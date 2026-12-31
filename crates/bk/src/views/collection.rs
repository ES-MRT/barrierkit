use freya_core::prelude::*;
use ragnarok::CursorPoint;
use std::any::Any;
use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::ops::Range;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};
use torin::prelude::{Alignment, Area as Frame, Content, Direction, Gaps, Position, Size};

/// The grid's tokens, for an app that lays items out on it (a free arrangement's Clean Up By).
pub use ctdesign::COLLECTION;
use ctdesign::{
    DRAG, FOCUS_RING, Font, HAIRLINE, Rgba, SUBHEADLINE, TAG_DOTS, TITLEBAR_DOUBLE_CLICK,
};

use crate::adornments::TagDots;
use crate::context_menu::open_context_menu;
use crate::drag::{DragPayload, DragPicture, DragTile, StartDrag};
use crate::elements::{Overrides, forward_overrides};
use crate::fonts::measure_face;
use crate::interaction::{Interaction, track_modifiers, use_held_modifiers, use_interaction};
use crate::menu::{MenuItem, truncate_middle};
use crate::platform::{KitSender, OwnedTimers, Timer, use_owned_timers, window_activated};
use crate::scroll::{ScrollController, ScrollView, use_scroll_controller, use_visible_rows};
use crate::search_popover::{Entry, SearchResults, use_search_popover};
use crate::style::text;
use crate::styles::{
    CollectionViewStyle, ControlState, Edge, LayoutDirection, Painted, Paints, Role, ShapeStyle,
    StateValue, SystemColor, TextViewStyle, Theme, appearance_index, resolve,
};
use crate::symbol::Image;
use crate::theme::{color, resolved};
use crate::views::text_view::{KeyPress, TextView};

type ContextMenu = (Callback<Vec<usize>, Vec<MenuItem>>, Callback<String, ()>);
// A drag that left this view: its items, where it started, the scroll offset then and the files it
// carries, sorted.
type Flight = (Vec<usize>, CursorPoint, i32, Vec<PathBuf>);

type FreeArrangement = (Rc<Vec<Option<(f32, f32)>>>, Callback<Vec<(f32, f32)>, ()>);
pub(crate) type DropDestination = (
    Callback<usize, bool>,
    Callback<(Vec<PathBuf>, Option<usize>), ()>,
);

#[derive(PartialEq)]
pub struct CollectionView {
    label: Cow<'static, str>,
    names: Rc<Vec<Cow<'static, str>>>,
    icons: Option<Callback<(usize, f32), Element>>,
    tag_dots: Option<Callback<usize, Vec<(Rgba, Rgba)>>>,
    item_info: Option<Callback<usize, Option<String>>>,
    selection: Option<State<Vec<usize>>>,
    selection_disabled: Option<Callback<usize, bool>>,
    selection_frame: Option<Callback<Frame, ()>>,
    primary_action: Option<Callback<Vec<usize>, ()>>,
    context_menu: Option<ContextMenu>,
    editing: Option<(usize, FieldEditor)>,
    rename_action: Option<Callback<usize, ()>>,
    background_action: Option<Callback<(), ()>>,
    draggable: Option<Callback<Vec<usize>, DragPayload>>,
    drag_preview: Option<Callback<usize, Option<Bytes>>>,
    free: Option<FreeArrangement>,
    snaps_to_grid: bool,
    drop_destination: Option<DropDestination>,
    sections: Vec<(usize, Cow<'static, str>)>,
    visibility_change: Option<Callback<Range<usize>, ()>>,
    style: Theme,
    overrides: Overrides,
}

impl CollectionView {
    pub fn new(label: impl Into<Cow<'static, str>>) -> Self {
        Self {
            label: label.into(),
            names: Rc::default(),
            icons: None,
            tag_dots: None,
            item_info: None,
            selection: None,
            selection_disabled: None,
            selection_frame: None,
            primary_action: None,
            context_menu: None,
            editing: None,
            rename_action: None,
            background_action: None,
            draggable: None,
            drag_preview: None,
            free: None,
            snaps_to_grid: false,
            drop_destination: None,
            sections: Vec::new(),
            visibility_change: None,
            style: Theme::tengen(),
            overrides: Overrides::default(),
        }
    }

    pub fn style(
        mut self,
        restyle: impl Fn(CollectionViewStyle) -> CollectionViewStyle + 'static,
    ) -> Self {
        self.style = self.style.style(restyle);
        self
    }

    /// Adds a tile for each of `names`, after those added before.
    pub fn items<S: Into<Cow<'static, str>>>(mut self, names: impl IntoIterator<Item = S>) -> Self {
        Rc::make_mut(&mut self.names).extend(names.into_iter().map(Into::into));
        self
    }

    /// An item's icon, an `Image` without a size at the style's `icon_size`, asked only for the items mounted.
    pub fn icons<V: IntoElement + 'static>(mut self, icon: impl Fn(usize) -> V + 'static) -> Self {
        self.icons = Some(Callback::new(move |(index, size)| {
            let mut icon = icon(index);
            if let Some(image) = (&mut icon as &mut dyn Any).downcast_mut::<Image>() {
                *image = image.clone().default_size(size);
            }
            icon.into_element()
        }));
        self
    }

    /// An item's tag dots before its name, as Finder's icon view draws them (`TagDots`), asked only for the items
    /// mounted.
    pub fn tag_dots(mut self, dots: impl Fn(usize) -> Vec<(Rgba, Rgba)> + 'static) -> Self {
        self.tag_dots = Some(Callback::new(dots));
        self
    }

    /// A line under an item's name, in the style's `info_font` and `info` ink, as Finder's «Show item info»
    /// (a folder's item count, a file's size), asked only for the items mounted; `None` adds none.
    pub fn item_info(mut self, info: impl Fn(usize) -> Option<String> + 'static) -> Self {
        self.item_info = Some(Callback::new(info));
        self
    }

    pub fn selection(mut self, selection: State<Vec<usize>>) -> Self {
        self.selection = Some(selection);
        self
    }

    /// SwiftUI's `selectionDisabled(_:)` per item: one it holds for is drawn dimmed, and neither the pointer nor the
    /// keyboard selects or opens it, as a file an open panel does not allow.
    pub fn selection_disabled(mut self, disabled: impl Fn(usize) -> bool + 'static) -> Self {
        self.selection_disabled = Some(Callback::new(disabled));
        self
    }

    /// Gets the frame of the last selected item's icon, in window points, each time it is laid out.
    pub fn on_selection_frame(mut self, action: impl Into<Callback<Frame, ()>>) -> Self {
        self.selection_frame = Some(action.into());
        self
    }

    /// Runs on a double click of an item with the selection, or only that item without `.selection`.
    pub fn primary_action(mut self, action: impl Into<Callback<Vec<usize>, ()>>) -> Self {
        self.primary_action = Some(action.into());
        self
    }

    /// A secondary click builds the menu for the selection, the clicked item alone when it is not
    /// selected, or no items on empty space; `on_activate` gets the chosen item's id.
    pub fn context_menu(
        mut self,
        menu: impl Fn(Vec<usize>) -> Vec<MenuItem> + 'static,
        on_activate: impl Into<Callback<String, ()>>,
    ) -> Self {
        self.context_menu = Some((Callback::new(menu), on_activate.into()));
        self
    }

    /// Starts a section with a header before the items added next, as SwiftUI's `Section` in a
    /// grid and Finder's groups.
    pub fn section(mut self, title: impl Into<Cow<'static, str>>) -> Self {
        self.sections.push((self.names.len(), title.into()));
        self
    }

    /// Draws `editor` in place of item `index`'s name, as Finder's inline rename.
    pub fn editing(mut self, index: usize, editor: FieldEditor) -> Self {
        self.editing = Some((index, editor));
        self
    }

    /// Runs on Return with exactly one item selected and no name being edited, as Finder starts a rename.
    pub fn rename_action(mut self, action: impl Into<Callback<usize, ()>>) -> Self {
        self.rename_action = Some(action.into());
        self
    }

    /// Runs when a primary click on empty space ends where it began, so not for a rubber band.
    pub fn background_action(mut self, action: impl Into<Callback<(), ()>>) -> Self {
        self.background_action = Some(action.into());
        self
    }

    /// A press on an item that moves past `DRAG.threshold` starts a system drag of what `payload`
    /// makes of the selection, or of that item alone without `.selection`.
    pub fn draggable(mut self, payload: impl Fn(Vec<usize>) -> DragPayload + 'static) -> Self {
        self.draggable = Some(Callback::new(payload));
        self
    }

    /// The encoded image (PNG) a drag shows for an item, the one the view draws as its icon; without
    /// it a drag of files shows the system's icon for each.
    pub fn drag_preview(mut self, preview: impl Fn(usize) -> Option<Bytes> + 'static) -> Self {
        self.drag_preview = Some(Callback::new(preview));
        self
    }

    /// Finder's free arrangement (Sort By None): each item's tile at its position in grid cells, or,
    /// without one, in the next free cell in reading order, which `on_move` then reports so the item
    /// keeps it once any item has a position. A drag of the view's own items onto space or onto themselves moves them by the
    /// pointer's offset instead of dropping them (⌥ still drops, to copy); `on_move` gets every
    /// item's position. The dragged items are no drop target.
    pub fn free_positions(
        mut self,
        positions: Vec<Option<(f32, f32)>>,
        on_move: impl Into<Callback<Vec<(f32, f32)>, ()>>,
    ) -> Self {
        self.free = Some((Rc::new(positions), on_move.into()));
        self
    }

    /// In a free arrangement, a moved item lands in the nearest free cell, as Finder's snap to grid.
    pub fn snaps_to_grid(mut self, snaps: bool) -> Self {
        self.snaps_to_grid = snaps;
        self
    }

    /// Calls `action` with the items it mounts each time they change: the rows in view and one more each way, by
    /// index, first to last.
    pub fn on_scroll_target_visibility_change(
        mut self,
        action: impl Into<Callback<Range<usize>, ()>>,
    ) -> Self {
        self.visibility_change = Some(action.into());
        self
    }

    /// Files dropped on the view go to `action` with the item under the pointer when `accepts`
    /// takes it. A drag held over such an item highlights it, and after `DRAG.spring_delay_ms`
    /// runs the primary action on it, as Finder's spring-loaded folders.
    pub fn drop_destination(
        mut self,
        accepts: impl Fn(usize) -> bool + 'static,
        action: impl Into<Callback<(Vec<PathBuf>, Option<usize>), ()>>,
    ) -> Self {
        self.drop_destination = Some((Callback::new(accepts), action.into()));
        self
    }
}

/// AppKit's field editor over an item's name: Return commits, Escape cancels and losing the focus
/// commits; the `selection` characters start selected.
#[derive(Clone, PartialEq)]
pub struct FieldEditor {
    value: State<String>,
    selection: Range<usize>,
    on_commit: Callback<(), ()>,
    on_cancel: Callback<(), ()>,
    suggestions: Vec<String>,
}

impl FieldEditor {
    pub fn new(
        value: State<String>,
        on_commit: impl Into<Callback<(), ()>>,
        on_cancel: impl Into<Callback<(), ()>>,
    ) -> Self {
        let selection = 0..value.peek().chars().count();
        Self {
            value,
            selection,
            on_commit: on_commit.into(),
            on_cancel: on_cancel.into(),
            suggestions: Vec::new(),
        }
    }

    pub fn selection(mut self, characters: Range<usize>) -> Self {
        self.selection = characters;
        self
    }

    /// macOS 27's Suggest File Names: a drop-down under the field lists `names`, and choosing one puts it in the field,
    /// still being edited; the field keeps the keyboard.
    pub fn text_input_suggestions(mut self, names: Vec<String>) -> Self {
        self.suggestions = names;
        self
    }

