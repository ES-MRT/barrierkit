use freya_core::prelude::*;
use ragnarok::CursorPoint;
use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};
use torin::prelude::{Area as Frame, Gaps, Size};

use ctdesign::{COLLECTION, DRAG, FOCUS_RING, Font, TITLEBAR_DOUBLE_CLICK};

use crate::drag::DragPicture;
use crate::fonts::measure_face;
use crate::interaction::Interaction;
use crate::platform::{OwnedTimers, Timer};
use crate::scroll::ScrollController;
use crate::search_popover::{Entry, SearchResults, use_search_popover};
use crate::styles::{
    ControlState, Painted, Paints, Role, ShapeStyle, StateValue, SystemColor, TextViewStyle,
};
use crate::theme::{color, resolved};
use crate::views::text_view::{KeyPress, TextView};

pub(crate) type DropDestination = (
    Callback<usize, bool>,
    Callback<(Vec<PathBuf>, Option<usize>), ()>,
);

/// Where a section starts among a view's items, and its title.
pub(crate) type SectionStart = (usize, Cow<'static, str>);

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

/// The rows `asked` for that exist and can be chosen; None when that leaves none of them, so the selection stays.
pub(crate) fn choosable(
    asked: Vec<usize>,
    count: usize,
    selectable: impl Fn(usize) -> bool,
) -> Option<Vec<usize>> {
    let clears = asked.is_empty();
    let rows: Vec<usize> = asked
        .into_iter()
        .filter(|row| *row < count && selectable(*row))
        .collect();
    (clears || !rows.is_empty()).then_some(rows)
}

/// The chosen rows among the `count` shown, in their order and as a set, made again only when they change: a view renders
/// on each step of its scroll.
pub(crate) fn use_chosen(
    selection: Option<State<Vec<usize>>>,
    count: usize,
) -> (Rc<Vec<usize>>, Rc<HashSet<usize>>) {
    let kept = use_hook(|| Rc::new(RefCell::new((Rc::new(Vec::new()), Rc::new(HashSet::new())))));
    let mut kept = kept.borrow_mut();
    let chosen = selection.as_ref().map(|chosen| chosen.read());
    let shown = || {
        let rows = chosen.iter().flat_map(|chosen| chosen.iter().copied());
        rows.filter(|row| *row < count)
    };
    if !kept.0.iter().copied().eq(shown()) {
        *kept = (
            Rc::new(shown().collect()),
            Rc::new(shown().collect::<HashSet<usize>>()),
        );
    }
    kept.clone()
}

/// The rows a drag or a menu from `row` takes: all the chosen when it is one of them, else that row alone.
pub(crate) fn taken_from(
    row: usize,
    (chosen, set): &(Rc<Vec<usize>>, Rc<HashSet<usize>>),
) -> Vec<usize> {
    match set.contains(&row) {
        true => chosen.to_vec(),
        false => vec![row],
    }
}

// shortcut: a column with more texts than these of nearly its greatest width may come out a point short.
const SHAPED_TEXTS: usize = 1000;

/// The width in `font` of the widest of `texts`, each with the room it needs besides. Shaping is the slow part of
/// measuring a text, so it goes from the one whose letters add up to the most and stops where no other can be wider:
/// kerned or joined, letters take no more than apart.
pub(crate) fn widest<T: AsRef<str>>(texts: impl Iterator<Item = (T, f32)>, font: Font) -> f32 {
    // Between bars, as a space alone may measure nothing.
    let bars = measure_face("||", font);
    let mut letters = HashMap::<char, f32>::new();
    let mut apart = |letter: char| {
        *letters
            .entry(letter)
            .or_insert_with(|| measure_face(&format!("|{letter}|"), font) - bars)
    };
    let mut texts: Vec<(f32, T, f32)> = texts
        .map(|(text, room)| {
            let most = text.as_ref().chars().map(&mut apart).sum::<f32>() + room;
            (most, text, room)
        })
        .collect();
    texts.sort_by(|(a, ..), (b, ..)| b.total_cmp(a));
    let mut widest = 0.0f32;
    for (most, text, room) in texts.iter().take(SHAPED_TEXTS) {
        if *most <= widest {
            break;
        }
        widest = widest.max(measure_face(text.as_ref(), font) + room);
    }
    widest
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

/// The autoscroll of a drag or a rubber band that rests at an edge: AppKit repeats a drag's hover there, Wayland sends
/// one per motion, so a repeat runs `scroll` where the pointer rests whenever no move came within a tick.
#[derive(Clone, Default)]
pub(crate) struct RestingScroll {
    timer: Rc<RefCell<Option<Timer>>>,
    last: Rc<Cell<Option<(Instant, CursorPoint)>>>,
}

impl RestingScroll {
    pub(crate) fn hovered(
        &self,
        timers: OwnedTimers,
        at: CursorPoint,
        scroll: impl Fn(CursorPoint) + 'static,
    ) {
        self.last.set(Some((Instant::now(), at)));
        if self.timer.borrow().is_some() {
            return;
        }
        let tick = Duration::from_millis(DRAG.autoscroll_tick_ms as u64);
        let last = self.last.clone();
        *self.timer.borrow_mut() = Some(timers.every(tick, move || {
            if let Some((since, at)) = last.get()
                && since.elapsed() > tick
            {
                scroll(at);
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

/// A drag of files over a view's items, as Finder's: the item under it, the folder it springs open, the scroll near an
/// edge and the drop.
#[derive(Clone)]
pub(crate) struct FileHover {
    target: State<Option<usize>>,
    timers: OwnedTimers,
    still: StillPointer,
    resting: RestingScroll,
    // Each change of target counts here, so a pending spring knows whether the drag left its item.
    changes: Rc<Cell<u64>>,
    dropped: Rc<RefCell<FileDrop>>,
}

/// What a drag of files left when it ended: the item it fell on, its files, none when it left without a drop, and
/// where in the window.
#[derive(Default)]
pub(crate) struct FileDrop {
    pub(crate) target: Option<usize>,
    pub(crate) files: Vec<PathBuf>,
    pub(crate) at: CursorPoint,
}

pub(crate) fn use_file_hover(timers: OwnedTimers) -> FileHover {
    FileHover {
        target: use_state(|| None),
        timers,
        still: use_still_pointer(),
        resting: use_hook(RestingScroll::default),
        changes: use_hook(Rc::default),
        dropped: use_hook(Rc::default),
    }
}

impl FileHover {
    /// The item under the drag that takes its files, which the view highlights.
    pub(crate) fn target(&self) -> Option<usize> {
        *self.target.read()
    }

    pub(crate) fn has_target(&self) -> bool {
        self.target.peek().is_some()
    }

    fn change(&self) -> u64 {
        self.changes.set(self.changes.get() + 1);
        self.changes.get()
    }

    /// Opens the item under the drag, as Space does at once and a rest on it after `DRAG.spring_delay_ms`.
    pub(crate) fn spring(&self, open: &Callback<usize, ()>) {
        let mut target = self.target;
        let hovered = *target.peek();
        if let Some(item) = hovered {
            target.set(None);
            self.change();
            self.still.sprung();
            open.call(item);
        }
    }

    /// `root` with the drag's handlers: `shown` gives the rows' top in the window and the band clear of bars under it,
    /// `over` the item at a window point that takes the files, and `open` springs one.
    pub(crate) fn attach(
        self,
        root: Rect,
        controller: ScrollController,
        shown: impl Fn() -> (f32, (f32, f32)) + Clone + 'static,
        over: impl Fn(CursorPoint) -> Option<usize> + 'static,
        open: Option<Callback<usize, ()>>,
        on_end: impl Fn(FileDrop) + 'static,
    ) -> Rect {
        let over = Rc::new(over);
        let (hover, drop, drop_over) = (self.clone(), self.clone(), over.clone());
        root.on_global_file_hover(move |event: Event<FileEventData>| {
            hover.still.hovered(event.cursor);
            // Each hover steps the scroll near an edge, and a resting drag keeps it going.
            let shown = shown.clone();
            let scroll = move |at: CursorPoint| {
                let (top, shown) = shown();
                scroll_near_edge(controller, at.y as f32 - top, shown);
            };
            scroll(event.cursor);
            hover.resting.hovered(hover.timers, event.cursor, scroll);
            let (mut target, next) = (hover.target, over(event.cursor));
            if next == *target.peek() {
                return;
            }
            target.set(next);
            let change = hover.change();
            if let Some(open) = open.clone().filter(|_| next.is_some()) {
                let waiting = hover.clone();
                let pause = Duration::from_millis(DRAG.spring_delay_ms as u64);
                hover.timers.after(pause, move || {
                    if waiting.changes.get() == change {
                        waiting.spring(&open);
                    }
                });
            }
        })
        .on_file_drop(move |event: Event<FileEventData>| {
            let mut dropped = drop.dropped.borrow_mut();
            dropped.target = drop_over(event.cursor).filter(|_| !drop.still.holds());
            dropped.files.extend(event.file_paths.iter().cloned());
            dropped.at = event.cursor;
        })
        // Each dropped file comes as its own event; the hover's end after them closes the drop.
        .on_global_file_hover_cancelled(move |_| {
            let mut target = self.target;
            self.resting.stop();
            self.still.ended();
            self.change();
            target.set_if_modified(None);
            on_end(self.dropped.take());
        })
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

/// Scrolls the rows under a drag at `y` as `autoscroll` asks.
pub(crate) fn scroll_near_edge(controller: ScrollController, y: f32, shown: (f32, f32)) {
    let step = autoscroll(y, shown, DRAG.autoscroll_edge);
    if step != 0.0 {
        controller.scroll_by_y(step);
    }
}

/// The picture of dragged items, without its tiles: each name lies on the active selection's capsule, as Finder's.
pub(crate) fn drag_picture(
    font: Font,
    radius: f32,
    backing: &StateValue<ShapeStyle>,
    ink: &StateValue<ShapeStyle>,
) -> DragPicture {
    let active = ControlState {
        focused: true,
        ..ControlState::default()
    };
    let paints = Paints::current(active);
    DragPicture {
        tiles: Vec::new(),
        font,
        backing: paints.color(backing.resolve(active)),
        ink: paints.color(ink.resolve(active)),
        radius,
        badge: paints.color(&ShapeStyle::System(SystemColor::Red)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::use_owned_timers;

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
    fn a_drag_near_an_edge_scrolls_more_the_nearer_it_is() {
        let shown = (50.0, 450.0);
        assert_eq!(autoscroll(250.0, shown, 20.0), 0.0);
        assert_eq!(autoscroll(445.0, shown, 20.0), 15.0);
        assert_eq!(autoscroll(55.0, shown, 20.0), -15.0);
        // Over the bars, outside the band, nothing scrolls.
        assert_eq!(autoscroll(460.0, shown, 20.0), 0.0);
    }

    #[test]
    fn arrows_pass_over_unselectable_items_and_stay_when_none_is_left() {
        let down = |from: Option<usize>| Some(from.map_or(0, |at| (at + 1).min(3)));
        let selectable = |index: usize| index == 0 || index == 2;
        assert_eq!(step_to_selectable(None, down, selectable), Some(0));
        assert_eq!(step_to_selectable(Some(0), down, selectable), Some(2));
        assert_eq!(step_to_selectable(Some(2), down, selectable), None);
    }

    #[test]
    fn tab_leaves_a_view_unless_it_selects_and_finds_an_item() {
        use crate::views::collection::CollectionView;
        use crate::views::{table::Table, tree};
        thread_local! {
            static CHOSEN: Cell<Option<State<Vec<usize>>>> = const { Cell::new(None) };
        }
        type View = fn(Vec<&'static str>, State<Vec<usize>>, bool) -> Element;
        let views: [View; 3] = [
            |names, chosen, selects| {
                let rows = names.iter().map(|name| vec![name.to_string()]);
                let table = Table::new("Files", ["Name"]).rows(rows.collect());
                table.selection(chosen).tab_selects(selects).into()
            },
            |names, chosen, selects| {
                let icons = CollectionView::new("Files").items(names);
                icons.selection(chosen).tab_selects(selects).into()
            },
            |names, chosen, selects| {
                let nodes = names.into_iter().map(tree::TreeNode::new).collect();
                let columns = tree::Browser::new("Files", nodes);
                columns.selection(chosen).tab_selects(selects).into()
            },
        ];
        let after_tab = |view: View, names: Vec<&'static str>, selects: bool| {
            let window = move || {
                let chosen = use_state(|| (0..names.len().min(1)).collect::<Vec<_>>());
                CHOSEN.set(Some(chosen));
                rect()
                    .child(crate::controls::Button::new("Back"))
                    .child(view(names.clone(), chosen, selects))
            };
            let size = torin::prelude::Size2D::new(400.0, 300.0);
            let (mut window, _) = freya_testing::TestingRunner::new(window, size, |_| {}, 1.0);
            window.sync_and_update();
            let mut tab = || {
                window.press_key(Key::Named(NamedKey::Tab));
                window.sync_and_update().focus
            };
            let (_, focus) = (tab(), tab());
            let kept = tab() == focus;
            let chosen = CHOSEN.get().expect("the selection");
            (kept, chosen.peek().clone())
        };
        for view in views {
            let names = || vec!["a.txt", "b.txt"];
            assert_eq!(after_tab(view, names(), false), (false, vec![0]));
            assert_eq!(after_tab(view, names(), true), (true, vec![1]));
            assert_eq!(after_tab(view, vec![], true), (false, vec![]));
        }
    }

    #[test]
    fn a_column_fits_its_widest_text_as_if_it_had_shaped_them_all() {
        let window = freya_testing::launch_test(rect);
        window.run_in(|| {
            let font = ctdesign::BODY;
            let mixed = (0..300).map(|index| {
                let (kerned, thin) = ("AVATo. ".repeat(index % 5), "il i ".repeat(index % 13));
                (format!("{kerned}{thin}{index}"), (index % 3) as f32)
            });
            let others = [
                "مرحبا بالعالم مرحبا بالعالم",
                "日本語のファイル",
                "",
                "👩‍👩‍👧 é  ",
            ];
            let texts: Vec<(String, f32)> = mixed
                .chain(others.map(|text| (text.to_owned(), 0.0)))
                .collect();
            for texts in [&texts[..], &texts[300..], &texts[302..303], &[]] {
                let shaped = texts
                    .iter()
                    .map(|(text, room)| measure_face(text, font) + room);
                let all = shaped.fold(0.0, f32::max);
                assert_eq!(
                    widest(texts.iter().map(|(text, room)| (text, *room)), font),
                    all
                );
            }
        });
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
        let at = CursorPoint::new(3.0, 4.0);
        runner.run_in(|| {
            resting.hovered(owned, at, move |rests| {
                assert_eq!(rests, at);
                counted.set(counted.get() + 1);
            });
        });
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
}