    // `owner` is the view that drew the field: Return and Escape give it the focus back.
    pub(crate) fn field(&self, font: Font, inset: f32, radius: f32, owner: Interaction) -> Element {
        let paints = Paints::current(ControlState::default());
        let (on_commit, on_cancel, commit) = (
            self.on_commit.clone(),
            self.on_cancel.clone(),
            self.on_commit.clone(),
        );
        rect()
            .padding(Gaps::new_all(inset))
            .corner_radius(radius)
            .painted(
                &paints,
                &StateValue::new(ShapeStyle::Role(Role::TextBackground)),
            )
            .border(
                Border::new()
                    .width(FOCUS_RING.width)
                    .alignment(BorderAlignment::Inner)
                    .fill(color(resolved().focus_ring)),
            )
            .child(
                TextView::new(
                    self.value,
                    font.family,
                    font.size as f32,
                    font.line_height as f32,
                    color(paints.color(&ShapeStyle::Role(Role::Label))),
                )
                .style(|style| TextViewStyle {
                    padding_x: 0.0,
                    ..style
                })
                .width(Size::auto())
                .auto_focus(true)
                .selection(self.selection.clone())
                .on_key(move |press: KeyPress| match press.key {
                    Key::Named(NamedKey::Enter) => {
                        on_commit.call(());
                        owner.request_focus();
                        true
                    }
                    Key::Named(NamedKey::Escape) => {
                        on_cancel.call(());
                        owner.request_focus();
                        true
                    }
                    _ => false,
                })
                .on_focus_change(move |focused: bool| {
                    if !focused {
                        commit.call(());
                    }
                }),
            )
            .maybe_child((!self.suggestions.is_empty()).then(|| NameSuggestions {
                names: self.suggestions.clone(),
                value: self.value,
            }))
            .into_element()
    }
}

// The field's drop-down of suggested names: a line under the text anchors the search pop-over, which takes no grab.
// shortcut: rows are chosen with the pointer only; route ↑, ↓ and Return from the field if the keyboard is wanted.
#[derive(PartialEq)]
struct NameSuggestions {
    names: Vec<String>,
    value: State<String>,
}

impl Component for NameSuggestions {
    fn render(&self) -> impl IntoElement {
        let mut anchor = use_state(Frame::default);
        let dismissed = use_state(|| false);
        let entries = self
            .names
            .iter()
            .map(|name| {
                let (name, mut value, mut dismissed) = (name.clone(), self.value, dismissed);
                Entry::Result {
                    tile: None,
                    title: name.clone().into(),
                    subtitle: None,
                    on_select: Callback::new(move |()| {
                        value.set(name.clone());
                        dismissed.set(true);
                    }),
                }
            })
            .collect();
        let style: crate::styles::SettingsWindowStyle =
            crate::styles::resolve(&crate::styles::Theme::tengen());
        let widest = self
            .names
            .iter()
            .map(|name| crate::menu::measure_text(name, style.title_font.size as f32))
            .fold(0.0, f32::max)
            + 2.0 * (style.result_padding_x + style.popover_padding);
        let mut field = *anchor.read();
        field.size.width = field.size.width.max(widest.ceil());
        use_search_popover(
            (!*dismissed.read()).then_some(SearchResults {
                entries,
                accent_highlight: false,
                active: None,
            }),
            field,
            &crate::styles::Theme::tengen(),
            move || {
                let mut dismissed = dismissed;
                dismissed.set(true);
            },
        );
        rect()
            .width(Size::fill())
            .height(Size::px(0.0))
            .on_sized(move |event: Event<SizedEventData>| anchor.set_if_modified(event.area))
    }
}

/// Home, End, Page Up and Page Down scroll a view by `page` within `limit` and leave the selection, as
/// Finder's views do; `false` for any other key.
pub(crate) fn scroll_by_key(
    controller: ScrollController,
    key: &NamedKey,
    page: f32,
    limit: f32,
) -> bool {
    let (_, offset): (i32, i32) = controller.into();
    let to = match key {
        NamedKey::Home => 0.0,
        NamedKey::End => -limit,
        NamedKey::PageUp => offset as f32 + page,
        NamedKey::PageDown => offset as f32 - page,
        _ => return false,
    };
    let mut inner = controller.raw();
    inner.scroll_to_y(to.clamp(-limit, 0.0) as i32);
    true
}

pub fn select(current: &[usize], index: usize, held: Modifiers) -> Vec<usize> {
    if held.contains(Modifiers::SHIFT)
        && let Some(&anchor) = current.last()
    {
        let mut range: Vec<usize> = if anchor <= index {
            (anchor + 1..=index).collect()
        } else {
            (index..anchor).rev().collect()
        };
        range.push(anchor);
        return range;
    }
    if !held.intersects(Modifiers::CONTROL | Modifiers::META) {
        return vec![index];
    }
    let mut next: Vec<usize> = current.iter().copied().filter(|&i| i != index).collect();
    if next.len() == current.len() {
        next.push(index);
    }
    next
}

/// Finder's icon name: lines end at the last space or after the last hyphen that fits (UAX #14),
/// or inside a word wider than `width`, and the last line keeps its start and end around an ellipsis.
pub fn name_lines(
    name: &str,
    width: f32,
    lines: usize,
    measure: impl Fn(&str) -> f32,
) -> Vec<String> {
    let mut rest = name.trim();
    let mut wrapped = Vec::new();
    while wrapped.len() + 1 < lines && measure(rest) > width {
        let ends: Vec<usize> = rest.char_indices().skip(1).map(|(at, _)| at).collect();
        let fitting = ends.partition_point(|&end| measure(&rest[..end]) <= width);
        let overflow = ends.get(fitting).copied().unwrap_or(rest.len());
        let end = rest[..overflow]
            .char_indices()
            .filter_map(|(at, letter)| match letter {
                ' ' if at > 0 => Some(at),
                '-' if at > 0 && at + 1 < overflow => Some(at + 1),
                _ => None,
            })
            .next_back()
            .unwrap_or_else(|| fitting.checked_sub(1).map_or(overflow, |last| ends[last]));
        wrapped.push(rest[..end].trim_end().to_owned());
        rest = rest[end..].trim_start();
    }
    wrapped.push(truncate_middle(rest, width, measure));
    wrapped
}

/// The item an arrow key moves to through the grid's visual `rows` (item ranges, top to
/// bottom); the first item when none is current.
pub fn grid_step(current: Option<usize>, rows: &[Range<usize>], key: NamedKey) -> Option<usize> {
    let last = rows.last()?.end.checked_sub(1)?;
    let Some(at) = current else {
        return Some(0);
    };
    let row = rows.iter().position(|row| row.contains(&at))?;
    let column = at - rows[row].start;
    let beside = |row: &Range<usize>| (row.start + column).min(row.end - 1);
    Some(match key {
        NamedKey::ArrowLeft => at.saturating_sub(1),
        NamedKey::ArrowRight => (at + 1).min(last),
        NamedKey::ArrowUp => row.checked_sub(1).map_or(at, |above| beside(&rows[above])),
        NamedKey::ArrowDown => rows.get(row + 1).map_or(at, beside),
        _ => at,
    })
}

/// The first selectable item that repeating `step` from `from` reaches; None when the steps end before one.
pub(crate) fn step_to_selectable(
    from: Option<usize>,
    step: impl Fn(Option<usize>) -> Option<usize>,
    selectable: impl Fn(usize) -> bool,
) -> Option<usize> {
    std::iter::successors(step(from), |at| step(Some(*at)).filter(|next| next != at))
        .find(|at| selectable(*at))
}

/// Counts a press, or a drag, for Finder's click-to-rename: one that comes before the pause cancels a pending rename.
pub(crate) fn rename_press(mut clock: State<u64>) -> u64 {
    let serial = *clock.peek() + 1;
    clock.set(serial);
    serial
}

/// Finder's click-to-rename: runs `rename` once the double-click pause passes with no other press, while `still`
/// holds, as a second press on the sole selection's name.
pub(crate) fn rename_after_pause(
    (timers, clock): (OwnedTimers, State<u64>),
    serial: u64,
    still: impl Fn() -> bool + 'static,
    rename: impl Fn() + 'static,
) {
    let pause = Duration::from_millis(TITLEBAR_DOUBLE_CLICK.interval_ms as u64);
    timers.after(pause, move || {
        if clock.try_peek().is_some_and(|now| *now == serial) && still() {
            rename();
        }
    });
}

/// A drag's autoscroll while it rests at an edge: AppKit repeats the hover there, Wayland sends one per motion, so a
/// repeat runs `scroll` whenever no hover came within a tick.
#[derive(Clone, Default)]
pub(crate) struct RestingScroll {
    timer: Rc<RefCell<Option<Timer>>>,
    last: Rc<Cell<Option<Instant>>>,
}

impl RestingScroll {
    pub(crate) fn hovered(&self, timers: OwnedTimers, scroll: impl Fn() + 'static) {
        self.last.set(Some(Instant::now()));
        if self.timer.borrow().is_some() {
            return;
        }
        let tick = Duration::from_millis(DRAG.autoscroll_tick_ms as u64);
        let last = self.last.clone();
        *self.timer.borrow_mut() = Some(timers.every(tick, move || {
            if last.get().is_some_and(|at| at.elapsed() > tick) {
                scroll();
            }
        }));
    }

    pub(crate) fn stop(&self) {
        if let Some(timer) = self.timer.borrow_mut().take() {
            timer.invalidate();
        }
        self.last.set(None);
    }
}

/// A spring under a drag changes what lies under a pointer that has not moved (L68): until a hover comes from another
/// point, a drop takes the view's own folder, not what is now under the pointer.
#[derive(Clone, Copy)]
pub(crate) struct StillPointer {
    sprung_at: State<Option<CursorPoint>>,
    last: State<CursorPoint>,
}

pub(crate) fn use_still_pointer() -> StillPointer {
    StillPointer {
        sprung_at: use_state(|| None),
        last: use_state(CursorPoint::default),
    }
}

impl StillPointer {
    pub(crate) fn hovered(self, at: CursorPoint) {
        let (mut sprung_at, mut last) = (self.sprung_at, self.last);
        if sprung_at.peek().is_some_and(|sprung| sprung != at) {
            sprung_at.set(None);
        }
        last.set_if_modified(at);
    }

    pub(crate) fn sprung(self) {
        let mut sprung_at = self.sprung_at;
        sprung_at.set(Some(*self.last.peek()));
    }

    pub(crate) fn holds(self) -> bool {
        self.sprung_at.peek().is_some()
    }

    pub(crate) fn ended(self) {
        let mut sprung_at = self.sprung_at;
        sprung_at.set_if_modified(None);
    }
}

pub fn type_select_prefix(typed: &mut (String, Instant), letters: &str) -> Option<String> {
    if typed.1.elapsed() > Duration::from_millis(COLLECTION.type_select_ms as u64) {
        typed.0.clear();
    }
    if typed.0.is_empty() && letters.trim().is_empty() {
        return None;
    }
    typed.0.push_str(letters);
    typed.1 = Instant::now();
    Some(typed.0.clone())
}

/// The item Tab (⇧Tab with `back`) picks after `current`: the next (previous) name alphabetically, ignoring case,
/// whatever the order shown, as Finder's; the first (last) name when nothing is chosen.
pub fn tab_select<'a>(
    names: impl Iterator<Item = &'a str>,
    current: Option<usize>,
    back: bool,
) -> Option<usize> {
    let mut by_name: Vec<(String, usize)> = names
        .enumerate()
        .map(|(index, name)| (name.to_lowercase(), index))
        .collect();
    by_name.sort();
    let last = by_name.len().checked_sub(1)?;
    let place = current.and_then(|current| by_name.iter().position(|(_, index)| *index == current));
    let step = match (place, back) {
        (None, false) => 0,
        (None, true) => last,
        (Some(place), false) => (place + 1).min(last),
        (Some(place), true) => place.saturating_sub(1),
    };
    Some(by_name[step].1)
}

pub fn type_select<'a>(names: impl Iterator<Item = &'a str> + Clone, typed: &str) -> Option<usize> {
    let typed = typed.to_lowercase();
    names
        .clone()
        .position(|name| name.to_lowercase().starts_with(&typed))
        .or_else(|| {
            names
                .map(str::to_lowercase)
                .enumerate()
                .filter(|(_, name)| *name > typed)
                .min_by(|(_, a), (_, b)| a.cmp(b))
                .map(|(index, _)| index)
        })
}

type Area = (f32, f32, f32, f32);

#[derive(Clone, PartialEq)]
struct Grid {
    padding: f32,
    tile: (f32, f32),
    icon_box: f32,
    label_top: f32,
    label_inset: f32,
    label_height: f32,
    // The name right of the icon (`Edge::Trailing`), centered on it.
    trailing: bool,
    // Each visual row: its items and its top; a section's header sits above its first row.
    rows: Rc<Vec<(Range<usize>, f32)>>,
    // A free arrangement's cell of each item, which replaces the rows.
    cells: Option<Rc<Vec<(f32, f32)>>>,
    columns: usize,
    height: f32,
}

impl Grid {
    fn new(
        style: &CollectionViewStyle,
        width: f32,
        count: usize,
        sections: &[usize],
        free: Option<&[Option<(f32, f32)>]>,
        expanded: &HashSet<usize>,
    ) -> Self {
        let icon_box = style.icon_size + 2.0 * style.backing_padding();
        let columns = (((width - 2.0 * style.padding) / style.tile_width).floor() as usize).max(1);
        let cells = free.map(|positions| Rc::new(placed(positions, count, columns)));
        let header = if sections.is_empty() {
            0.0
        } else {
            style.header_height
        };
        let starts: Vec<usize> = std::iter::once(0)
            .chain(sections.iter().copied().filter(|&start| start > 0))
            .collect();
        let mut top = style.padding;
        let mut rows = Vec::new();
        for (position, &start) in starts.iter().enumerate() {
            let end = starts.get(position + 1).copied().unwrap_or(count);
            top += header;
            let collapsed = sections
                .iter()
                .position(|&section| section == start)
                .is_some_and(|section| !expanded.contains(&section));
            let step = if collapsed {
                (end - start).max(1)
            } else {
                columns
            };
            for first in (start..end).step_by(step) {
                rows.push((first..(first + step).min(end), top));
                top += style.tile_height;
            }
        }
        Self {
            padding: style.padding,
            tile: (style.tile_width, style.tile_height),
            icon_box,
            label_top: icon_box + style.label_spacing,
            label_inset: style.label_padding_x,
            label_height: COLLECTION.label_lines * style.font.line_height as f32
                + 2.0 * style.label_padding_y,
            trailing: style.label_position == Edge::Trailing,
            height: cells.as_ref().map_or(top + style.padding, |cells| {
                cells
                    .iter()
                    .map(|cell| style.padding + (cell.1 + 1.0) * style.tile_height)
                    .fold(style.padding, f32::max)
                    + style.padding
            }),
            rows: Rc::new(rows),
            cells,
            columns,
        }
    }

    // The free arrangement's step from `from` toward the arrow: the nearest tile that way, a tile off
    // to the side counting double; with nothing selected, the first tile in reading order.
    // shortcut: the weights are not measured against Finder; measure them if arrows land oddly.
    fn free_step(&self, from: Option<usize>, key: NamedKey) -> Option<usize> {
        let cells = self.cells.as_ref()?;
        let Some(from) = from.filter(|&from| from < cells.len()) else {
            return (0..cells.len())
                .min_by(|&a, &b| reading(cells[a]).total_cmp(&reading(cells[b])));
        };
        let at = cells[from];
        let score = |cell: (f32, f32)| {
            let (dx, dy) = (cell.0 - at.0, cell.1 - at.1);
            let (ahead, aside) = match key {
                NamedKey::ArrowLeft => (-dx, dy),
                NamedKey::ArrowRight => (dx, dy),
                NamedKey::ArrowUp => (-dy, dx),
                _ => (dy, dx),
            };
            (ahead > 0.0).then_some(ahead + 2.0 * aside.abs())
        };
        (0..cells.len())
            .filter(|&index| index != from)
            .filter_map(|index| score(cells[index]).map(|score| (index, score)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(index, _)| index)
    }

    fn rows(&self) -> Vec<Range<usize>> {
        self.rows.iter().map(|(items, _)| items.clone()).collect()
    }

    // The left edge and top of the tile of `index`.
    fn slot(&self, index: usize) -> (f32, f32) {
        if let Some(cell) = self.cells.as_ref().and_then(|cells| cells.get(index)) {
            return (
                self.padding + cell.0 * self.tile.0,
                self.padding + cell.1 * self.tile.1,
            );
        }
        let row = self.rows.partition_point(|(items, _)| items.end <= index);
        self.rows
            .get(row)
            .filter(|(items, _)| items.contains(&index))
            .map_or((self.padding, self.padding), |(items, top)| {
                (
                    self.padding + (index - items.start) as f32 * self.tile.0,
                    *top,
                )
            })
    }

    // The icon's backing and the name's area: what a rubber band must touch to take the item.
    fn targets(&self, index: usize) -> [Area; 2] {
        let (left, top) = self.slot(index);
        if self.trailing {
            let icon_left = left + COLLECTION.trailing_icon_inset;
            let icon_top = top + (self.tile.1 - self.icon_box) / 2.0;
            let label_left = icon_left + self.icon_box + COLLECTION.trailing_label_gap;
            let label_top = top + (self.tile.1 - self.label_height) / 2.0;
            return [
                (
                    icon_left,
                    icon_top,
                    icon_left + self.icon_box,
                    icon_top + self.icon_box,
                ),
                (
                    label_left,
                    label_top,
                    label_left + COLLECTION.trailing_label_width,
                    label_top + self.label_height,
                ),
            ];
        }
        let icon_left = left + (self.tile.0 - self.icon_box) / 2.0;
        let label_top = top + self.label_top;
        [
            (
                icon_left,
                top,
                icon_left + self.icon_box,
                top + self.icon_box,
            ),
            (
                left + self.label_inset,
                label_top,
                left + self.tile.0 - self.label_inset,
                label_top + self.label_height,
            ),
        ]
    }

    // The items whose rows overlap the band `shown` of the grid: only those mount.
    fn mounted(&self, count: usize, shown: Range<f32>) -> Vec<usize> {
        let in_view = |top: f32| top + self.tile.1 > shown.start && top < shown.end;
        match &self.cells {
            Some(_) => (0..count)
                .filter(|&index| in_view(self.slot(index).1))
                .collect(),
            None => self
                .rows
                .iter()
                .filter(|(_, top)| in_view(*top))
                .flat_map(|(items, _)| items.clone())
                .collect(),
        }
    }

    // The top and bottom of the row that holds `index`, its margin included at the ends.
    fn row_span(&self, index: usize) -> (f32, f32) {
        let (_, top) = self.slot(index);
        (top - self.padding, top + self.tile.1 + self.padding)
    }

    fn hits(&self, band: Area, count: usize) -> impl Iterator<Item = usize> {
        let grid = self.clone();
        (0..count).filter(move |&index| {
            grid.targets(index)
                .iter()
                .any(|&(left, top, right, bottom)| {
                    left < band.2 && band.0 < right && top < band.3 && band.1 < bottom
                })
        })
    }
}

// The dragged `items` as the grid draws them selected, from the pointer `at` in grid points: each
// icon's square with its preview, and its name's lines on one backing under it.
fn drag_tiles(
    grid: &Grid,
    style: &CollectionViewStyle,
    names: &[Cow<'static, str>],
    preview: Option<&Callback<usize, Option<Bytes>>>,
    items: &[usize],
    at: (f32, f32),
) -> Vec<DragTile> {
    let line = style.font.line_height as f32;
    let icon_box = style.icon_size + 2.0 * style.backing_padding();
    let measure = |text: &str| measure_face(text, style.font);
    items
        .iter()
        .filter_map(|&index| {
            let name = names.get(index)?;
            let (left, top) = grid.slot(index);
            let width = match grid.trailing {
                true => COLLECTION.trailing_label_width,
                false => style.tile_width,
            } - 2.0 * style.label_padding_x;
            let lines: Vec<(String, f32)> =
                name_lines(name, width, COLLECTION.label_lines as usize, measure)
                    .into_iter()
                    .map(|text| {
                        let text_width = measure(&text);
                        (text, text_width)
                    })
                    .collect();
            let widest = lines.iter().map(|(_, width)| *width).fold(0.0, f32::max);
            let backing = (
                widest + 2.0 * style.label_padding_x,
                lines.len() as f32 * line + 2.0 * style.label_padding_y,
            );
            let (icon, backing) = match grid.trailing {
                true => {
                    let icon_top = top + (style.tile_height - icon_box) / 2.0;
                    (
                        (
                            left + COLLECTION.trailing_icon_inset + style.backing_padding(),
                            icon_top + style.backing_padding(),
                        ),
                        (
                            left + COLLECTION.trailing_icon_inset
                                + icon_box
                                + COLLECTION.trailing_label_gap,
                            top + (style.tile_height - backing.1) / 2.0,
                            backing.0,
                            backing.1,
                        ),
                    )
                }
                false => (
                    (
                        left + (style.tile_width - style.icon_size) / 2.0,
                        top + style.backing_padding(),
                    ),
                    (
                        left + (style.tile_width - backing.0) / 2.0,
                        top + icon_box + style.label_spacing,
                        backing.0,
                        backing.1,
                    ),
                ),
            };
            Some(DragTile {
                icon: (icon.0 - at.0, icon.1 - at.1, style.icon_size),
                image: preview.and_then(|preview| preview.call(index)),
                backing: (backing.0 - at.0, backing.1 - at.1, backing.2, backing.3),
                lines,
            })
        })
        .collect()
}

// Rows first, then columns: the order Finder reads a free arrangement in.
fn reading(cell: (f32, f32)) -> f32 {
    cell.1 * 1e4 + cell.0
}

// The whole cells a tile at `tile` overlaps, those less than a cell away both ways: one or two each way.
fn covered(tile: (f32, f32)) -> impl Iterator<Item = (i32, i32)> {
    let span = |at: f32| {
        let first = at.floor() as i32;
        first..=first + i32::from(at.fract() != 0.0)
    };
    span(tile.0).flat_map(move |x| span(tile.1).map(move |y| (x, y)))
}

fn taken(tiles: impl IntoIterator<Item = (f32, f32)>) -> HashSet<(i32, i32)> {
    tiles.into_iter().flat_map(covered).collect()
}

// Every item's cell: its own position, or for an item without one the next cell in reading order,
// `columns` wide, that no tile overlaps, where Finder puts a new item.
fn placed(positions: &[Option<(f32, f32)>], count: usize, columns: usize) -> Vec<(f32, f32)> {
    let columns = columns.max(1);
    let mut taken = taken(positions.iter().flatten().copied());
    let mut next = 0;
    (0..count)
        .map(|index| {
            if let Some(cell) = positions.get(index).copied().flatten() {
                return cell;
            }
            let cell = loop {
                let cell = ((next % columns) as i32, (next / columns) as i32);
                next += 1;
                if !taken.contains(&cell) {
                    break cell;
                }
            };
            taken.insert(cell);
            (cell.0 as f32, cell.1 as f32)
        })
        .collect()
}

// The whole cell nearest `at` that no tile in `taken` overlaps, never left of column 0 or above row 0,
// as Finder's snap to grid places a dropped item; distances are in points, by the grid's `pitch`.
fn nearest_free_cell(at: (f32, f32), taken: &HashSet<(i32, i32)>, pitch: (f32, f32)) -> (i32, i32) {
    // A NaN or infinite position, or a pitch under a point, would never let the ring search end.
    let at = if at.0.is_finite() && at.1.is_finite() {
        at
    } else {
        (0.0, 0.0)
    };
    let pitch = (pitch.0.max(1.0), pitch.1.max(1.0));
    let start = (at.0.round().max(0.0) as i32, at.1.round().max(0.0) as i32);
    // Ties go to the same row, then left, as Finder's Clean Up moved f.txt off e.txt.
    let key = |cell: (i32, i32)| {
        let (dx, dy) = (cell.0 as f32 - at.0, cell.1 as f32 - at.1);
        (
            (dx * pitch.0).powi(2) + (dy * pitch.1).powi(2),
            dy.abs(),
            cell.0 as f32,
        )
    };
    let mut best: Option<(i32, i32)> = None;
    for ring in 0i32.. {
        // A ring's cells are at least `ring - 0.5` cells away one way: past the best, nothing nearer.
        let near = (ring as f32 - 0.5).max(0.0) * pitch.0.min(pitch.1);
        if best.is_some_and(|best| near * near > key(best).0) {
            break;
        }
        let edges = (-ring..=ring)
            .flat_map(|dx| [(dx, -ring), (dx, ring)])
            .chain((1 - ring..ring).flat_map(|dy| [(-ring, dy), (ring, dy)]));
        for cell in edges.map(|(dx, dy)| (start.0 + dx, start.1 + dy)) {
            let free = cell.0 >= 0 && cell.1 >= 0 && !taken.contains(&cell);
            if free && best.is_none_or(|best| key(cell) < key(best)) {
                best = Some(cell);
            }
        }
    }
    best.expect("an unbounded grid always has a free cell")
}

/// Finder's Clean Up of a free arrangement: in reading order, each `cleaned` item (an index into
/// `positions`, in grid cells as [`CollectionView::free_positions`] takes them) goes to its nearest
/// whole cell no other item holds, distances weighed by the grid's `pitch` in points; the rest stay.
pub fn clean_up(positions: &[(f32, f32)], cleaned: &[usize], pitch: (f32, f32)) -> Vec<(f32, f32)> {
    let moving: HashSet<usize> = cleaned.iter().copied().collect();
    let mut taken = taken(
        (0..positions.len())
            .filter(|index| !moving.contains(index))
            .map(|index| positions[index]),
    );
    let mut order: Vec<usize> = cleaned
        .iter()
        .copied()
        .filter(|&index| index < positions.len())
        .collect();
    order.sort_by(|&a, &b| reading(positions[a]).total_cmp(&reading(positions[b])));
    let mut next = positions.to_vec();
    for index in order {
        let cell = nearest_free_cell(positions[index], &taken, pitch);
        taken.insert(cell);
        next[index] = (cell.0 as f32, cell.1 as f32);
    }
    next
}

// The dragged items moved by `delta` cells, kept right of column 0, below row 0 and within the
// `columns` that fit; snapping puts each, in reading order, in its nearest free cell.
// shortcut: the view scrolls one way only, so a move stops at the last column; Finder scrolls sideways.
fn moved(
    cells: &[(f32, f32)],
    dragged: &[usize],
    delta: (f32, f32),
    snaps: bool,
    columns: usize,
    pitch: (f32, f32),
) -> Vec<(f32, f32)> {
    let dragged: Vec<usize> = dragged
        .iter()
        .copied()
        .filter(|&index| index < cells.len())
        .collect();
    let span = |axis: fn(&(f32, f32)) -> f32| {
        let values = dragged.iter().map(|&index| axis(&cells[index]));
        (
            values.clone().fold(f32::MAX, f32::min),
            values.fold(f32::MIN, f32::max),
        )
    };
    let ((left, right), (top, _)) = (span(|cell| cell.0), span(|cell| cell.1));
    let delta = (
        delta.0.min(columns.max(1) as f32 - 1.0 - right).max(-left),
        delta.1.max(-top),
    );
    let mut next = cells.to_vec();
    for &index in &dragged {
        next[index] = (cells[index].0 + delta.0, cells[index].1 + delta.1);
    }
    match snaps {
        true => clean_up(&next, &dragged, pitch),
        false => next,
    }
}

// The scroll a drag over `y` asks for: toward the end within `edge` of the bottom of the band
// `shown`, toward the start within `edge` of its top, more the nearer the edge; 0 elsewhere.
pub(crate) fn autoscroll(y: f32, (top, bottom): (f32, f32), edge: f32) -> f32 {
    if !(top..=bottom).contains(&y) {
        return 0.0;
    }
    match (edge - (bottom - y), edge - (y - top)) {
        (end, _) if end > 0.0 => end,
        (_, start) if start > 0.0 => -start,
        _ => 0.0,
    }
}

// The tiles wrapped in rows, each section under its header; torin 0.5.3 adds a wrapping node's extra
// rows on top of a fixed height, so the rows wrap inside a node of the section's height rather than in it, below its
// rows out of view. Finder shows a group as one row that scrolls sideways until «Show All» opens it into rows.
// shortcut: a group's sideways row mounts all its items while it is in view; mount only those scrolled into it if a
// group of thousands of items stalls.
// shortcut: a band or a drop over a row scrolled sideways reads the tiles at their unscrolled places; keep the row's
// offset in the grid if band selection in a scrolled group lands oddly.
fn sectioned(
    mut tiles: Vec<(usize, Element)>,
    sections: &[(usize, Cow<'static, str>)],
    grid: &Grid,
    expanded: &HashSet<usize>,
    (style, trailing): (&CollectionViewStyle, f32),
    toggle: Callback<usize, ()>,
) -> Vec<Element> {
    let (columns, total) = (grid.columns, grid.rows.last().map_or(0, |(row, _)| row.end));
    let wrap = |tiles: Vec<(usize, Element)>, items: Range<usize>| {
        let section_rows: Vec<&Range<usize>> = grid
            .rows
            .iter()
            .map(|(row, _)| row)
            .filter(|row| items.contains(&row.start))
            .collect();
        let above = tiles.first().map_or(0, |(first, _)| {
            section_rows
                .iter()
                .position(|row| row.contains(first))
                .unwrap_or(0)
        });
        rect()
            .width(Size::fill())
            .height(Size::px(section_rows.len() as f32 * style.tile_height))
            .padding(Gaps::new(above as f32 * style.tile_height, 0.0, 0.0, 0.0))
            .child(
                rect()
                    .width(Size::fill())
                    .direction(Direction::Horizontal)
                    .content(Content::wrap())
                    .children(tiles.into_iter().map(|(_, tile)| tile)),
            )
            .into_element()
    };
    if sections.is_empty() {
        return vec![wrap(tiles, 0..total)];
    }
    let paints = Paints::current(ControlState::default());
    let mut parts = Vec::new();
    let mut end = total;
    for (position, (start, title)) in sections.iter().enumerate().rev() {
        let rest = tiles.split_off(tiles.partition_point(|(index, _)| index < start));
        let items = *start..end;
        end = *start;
        let count = items.len();
        let collapsed = !expanded.contains(&position);
        let toggle = toggle.clone();
        let link = (count > columns).then(|| {
            let label = if collapsed {
                crate::i18n::text!("show-all-count", count = count)
            } else {
                crate::i18n::text!("show-less").to_string()
            };
            // Finder's Show All stands clear of an inspector over the view's trailing edge.
            rect()
                .position(
                    Position::new_absolute()
                        .right(style.header_inset + trailing)
                        .top(0.0),
                )
                .height(Size::fill())
                .main_align(Alignment::Center)
                .a11y_role(AccessibilityRole::Link)
                .a11y_alt(label.clone())
                .on_press(move |_| toggle.call(position))
                .child(text(
                    label,
                    SUBHEADLINE,
                    paints.color(&ShapeStyle::Role(Role::TertiaryLabel)),
                ))
        });
        let header = rect()
            .width(Size::fill())
            .height(Size::px(style.header_height))
            .direction(Direction::Horizontal)
            .cross_align(Alignment::Center)
            .padding(Gaps::new(0.0, 0.0, 0.0, style.header_inset))
            .maybe_child((position > 0).then(|| {
                rect()
                    .position(Position::new_absolute().left(0.0).top(0.0))
                    .width(Size::fill())
                    .height(Size::px(HAIRLINE))
                    .painted(&paints, &StateValue::new(style.separator.clone()))
            }))
            .child(text(
                title.clone(),
                style.header_font,
                paints.color(style.header_label.resolve(ControlState::default())),
            ))
            .maybe_child(link);
        parts.push(if collapsed {
            crate::scroll::ScrollView::new()
                .direction(Direction::Horizontal)
                .width(Size::fill())
                .height(Size::px(style.tile_height))
                .scroll_bar(false)
                .child(
                    rect()
                        .direction(Direction::Horizontal)
                        .children(rest.into_iter().map(|(_, tile)| tile)),
                )
                .into_element()
        } else {
            wrap(rest, items)
        });
        parts.push(header.into_element());
    }
    parts.reverse();
    parts
}

#[derive(Clone, PartialEq)]
struct Band {
    origin: (f64, f64),
    from: (f32, f32),
    to: (f32, f32),
    kept: Vec<usize>,
}

impl Band {
    fn pressed_at(&self) -> CursorPoint {
        CursorPoint::new(
            self.origin.0 + f64::from(self.from.0),
            self.origin.1 + f64::from(self.from.1),
        )
    }

    fn area(&self) -> Area {
        (
            self.from.0.min(self.to.0),
            self.from.1.min(self.to.1),
            self.from.0.max(self.to.0),
            self.from.1.max(self.to.1),
        )
    }
}

forward_overrides!(CollectionView);

impl Component for CollectionView {
    fn render(&self) -> impl IntoElement {
        let style: CollectionViewStyle = resolve(&self.style);
        let interaction = use_interaction();
        let claimed = use_hook(|| Rc::new(std::cell::Cell::new(false)));
        use_after_side_effect(move || {
            if !claimed.replace(true)
                && freya_core::accessibility::tree::ACCESSIBILITY_ROOT_ID.is_focused()
            {
                interaction.request_focus();
            }
        });
        let emphasized = interaction.focused() && window_activated();
        let held = use_held_modifiers();
        let mut width = use_state(|| 0.0f32);
        let mut viewport = use_state(|| 0.0f32);
        let controller = use_scroll_controller();
        // The ScrollView pads the grid by the bars over it; what is revealed must clear them too.
        let insets = crate::modifiers::use_safe_area_insets();
        let cleared = insets.top + insets.bottom;
        let mut cursor = use_state(|| None::<usize>);
        let mut typed = use_state(|| (String::new(), Instant::now()));
        let mut band = use_state(|| None::<Band>);
        let mut drag_start = use_state(|| None::<(CursorPoint, Vec<usize>)>);
        // Each press counts here, so a pending click-to-rename knows when another press, or a drag, came after it.
        let rename_clock = use_state(|| 0u64);
        let timers = use_owned_timers();
        let mut drop_target = use_state(|| None::<usize>);
        let mut origin = use_state(|| (0.0f32, 0.0f32));
        let dropped = use_hook(|| {
            Rc::new(RefCell::new((
                None::<usize>,
                Vec::<PathBuf>::new(),
                CursorPoint::default(),
            )))
        });
        let hovers = use_hook(|| Rc::new(Cell::new(0u64)));
        let space_hovers = hovers.clone();
        let still = use_still_pointer();
        let resting = use_hook(RestingScroll::default);
        let drag_y = use_hook(|| Rc::new(Cell::new(0.0f32)));
        let section_starts: Vec<usize> = self.sections.iter().map(|(start, _)| *start).collect();
        let free = self.free.clone();
        let mut expanded = use_state(HashSet::<usize>::new);
        // The grid lays out clear of an inspector over its trailing edge; a group's row runs on under it.
        let grid = Grid::new(
            &style,
            *width.read() - insets.trailing,
            self.names.len(),
            &section_starts,
            free.as_ref().map(|(positions, _)| &positions[..]),
            &expanded.read(),
        );
        // The items of a drag that left this view and where it started, to tell its drop back here.
        let in_flight = use_hook(|| Rc::new(RefCell::new(None::<Flight>)));
        let (band_grid, key_grid, placed_grid) = (grid.clone(), grid.clone(), grid.clone());
        let (flying, snaps) = (in_flight.clone(), self.snaps_to_grid);
        let draggable = self.draggable.clone();
        let kit = KitSender::get();
        let destination = self.drop_destination.clone();
        // The accepted item under a drag's window point: the view's place in the window, less the scroll.
        let hovered = {
            let grid = grid.clone();
            let accepts = destination.as_ref().map(|(accepts, _)| accepts.clone());
            let count = self.names.len();
            let flight = in_flight.clone();
            Rc::new(move |cursor: CursorPoint| {
                let (left, top) = *origin.peek();
                let (_, offset): (i32, i32) = controller.into();
                let (x, y) = (cursor.x as f32 - left, cursor.y as f32 - top);
                let inside =
                    (0.0..*width.peek()).contains(&x) && (0.0..*viewport.peek()).contains(&y);
                let y = y - offset as f32 - insets.top;
                // The topmost item takes the point: in a free arrangement tiles may overlap.
                inside
                    .then(|| grid.hits((x, y, x, y), count).last())
                    .flatten()
                    .filter(|&index| accepts.as_ref().is_some_and(|accepts| accepts.call(index)))
                    // Finder neither highlights nor springs open the items being dragged.
                    .filter(|index| {
                        !flight
                            .borrow()
                            .as_ref()
                            .is_some_and(|(dragged, ..)| dragged.contains(index))
                    })
            })
        };
        // Once some item has a position, one without keeps the cell it first gets, as Finder places a
        // new file. shortcut: with none placed yet the view reflows on resize and stores nothing, where
        // Finder keeps the first layout; record it too once apps can store every folder they show.
        let unplaced = use_reactive(
            &free
                .as_ref()
                .filter(|(positions, _)| {
                    *width.peek() > 0.0
                        && positions.iter().any(Option::is_some)
                        && (positions.len() < self.names.len() || positions.contains(&None))
                })
                .and(grid.cells.clone()),
        );
        let recorded = free.as_ref().map(|(_, on_move)| on_move.clone());
        let record = use_hook(|| Rc::new(RefCell::new(None)));
        *record.borrow_mut() = recorded;
        use_side_effect(move || {
            if let (Some(cells), Some(on_move)) = (&*unplaced.read(), &*record.borrow()) {
                on_move.call(cells.to_vec());
            }
        });
        let edited_span = use_reactive(
            &self
                .editing
                .as_ref()
                .map(|(index, _)| grid.row_span(*index)),
        );
        use_side_effect(move || {
            if let Some((top, bottom)) = *edited_span.read() {
                controller.reveal_y(top, bottom + cleared);
            }
        });
        let selection = self.selection;
        let count = self.names.len();
        let chosen: HashSet<usize> = selection
            .map(|selected| selected.read().iter().copied().collect())
            .unwrap_or_default();
        let lead = selection.and_then(|selected| selected.read().last().copied());
        let open_menu = self.context_menu.clone().map(|(menu, on_activate)| {
            Callback::new(move |(targets, at): (Vec<usize>, CursorPoint)| {
                open_context_menu(menu.call(targets), at, on_activate.clone())
            })
        });
        let editing = self.editing.clone();
        let is_editing = editing.is_some();
        let unselectable = self.selection_disabled.clone();
        let selectable = move |index: usize| {
            !unselectable
                .as_ref()
                .is_some_and(|disabled| disabled.call(index))
        };
        let (band_selectable, key_selectable) = (selectable.clone(), selectable.clone());
        let primary = self.primary_action.clone();
        let rename_action = self.rename_action.clone();
        let background_action = self.background_action.clone();
        let target = *drop_target.read();
        // Only the rows in view, one more each way, mount: a folder of 259,000 items would mount a tile for each.
        let (_, scrolled): (i32, i32) = controller.into();
        let shown_top = -scrolled as f32 - insets.top - style.tile_height;
        let shown = shown_top..shown_top + *viewport.read() + 3.0 * style.tile_height;
        let mounted = grid.mounted(count, shown);
        let first = mounted.iter().min().copied().unwrap_or_default();
        let last = mounted.iter().max().map_or(first, |last| last + 1);
        use_visible_rows(first..last, self.visibility_change.clone());
        let tiles = mounted.into_iter().map(|index| {
            let is_selected = chosen.contains(&index);
            let renames = self.rename_action.clone();
            let dragging = self.draggable.is_some();
            let cancelled = in_flight.clone();
            let editor = editing
                .as_ref()
                .filter(|(at, _)| *at == index)
                .map(|(_, editor)| editor.clone());
            let primary_action = self.primary_action.clone();
            let open_menu = open_menu.clone();
            let enabled = selectable(index);
            let tile = Tile {
                index,
                enabled,
                icon: self.icons.as_ref().map_or_else(
                    || rect().into_element(),
                    |icon| icon.call((index, style.icon_size)),
                ),
                frame: self.selection_frame.clone().filter(|_| lead == Some(index)),
                name: self.names[index].clone(),
                dots: self
                    .tag_dots
                    .as_ref()
                    .map(|dots| dots.call(index))
                    .unwrap_or_default(),
                info: self.item_info.as_ref().and_then(|info| info.call(index)),
                selected: is_selected || target == Some(index),
                emphasized,
                editor,
                owner: interaction,
                style: self.style.clone(),
                on_down: Callback::new(move |(mouse, on_name): (MouseEventData, bool)| {
                    let current =
                        selection.map_or_else(|| vec![index], |chosen| chosen.peek().clone());
                    // Read now: a tile whose look did not change keeps this callback from an older selection.
                    let is_selected = selection.is_some() && current.contains(&index);
                    let sole = is_selected && current.len() == 1;
                    match mouse.button {
                        Some(MouseButton::Left) if !enabled => {}
                        Some(MouseButton::Left) => {
                            let held = *held.peek();
                            if let Some(mut selection) = selection
                                && (!is_selected || !held.is_empty())
                            {
                                selection.set(select(&current, index, held));
                            }
                            cursor.set(Some(index));
                            // A drag that ended outside the view never dropped here.
                            cancelled.borrow_mut().take();
                            if dragging {
                                let dragged = selection
                                    .map_or_else(|| vec![index], |chosen| chosen.peek().clone());
                                drag_start.set(Some((mouse.global_location, dragged)));
                            }
                            let double =
                                EventsCombos::<()>::pressed(mouse.global_location).is_double();
                            if let Some(action) = &primary_action
                                && double
                            {
                                action.call(current.clone());
                            }
                            // Finder renames an item whose name is pressed again once it is the only one
                            // selected, after the double-click pause; another press or a drag cancels it.
                            let serial = rename_press(rename_clock);
                            if let Some(rename) = renames
                                .clone()
                                .filter(|_| on_name && sole && !double && held.is_empty())
                            {
                                rename_after_pause(
                                    (timers, rename_clock),
                                    serial,
                                    move || {
                                        selection.is_none_or(|chosen| *chosen.peek() == [index])
                                    },
                                    move || rename.call(index),
                                );
                            }
                        }
                        Some(MouseButton::Right) => {
                            if let Some(open_menu) = &open_menu {
                                let targets = if is_selected { current } else { vec![index] };
                                open_menu.call((targets, mouse.global_location));
                            }
                        }
                        _ => {}
                    }
                }),
            };
            (index, tile.into_element())
        });
        let names = self.names.clone();
        // Finder drags the items as it draws them selected in the active window.
        let look = {
            let focused = ControlState {
                focused: true,
                ..ControlState::default()
            };
            let paints = Paints::current(focused);
            let line = style.font.line_height as f32;
            let radius = style
                .label_shape
                .corner_radius(line, line, LayoutDirection::LeftToRight);
            DragPicture {
                tiles: Vec::new(),
                font: style.font,
                backing: paints.color(style.selected_label_background.resolve(focused)),
                ink: paints.color(style.selected_label.resolve(focused)),
                radius: radius.top_left(),
                badge: paints.color(&ShapeStyle::System(SystemColor::Red)),
            }
        };
        let (picture_grid, picture_style, picture_names) =
            (grid.clone(), style.clone(), names.clone());
        let preview = self.drag_preview.clone();
        let band_area = band.read().as_ref().map(Band::area);
        let paints = Paints::current(ControlState::default());
        // The band's step for a pointer at `global`; a resting pointer (the timer's tick) only scrolls the view.
        let advance_band = Rc::new({
            let band_grid = band_grid.clone();
            move |global: CursorPoint, resting: bool| {
                let mut band = band;
                let Some(mut moved) = band.peek().clone() else {
                    return;
                };
                // A band near the top or bottom edge scrolls the view, as a drag does; the band's origin follows the
                // content by what the view really scrolled.
                let shown = (insets.top, *viewport.peek() - insets.bottom);
                let step = autoscroll(
                    global.y as f32 - origin.peek().1,
                    shown,
                    DRAG.autoscroll_edge,
                );
                if resting && step == 0.0 {
                    return;
                }
                if step != 0.0 {
                    let (_, before): (i32, i32) = controller.into();
                    controller.scroll_by_y(step);
                    let (_, after): (i32, i32) = controller.into();
                    moved.origin.1 += f64::from(after - before);
                }
                moved.to = (
                    (global.x - moved.origin.0) as f32,
                    (global.y - moved.origin.1) as f32,
                );
                if let Some(mut selection) = selection {
                    let kept: HashSet<usize> = moved.kept.iter().copied().collect();
                    let mut next = moved.kept.clone();
                    next.extend(
                        band_grid
                            .hits(moved.area(), count)
                            .filter(|hit| !kept.contains(hit) && band_selectable(*hit)),
                    );
                    selection.set_if_modified(next);
                }
                band.set(Some(moved));
            }
        });
        let band_timer = use_hook(|| Rc::new(RefCell::new(None::<Timer>)));
        let band_pointer = use_hook(|| Rc::new(Cell::new(None::<CursorPoint>)));
        let released_timer = band_timer.clone();
        let grid_view = track_modifiers(interaction.attach(rect(), true), held)
            .a11y_role(AccessibilityRole::Grid)
            .a11y_alt(&*self.label)
            .width(Size::fill())
            .height(Size::px(grid.height.max(*viewport.read() - cleared)))
            .padding(Gaps::new_all(style.padding))
            .on_sized(move |event: Event<SizedEventData>| {
                width.set_if_modified(event.area.width());
            })
            .on_mouse_down({
                let open_menu = open_menu.clone();
                move |event: Event<MouseEventData>| match event.button {
                    Some(MouseButton::Left) => {
                        let kept = if held
                            .peek()
                            .intersects(Modifiers::SHIFT | Modifiers::CONTROL | Modifiers::META)
                        {
                            selection.map_or_else(Vec::new, |chosen| chosen.peek().clone())
                        } else {
                            Vec::new()
                        };
                        if let Some(mut selection) = selection {
                            selection.set_if_modified(kept.clone());
                        }
                        let (global, local) = (event.global_location, event.element_location);
                        let at = (local.x as f32, local.y as f32);
                        band.set(Some(Band {
                            origin: (global.x - local.x, global.y - local.y),
                            from: at,
                            to: at,
                            kept,
                        }));
                    }
                    Some(MouseButton::Right) => {
                        if let Some(open_menu) = &open_menu {
                            open_menu.call((Vec::new(), event.global_location));
                        }
                    }
                    _ => {}
                }
            })
            .on_global_pointer_move(move |event: Event<PointerEventData>| {
                let flight = &flying;
                let pressed = drag_start.peek().clone();
                if let Some((start, dragged)) = pressed {
                    if (event.global_location() - start).length() as f32 > DRAG.threshold {
                        drag_start.set(None);
                        rename_press(rename_clock);
                        if let Some(payload) = draggable.as_ref().filter(|_| !dragged.is_empty()) {
                            let payload = payload.call(dragged.clone());
                            let mut paths = match &payload {
                                DragPayload::Files(paths) => paths.clone(),
                                _ => Vec::new(),
                            };
                            paths.sort();
                            let (_, scrolled): (i32, i32) = controller.into();
                            let (left, top) = *origin.peek();
                            let at = (
                                start.x as f32 - left,
                                start.y as f32 - top - scrolled as f32 - insets.top,
                            );
                            let picture = DragPicture {
                                tiles: drag_tiles(
                                    &picture_grid,
                                    &picture_style,
                                    &picture_names,
                                    preview.as_ref(),
                                    &dragged,
                                    at,
                                ),
                                ..look.clone()
                            };
                            *flight.borrow_mut() = Some((dragged, start, scrolled, paths));
                            kit.send(StartDrag::new(payload, Some(picture)));
                        }
                    }
                    return;
                }
                if band.peek().is_none() {
                    return;
                }
                let global = event.global_location();
                band_pointer.set(Some(global));
                // Finder's band keeps scrolling while the pointer rests at the edge, so a timer steps it too.
                if band_timer.borrow().is_none() {
                    let (advance, pointer) = (advance_band.clone(), band_pointer.clone());
                    let tick = Duration::from_millis(DRAG.autoscroll_tick_ms as u64);
                    *band_timer.borrow_mut() = Some(timers.every(tick, move || {
                        if let Some(at) = pointer.get() {
                            advance(at, true);
                        }
                    }));
                }
                advance_band(global, false);
            })
            .on_global_pointer_up(move |event: Event<PointerEventData>| {
                interaction.release();
                if let Some(timer) = released_timer.borrow_mut().take() {
                    timer.invalidate();
                }
                let pressed = band.peek().as_ref().map(Band::pressed_at);
                if let Some(pressed) = pressed {
                    band.set(None);
                    let moved = (event.global_location() - pressed).length() as f32;
                    if let Some(action) = background_action
                        .as_ref()
                        .filter(|_| moved <= DRAG.threshold)
                    {
                        action.call(());
                    }
                }
                if drag_start.peek().is_some() {
                    drag_start.set(None);
                }
            })
            .on_key_down(move |event: Event<KeyboardEventData>| {
                let Some(mut selection) = selection else {
                    return;
                };
                if is_editing {
                    return;
                }
                let current = selection.peek().clone();
                let next = match &event.key {
                    Key::Named(NamedKey::Enter) => {
                        if let (Some(action), [only]) = (&rename_action, &current[..]) {
                            event.stop_propagation();
                            action.call(*only);
                        }
                        None
                    }
                    // ⌘↓ opens the selection, as Finder's Open; ⌘↑ and the other ⌘ arrows are the app's.
                    Key::Named(key)
                        if event
                            .modifiers
                            .intersects(Modifiers::META | Modifiers::CONTROL) =>
                    {
                        if let Some(action) = primary
                            .as_ref()
                            .filter(|_| *key == NamedKey::ArrowDown && !current.is_empty())
                        {
                            event.stop_propagation();
                            action.call(current.clone());
                        }
                        None
                    }
                    // ⌥ with an arrow goes to the first or the last item, as Finder's.
                    Key::Named(
                        key @ (NamedKey::ArrowLeft
                        | NamedKey::ArrowRight
                        | NamedKey::ArrowUp
                        | NamedKey::ArrowDown),
                    ) if event.modifiers.contains(Modifiers::ALT) && count > 0 => {
                        let last = matches!(key, NamedKey::ArrowRight | NamedKey::ArrowDown);
                        let at = if last { count - 1 } else { 0 };
                        Some((vec![at], at))
                    }
                    Key::Named(
                        key @ (NamedKey::Home
                        | NamedKey::End
                        | NamedKey::PageUp
                        | NamedKey::PageDown),
                    ) => {
                        let page = *viewport.peek() - cleared;
                        let limit = (key_grid.height + cleared - *viewport.peek()).max(0.0);
                        if scroll_by_key(controller, key, page, limit) {
                            event.stop_propagation();
                        }
                        None
                    }
                    Key::Named(
                        key @ (NamedKey::ArrowLeft
                        | NamedKey::ArrowRight
                        | NamedKey::ArrowUp
                        | NamedKey::ArrowDown),
                    ) => {
                        let from = cursor
                            .peek()
                            .filter(|at| current.contains(at))
                            .or(current.last().copied());
                        let step = |from| match key_grid.cells {
                            Some(_) => key_grid.free_step(from, *key),
                            None => grid_step(from, &key_grid.rows(), *key),
                        };
                        step_to_selectable(from, step, &key_selectable).map(|next| {
                            if event.modifiers.contains(Modifiers::SHIFT) {
                                (select(&current, next, Modifiers::SHIFT), next)
                            } else {
                                (vec![next], next)
                            }
                        })
                    }
                    // Space springs the folder under a file drag at once, as Finder's.
                    Key::Character(typed) if typed == " " && drop_target.peek().is_some() => {
                        let hovered = *drop_target.peek();
                        if let (Some(index), Some(spring)) = (hovered, primary.as_ref()) {
                            event.stop_propagation();
                            // Springing now drops the pending spring of the same hover.
                            space_hovers.set(space_hovers.get() + 1);
                            drop_target.set(None);
                            still.sprung();
                            spring.call(vec![index]);
                        }
                        None
                    }
                    Key::Character(letters)
                        if !event
                            .modifiers
                            .intersects(Modifiers::META | Modifiers::CONTROL | Modifiers::ALT) =>
                    {
                        let mut state = typed.peek().clone();
                        let Some(buffer) = type_select_prefix(&mut state, letters) else {
                            return;
                        };
                        let found = type_select(names.iter().map(|name| &**name), &buffer);
                        typed.set(state);
                        found.map(|next| (vec![next], next))
                    }
                    Key::Named(NamedKey::Tab) => {
                        // Without prevent_default Freya also moves the focus on Tab.
                        event.prevent_default();
                        tab_select(
                            names.iter().map(|name| &**name),
                            current.last().copied(),
                            event.modifiers.contains(Modifiers::SHIFT),
                        )
                        .map(|next| (vec![next], next))
                    }
                    _ => None,
                };
                if let Some((mut chosen, at)) = next {
                    event.stop_propagation();
                    chosen.retain(|index| key_selectable(*index));
                    if chosen.is_empty() {
                        return;
                    }
                    selection.set_if_modified(chosen);
                    cursor.set(Some(at));
                    let (top, bottom) = key_grid.row_span(at);
                    controller.reveal_y(top, bottom + cleared);
                }
            })
            .children(match &placed_grid.cells {
                Some(_) => tiles
                    .map(|(index, tile)| {
                        // The grid's padding already offsets its children; `slot` counts it too.
                        let (left, top) = placed_grid.slot(index);
                        let padding = placed_grid.padding;
                        rect()
                            .position(
                                Position::new_absolute()
                                    .left(left - padding)
                                    .top(top - padding),
                            )
                            .child(tile)
                            .into_element()
                    })
                    .collect(),
                None => sectioned(
                    tiles.collect(),
                    &self.sections,
                    &placed_grid,
                    &expanded.read(),
                    (&style, insets.trailing),
                    Callback::new(move |section: usize| {
                        let mut shown = expanded.write();
                        if !shown.remove(&section) {
                            shown.insert(section);
                        }
                    }),
                ),
            })
            .maybe_child(band_area.map(|(left, top, right, bottom)| {
                rect()
                    .position(Position::new_absolute().left(left).top(top))
                    .width(Size::px(right - left))
                    .height(Size::px(bottom - top))
                    .painted(&paints, &StateValue::new(style.band_background.clone()))
                    .bordered(&paints, style.band_border.as_ref())
            }));
        // The grid fills the viewport too, so a press below the last row still clears, bands and opens the background menu.
        let primary = self.primary_action.clone();
        let root = rect()
            .expanded()
            .painted(&paints, &style.background)
            .on_sized(move |event: Event<SizedEventData>| {
                viewport.set_if_modified(event.area.height());
                origin.set_if_modified((event.area.min_x(), event.area.min_y()));
            })
            .map(destination, |root, (_, action)| {
                let (over, dropping, left) = (hovered.clone(), dropped.clone(), dropped);
                let (landed, free_drop, drop_grid) =
                    (in_flight.clone(), free.clone(), grid.clone());
                let (springs, sprung) = (hovers.clone(), in_flight.clone());
                let resting_end = resting.clone();
                root.on_global_file_hover(move |event: Event<FileEventData>| {
                    still.hovered(event.cursor);
                    // Each hover steps the scroll near an edge, and a resting drag keeps it going.
                    let shown = (insets.top, *viewport.peek() - insets.bottom);
                    let y = event.cursor.y as f32 - origin.peek().1;
                    drag_y.set(y);
                    let step = autoscroll(y, shown, DRAG.autoscroll_edge);
                    if step != 0.0 {
                        controller.scroll_by_y(step);
                    }
                    let resting_y = drag_y.clone();
                    resting.hovered(timers, move || {
                        let shown = (insets.top, *viewport.peek() - insets.bottom);
                        let step = autoscroll(resting_y.get(), shown, DRAG.autoscroll_edge);
                        if step != 0.0 {
                            controller.scroll_by_y(step);
                        }
                    });
                    let target = over(event.cursor);
                    if target == *drop_target.peek() {
                        return;
                    }
                    drop_target.set(target);
                    hovers.set(hovers.get() + 1);
                    let (hover, hovers, sprung) = (hovers.get(), hovers.clone(), sprung.clone());
                    if let (Some(index), Some(primary)) = (target, primary.clone()) {
                        timers.after(
                            Duration::from_millis(DRAG.spring_delay_ms as u64),
                            move || {
                                if hovers.get() == hover {
                                    let mut drop_target = drop_target;
                                    drop_target.set(None);
                                    // The view may show another folder now: a drop is no longer a move.
                                    sprung.borrow_mut().take();
                                    still.sprung();
                                    primary.call(vec![index]);
                                }
                            },
                        );
                    }
                })
                .on_file_drop(move |event: Event<FileEventData>| {
                    let mut dropped = dropping.borrow_mut();
                    dropped.0 = hovered(event.cursor).filter(|_| !still.holds());
                    dropped.1.extend(event.file_paths.iter().cloned());
                    dropped.2 = event.cursor;
                })
                // Each dropped file comes as its own event; the hover's end after them closes the drop.
                .on_global_file_hover_cancelled(move |_| {
                    resting_end.stop();
                    still.ended();
                    springs.set(springs.get() + 1);
                    if drop_target.peek().is_some() {
                        drop_target.set(None);
                    }
                    let (target, paths, at) = std::mem::take(&mut *left.borrow_mut());
                    let flight = landed.borrow_mut().take();
                    if paths.is_empty() {
                        return;
                    }
                    let mut sorted = paths.clone();
                    sorted.sort();
                    // This view's own drag dropped on space or on its own items moves them on the
                    // canvas; with ⌥ it copies them, as Finder's.
                    let option = crate::platform::modifier_flags().contains(Modifiers::ALT);
                    match (flight, &free_drop, &drop_grid.cells) {
                        (
                            Some((dragged, start, scrolled_from, sent)),
                            Some((_, on_move)),
                            Some(cells),
                        ) if target.is_none() && !option && sent == sorted => {
                            // A scroll under the drag moves the grid by as much as the pointer.
                            let (_, scrolled): (i32, i32) = controller.into();
                            let delta = (
                                (at.x - start.x) as f32 / drop_grid.tile.0,
                                ((at.y - start.y) as f32 - (scrolled - scrolled_from) as f32)
                                    / drop_grid.tile.1,
                            );
                            let (columns, pitch) = (drop_grid.columns, drop_grid.tile);
                            on_move.call(moved(cells, &dragged, delta, snaps, columns, pitch));
                        }
                        _ => action.call((paths, target)),
                    }
                })
            })
            .child(
                ScrollView::new()
                    .controller(controller)
                    .expanded()
                    .child(interaction.inner_focus_ring(grid_view)),
            );
        self.overrides.apply(root)
    }
}

struct Tile {
    index: usize,
    enabled: bool,
    icon: Element,
    frame: Option<Callback<Frame, ()>>,
    name: Cow<'static, str>,
    dots: Vec<(Rgba, Rgba)>,
    info: Option<String>,
    selected: bool,
    emphasized: bool,
    editor: Option<FieldEditor>,
    owner: Interaction,
    /// A press on the tile, and whether it fell on the name.
    on_down: Callback<(MouseEventData, bool), ()>,
    style: Theme,
}

// A Callback never equals another, so comparing it would rebuild every tile on each pointer move of a rubber band.
impl PartialEq for Tile {
    fn eq(&self, other: &Self) -> bool {
        (
            (&self.icon, self.enabled),
            self.frame.is_some(),
            &self.name,
            &self.dots,
            &self.info,
            self.selected,
            self.emphasized,
            &self.editor,
            &self.style,
        ) == (
            (&other.icon, other.enabled),
            other.frame.is_some(),
            &other.name,
            &other.dots,
            &other.info,
            other.selected,
            other.emphasized,
            &other.editor,
            &other.style,
        )
    }
}

impl Component for Tile {
    fn render_key(&self) -> DiffKey {
        DiffKey::from(&self.index)
    }

    fn render(&self) -> impl IntoElement {
        let style: CollectionViewStyle = resolve(&self.style);
        let state = ControlState {
            focused: self.emphasized,
            ..ControlState::default()
        };
        let paints = Paints::current(state);
        let selected = self.selected;
        let (icon_background, label_background, label) = if selected {
            (
                &style.selected_icon_background,
                &style.selected_label_background,
                &style.selected_label,
            )
        } else {
            (
                &style.icon_background,
                &style.label_background,
                &style.label,
            )
        };
        let direction = LayoutDirection::LeftToRight;
        let icon_box = style.icon_size + 2.0 * style.backing_padding();
        let icon_radius = style
            .shape
            .corner_radius(icon_box, icon_box, direction)
            .top_left()
            * style.icon_scale();
        let line = style.font.line_height as f32;
        let label_radius = style.label_shape.corner_radius(line, line, direction);
        let ink = paints.color(label.resolve(state));
        let info_ink = match selected {
            true => ink,
            false => paints.color(&style.info),
        };
        let font = style.font;
        let trailing = style.label_position == Edge::Trailing;
        let label_room = match trailing {
            true => COLLECTION.trailing_label_width,
            false => style.tile_width,
        };
        let lines = name_lines(
            &self.name,
            label_room
                - 2.0 * style.label_padding_x
                - if self.dots.is_empty() {
                    0.0
                } else {
                    TagDots::width(self.dots.len()) + TAG_DOTS.label_gap
                },
            COLLECTION.label_lines as usize,
            |text| measure_face(text, font),
        );
        let pressed = |on_down: Callback<(MouseEventData, bool), ()>, on_name: bool| {
            move |event: Event<MouseEventData>| {
                event.stop_propagation();
                on_down.call((event.data().clone(), on_name));
            }
        };
        let on_down = self.on_down.clone();
        rect()
            // An item of a list, as Finder's icons are: AppKit then reads and sets its selection (AXSelected).
            .a11y_role(AccessibilityRole::ListItem)
            .a11y_alt(self.name.clone())
            .a11y_builder(move |node| {
                node.set_selected(selected);
                node.add_action(AccessibilityAction::Click);
            })
            .on_accessibility_action(move |event: Event<AccessibilityActionEventData>| {
                if event.action == AccessibilityAction::Click {
                    on_down.call((
                        MouseEventData {
                            global_location: CursorPoint::default(),
                            element_location: CursorPoint::default(),
                            button: Some(MouseButton::Left),
                        },
                        false,
                    ));
                }
            })
            .width(Size::px(style.tile_width))
            .height(Size::px(style.tile_height))
            .direction(if trailing {
                Direction::Horizontal
            } else {
                Direction::Vertical
            })
            .cross_align(Alignment::Center)
            .maybe(trailing, |tile| {
                tile.padding(Gaps::new(0.0, 0.0, 0.0, COLLECTION.trailing_icon_inset))
            })
            .spacing(if trailing {
                COLLECTION.trailing_label_gap
            } else {
                style.label_spacing
            })
            .child(
                rect()
                    .width(Size::px(icon_box))
                    .height(Size::px(icon_box))
                    .center()
                    .corner_radius(icon_radius)
                    .painted(&paints, icon_background)
                    .on_mouse_down(pressed(self.on_down.clone(), false))
                    .map(self.frame.clone(), |icon, frame| {
                        icon.on_sized(move |event: Event<SizedEventData>| frame.call(event.area))
                    })
                    .maybe(!self.enabled, |icon| {
                        icon.opacity(COLLECTION.unselectable_icon_opacity[appearance_index()])
                    })
                    .child(self.icon.clone()),
            )
            .child(match &self.editor {
                Some(editor) => editor
                    .field(
                        font,
                        COLLECTION.editor_inset,
                        COLLECTION.editor_radius,
                        self.owner,
                    )
                    .into_element(),
                None => with_dots(
                    &self.dots,
                    rect()
                        .direction(Direction::Vertical)
                        .cross_align(if trailing {
                            Alignment::Start
                        } else {
                            Alignment::Center
                        })
                        .padding(Gaps::new(
                            style.label_padding_y,
                            style.label_padding_x,
                            style.label_padding_y,
                            style.label_padding_x,
                        ))
                        .corner_radius(label_radius)
                        .maybe(!self.enabled, |name| {
                            name.opacity(COLLECTION.unselectable_label_opacity[appearance_index()])
                        })
                        .painted(&paints, label_background)
                        .map(style.label_shadow.filter(|_| !selected), |name, shadow| {
                            name.text_shadow(shadow)
                        })
                        .on_mouse_down(pressed(self.on_down.clone(), true))
                        .children(
                            lines
                                .into_iter()
                                .map(|line| text(line, font, ink).into_element()),
                        )
                        .maybe_child(
                            self.info
                                .clone()
                                .map(|info| text(info, style.info_font, info_ink)),
                        ),
                    style.label_padding_y + (line - TAG_DOTS.diameter) / 2.0,
                ),
            })
    }
}

// The label after Finder's tag dots, which sit `top` down, beside its first line.
fn with_dots(dots: &[(Rgba, Rgba)], label: Rect, top: f32) -> Element {
    if dots.is_empty() {
        return label.into_element();
    }
    rect()
        .direction(Direction::Horizontal)
        .spacing(TAG_DOTS.label_gap)
        .child(
            rect()
                .margin(Gaps::new(top, 0.0, 0.0, 0.0))
                .child(TagDots::new(dots.to_vec())),
        )
        .child(label)
        .into_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(name: &str, width: f32) -> Vec<String> {
        name_lines(name, width, 2, |text| text.chars().count() as f32)
    }

    #[test]
    fn name_lines_keeps_a_name_that_fits_on_one_line() {
        assert_eq!(lines("Aplicaciones", 12.0), ["Aplicaciones"]);
    }

    #[test]
    fn name_lines_wraps_at_the_last_space_and_cuts_the_rest_in_the_middle() {
        assert_eq!(
            lines("Imágenes y fotos.png", 12.0),
            ["Imágenes y", "fotos.png"]
        );
        assert_eq!(
            lines("Un nombre de carpeta bastante largo", 12.0),
            ["Un nombre de", "carpe…largo"]
        );
    }

    #[test]
    fn name_lines_breaks_after_a_hyphen_before_inside_a_word() {
        assert_eq!(lines("OneDrive-Personal", 16.0), ["OneDrive-", "Personal"]);
        assert_eq!(
            lines("Un-dos tres-cuatro", 12.0),
            ["Un-dos tres-", "cuatro"]
        );
    }

    #[test]
    fn name_lines_breaks_inside_a_word_wider_than_the_line() {
        assert_eq!(
            lines("Supercalifragilisticoespialidoso.txt", 12.0),
            ["Supercalifra", "gilis…o.txt"]
        );
    }

    #[test]
    fn grid_step_moves_by_one_across_and_by_a_row_down() {
        let rows = [0..5, 5..7];
        assert_eq!(grid_step(None, &rows, NamedKey::ArrowDown), Some(0));
        assert_eq!(grid_step(Some(4), &rows, NamedKey::ArrowRight), Some(5));
        assert_eq!(grid_step(Some(0), &rows, NamedKey::ArrowLeft), Some(0));
        assert_eq!(grid_step(Some(1), &rows, NamedKey::ArrowDown), Some(6));
        assert_eq!(grid_step(Some(3), &rows, NamedKey::ArrowDown), Some(6));
        assert_eq!(grid_step(Some(6), &rows, NamedKey::ArrowDown), Some(6));
        assert_eq!(grid_step(Some(6), &rows, NamedKey::ArrowUp), Some(1));
        assert_eq!(grid_step(Some(2), &rows, NamedKey::ArrowUp), Some(2));
        assert_eq!(grid_step(None, &[], NamedKey::ArrowDown), None);
    }

    #[test]
    fn grid_step_crosses_sections_by_visual_row() {
        let rows = [0..2, 2..7, 7..9];
        assert_eq!(grid_step(Some(1), &rows, NamedKey::ArrowDown), Some(3));
        assert_eq!(grid_step(Some(6), &rows, NamedKey::ArrowDown), Some(8));
        assert_eq!(grid_step(Some(5), &rows, NamedKey::ArrowUp), Some(1));
    }

    #[test]
    fn grid_hits_take_the_items_whose_icon_or_name_a_band_touches() {
        let grid = Grid {
            padding: 10.0,
            tile: (112.0, 112.0),
            icon_box: 70.0,
            label_top: 73.0,
            label_inset: 4.0,
            label_height: 32.0,
            trailing: false,
            rows: Rc::new(vec![(0..5, 10.0), (5..7, 122.0)]),
            cells: None,
            columns: 5,
            height: 244.0,
        };
        let across_first_icons: Vec<usize> = grid.hits((20.0, 20.0, 150.0, 30.0), 7).collect();
        assert_eq!(across_first_icons, [0, 1]);
        let between_tiles: Vec<usize> = grid.hits((110.0, 20.0, 125.0, 30.0), 7).collect();
        assert!(between_tiles.is_empty());
        let second_row: Vec<usize> = grid.hits((40.0, 130.0, 50.0, 140.0), 7).collect();
        assert_eq!(second_row, [5]);
    }

    #[test]
    fn unplaced_items_take_the_next_cells_no_tile_overlaps_in_reading_order() {
        assert_eq!(placed(&[], 3, 2), [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0)]);
        assert_eq!(
            placed(&[None, Some((0.0, 0.0)), None], 3, 4),
            [(1.0, 0.0), (0.0, 0.0), (2.0, 0.0)]
        );
        // A tile half a cell over blocks both cells it touches.
        assert_eq!(
            placed(&[Some((0.5, 0.0)), None], 2, 4),
            [(0.5, 0.0), (2.0, 0.0)]
        );
        assert_eq!(covered((1.0, 2.0)).collect::<Vec<_>>(), [(1, 2)]);
        assert_eq!(covered((0.5, 1.0)).count(), 2);
    }

    #[test]
    fn shift_extends_from_the_anchor_kept_last_and_command_toggles_one_item() {
        assert_eq!(select(&[1, 2], 5, Modifiers::empty()), [5]);
        assert_eq!(select(&[1], 3, Modifiers::SHIFT), [2, 3, 1]);
        assert_eq!(select(&[4], 2, Modifiers::SHIFT), [3, 2, 4]);
        assert_eq!(select(&[], 3, Modifiers::SHIFT), [3]);
        assert_eq!(select(&[1, 2], 2, Modifiers::CONTROL), [1]);
        assert_eq!(select(&[1], 2, Modifiers::META), [1, 2]);
    }

    #[test]
    fn snapping_takes_the_nearest_free_cell_by_points() {
        let square = (1.0, 1.0);
        assert_eq!(nearest_free_cell((1.3, 0.2), &taken([]), square), (1, 0));
        assert_eq!(
            nearest_free_cell((1.3, 0.2), &taken([(1.0, 0.0)]), square),
            (2, 0)
        );
        assert_eq!(nearest_free_cell((-2.0, -1.0), &taken([]), square), (0, 0));
        // A tie goes to the same row, then left.
        assert_eq!(
            nearest_free_cell((1.0, 1.0), &taken([(1.0, 1.0)]), square),
            (0, 1)
        );
        // Finder's rows are taller than its columns are wide: the cell beside can be nearer.
        let blocked = taken([(1.0, 0.0)]);
        assert_eq!(nearest_free_cell((1.0, 0.1), &blocked, square), (1, 1));
        assert_eq!(
            nearest_free_cell((1.0, 0.1), &blocked, (126.0, 158.0)),
            (0, 0)
        );
        // A cell two rings out can be nearer than a ring's corner.
        let ring = taken([(0.0, 0.0), (1.0, 0.0), (2.0, 0.0), (1.0, 1.0), (2.0, 1.0)]);
        assert_eq!(nearest_free_cell((1.49, 0.0), &ring, square), (3, 0));
        assert_eq!(
            nearest_free_cell((f32::NAN, 0.0), &ring, (0.0, 0.0)),
            (0, 1)
        );
    }

    #[test]
    fn clean_up_moves_each_item_to_its_nearest_free_cell_in_reading_order() {
        let pitch = (126.0, 158.0);
        assert_eq!(
            clean_up(&[(0.4, 0.2), (2.6, 0.1)], &[0, 1], pitch),
            [(0.0, 0.0), (3.0, 0.0)]
        );
        assert_eq!(
            clean_up(&[(1.0, 1.0), (1.0, 1.0)], &[0, 1], pitch),
            [(1.0, 1.0), (0.0, 1.0)]
        );
        assert_eq!(clean_up(&[(1.0, 1.0)], &[0, 7], pitch), [(1.0, 1.0)]);
    }

    #[test]
    fn clean_up_of_a_selection_leaves_the_other_items_where_they_are() {
        let pitch = (126.0, 158.0);
        // The item left out keeps its place, half a cell over, and blocks both cells it touches.
        assert_eq!(
            clean_up(&[(0.5, 0.0), (1.2, 0.1)], &[1], pitch),
            [(0.5, 0.0), (2.0, 0.0)]
        );
    }

    #[test]
    fn a_drag_near_an_edge_scrolls_more_the_nearer_it_is() {
        let shown = (50.0, 450.0);
        assert_eq!(autoscroll(250.0, shown, 20.0), 0.0);
        assert_eq!(autoscroll(445.0, shown, 20.0), 15.0);
        assert_eq!(autoscroll(55.0, shown, 20.0), -15.0);
        // Over the bars, outside the band, nothing scrolls.
        assert_eq!(autoscroll(460.0, shown, 20.0), 0.0);
    }

    #[test]
    fn a_free_move_keeps_offsets_inside_the_grid_or_snaps_to_free_cells() {
        let cells = [(0.0, 0.0), (1.0, 0.0), (2.0, 0.0)];
        let pitch = (1.0, 1.0);
        assert_eq!(
            moved(&cells, &[0], (1.5, 0.25), false, 4, pitch),
            [(1.5, 0.25), (1.0, 0.0), (2.0, 0.0)]
        );
        assert_eq!(
            moved(&cells, &[0], (1.4, 0.0), true, 4, pitch),
            [(1.0, 1.0), (1.0, 0.0), (2.0, 0.0)]
        );
        // The group stops at the edges: column 0, row 0 and the last column that fits.
        assert_eq!(
            moved(&cells, &[0, 1], (-1.0, -2.0), false, 4, pitch),
            [(0.0, 0.0), (1.0, 0.0), (2.0, 0.0)]
        );
        assert_eq!(
            moved(&cells, &[1, 2], (5.0, 1.0), false, 4, pitch),
            [(0.0, 0.0), (2.0, 1.0), (3.0, 1.0)]
        );
        // Dragged items leave their own cells free for each other.
        assert_eq!(
            moved(&cells, &[0, 1], (1.0, 0.0), true, 4, pitch),
            [(1.0, 0.0), (3.0, 0.0), (2.0, 0.0)]
        );
    }

    #[test]
    fn free_tiles_hit_topmost_first_and_arrows_step_toward_the_nearest() {
        let grid = |cells: Vec<(f32, f32)>| Grid {
            padding: 10.0,
            tile: (112.0, 112.0),
            icon_box: 70.0,
            label_top: 73.0,
            label_inset: 4.0,
            label_height: 32.0,
            trailing: false,
            rows: Rc::new(Vec::new()),
            cells: Some(Rc::new(cells)),
            columns: 5,
            height: 244.0,
        };
        let overlapping = grid(vec![(1.0, 0.0), (1.0, 0.0), (0.0, 1.0)]);
        assert_eq!(
            overlapping.hits((160.0, 40.0, 160.0, 40.0), 3).last(),
            Some(1)
        );
        let scattered = grid(vec![(0.0, 0.0), (2.0, 0.0), (1.0, 1.0), (2.2, 1.1)]);
        assert_eq!(scattered.free_step(None, NamedKey::ArrowRight), Some(0));
        assert_eq!(scattered.free_step(Some(0), NamedKey::ArrowRight), Some(1));
        assert_eq!(scattered.free_step(Some(0), NamedKey::ArrowDown), Some(2));
        assert_eq!(scattered.free_step(Some(1), NamedKey::ArrowLeft), Some(0));
        assert_eq!(scattered.free_step(Some(0), NamedKey::ArrowUp), None);
    }

    #[test]
    fn arrows_pass_over_unselectable_items_and_stay_when_none_is_left() {
        let down = |from| grid_step(from, &[0..1, 1..2, 2..3, 3..4], NamedKey::ArrowDown);
        let selectable = |index: usize| index == 0 || index == 2;
        assert_eq!(step_to_selectable(None, down, selectable), Some(0));
        assert_eq!(step_to_selectable(Some(0), down, selectable), Some(2));
        assert_eq!(step_to_selectable(Some(2), down, selectable), None);
    }

    #[test]
    fn type_select_takes_the_first_prefix_match_or_the_next_name() {
        let names = ["Aplicaciones", "Descargas", "Documentos", "Música"];
        assert_eq!(
            tab_select(["c", "A", "b"].into_iter(), Some(1), false),
            Some(2)
        );
        assert_eq!(
            tab_select(["c", "A", "b"].into_iter(), Some(1), true),
            Some(1)
        );
        assert_eq!(tab_select(["c", "A", "b"].into_iter(), None, true), Some(0));
        assert_eq!(type_select(names.iter().copied(), "do"), Some(2));
        assert_eq!(type_select(names.iter().copied(), "D"), Some(1));
        assert_eq!(type_select(names.iter().copied(), "e"), Some(3));
        assert_eq!(type_select(names.iter().copied(), "z"), None);
    }

    #[test]
    fn a_collapsed_group_is_one_row_and_show_all_wraps_it() {
        // The style reads the theme, which lives in a window's context.
        let window = freya_testing::launch_test(rect);
        let rows = |expanded: &[usize]| {
            window.run_in(|| {
                let style: CollectionViewStyle = crate::styles::ControlStyle::tengen();
                let width = 2.0 * style.padding + 4.0 * style.tile_width;
                let shown = expanded.iter().copied().collect();
                let grid = Grid::new(&style, width, 10, &[0, 3], None, &shown);
                grid.rows
                    .iter()
                    .map(|(items, _)| items.clone())
                    .collect::<Vec<_>>()
            })
        };
        assert_eq!(rows(&[]), vec![0..3, 3..10]);
        assert_eq!(rows(&[1]), vec![0..3, 3..7, 7..10]);
    }

    #[test]
    fn only_the_rows_in_view_mount() {
        let window = freya_testing::launch_test(rect);
        let mounted = window.run_in(|| {
            let style: CollectionViewStyle = crate::styles::ControlStyle::tengen();
            let width = 2.0 * style.padding + 4.0 * style.tile_width;
            let grid = Grid::new(&style, width, 10_000, &[], None, &HashSet::new());
            let top = style.padding + 100.0 * style.tile_height;
            grid.mounted(10_000, top..top + 2.0 * style.tile_height)
        });
        assert_eq!(mounted, (400..408).collect::<Vec<_>>());
    }

    #[test]
    fn a_trailing_label_sits_right_of_the_icon_centered_on_it() {
        let window = freya_testing::launch_test(rect);
        let [icon, label] = window.run_in(|| {
            let style = CollectionViewStyle {
                label_position: Edge::Trailing,
                tile_height: 124.0,
                ..crate::styles::ControlStyle::tengen()
            };
            Grid::new(&style, 1000.0, 1, &[], None, &HashSet::new()).targets(0)
        });
        assert_eq!(icon.0 - COLLECTION.inset, COLLECTION.trailing_icon_inset);
        assert_eq!(label.0, icon.2 + COLLECTION.trailing_label_gap);
        assert_eq!(label.2 - label.0, COLLECTION.trailing_label_width);
        assert_eq!((icon.1 + icon.3) / 2.0, (label.1 + label.3) / 2.0);
    }

    use crate::symbol::{Image, Symbol};

    thread_local! {
        static FRAMES: RefCell<Vec<Frame>> = const { RefCell::new(Vec::new()) };
        static CHOSEN: Cell<Option<State<Vec<usize>>>> = const { Cell::new(None) };
    }

    fn framed_grid() -> impl IntoElement {
        let selection = use_state(|| vec![0]);
        CHOSEN.set(Some(selection));
        CollectionView::new("Items")
            .items(["a", "b", "c"])
            .icons(|_| Image::system(Symbol::Folder))
            .selection(selection)
            .on_selection_frame(|frame| FRAMES.with_borrow_mut(|frames| frames.push(frame)))
    }

    #[test]
    fn the_selection_frame_follows_the_last_selected_items_icon() {
        let (mut window, _) = freya_testing::TestingRunner::new(
            framed_grid,
            torin::prelude::Size2D::new(600.0, 400.0),
            |_| {},
            1.0,
        );
        window.sync_and_update();
        window.sync_and_update();
        let first = FRAMES.with_borrow(|frames| *frames.last().expect("the first item's frame"));
        let mut selection = CHOSEN.get().expect("the grid's selection");
        window.run_in(|| selection.set(vec![0, 2]));
        window.sync_and_update();
        window.sync_and_update();
        let last = FRAMES.with_borrow(|frames| *frames.last().expect("the last item's frame"));
        let style: CollectionViewStyle = window.run_in(crate::styles::ControlStyle::tengen);
        assert_eq!(last.size, first.size);
        assert_eq!(last.min_y(), first.min_y());
        assert_eq!(last.min_x() - first.min_x(), 2.0 * style.tile_width);
    }

    #[test]
    fn a_symbol_without_a_size_fills_the_icon_box() {
        let window = freya_testing::launch_test(rect);
        window.run_in(|| {
            let sized = |view: Image| {
                let grid = CollectionView::new("Items").icons(move |_| view.clone());
                grid.icons.expect("the icons").call((0, 64.0))
            };
            let symbol = || Image::system(Symbol::Folder);
            assert!(sized(symbol()) == symbol().size(64.0).into_element());
            assert!(sized(symbol().size(32.0)) == symbol().size(32.0).into_element());
        });
    }

    #[test]
    fn a_resting_drag_keeps_scrolling_until_its_hover_ends() {
        thread_local! {
            static OWNED: Cell<Option<OwnedTimers>> = const { Cell::new(None) };
        }
        fn owner() -> impl IntoElement {
            OWNED.set(Some(use_owned_timers()));
            rect()
        }
        let (timers, queue) = crate::platform::Timers::for_tests();
        let (mut runner, _) = freya_testing::TestingRunner::new(
            owner,
            torin::prelude::Size2D::new(100.0, 100.0),
            move |runner| {
                runner.provide_root_context(move || timers);
            },
            1.0,
        );
        runner.sync_and_update();
        let (resting, steps) = (RestingScroll::default(), Rc::new(Cell::new(0)));
        let owned = OWNED.get().expect("the owner's timers");
        let counted = steps.clone();
        runner.run_in(|| resting.hovered(owned, move || counted.set(counted.get() + 1)));
        let tick = |runner: &mut freya_testing::TestingRunner| {
            let due: Vec<_> = queue.borrow_mut().drain(..).collect();
            for (_, callback) in due {
                runner.run_in(|| callback());
            }
        };
        std::thread::sleep(Duration::from_millis(DRAG.autoscroll_tick_ms as u64 + 10));
        tick(&mut runner);
        assert_eq!(steps.get(), 1);
        resting.stop();
        std::thread::sleep(Duration::from_millis(DRAG.autoscroll_tick_ms as u64 + 10));
        tick(&mut runner);
        tick(&mut runner);
        assert_eq!(steps.get(), 1);
    }

    thread_local! {
        static SPRUNG_DROPS: std::cell::RefCell<Vec<Option<usize>>> =
            const { std::cell::RefCell::new(Vec::new()) };
    }

    // Six folders; its first item lies under (SPRUNG_X, SPRUNG_Y).
    const SPRUNG_X: f64 = 60.0;
    const SPRUNG_Y: f64 = 40.0;

    fn sprung_view() -> impl IntoElement {
        CollectionView::new("x")
            .items((0..6).map(|index| format!("{index}")))
            .icons(|_| Image::system(Symbol::Folder))
            .drop_destination(
                |_| true,
                |(_, target): (Vec<PathBuf>, Option<usize>)| {
                    SPRUNG_DROPS.with(|drops| drops.borrow_mut().push(target))
                },
            )
            .primary_action(|_: Vec<usize>| {})
    }

    #[test]
    fn a_release_right_after_a_spring_drops_into_the_view_not_on_the_item_under_it() {
        use freya_core::integration::{FileEventName, PlatformEvent};
        let (timers, queue) = crate::platform::Timers::for_tests();
        let (mut window, _) = freya_testing::TestingRunner::new(
            sprung_view,
            torin::prelude::Size2D::new(600.0, 300.0),
            move |runner| {
                runner.provide_root_context(move || timers);
            },
            1.0,
        );
        window.sync_and_update();
        let send = |window: &mut freya_testing::TestingRunner, name, x: f64, file: Option<&str>| {
            window.send_event(PlatformEvent::File {
                name,
                cursor: CursorPoint::new(x, SPRUNG_Y),
                file_paths: file.map(PathBuf::from).into_iter().collect(),
            });
            window.sync_and_update();
        };
        let drag = |window: &mut freya_testing::TestingRunner, moves: bool| {
            send(window, FileEventName::FileHover, SPRUNG_X, None);
            let due: Vec<_> = queue.borrow_mut().drain(..).collect();
            for (_, spring) in due {
                window.run_in(|| spring());
            }
            window.sync_and_update();
            let x = SPRUNG_X + f64::from(u8::from(moves));
            if moves {
                send(window, FileEventName::FileHover, x, None);
            }
            send(window, FileEventName::FileDrop, x, Some("/tmp/f.txt"));
            send(window, FileEventName::FileHoverCancelled, x, None);
            SPRUNG_DROPS.with(|drops| drops.borrow_mut().drain(..).collect::<Vec<_>>())
        };
        assert_eq!(drag(&mut window, false), vec![None]);
        assert_eq!(drag(&mut window, true), vec![Some(0)]);
    }
}
