use ctdesign::{
    COLLECTION, DISCLOSURE, DRAG, Font, HAIRLINE, LIST_SECTION, Rgba, SUBHEADLINE, TABLE, TAG_DOTS,
};
use freya_animation::prelude::use_animation_transition;
use freya_components::scrollviews::{ItemSize, VirtualItem};
use freya_core::prelude::*;
use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Instant;
use torin::prelude::{Alignment, Area, Content, Direction, Gaps, Position, Size};

use crate::adornments::TagDots;
use crate::animation::{Clock, effective, now, transaction, with_animation};
use crate::context_menu::{context_menu, open_context_menu};
use crate::controlled::{use_kept, use_latest};
use crate::drag::{DragPayload, DragPicture, DragTile, StartDrag};
use crate::elements::{Overrides, forward_overrides};
use crate::fonts::measure_face;
use crate::interaction::{control_state, use_interaction};
use crate::interaction::{track_modifiers, use_held_modifiers};
use crate::menu::{CheckState, MenuItem, truncate_middle};
use crate::platform::{KitSender, use_owned_timers};
use crate::scroll::{
    Elastic, ScrollController, VirtualRows, use_elastic, use_scroll_bar, use_scroll_controller,
    use_visible_rows,
};
use crate::style::{continuous_corner, text};
pub use crate::styles::Visibility;
use crate::styles::{
    Animation, ControlState, Painted, Paints, Role, ScrollViewStyle, ShapeStyle, StateValue,
    TableStyle, TextStyleScope, Theme, appearance_index, resolve,
};
use crate::symbol::{Image, Symbol, stroked_symbol, symbol};
use crate::views::list_base::{
    DropDestination, FieldEditor, FileDrop, RestingScroll, SectionStart, choosable, drag_picture,
    rename_after_pause, rename_press, scroll_by_key, scroll_near_edge, select, step_to_selectable,
    tab_select, taken_from, type_select, type_select_prefix, use_chosen, use_file_hover, widest,
};
use crate::views::split::InitialFocus;
use ragnarok::CursorPoint;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SortOrder {
    pub column: usize,
    pub ascending: bool,
}

/// A row of a hierarchical table: its depth, and whether it is open (`Some(true)`), closed
/// (`Some(false)`) or has no children (`None`), as SwiftUI's `DisclosureTableRow`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DisclosureTableRow {
    pub level: usize,
    pub expanded: Option<bool>,
}

type ContextMenu = (Callback<Vec<usize>, Vec<MenuItem>>, Callback<String, ()>);

// Each row's place in the hierarchy, and the app's toggle: the row, and whether Option was held.
type Disclosure = (Rc<Vec<DisclosureTableRow>>, Callback<(usize, bool), ()>);

/// How a text cell that does not fit is shortened, as SwiftUI's `Text.TruncationMode`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TruncationMode {
    Middle,
    Tail,
}

#[derive(Clone, Default, PartialEq)]
pub struct ListRows {
    insets: Option<Callback<usize, f32>>,
    separator: Option<Callback<usize, Visibility>>,
    background: Option<Callback<usize, ShapeStyle>>,
}

pub trait ListRowModifiers: Sized {
    fn list_rows(&mut self) -> &mut ListRows;

    fn list_row_insets(mut self, insets: impl Fn(usize) -> f32 + 'static) -> Self {
        self.list_rows().insets = Some(Callback::new(insets));
        self
    }

    fn list_row_separator(mut self, visibility: impl Fn(usize) -> Visibility + 'static) -> Self {
        self.list_rows().separator = Some(Callback::new(visibility));
        self
    }

    fn list_row_background(mut self, background: impl Fn(usize) -> ShapeStyle + 'static) -> Self {
        self.list_rows().background = Some(Callback::new(background));
        self
    }
}

pub struct Table {
    label: Cow<'static, str>,
    columns: Vec<Cow<'static, str>>,
    rows: Rc<Vec<Vec<String>>>,
    values: Vec<(usize, Callback<usize, String>)>,
    cells: Vec<(usize, Callback<usize, Element>)>,
    pub(crate) list_rows: ListRows,
    sort_order: Option<State<Option<SortOrder>>>,
    selection: Option<State<Vec<usize>>>,
    selection_disabled: Option<Callback<usize, bool>>,
    selection_frame: Option<Callback<Area, ()>>,
    primary_action: Option<Callback<Vec<usize>, ()>>,
    // The first row of each section and its title, for a `List`.
    pub(crate) sections: Rc<Vec<SectionStart>>,
    icons: Option<Callback<usize, Image>>,
    tag_dots: RowDots,
    visibility_change: Option<Callback<Range<usize>, ()>>,
    widths: Vec<Option<f32>>,
    min_widths: Vec<Option<f32>>,
    editing: Option<(usize, FieldEditor)>,
    rename_action: Option<Callback<usize, ()>>,
    context_menu: Option<ContextMenu>,
    default_focus: bool,
    tab_selects: bool,
    middle_truncated: Vec<usize>,
    disclosure: Option<Disclosure>,
    draggable: Option<Callback<Vec<usize>, DragPayload>>,
    drag_preview: Option<Callback<usize, Option<Bytes>>>,
    pub(crate) drop_destination: Option<DropDestination>,
    scroll_bar: bool,
    hidden_columns: Option<State<Vec<usize>>>,
    fixed_columns: Vec<usize>,
    column_order: Option<State<Vec<usize>>>,
    column_widths: Option<State<Vec<Option<f32>>>>,
    style: Theme,
    overrides: Overrides,
}

impl Table {
    pub fn new(
        label: impl Into<Cow<'static, str>>,
        columns: impl IntoIterator<Item = impl Into<Cow<'static, str>>>,
    ) -> Self {
        Self {
            label: label.into(),
            columns: columns.into_iter().map(Into::into).collect(),
            rows: Rc::default(),
            values: Vec::new(),
            cells: Vec::new(),
            list_rows: ListRows::default(),
            sort_order: None,
            selection: None,
            selection_disabled: None,
            selection_frame: None,
            primary_action: None,
            sections: Rc::default(),
            icons: None,
            tag_dots: RowDots::default(),
            visibility_change: None,
            widths: Vec::new(),
            min_widths: Vec::new(),
            editing: None,
            rename_action: None,
            context_menu: None,
            default_focus: false,
            tab_selects: false,
            middle_truncated: Vec::new(),
            disclosure: None,
            draggable: None,
            drag_preview: None,
            drop_destination: None,
            scroll_bar: true,
            hidden_columns: None,
            fixed_columns: Vec::new(),
            column_order: None,
            column_widths: None,
            style: Theme::tengen(),
            overrides: Overrides::default(),
        }
    }

    /// The columns hidden, kept by the app: the header's menu writes them, and the app may set them itself.
    pub fn column_customization(mut self, hidden: State<Vec<usize>>) -> Self {
        self.hidden_columns = Some(hidden);
        self
    }

    /// Keeps `column` shown, in its place and out of the header's menu, as Finder's Name.
    pub fn disabled_customization(mut self, column: usize) -> Self {
        self.fixed_columns.push(column);
        self
    }

    /// The columns' left-to-right order, kept by the app: dragging a header sideways moves its column, as
    /// `NSTableView.allowsColumnReordering`; a column missing from it shows after the others.
    pub fn column_order(mut self, order: State<Vec<usize>>) -> Self {
        self.column_order = Some(order);
        self
    }

    /// The columns' widths, kept by the app: dragging a header's divider sets one, and a double click on it fits
    /// the column to its widest cell; `None` shares the room left.
    pub fn column_widths(mut self, widths: State<Vec<Option<f32>>>) -> Self {
        self.column_widths = Some(widths);
        self
    }

    pub fn style(mut self, restyle: impl Fn(TableStyle) -> TableStyle + 'static) -> Self {
        self.style = self.style.style(restyle);
        self
    }

    pub(crate) fn themed(mut self, style: Theme) -> Self {
        self.style = style;
        self
    }

    pub fn rows(mut self, rows: Vec<Vec<String>>) -> Self {
        self.rows = Rc::new(rows);
        self
    }

    /// `column`'s text in a row, asked only for the rows drawn and when a divider's double click fits the column;
    /// it takes the place of the column's strings in `rows`.
    pub fn value(mut self, column: usize, text: impl Fn(usize) -> String + 'static) -> Self {
        self.values.push((column, Callback::new(text)));
        self
    }

    pub fn cell<V: IntoElement>(
        mut self,
        column: usize,
        cell: impl Fn(usize) -> V + 'static,
    ) -> Self {
        self.cells
            .push((column, Callback::new(move |row| cell(row).into_element())));
        self
    }

    pub fn sort_order(mut self, sort_order: State<Option<SortOrder>>) -> Self {
        self.sort_order = Some(sort_order);
        self
    }

    pub fn selection(mut self, selection: State<Vec<usize>>) -> Self {
        self.selection = Some(selection);
        self
    }

    /// As `CollectionView::selection_disabled`, by row.
    pub fn selection_disabled(mut self, disabled: impl Fn(usize) -> bool + 'static) -> Self {
        self.selection_disabled = Some(Callback::new(disabled));
        self
    }

    /// Gets the frame of the last selected row's icon, in window points, each time it is laid out.
    pub fn on_selection_frame(mut self, action: impl Into<Callback<Area, ()>>) -> Self {
        self.selection_frame = Some(action.into());
        self
    }

    /// Runs on a double click of a row with the selection, or only that row without `.selection`.
    pub fn primary_action(mut self, action: impl Into<Callback<Vec<usize>, ()>>) -> Self {
        self.primary_action = Some(action.into());
        self
    }

    /// Each row's image before the first column's title, asked only for the rows drawn.
    pub fn icons(mut self, icon: impl Fn(usize) -> Image + 'static) -> Self {
        self.icons = Some(Callback::new(icon));
        self
    }

    /// Each row's tag dots at the end of its first column, by row, as Finder's list view draws them (`TagDots`).
    pub fn tag_dots(mut self, dots: Vec<Vec<(Rgba, Rgba)>>) -> Self {
        self.tag_dots = RowDots(Rc::new(dots));
        self
    }

    pub fn scroll_bar(mut self, shown: bool) -> Self {
        self.scroll_bar = shown;
        self
    }

    /// Calls `action` with the rows on screen each time they change: the rows the body's height shows from the
    /// scroll offset.
    pub fn on_scroll_target_visibility_change(
        mut self,
        action: impl Into<Callback<Range<usize>, ()>>,
    ) -> Self {
        self.visibility_change = Some(action.into());
        self
    }

    /// Draws `editor` in place of the first column's text in `row`, as Finder's inline rename.
    pub fn editing(mut self, row: usize, editor: FieldEditor) -> Self {
        self.editing = Some((row, editor));
        self
    }

    /// Runs on Return with exactly one row selected and no row being edited, as Finder starts a rename.
    pub fn rename_action(mut self, action: impl Into<Callback<usize, ()>>) -> Self {
        self.rename_action = Some(action.into());
        self
    }

    /// Indents the first column by each row's level and draws a disclosure chevron on rows with
    /// children; a press on it calls `on_toggle` with the row, which the app opens or closes, and
    /// whether Option was held, which opens or closes every folder inside too (NSOutlineView).
    pub fn disclosure_rows(
        mut self,
        rows: Vec<DisclosureTableRow>,
        on_toggle: impl Into<Callback<(usize, bool), ()>>,
    ) -> Self {
        self.disclosure = Some((Rc::new(rows), on_toggle.into()));
        self
    }

    /// As `CollectionView::context_menu`: a secondary click builds the menu for the selection, the
    /// clicked row alone when it is not selected, or no rows below the last one.
    pub fn context_menu(
        mut self,
        menu: impl Fn(Vec<usize>) -> Vec<MenuItem> + 'static,
        on_activate: impl Into<Callback<String, ()>>,
    ) -> Self {
        self.context_menu = Some((Callback::new(menu), on_activate.into()));
        self
    }

    /// Takes the keyboard focus when the window opens with nothing focused, as SwiftUI's
    /// `prefersDefaultFocus(_:in:)`; a table in a split view's content column does without it.
    pub fn prefers_default_focus(mut self, prefers: bool) -> Self {
        self.default_focus = prefers;
        self
    }

    /// Tab and ⇧Tab select the next or previous row by its first column, as Finder's list view, and the focus stays.
    pub fn tab_selects(mut self, selects: bool) -> Self {
        self.tab_selects = selects;
        self
    }

    /// As `CollectionView::draggable`: a press on a row that moves past `DRAG.threshold` drags the
    /// selection when the row is selected, or that row alone.
    pub fn draggable(mut self, payload: impl Fn(Vec<usize>) -> DragPayload + 'static) -> Self {
        self.draggable = Some(Callback::new(payload));
        self
    }

    /// As `CollectionView::drag_preview`: the image a row's drag shows, the one the row draws as its
    /// icon.
    pub fn drag_preview(mut self, preview: impl Fn(usize) -> Option<Bytes> + 'static) -> Self {
        self.drag_preview = Some(Callback::new(preview));
        self
    }

    /// As `CollectionView::drop_destination`, with the row under the pointer.
    pub fn drop_destination(
        mut self,
        accepts: impl Fn(usize) -> bool + 'static,
        action: impl Into<Callback<(Vec<PathBuf>, Option<usize>), ()>>,
    ) -> Self {
        self.drop_destination = Some((Callback::new(accepts), action.into()));
        self
    }

    /// How the text of `column` is shortened when it does not fit; `Tail` by default.
    pub fn truncation_mode(mut self, column: usize, mode: TruncationMode) -> Self {
        self.middle_truncated.retain(|&middle| middle != column);
        if mode == TruncationMode::Middle {
            self.middle_truncated.push(column);
        }
        self
    }

    /// The width `column` starts with, which the user may drag; columns without one share the rest.
    pub fn column_width(mut self, column: usize, width: f32) -> Self {
        if self.widths.len() <= column {
            self.widths.resize(column + 1, None);
        }
        self.widths[column] = Some(width);
        self
    }

    /// AppKit's `NSTableColumn.minWidth` for a column without a width: below the sum, the table scrolls sideways.
    pub fn column_min_width(mut self, column: usize, width: f32) -> Self {
        if self.min_widths.len() <= column {
            self.min_widths.resize(column + 1, None);
        }
        self.min_widths[column] = Some(width);
        self
    }

    // A double click on the divider fits the column to its widest cell, as AppKit's; the cells are measured
    // only then, as a table may hold hundreds of thousands of rows.
    fn fitting(
        &self,
        style: &TableStyle,
        position: usize,
        column: usize,
    ) -> impl Fn() -> f32 + use<> {
        let (font, rows, values) = (style.font, self.rows.clone(), self.values.clone());
        let title = measure_face(&self.columns[column], style.header_font);
        let icon = self
            .icons
            .is_some()
            .then(|| icon_box(style.icon_size) + style.icon_spacing);
        let padding = (style.padding_x, style.column_shift);
        move || {
            let texts = (0..rows.len()).map(|row| (cell_text(&rows, &values, row, column), 0.0));
            let texts = widest(texts, font);
            divider_fit(texts.max(title), position, icon, padding)
        }
    }

    // Each section's title over the line that parts it from its rows, under the gap that parts it from the section before.
    fn section_headers(&self, style: &TableStyle) -> impl Fn(usize) -> Element + use<> {
        let sections = self.sections.clone();
        let paints = Paints::current(ControlState::default());
        let ink = paints.color(&ShapeStyle::Role(Role::SecondaryLabel));
        let line = paints.fill(&StateValue::new(ShapeStyle::Role(Role::Separator)));
        let font = Font {
            weight: LIST_SECTION.header_weight,
            ..SUBHEADLINE
        };
        let (inset, padding_x, line_end) =
            (style.row_inset, style.padding_x, style.separator_margin.1);
        let (gap, line_start) = match section_gap(style) {
            0.0 => (0.0, 0.0),
            gap => (gap, padding_x),
        };
        move |section| {
            rect()
                .key(("section", section))
                .width(Size::fill())
                .margin(Gaps::new(
                    if section == 0 { 0.0 } else { gap },
                    0.0,
                    0.0,
                    0.0,
                ))
                .child(
                    rect()
                        .width(Size::fill())
                        .height(Size::px(LIST_SECTION.header_height))
                        .padding(Gaps::new(0.0, inset, 0.0, inset))
                        .main_align(Alignment::Center)
                        .child(
                            text(sections[section].1.clone(), font, ink)
                                .margin(Gaps::new(0.0, padding_x, 0.0, padding_x)),
                        )
                        .child(row_divider(line.clone(), line_start, line_end)),
                )
                .into_element()
        }
    }

    // The accepted row under a drag's window point: the body's place in the window, less the scroll.
    fn accepted_row(
        &self,
        places: RowPlaces,
        frame: State<(f32, f32, f32)>,
        height: State<f32>,
        controller: ScrollController,
    ) -> impl Fn(CursorPoint) -> Option<usize> + use<> {
        let accepts = self
            .drop_destination
            .as_ref()
            .map(|(accepts, _)| accepts.clone());
        move |cursor| {
            let (left, top, width) = *frame.peek();
            let (_, scrolled): (i32, i32) = controller.into();
            let (x, y) = (cursor.x as f32 - left, cursor.y as f32 - top);
            let inside = (0.0..width).contains(&x) && (0.0..*height.peek()).contains(&y);
            inside
                .then(|| places.row_at(y - scrolled as f32))
                .flatten()
                .filter(|&row| accepts.as_ref().is_some_and(|accepts| accepts.call(row)))
        }
    }

    // Starts the drag of `rows` pressed at a point of the content; Finder drags them as their icon and name on the
    // active selection's capsule.
    fn drag_source(
        &self,
        style: &TableStyle,
        places: RowPlaces,
    ) -> impl Fn(Vec<usize>, (f32, f32)) + use<> {
        let (draggable, kit) = (self.draggable.clone(), KitSender::get());
        let picture = drag_picture(
            style.font,
            style.font.line_height as f32 / 2.0,
            &style.selected_row_background,
            &style.selected_label,
        );
        let layout = RowLayout {
            places,
            inset: style.row_inset,
            padding_x: style.padding_x,
            icon_size: style.icon_size,
            gap: style.icon_spacing,
            font: style.font,
        };
        let (rows, insets, disclosure, preview) = (
            self.rows.clone(),
            self.list_rows.insets.clone(),
            self.disclosure.clone(),
            self.drag_preview.clone(),
        );
        move |dragged, at| {
            let Some(payload) = draggable.as_ref() else {
                return;
            };
            let tiles = dragged
                .iter()
                .filter_map(|&row| {
                    let name = rows.get(row)?.first()?;
                    let padding = insets
                        .as_ref()
                        .map_or(layout.padding_x, |insets| insets.call(row));
                    let lead = disclosure_lead(&disclosure, row, 0);
                    let image = preview.as_ref().and_then(|preview| preview.call(row));
                    Some(layout.tile(row, name, padding + lead, image, at))
                })
                .collect();
            let picture = DragPicture {
                tiles,
                ..picture.clone()
            };
            kit.send(StartDrag::new(payload.call(dragged), Some(picture)));
        }
    }
}

// Freya compares a child with itself when only its container re-renders, and a Callback is never equal.
impl PartialEq for Table {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
    }
}

#[derive(Clone, Default)]
struct RowDots(Rc<Vec<Vec<(Rgba, Rgba)>>>);

impl PartialEq for RowDots {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0) || self.0 == other.0
    }
}

impl ListRowModifiers for Table {
    fn list_rows(&mut self) -> &mut ListRows {
        &mut self.list_rows
    }
}

fn next_sort(current: Option<SortOrder>, column: usize) -> SortOrder {
    match current {
        Some(order) if order.column == column => SortOrder {
            column,
            ascending: !order.ascending,
        },
        _ => SortOrder {
            column,
            ascending: true,
        },
    }
}

#[derive(PartialEq)]
struct RowLook {
    background: Fill,
    label: Rgba,
    foreground: ShapeStyle,
}

fn row_look(
    paints: &Paints,
    state: ControlState,
    background: &StateValue<ShapeStyle>,
    label: &StateValue<ShapeStyle>,
) -> RowLook {
    RowLook {
        background: paints.fill(background),
        label: paints.color(label.resolve(state)),
        foreground: label.resolve(state).clone(),
    }
}

// Finder's list view keeps its columns' widths when the window narrows past them and scrolls sideways.
// shortcut: the vertical bar scrolls sideways with the columns, where Finder pins it to the table's edge; pin it if narrow tables show it.
// Columns that fit lay out clear of an inspector over the trailing edge; wider ones run under it, as Finder's list under its preview pane.
fn sideways(widest: Option<f32>, header: Option<Element>, body: Rect, trailing: f32) -> Element {
    let columns = rect()
        .direction(Direction::Vertical)
        .maybe_child(header)
        .child(body);
    match widest {
        Some(width) => crate::scroll::ScrollView::new()
            .direction(Direction::Horizontal)
            .expanded()
            .child(columns.width(Size::px(width)).height(Size::fill()))
            .into_element(),
        None => columns
            .expanded()
            .padding(Gaps::new(0.0, trailing, 0.0, 0.0))
            .into_element(),
    }
}

// Finder draws a run of selected rows as one rounded block: a row rounds only the corners no selected neighbour touches.
fn selection_corners(radius: f32, joined_above: bool, joined_below: bool) -> CornerRadius {
    let corner = |joined: bool| if joined { 0.0 } else { radius };
    crate::style::continuous(CornerRadius::new_symmetric(
        corner(joined_above),
        corner(joined_below),
    ))
}

pub(crate) fn row_divider(fill: Fill, before: f32, after: f32) -> Rect {
    rect()
        .layer(1)
        .position(Position::new_absolute().left(0.0).bottom(0.0))
        .width(Size::fill())
        .padding(Gaps::new(0.0, after, 0.0, before))
        .child(
            rect()
                .width(Size::fill())
                .height(Size::px(HAIRLINE))
                .background(fill),
        )
}

fn cells(
    padding_x: f32,
    column_shift: f32,
    overflow: Overflow,
    values: impl Iterator<Item = (Option<f32>, Element)>,
) -> Rect {
    rect()
        .width(Size::fill())
        .direction(Direction::Horizontal)
        .content(Content::flex())
        .cross_align(Alignment::Center)
        .children(values.enumerate().map(|(position, (width, cell))| {
            let leading = padding_x + if position > 0 { column_shift } else { 0.0 };
            rect()
                .width(width.map_or(Size::flex(1.0), Size::px))
                .padding(Gaps::new(0.0, padding_x, 0.0, leading))
                .overflow(overflow)
                .child(cell)
                .into_element()
        }))
}

// The icon's box holds a larger icon than Finder's 16-point one, as list view's large icons, and moves the names past it.
fn icon_box(icon_size: f32) -> f32 {
    TABLE.icon_box.max(icon_size)
}

pub fn shown_columns(hidden: &[usize], count: usize) -> Vec<usize> {
    (0..count)
        .filter(|column| !hidden.contains(column))
        .collect()
}

/// The columns as they stand: `order` first, then the ones it misses, all but the hidden.
fn arranged(order: &[usize], hidden: &[usize], count: usize) -> Vec<usize> {
    let listed = order.iter().copied().filter(|&column| column < count);
    let missing = (0..count).filter(|column| !order.contains(column));
    let mut seen = Vec::new();
    listed
        .chain(missing)
        .filter(|column| !hidden.contains(column))
        .filter(|column| {
            let fresh = !seen.contains(column);
            seen.push(*column);
            fresh
        })
        .collect()
}

/// `shown` with `column` placed so `before` of the others stand left of it, never left of a fixed column that leads.
fn moved_column(shown: &[usize], column: usize, before: usize, fixed: &[usize]) -> Vec<usize> {
    let mut rest: Vec<usize> = shown.iter().copied().filter(|&c| c != column).collect();
    let leading = rest.iter().take_while(|c| fixed.contains(c)).count();
    rest.insert(before.clamp(leading, rest.len()), column);
    rest
}

/// How many of the other `shown` columns, from `left` and as wide as `measured`, have their middle left of `x`.
fn columns_before(x: f32, left: f32, shown: &[usize], measured: &[f32], column: usize) -> usize {
    shown
        .iter()
        .scan(left, |edge, &c| {
            let left = *edge;
            *edge += measured[c];
            Some((c, left + measured[c] / 2.0))
        })
        .filter(|&(c, center)| c != column && x > center)
        .count()
}

// Widens the column whose divider was pressed, its place then and the column's width in `drag`.
fn drag_divider(
    x: f64,
    drag: State<Option<(usize, f64, f32)>>,
    mut widths: State<Vec<Option<f32>>>,
) {
    if let Some((column, origin, start)) = *drag.peek() {
        let width = (start + (x - origin) as f32).max(TABLE.min_column_width);
        widths.write()[column] = Some(width);
    }
}

// Follows a pressed header, which moves its column once past a click's threshold.
fn drag_header(x: f64, mut drag: State<Option<(usize, f64, f64)>>, mut moved: State<bool>) {
    let pressed = *drag.peek();
    if let Some((column, origin, _)) = pressed {
        drag.set(Some((column, origin, x)));
        if (x - origin).abs() as f32 > DRAG.threshold && !*moved.peek() {
            moved.set(true);
        }
    }
}

/// The width a double click on a column's divider gives it: its `widest` cell or title, its padding, the first column's
/// `icon`, and the `column_shift` a later column's cells start with.
fn divider_fit(
    widest: f32,
    position: usize,
    icon: Option<f32>,
    (padding_x, column_shift): (f32, f32),
) -> f32 {
    let icon = icon.filter(|_| position == 0).unwrap_or(0.0);
    let shift = if position > 0 { column_shift } else { 0.0 };
    widest + 2.0 * padding_x + icon + shift
}

fn toggle_column(hidden: &[usize], column: usize, count: usize) -> Vec<usize> {
    if hidden.contains(&column) {
        return hidden.iter().copied().filter(|&c| c != column).collect();
    }
    let mut next = hidden.to_vec();
    if shown_columns(hidden, count).len() > 1 {
        next.push(column);
    }
    next
}

forward_overrides!(Table);

impl Component for Table {
    forward_overrides!();

    fn render(&self) -> impl IntoElement {
        let style: TableStyle = resolve(&self.style);
        let interaction = use_interaction();
        let first_responder = self.default_focus || try_consume_context::<InitialFocus>().is_some();
        let claimed = use_hook(|| Rc::new(std::cell::Cell::new(false)));
        use_after_side_effect(move || {
            if first_responder
                && !claimed.replace(true)
                && freya_core::accessibility::tree::ACCESSIBILITY_ROOT_ID.is_focused()
            {
                interaction.request_focus();
            }
        });
        let insets = crate::modifiers::use_safe_area_insets();
        let pinned_header = try_consume_context::<crate::sidebar::BarOverhang>()
            .map(|overhang| overhang.pinned_header);
        // Under Reduce Transparency the header is clear but still stands under the bar, as Finder's list keeps its toolbar line off.
        let pins = insets.top > 0.0
            && style.header_height > 0.0
            && (*style.header_background.resolve(ControlState::default()) != ShapeStyle::Clear
                || crate::glass::transparency_reduced());
        use_side_effect_with_deps(&pins, move |&pins| {
            if let Some(mut pinned) = pinned_header {
                pinned.set_if_modified(pins);
            }
        });
        use_drop(move || {
            if let Some(mut pinned) = pinned_header {
                pinned.set_if_modified(false);
            }
        });
        let focused = ControlState {
            focused: interaction.focused(),
            ..ControlState::default()
        };
        let paints = Paints::current(focused);
        let padding_x = style.padding_x;
        let header_padding_x = style.header_padding_x;
        let header_column_shift = style.header_column_shift;
        let column_shift = style.column_shift;
        let sort = self.sort_order.and_then(|order| *order.read());
        let picked = use_chosen(self.selection, self.rows.len());
        let selected = picked.0.clone();
        let places = RowPlaces::new(&style, self.rows.len(), &self.sections);
        // Each row press counts here, so a pending click-to-rename knows when another press, or a drag, came after it.
        let rename_clock = use_state(|| 0u64);
        let timers = use_owned_timers();
        let file_hover = use_file_hover(timers);
        // The name cell flags its press before the row's handler reads it.
        let name_hit = Rc::new(Cell::new(false));
        let (row_renames, row_selection) = (self.rename_action.clone(), self.selection);
        let held = use_held_modifiers();
        let unselectable = self.selection_disabled.clone();
        let selectable = move |row: usize| {
            !unselectable
                .as_ref()
                .is_some_and(|disabled| disabled.call(row))
        };
        let (key_selectable, row_selectable) = (selectable.clone(), selectable.clone());
        let on_select = self.selection.map(|mut selection| {
            let selectable = selectable.clone();
            let count = self.rows.len();
            Callback::new(move |asked: Vec<usize>| {
                if let Some(rows) = choosable(asked, count, &selectable) {
                    selection.set(rows);
                }
            })
        });
        let own_hidden = use_state(Vec::<usize>::new);
        let mut hidden = self.hidden_columns.unwrap_or(own_hidden);
        let fixed = self.fixed_columns.clone();
        let own_order = use_state(Vec::<usize>::new);
        let mut order = self.column_order.unwrap_or(own_order);
        let own_widths = use_state(|| {
            let mut widths = self.widths.clone();
            widths.resize(self.columns.len(), None);
            widths
        });
        let mut widths = self.column_widths.unwrap_or(own_widths);
        // A header pressed to move: its column, where the press began and where the pointer is.
        let mut header_drag = use_state(|| None::<(usize, f64, f64)>);
        // Whether the last header press moved its column, so its release does not also sort.
        let mut header_moved = use_state(|| false);
        let mut header_left = use_state(|| 0.0f32);
        let mut measured = use_state(|| vec![0.0f32; self.columns.len()]);
        let mut drag = use_state(|| None::<(usize, f64, f32)>);
        let typed = use_state(|| (String::new(), Instant::now()));
        let mut body_height = use_state(|| 0.0f32);
        let mut body_frame = use_state(|| (0.0f32, 0.0f32, 0.0f32));
        let mut drag_start = use_state(|| None::<(CursorPoint, Vec<usize>)>);
        let mut band = use_state(|| None::<RowBand>);
        // A press on a row's icon or name drags it; any other press arms a band. The row tells the body which it was.
        let item_press = use_hook(|| Rc::new(Cell::new(false)));
        // A band that moved keeps the press's release from choosing the row it ended on.
        let banded = use_hook(|| Rc::new(Cell::new(false)));
        let (row_item_press, row_banded) = (item_press.clone(), banded.clone());
        let disclosed = use_hook(|| Rc::new(Cell::new(None::<Animation>)));
        let dragging = self.draggable.is_some();
        let clicked = use_state(|| None::<usize>);
        let controller = use_scroll_controller();
        // A table scrolls, so the bar over it takes it as content that scrolls under, as over SwiftUI's List.
        let frame = use_state(|| (0.0f32, 0.0f32));
        let frames = try_consume_root_context::<crate::titlebar::ScrollFrames>();
        use_drop(move || {
            if let Some(frames) = frames {
                frames.forget(frame);
            }
        });
        let elastic = use_elastic(controller);
        let scroll_style: ScrollViewStyle = resolve(&self.style);
        if widths.peek().len() != self.columns.len() {
            widths.write().resize(self.columns.len(), None);
        }
        if measured.peek().len() != self.columns.len() {
            measured.write().resize(self.columns.len(), 0.0);
        }
        let shown = arranged(&order.read(), &hidden.read(), self.columns.len());
        let width_of = move |column: usize| widths.read().get(column).copied().flatten();

        // Finder's Name title starts past the disclosure chevron and the icon, over the names.
        let title_lead = if self.disclosure.is_some() && self.icons.is_some() {
            TABLE.disclosure_width + icon_box(style.icon_size) + style.icon_spacing
        } else {
            0.0
        };
        let header_cells = shown.iter().enumerate().map(|(position, &index)| {
            let arrow = match sort {
                Some(order) if order.column == index && order.ascending => Some(Symbol::ChevronUp),
                Some(order) if order.column == index => Some(Symbol::ChevronDown),
                _ => None,
            };
            let cell = HeaderCell {
                title: self.columns[index].clone(),
                arrow,
                style: self.style.clone(),
                on_press: self.sort_order.map(|mut order| {
                    Callback::new(move |_| {
                        if !*header_moved.peek() {
                            order.set(Some(next_sort(sort, index)));
                        }
                    })
                }),
            };
            let movable = !self.fixed_columns.contains(&index);
            let fitting = self.fitting(&style, position, index);
            let handle = rect()
                .position(
                    Position::new_absolute().right(-header_padding_x - TABLE.resize_handle / 2.0),
                )
                .width(Size::px(TABLE.resize_handle))
                .height(Size::px(style.header_height))
                .cursor(CursorIcon::ColResize)
                .on_pointer_down(move |event: Event<PointerEventData>| {
                    event.stop_propagation();
                    if EventsCombos::<()>::pressed(event.global_location()).is_double() {
                        if let Some(width) = widths.write().get_mut(index) {
                            *width = Some(fitting());
                        }
                        return;
                    }
                    let start = measured.peek()[index];
                    drag.set(Some((index, event.global_location().x, start)));
                });
            let content = rect()
                .width(Size::fill())
                .on_sized(move |event: Event<SizedEventData>| {
                    let width = event.area.width()
                        + 2.0 * header_padding_x
                        + if position > 0 {
                            header_column_shift
                        } else {
                            0.0
                        };
                    if measured.peek()[index] != width {
                        measured.write()[index] = width;
                    }
                })
                .padding(Gaps::new(
                    0.0,
                    0.0,
                    0.0,
                    if position == 0 { title_lead } else { 0.0 },
                ))
                .on_pointer_down(move |event: Event<PointerEventData>| {
                    header_moved.set(false);
                    if movable {
                        let x = event.global_location().x;
                        header_drag.set(Some((index, x, x)));
                    }
                })
                .child(cell)
                .child(handle);
            (width_of(index), content.into_element())
        });
        let inset = style.row_inset;
        let mut available = use_state(|| f32::INFINITY);
        let min_widths = &self.min_widths;
        let narrowest = 2.0 * inset
            + shown
                .iter()
                .map(|&column| {
                    width_of(column)
                        .or_else(|| min_widths.get(column).copied().flatten())
                        .unwrap_or(0.0)
                })
                .sum::<f32>();
        // The table pads itself by the insets, so the body its bar runs along is already clear of the bars.
        let bars = use_scroll_bar(
            controller,
            false,
            self.scroll_bar,
            true,
            &scroll_style,
            (0.0, 0.0),
            insets.trailing,
        );
        controller.set_content((0.0, places.end()));
        let header = rect()
            .width(Size::fill())
            .height(Size::px(style.header_height))
            .padding(Gaps::new(0.0, bars.reserved, 0.0, 0.0))
            .maybe(insets.top > 0.0, |header| {
                header.background(paints.fill(&style.header_background))
            })
            .on_sized(move |event: Event<SizedEventData>| {
                header_left.set_if_modified(event.area.min_x())
            })
            .child(
                rect()
                    .width(Size::fill())
                    .height(Size::px(style.header_height))
                    .padding(Gaps::new(0.0, inset, 0.0, inset))
                    .child(
                        cells(
                            header_padding_x,
                            header_column_shift,
                            Overflow::None,
                            header_cells,
                        )
                        .height(Size::fill()),
                    ),
            )
            .maybe_child(header_border(&style, &paints))
            .children(header_separators(
                &style,
                &paints,
                shown.iter().map(|&column| measured.read()[column]),
            ));
        let count = self.columns.len();
        let menu = shown_columns(&self.fixed_columns, count)
            .into_iter()
            .map(|index| {
                MenuItem::action(index.to_string(), self.columns[index].clone())
                    .with_check(CheckState::Checkbox(!hidden.read().contains(&index)))
            })
            .collect();
        let header = context_menu(header, menu, move |id: String| {
            if let Ok(column) = id.parse::<usize>() {
                let next = toggle_column(&hidden.peek(), column, count);
                hidden.set(next);
            }
        });

        let column_widths: Vec<Option<f32>> = shown.iter().map(|&c| width_of(c)).collect();
        let looks = [
            row_look(&paints, focused, &style.row_background, &style.label),
            row_look(
                &paints,
                focused,
                &style.alternate_row_background,
                &style.label,
            ),
            row_look(
                &paints,
                focused,
                &style.selected_row_background,
                &style.selected_label,
            ),
        ];
        let stripe = looks[1].background.clone();
        let separator = (
            paints.fill(&StateValue::new(
                style
                    .row_separator
                    .clone()
                    .unwrap_or(ShapeStyle::Role(Role::Separator)),
            )),
            style.separator_margin,
        );
        let separated = style.row_separator.is_some();
        let background = self.list_rows.background.clone().map(|background| {
            let paints = Paints::current(focused);
            Callback::new(move |row| paints.fill(&StateValue::new(background.call(row))))
        });
        let list_rows = (
            self.list_rows.insets.clone(),
            self.list_rows.separator.clone(),
            background,
            separated,
        );
        let metrics = (
            style.font,
            style.row_height,
            padding_x,
            inset,
            style.row_radius,
            column_shift,
        );
        let open_menu = self.context_menu.clone().map(|(menu, on_activate)| {
            Callback::new(move |(rows, at): (Vec<usize>, CursorPoint)| {
                open_context_menu(menu.call(rows), at, on_activate.clone())
            })
        });
        let icons = (
            self.icons.clone(),
            [
                paints.color(style.icon.resolve(focused)),
                paints.color(style.selected_icon.resolve(focused)),
            ],
            style.icon_size,
            style.icon_spacing,
            self.editing.clone(),
            (
                self.middle_truncated.clone(),
                measured.read().clone(),
                self.disclosure.clone(),
                open_menu.clone(),
                self.selection_frame.clone(),
            ),
            self.tag_dots.clone(),
        );
        let ghosts = use_hook(|| Rc::new(RefCell::new(HashMap::<usize, Element>::new())));
        // A section's header comes and goes, and moves, as one more row.
        let listed = use_kept(
            (self.rows.clone(), self.sections.clone()),
            |(rows, sections)| match sections.is_empty() {
                true => rows.clone(),
                false => Rc::new(with_headers(rows, sections)),
            },
        );
        let moving = use_row_motion(&listed, style.animation, &disclosed, &ghosts);
        let (_, scrolled): (i32, i32) = controller.into();
        let top = (-scrolled).max(0) as f32;
        let on_screen = places.between(top, top + *body_height.read());
        let kept = places.slot(on_screen.start).saturating_sub(1)..places.slot(on_screen.end) + 1;
        ghosts.borrow_mut().retain(|slot, _| kept.contains(slot));
        use_visible_rows(on_screen, self.visibility_change.clone());
        let length = moving
            .as_ref()
            .map_or(listed.len(), |(_, slots)| slots.len());
        let overscan = moving.as_ref().map_or(0, |(_, slots)| overscan(slots));
        let (row_height, sizes) = (style.row_height, places.clone());
        let (item_size, height) = match &moving {
            Some((progress, slots)) => {
                let (progress, slots) = (*progress, slots.clone());
                let size = move |index: usize| {
                    let slot = &slots[index];
                    let whole = slot.row.map_or(row_height, |at| sizes.height_of(at));
                    slot.height_at(progress).max(0.0) * whole
                };
                (ItemSize::from(size), None)
            }
            None if self.sections.is_empty() => (ItemSize::from(row_height), None),
            None => (
                ItemSize::from(move |slot: usize| sizes.height_of(slot)),
                Some(places.end() - style.body_inset),
            ),
        };
        let selection = self.selection;
        // A table whose rows open is AppKit's outline, as Finder's list view: its rows are outline rows, which
        // AccessKit lets an assistive app select (AXSelected); a plain table's rows are not.
        // shortcut: AccessKit takes a set of AXSelected only on item-like roles, which leave out a plain row.
        let (container_role, row_role) = match self.disclosure.is_some() {
            true => (AccessibilityRole::Tree, AccessibilityRole::TreeItem),
            false => (AccessibilityRole::Table, AccessibilityRole::Row),
        };
        let on_open = self.primary_action.clone().map(|action| {
            Callback::new(move |index: usize| {
                if !selectable(index) {
                    return;
                }
                action.call(selection.map_or_else(|| vec![index], |chosen| chosen.peek().clone()))
            })
        });
        let data = (
            (self.rows.clone(), self.values.clone()),
            self.cells.clone(),
            (picked, file_hover.target()),
            (on_select.clone(), on_open),
            looks,
            metrics,
            shown.clone(),
            column_widths,
            held,
            separator,
            icons,
            (list_rows, moving, Callback::new(row_selectable)),
        );
        let striped = !matches!(
            style.alternate_row_background.resolve(focused),
            ShapeStyle::Clear
        );
        let empty_rows = if striped && self.sections.is_empty() {
            ((*body_height.read() - style.body_inset) / style.row_height.max(1.0)).ceil() as usize
        } else {
            0
        };
        let empty_stripes = empty_stripes(self.rows.len()..empty_rows, &style, stripe);
        let row_elastic = elastic.clone();
        let row_disclosed = disclosed.clone();
        let (key_places, band_places) = (places.clone(), places.clone());
        let drag_rows = self.drag_source(&style, places.clone());
        let hovered = self.accepted_row(places.clone(), body_frame, body_height, controller);
        let edited_span = use_reactive(&self.editing.as_ref().map(|(row, _)| places.span(*row)));
        let headers = self.section_headers(&style);
        let body = rows_view(
            data,
            move |item,
                  (
                (rows, texts),
                views,
                (picked, target),
                (on_select, on_open),
                looks,
                metrics,
                shown,
                column_widths,
                held,
                separator,
                icons,
                ((row_insets, row_separator, row_background, separated), moving, selectable),
            )| {
                let slot = moving
                    .as_ref()
                    .map(|(progress, slots)| (*progress, &slots[item.index]));
                let at = match slot {
                    None => item.index,
                    Some((_, Slot { row: Some(row), .. })) => *row,
                    Some((progress, leaving)) => {
                        return placed(leaving.ghost.clone(), leaving, progress, metrics.1);
                    }
                };
                let draw = |row: Element| {
                    ghosts.borrow_mut().insert(at, row.clone());
                    match slot {
                        Some((progress, slot)) => {
                            placed(Some(row), slot, progress, places.height_of(at))
                        }
                        None => row,
                    }
                };
                let index = match places.item(at) {
                    RowItem::Row(row) => row,
                    RowItem::Header(section) => return draw(headers(section)),
                };
                let (selected, chosen) = picked;
                let lit = |row: usize| chosen.contains(&row) || *target == Some(row);
                let joined_above = index > places.run_start(index);
                let joined_below = index + 1 < rows.len() && places.run_start(index + 1) <= index;
                let (font, row_height, padding_x, inset, row_radius, column_shift): &(
                    Font,
                    f32,
                    f32,
                    f32,
                    f32,
                    f32,
                ) = metrics;
                let padding_x = row_insets
                    .as_ref()
                    .map_or(*padding_x, |insets| insets.call(index));
                let selected_row = lit(index);
                let enabled = selectable.call(index);
                let look = if selected_row {
                    &looks[2]
                } else {
                    &looks[(index - places.run_start(index)) % 2]
                };
                let on_select = on_select.clone();
                let selected = selected.clone();
                let held = *held;
                let (symbols, ..) = icons;
                let values = shown.iter().zip(column_widths).enumerate().map(
                    |(position, (&column, width))| {
                        let value = cell_text(rows, texts, index, column);
                        let icon = symbols
                            .as_ref()
                            .filter(|_| column == 0)
                            .map(|icon| icon.call(index));
                        let (title, name) = match views.iter().find(|(target, _)| *target == column)
                        {
                            Some((_, cell)) => {
                                let cell = cell.clone();
                                let scope = TextStyleScope::new(
                                    *font,
                                    look.foreground.clone(),
                                    Callback::new(move |()| cell.call(index)),
                                );
                                (
                                    scope.into_element(),
                                    Some(value).filter(|name| !name.is_empty()),
                                )
                            }
                            None => {
                                let (_, _, size, gap, _, (middle, measured, disclosure, _, _), ..) =
                                    icons;
                                let iconed = icon.is_some();
                                let fixed = 2.0 * padding_x
                                    + if position > 0 { *column_shift } else { 0.0 }
                                    + if iconed { icon_box(*size) + gap } else { 0.0 }
                                    + dots_room(&icons.6.0, index, column, padding_x)
                                    + (disclosure_lead(disclosure, index, column) - padding_x)
                                        .max(0.0);
                                let room =
                                    measured.get(column).copied().unwrap_or_default() - fixed;
                                // Before the header measures the column, the text ends in Freya's ellipsis.
                                let value = if middle.contains(&column) && room > 0.0 {
                                    truncate_middle(&value, room, |text| measure_face(text, *font))
                                } else {
                                    value
                                };
                                let (hit, item) = (name_hit.clone(), row_item_press.clone());
                                (
                                    text(value, *font, look.label)
                                        .text_overflow(TextOverflow::Ellipsis)
                                        .maybe(column == 0, |title| {
                                            title.on_mouse_down(move |_| {
                                                hit.set(true);
                                                item.set(true);
                                            })
                                        })
                                        .into_element(),
                                    None,
                                )
                            }
                        };
                        let (_, inks, size, gap, editing, (_, _, disclosure, _, frame), ..) = icons;
                        let title = match editing
                            .as_ref()
                            .filter(|(row, _)| *row == index && column == 0)
                        {
                            Some((_, editor)) => editor.field(*font, 0.0, 0.0, interaction),
                            None => title,
                        };
                        let content = match icon {
                            Some(icon) => rect()
                                .direction(Direction::Horizontal)
                                .cross_align(Alignment::Center)
                                .spacing(*gap)
                                .child(
                                    rect()
                                        .width(Size::px(icon_box(*size)))
                                        .main_align(Alignment::Center)
                                        .direction(Direction::Horizontal)
                                        .on_mouse_down({
                                            let item = row_item_press.clone();
                                            move |_| item.set(true)
                                        })
                                        .map(
                                            frame
                                                .clone()
                                                .filter(|_| selected.last() == Some(&index)),
                                            |icon, frame| {
                                                icon.on_sized(
                                                    move |event: Event<SizedEventData>| {
                                                        frame.call(event.area)
                                                    },
                                                )
                                            },
                                        )
                                        .child(
                                            icon.size(*size).color(inks[usize::from(selected_row)]),
                                        ),
                                )
                                .child(title)
                                .into_element(),
                            None => title,
                        };
                        let content = dotted(content, &icons.6.0, index, column, padding_x);
                        let content = match disclosure.as_ref().filter(|_| column == 0) {
                            Some((levels, on_toggle)) => {
                                let row =
                                    levels.get(index).copied().unwrap_or(DisclosureTableRow {
                                        level: 0,
                                        expanded: None,
                                    });
                                let on_toggle = on_toggle.clone();
                                let disclosed = row_disclosed.clone();
                                let toggle = move |opening| {
                                    let all = held.peek().contains(Modifiers::ALT);
                                    disclose(&disclosed, opening, || on_toggle.call((index, all)));
                                };
                                let ink = inks[usize::from(selected_row)];
                                let name = || cell_text(rows, texts, index, column);
                                outline_cell(content, row, name, padding_x, ink, toggle)
                            }
                            None => content,
                        };
                        let value = rect()
                            .width(Size::fill())
                            .maybe(!enabled, |cell| {
                                cell.opacity(
                                    COLLECTION.unselectable_label_opacity[appearance_index()],
                                )
                            })
                            .map(name, |cell, name| cell.a11y_alt(name))
                            .child(content);
                        (*width, value.into_element())
                    },
                );
                let shown = match row_separator
                    .as_ref()
                    .map(|visibility| visibility.call(index))
                {
                    Some(Visibility::Visible) => true,
                    Some(Visibility::Hidden) => false,
                    _ => *separated,
                };
                // Finder parts a run of selected rows with the separator, inset from the block's edges.
                let chosen_below = joined_below && lit(index + 1);
                let inner = selected_row && chosen_below;
                let last = places.slot(index) + 1 == places.slots();
                let divided = inner || shown && !selected_row && !last && !chosen_below;
                let row_fill = row_background
                    .as_ref()
                    .filter(|_| !selected_row)
                    .map(|fill| fill.call(index));
                let expanded = icons
                    .5
                    .2
                    .as_ref()
                    .and_then(|(rows, _)| rows.get(index)?.expanded);
                let row = rect()
                    .key(index)
                    .width(Size::fill())
                    .height(Size::px(*row_height))
                    .padding(Gaps::new(0.0, *inset, 0.0, *inset))
                    .on_wheel(row_elastic.wheel(controller, false))
                    .a11y_role(row_role)
                    .a11y_builder(move |node| {
                        node.set_selected(selected_row);
                        if !enabled {
                            node.set_disabled();
                        }
                        if let Some(open) = expanded {
                            node.set_expanded(open);
                        }
                    })
                    .child(
                        cells(padding_x, *column_shift, Overflow::Clip, values)
                            .height(Size::fill())
                            .corner_radius(selection_corners(
                                *row_radius,
                                selected_row && joined_above && lit(index - 1),
                                selected_row && chosen_below,
                            ))
                            .background(row_fill.unwrap_or_else(|| look.background.clone())),
                    )
                    .maybe_child(divided.then(|| {
                        let (fill, (before, after)) = separator;
                        let [inner_before, inner_after] = TABLE.selection_separator_margin;
                        match inner {
                            true => row_divider(fill.clone(), inner_before, inner_after),
                            false => row_divider(fill.clone(), *before, *after),
                        }
                    }))
                    .on_mouse_down({
                        let on_open = on_open.clone();
                        let (hit, renames) = (name_hit.clone(), row_renames.clone());
                        let sole = selected.len() == 1 && selected.contains(&index);
                        let selection = row_selection;
                        let picked = picked.clone();
                        let (on_item, banded) = (row_item_press.clone(), row_banded.clone());
                        move |event: Event<MouseEventData>| {
                            banded.set(false);
                            if dragging && event.button == Some(MouseButton::Left) && on_item.get()
                            {
                                let mut drag_start = drag_start;
                                drag_start
                                    .set(Some((event.global_location, taken_from(index, &picked))));
                            }
                            let double =
                                EventsCombos::<()>::pressed(event.global_location).is_double();
                            if let Some(on_open) = &on_open
                                && double
                            {
                                on_open.call(index);
                            }
                            // Finder renames the only selected row whose name is pressed again, after the
                            // double-click pause; another press or a drag cancels it.
                            let serial = rename_press(rename_clock);
                            let plain = event.button == Some(MouseButton::Left)
                                && crate::platform::modifier_flags().is_empty();
                            let on_name = hit.replace(false);
                            if let Some(rename) = renames
                                .clone()
                                .filter(|_| on_name && sole && !double && plain)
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
                    })
                    .map(icons.5.3.clone(), |row, open_menu| {
                        let picked = picked.clone();
                        row.on_secondary_down(move |event: Event<PressEventData>| {
                            event.stop_propagation();
                            if let PressEventData::Mouse(mouse) = event.data() {
                                open_menu.call((taken_from(index, &picked), mouse.global_location));
                            }
                        })
                    })
                    .on_press({
                        let banded = row_banded.clone();
                        move |_| {
                            if banded.replace(false) {
                                return;
                            }
                            let mut clicked = clicked;
                            clicked.set(Some(index));
                            if let Some(cb) = &on_select {
                                cb.call(select(&selected, index, *held.peek()));
                            }
                        }
                    })
                    .into_element();
                draw(row)
            },
            (controller, elastic.clone()),
            (length, overscan),
            (item_size, height),
        );

        let rows = self.rows.len();
        let is_editing = self.editing.is_some();
        let (disclosure, primary, names) = (
            self.disclosure.clone(),
            self.primary_action.clone(),
            self.rows.clone(),
        );
        use_side_effect(move || {
            if let Some((top, bottom)) = *edited_span.read() {
                controller.reveal_y(top, bottom);
            }
        });
        let rename_action = self.rename_action.clone();
        let tab_selects = self.tab_selects;
        let destination = self.drop_destination.clone();
        let spring = self
            .primary_action
            .clone()
            .map(|open| Callback::new(move |row: usize| open.call(vec![row])));
        let (key_hover, key_spring) = (file_hover.clone(), spring.clone());
        // The band's press flag and the selection it starts from, for the body's and the window's handlers.
        let (band_press, band_moved, band_held) = (item_press.clone(), banded.clone(), held);
        let (band_select, band_selected) = (on_select.clone(), selected.clone());
        let band_rest = use_hook(RestingScroll::default);
        let released_band = band_rest.clone();
        // As CollectionView's band, one near the top or bottom edge scrolls the rows.
        let advance_band = Rc::new(move |at: CursorPoint| {
            let shown = band.peek().clone();
            let Some(mut moving) = shown else {
                return;
            };
            let frame = *body_frame.peek();
            // A click that trembles is no band yet, and scrolls nothing.
            if moving.dragged_to(content_point(at, frame, controller)) {
                scroll_near_edge(
                    controller,
                    at.y as f32 - frame.1,
                    (0.0, *body_height.peek()),
                );
                moving.to = content_point(at, frame, controller);
                band_moved.set(true);
                if let Some(choose) = &band_select {
                    choose.call(moving.rows(&band_places));
                }
            }
            let mut band = band;
            band.set_if_modified(Some(moving));
        });
        let latest_band = use_latest(advance_band.clone());
        let band_paints = Paints::current(ControlState::default());
        let band_area = band
            .read()
            .as_ref()
            .filter(|shown| shown.moved)
            .map(|shown| shown.area(scrolled as f32));
        let table = track_modifiers(interaction.attach(rect(), true), held)
            .a11y_role(container_role)
            .a11y_alt(&*self.label)
            .expanded()
            // Finder's list view keeps its header under the toolbar and its last row above the bottom bar.
            .padding(Gaps::new(insets.top, 0.0, insets.bottom, 0.0))
            .direction(Direction::Vertical)
            .cursor(drag.read().is_some().then_some(CursorIcon::ColResize))
            .on_global_pointer_move(move |event: Event<PointerEventData>| {
                let at = event.global_location();
                if band.peek().is_some() {
                    advance_band(at);
                    let latest = latest_band.clone();
                    band_rest.hovered(timers, at, move |at| {
                        let advance = latest.borrow().clone();
                        advance(at);
                    });
                }
                let pressed = drag_start.peek().clone();
                if let Some((start, dragged)) = pressed {
                    if (at - start).length() as f32 > DRAG.threshold {
                        drag_start.set(None);
                        rename_press(rename_clock);
                        drag_rows(
                            dragged,
                            content_point(start, *body_frame.peek(), controller),
                        );
                    }
                    return;
                }
                drag_divider(at.x, drag, widths);
                drag_header(at.x, header_drag, header_moved);
            })
            .on_global_pointer_up(move |_| {
                interaction.release();
                released_band.stop();
                if band.peek().is_some() {
                    band.set(None);
                }
                if drag.peek().is_some() {
                    drag.set(None);
                }
                let released_header = *header_drag.peek();
                if let Some((column, _, x)) = released_header {
                    header_drag.set(None);
                    if *header_moved.peek() {
                        let shown = arranged(&order.peek(), &hidden.peek(), count);
                        let left = *header_left.peek() + inset;
                        let before =
                            columns_before(x as f32, left, &shown, &measured.peek(), column);
                        let next = moved_column(&shown, column, before, &fixed);
                        order.set(
                            next.into_iter()
                                .chain((0..count).filter(|c| !shown.contains(c)))
                                .collect(),
                        );
                    }
                }
                if drag_start.peek().is_some() {
                    drag_start.set(None);
                }
            })
            .on_key_down(move |event: Event<KeyboardEventData>| {
                if is_editing {
                    return;
                }
                let held = event.modifiers;
                let command = held.intersects(Modifiers::META | Modifiers::CONTROL);
                let from = cursor_row(&selected, *clicked.peek());
                let choose = |next: usize, extend: bool| {
                    let mut clicked = clicked;
                    if let Some(cb) = &on_select {
                        cb.call(if extend {
                            select(&selected, next, Modifiers::SHIFT)
                        } else {
                            vec![next]
                        });
                    }
                    clicked.set(Some(next));
                    let (top, bottom) = key_places.span(next);
                    controller.reveal_y(top, bottom);
                };
                match &event.key {
                    Key::Named(NamedKey::Enter) => {
                        if let (Some(action), [only]) = (&rename_action, &selected[..]) {
                            event.stop_propagation();
                            action.call(*only);
                        }
                    }
                    // ⌘↓ opens the selection, as Finder's Open; ⌘↑ is the app's to take.
                    Key::Named(NamedKey::ArrowDown) if command => {
                        if let Some(action) = primary.as_ref().filter(|_| !selected.is_empty()) {
                            event.stop_propagation();
                            action.call(selected.to_vec());
                        }
                    }
                    Key::Named(NamedKey::ArrowUp) if command => {}
                    // ⌥↑ and ⌥↓ go to the first and the last row, as Finder's.
                    Key::Named(key @ (NamedKey::ArrowDown | NamedKey::ArrowUp))
                        if held.contains(Modifiers::ALT) && rows > 0 =>
                    {
                        event.stop_propagation();
                        choose(
                            if *key == NamedKey::ArrowDown {
                                rows - 1
                            } else {
                                0
                            },
                            false,
                        );
                    }
                    Key::Named(
                        key @ (NamedKey::Home
                        | NamedKey::End
                        | NamedKey::PageUp
                        | NamedKey::PageDown),
                    ) => {
                        let page = *body_height.peek() - style.body_inset;
                        let limit = (key_places.end() - *body_height.peek()).max(0.0);
                        if scroll_by_key(controller, key, page, limit) {
                            event.stop_propagation();
                        }
                    }
                    Key::Named(key @ (NamedKey::ArrowDown | NamedKey::ArrowUp)) => {
                        event.stop_propagation();
                        let step = |from| step_selection(from, rows, *key == NamedKey::ArrowDown);
                        let next = step_to_selectable(from, step, &key_selectable);
                        if let Some(next) = next.filter(|_| next != from) {
                            choose(next, held.contains(Modifiers::SHIFT));
                        }
                    }
                    // → opens and ← closes the selected folder, as NSOutlineView.
                    Key::Named(key @ (NamedKey::ArrowRight | NamedKey::ArrowLeft)) => {
                        if let (Some((levels, toggle)), [only]) = (&disclosure, &selected[..]) {
                            let open = levels.get(*only).and_then(|row| row.expanded);
                            let right = *key == NamedKey::ArrowRight;
                            if open == Some(!right) {
                                event.stop_propagation();
                                let all = held.contains(Modifiers::ALT);
                                disclose(&disclosed, right, || toggle.call((*only, all)));
                            }
                        }
                    }
                    // Tab and ⇧Tab pick the next or previous row by name, whatever the sort, as Finder's.
                    Key::Named(NamedKey::Tab) if tab_selects && !command => {
                        let names = names
                            .iter()
                            .map(|row| row.first().map_or("", String::as_str));
                        let back = held.contains(Modifiers::SHIFT);
                        if let Some(next) = tab_select(names, selected.last().copied(), back) {
                            // Without prevent_default Freya also moves the focus on Tab.
                            event.prevent_default();
                            event.stop_propagation();
                            choose(next, false);
                        }
                    }
                    // Space springs the folder under a file drag at once, as Finder's.
                    Key::Character(typed) if typed == " " && key_hover.has_target() => {
                        if let Some(open) = &key_spring {
                            event.stop_propagation();
                            key_hover.spring(open);
                        }
                    }
                    Key::Character(letters) if !command && !held.contains(Modifiers::ALT) => {
                        let mut typed = typed;
                        let mut state = typed.peek().clone();
                        let Some(buffer) = type_select_prefix(&mut state, letters) else {
                            return;
                        };
                        let names = names
                            .iter()
                            .map(|row| row.first().map_or("", String::as_str));
                        let found = type_select(names, &buffer);
                        typed.set(state);
                        if let Some(found) = found {
                            event.stop_propagation();
                            choose(found, false);
                        }
                    }
                    _ => {}
                }
            })
            .background(paints.fill(&style.background))
            .bordered(&paints, style.border.as_ref())
            .on_sized(move |event: Event<SizedEventData>| {
                available.set_if_modified(event.area.width())
            })
            .child(sideways(
                Some(narrowest + bars.reserved)
                    .filter(|widest| *widest > *available.read() - insets.trailing),
                (style.header_height > 0.0).then(|| header.into_element()),
                rect()
                    .expanded()
                    .overflow(Overflow::Clip)
                    // A press beside a name or below the rows arms Finder's rubber band; ⌘ and ⇧ keep the selection.
                    .on_mouse_down(move |event: Event<MouseEventData>| {
                        if band_press.replace(false) || event.button != Some(MouseButton::Left) {
                            return;
                        }
                        let from =
                            content_point(event.global_location, *body_frame.peek(), controller);
                        let keeps = band_held
                            .peek()
                            .intersects(Modifiers::SHIFT | Modifiers::CONTROL | Modifiers::META);
                        let kept = if keeps {
                            band_selected.to_vec()
                        } else {
                            Vec::new()
                        };
                        band.set(Some(RowBand {
                            from,
                            to: from,
                            kept,
                            moved: false,
                        }));
                    })
                    .map(open_menu, |body, open_menu| {
                        body.on_secondary_down(move |event: Event<PressEventData>| {
                            if let PressEventData::Mouse(mouse) = event.data() {
                                open_menu.call((Vec::new(), mouse.global_location));
                            }
                        })
                    })
                    .map(destination, |body, (_, action)| {
                        let shown = move || (body_frame.peek().1, (0.0, *body_height.peek()));
                        file_hover.attach(body, controller, shown, hovered, spring, move |drop| {
                            let FileDrop { target, files, .. } = drop;
                            if !files.is_empty() {
                                action.call((files, target));
                            }
                        })
                    })
                    .on_sized(move |event: Event<SizedEventData>| {
                        body_height.set_if_modified(event.area.height());
                        body_frame.set_if_modified((
                            event.area.min_x(),
                            event.area.min_y(),
                            event.area.width(),
                        ));
                        controller.set_viewport((event.area.width(), event.area.height()));
                        if let Some(frames) = frames {
                            frames.report(frame, event.area);
                        }
                    })
                    .maybe_child(band_area.map(|(left, top, right, bottom)| {
                        rect()
                            .position(Position::new_absolute().left(left).top(top))
                            .width(Size::px(right - left))
                            .height(Size::px(bottom - top))
                            .painted(
                                &band_paints,
                                &StateValue::new(style.band_background.clone()),
                            )
                            .bordered(&band_paints, style.band_border.as_ref())
                    }))
                    .maybe_child(bars.track)
                    .maybe_child(bars.thumb)
                    .child(
                        rect()
                            .key("body")
                            .expanded()
                            .offset_y(elastic.shift())
                            .padding(Gaps::new(style.body_inset, bars.reserved, 0.0, 0.0))
                            .children(empty_stripes)
                            .child(body),
                    ),
                insets.trailing,
            ));
        self.overrides.apply(interaction.inner_focus_ring(table))
    }
}

/// A rubber band in a table: its press and the pointer, across in the body and down in the rows' content, and the
/// rows chosen before it.
#[derive(Clone, PartialEq)]
struct RowBand {
    from: (f32, f32),
    to: (f32, f32),
    kept: Vec<usize>,
    moved: bool,
}

impl RowBand {
    /// Follows the pointer; whether it is a band yet, past a click's threshold.
    fn dragged_to(&mut self, to: (f32, f32)) -> bool {
        self.to = to;
        self.moved |= (to.0 - self.from.0).hypot(to.1 - self.from.1) > DRAG.threshold;
        self.moved
    }

    /// The rows chosen before it and the ones it crosses.
    fn rows(&self, places: &RowPlaces) -> Vec<usize> {
        let (from, to) = (self.from.1, self.to.1);
        let crossed = places.between(from.min(to), from.max(to));
        let kept: HashSet<usize> = self.kept.iter().copied().collect();
        let mut chosen = self.kept.clone();
        chosen.extend(crossed.filter(|row| !kept.contains(row)));
        chosen
    }

    /// Its left, top, right and bottom in the body.
    fn area(&self, scrolled: f32) -> (f32, f32, f32, f32) {
        let (from, to) = (self.from, self.to);
        (
            from.0.min(to.0),
            from.1.min(to.1) + scrolled,
            from.0.max(to.0),
            from.1.max(to.1) + scrolled,
        )
    }
}

/// A window point as a point of the rows' content, across the body's `frame` and down past what is scrolled.
fn content_point(
    at: CursorPoint,
    (left, top, _): (f32, f32, f32),
    controller: ScrollController,
) -> (f32, f32) {
    let (_, scrolled): (i32, i32) = controller.into();
    (at.x as f32 - left, at.y as f32 - top - scrolled as f32)
}

/// Where a table's rows stand down its content: one after another, or in sections, each under its header.
#[derive(Clone, PartialEq)]
struct RowPlaces {
    rows: usize,
    height: f32,
    inset: f32,
    // The first row of each section, whose header is `header` high and stands `gap` under the section before.
    starts: Rc<Vec<usize>>,
    header: f32,
    gap: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum RowItem {
    Row(usize),
    Header(usize),
}

impl RowPlaces {
    fn new(style: &TableStyle, rows: usize, sections: &[SectionStart]) -> Self {
        Self {
            rows,
            height: style.row_height,
            inset: style.body_inset,
            starts: Rc::new(sections.iter().map(|(start, _)| *start).collect()),
            header: LIST_SECTION.header_height,
            gap: section_gap(style),
        }
    }

    /// The headers over `row`.
    fn headers(&self, row: usize) -> usize {
        self.starts.partition_point(|start| *start <= row)
    }

    fn top(&self, row: usize) -> f32 {
        let headers = self.headers(row);
        self.inset
            + row as f32 * self.height
            + headers as f32 * self.header
            + headers.saturating_sub(1) as f32 * self.gap
    }

    fn end(&self) -> f32 {
        self.top(self.rows)
    }

    /// The top and bottom to scroll to for `row`, with the inset above the first and the header above a section's first.
    fn span(&self, row: usize) -> (f32, f32) {
        let top = self.top(row);
        let header = match self.starts.binary_search(&row) {
            Ok(_) => self.header,
            Err(_) => 0.0,
        };
        (top - self.inset - header, top + self.height)
    }

    /// The first row of the section `row` is in.
    fn run_start(&self, row: usize) -> usize {
        let section = self.headers(row).checked_sub(1);
        section.map_or(0, |section| self.starts[section])
    }

    /// The first row that ends under `y`: the one there, or the one after a header there.
    fn row_from(&self, y: f32) -> usize {
        let runs = (0..self.starts.len().max(1)).map(|section| {
            let start = self.starts.get(section).copied().unwrap_or_default();
            start..self.starts.get(section + 1).copied().unwrap_or(self.rows)
        });
        let mut under = runs.filter_map(|run| {
            let over = ((y - self.top(run.start)) / self.height.max(1.0)).max(0.0) as usize;
            (over < run.len()).then_some(run.start + over)
        });
        under.next().unwrap_or(self.rows)
    }

    fn row_at(&self, y: f32) -> Option<usize> {
        Some(self.row_from(y)).filter(|&row| row < self.rows && self.top(row) <= y)
    }

    fn between(&self, top: f32, bottom: f32) -> Range<usize> {
        let (first, last) = (self.row_from(top), self.row_from(bottom));
        first..last + usize::from(last < self.rows && self.top(last) < bottom)
    }

    /// The place of `row` among the rows and the headers.
    fn slot(&self, row: usize) -> usize {
        row + self.headers(row)
    }

    fn slots(&self) -> usize {
        self.rows + self.starts.len()
    }

    fn item(&self, slot: usize) -> RowItem {
        let before = self.starts.iter().enumerate();
        let headers = before
            .take_while(|(section, start)| *start + section <= slot)
            .count();
        match headers.checked_sub(1) {
            Some(section) if self.starts[section] + section == slot => RowItem::Header(section),
            _ => RowItem::Row(slot - headers),
        }
    }

    fn height_of(&self, slot: usize) -> f32 {
        match self.item(slot) {
            RowItem::Row(_) => self.height,
            RowItem::Header(0) => self.header,
            RowItem::Header(_) => self.header + self.gap,
        }
    }
}

// As SwiftUI's `.plain`: where the rows run edge to edge the sections touch and their header lines run as far.
fn section_gap(style: &TableStyle) -> f32 {
    match style.row_inset {
        0.0 => 0.0,
        _ => LIST_SECTION.gap,
    }
}

// The rows with each section's title before its own, set apart from a row of the same text by its place.
fn with_headers(rows: &[Vec<String>], sections: &[SectionStart]) -> Vec<Vec<String>> {
    let ends = sections.iter().skip(1).map(|(start, _)| *start);
    sections
        .iter()
        .zip(ends.chain([rows.len()]))
        .enumerate()
        .flat_map(|(section, ((start, title), end))| {
            let header = vec![title.to_string(), format!("section {section}")];
            std::iter::once(header).chain(rows[*start..end].iter().cloned())
        })
        .collect()
}

fn header_border(style: &TableStyle, paints: &Paints) -> Option<Rect> {
    style.header_border.as_ref().map(|lines| {
        rect()
            .position(
                Position::new_absolute()
                    .left(0.0)
                    .bottom(1.0 - 2.0 * HAIRLINE),
            )
            .width(Size::fill())
            .children(lines.iter().map(|paint| {
                rect()
                    .width(Size::fill())
                    .height(Size::px(HAIRLINE))
                    .background(paints.fill(&StateValue::new(paint.clone())))
                    .into_element()
            }))
    })
}

// A line at the end of each column, as wide as `widths`.
fn header_separators(
    style: &TableStyle,
    paints: &Paints,
    widths: impl Iterator<Item = f32>,
) -> Vec<Element> {
    let Some((paint, height)) = style.header_separator.as_ref() else {
        return Vec::new();
    };
    let top = (style.header_height - height) / 2.0;
    let fill = paints.fill(&StateValue::new(paint.clone()));
    widths
        .scan(style.row_inset, |edge, width| {
            *edge += width;
            Some(*edge)
        })
        .map(|edge| {
            rect()
                .position(Position::new_absolute().left(edge - HAIRLINE).top(top))
                .width(Size::px(HAIRLINE))
                .height(Size::px(*height))
                .background(fill.clone())
                .into_element()
        })
        .collect()
}

// The stripes below the last row, where the body is taller than its `rows`.
fn empty_stripes(rows: Range<usize>, style: &TableStyle, stripe: Fill) -> Vec<Rect> {
    rows.filter(|index| index % 2 == 1)
        .map(|index| {
            rect()
                .layer(-1)
                .position(
                    Position::new_absolute()
                        .left(0.0)
                        .top(index as f32 * style.row_height),
                )
                .width(Size::fill())
                .padding(Gaps::new(0.0, style.row_inset, 0.0, style.row_inset))
                .child(
                    rect()
                        .width(Size::fill())
                        .height(Size::px(style.row_height))
                        .corner_radius(continuous_corner(style.row_radius))
                        .background(stripe.clone()),
                )
        })
        .collect()
}

// The first column's `content` after its level's indent and, on a row with children, the chevron that calls `toggle`
// with whether it opens.
fn outline_cell(
    content: Element,
    row: DisclosureTableRow,
    name: impl FnOnce() -> String,
    padding_x: f32,
    ink: Rgba,
    toggle: impl Fn(bool) + 'static,
) -> Element {
    let chevron = row.expanded.map(|open| {
        rect()
            .width(Size::px(TABLE.disclosure_width))
            .center()
            .a11y_role(AccessibilityRole::Button)
            .a11y_alt(name())
            .a11y_builder(move |node| node.set_expanded(open))
            .on_press(move |event: Event<PressEventData>| {
                event.stop_propagation();
                toggle(!open);
            })
            .child(symbol(
                if open {
                    Symbol::ChevronDown
                } else {
                    Symbol::ChevronRight
                },
                DISCLOSURE.chevron,
                ink,
            ))
    });
    rect()
        .direction(Direction::Horizontal)
        .cross_align(Alignment::Center)
        .child(
            rect()
                .width(Size::px(
                    row.level as f32 * TABLE.disclosure_indent + TABLE.disclosure_width,
                ))
                .margin(Gaps::new(0.0, 0.0, 0.0, -padding_x))
                .main_align(Alignment::End)
                .direction(Direction::Horizontal)
                .maybe_child(chevron),
        )
        .child(content)
        .into_element()
}

// Finder's list view opens a folder along Core Animation's ease-in-out and closes it along its ease-out
// (https://github.com/ES-MRT/fushi/blob/main/docs/finder-behavior/micro-animations.md, "List disclosure"); the rows the toggle adds or takes take that motion.
fn disclose(disclosed: &Cell<Option<Animation>>, opening: bool, toggle: impl FnOnce()) {
    let motion = if opening {
        Animation::Custom {
            duration_ms: TABLE.disclosure_open_ms as u64,
            curve: ctdesign::ease_in_ease_out,
        }
    } else {
        Animation::Custom {
            duration_ms: TABLE.disclosure_close_ms as u64,
            curve: ctdesign::ease_out_appkit,
        }
    };
    disclosed.set(Some(motion));
    with_animation(motion, toggle);
}

fn rows_view<D: PartialEq + 'static>(
    data: D,
    build: impl Fn(VirtualItem, &D) -> Element + 'static,
    (controller, elastic): (ScrollController, Elastic),
    (length, overscan): (usize, usize),
    (item_size, height): (ItemSize, Option<f32>),
) -> Element {
    VirtualRows {
        controller,
        elastic,
        data,
        build,
        length,
        item_size,
        height,
        overscan,
    }
    .into_element()
}

type RowKey = (Vec<String>, usize);

#[derive(Clone, PartialEq)]
struct Slot {
    key: RowKey,
    row: Option<usize>,
    grow: (f32, f32),
    shift: f32,
    ghost: Option<Element>,
    // Its place in a run of rows that come or go, and the run's length: the run slides as one block.
    block: (usize, usize),
    fades: bool,
    // Drawn over the rows it crosses, as AppKit's: of two that change places, the one that goes up.
    front: bool,
}

impl Slot {
    fn grow_at(&self, progress: f32) -> f32 {
        self.grow.0 + (self.grow.1 - self.grow.0) * progress
    }

    fn shift_at(&self, progress: f32) -> f32 {
        self.shift * (1.0 - progress)
    }

    // A run shows its last rows first: it slides out from under the row before it.
    fn height_at(&self, progress: f32) -> f32 {
        let (index, length) = self.block;
        (index as f32 + 1.0 - (1.0 - self.grow_at(progress)) * length as f32).clamp(0.0, 1.0)
    }
}

// Marks each run of rows coming in, or going out, so it slides as one block.
fn slide_runs(slots: &mut [Slot], fades: bool) {
    let mut start = 0;
    while start < slots.len() {
        let run = slots[start..]
            .iter()
            .take_while(|slot| slot.grow == slots[start].grow)
            .count();
        if slots[start].grow != (1.0, 1.0) {
            for (index, slot) in slots[start..start + run].iter_mut().enumerate() {
                slot.block = (index, run);
                slot.fades = fades;
            }
        }
        start += run;
    }
}

// A row is its values, as SwiftUI's `id: \.self`; equal rows count by occurrence.
fn row_keys(rows: &[Vec<String>]) -> Vec<RowKey> {
    let mut seen = HashMap::<&Vec<String>, usize>::new();
    rows.iter()
        .map(|row| {
            let count = seen.entry(row).or_default();
            *count += 1;
            (row.clone(), *count - 1)
        })
        .collect()
}

fn settled(rows: &[Vec<String>]) -> Vec<Slot> {
    row_keys(rows)
        .into_iter()
        .enumerate()
        .map(|(row, key)| Slot {
            key,
            row: Some(row),
            grow: (1.0, 1.0),
            shift: 0.0,
            ghost: None,
            block: (0, 1),
            fades: false,
            front: false,
        })
        .collect()
}

// Heights and shifts are in rows. A leaving row stays after the row before it and collapses there; every row starts where it was shown (FLIP).
fn rearranged(
    old: &[Slot],
    progress: f32,
    rows: &[Vec<String>],
    mut ghost: impl FnMut(usize) -> Option<Element>,
) -> Vec<Slot> {
    let tops = old.iter().scan(0.0, |top, slot| {
        let shown = *top + slot.shift_at(progress);
        *top += slot.grow_at(progress);
        Some(shown)
    });
    let before: HashMap<&RowKey, (f32, f32, Option<bool>)> = old
        .iter()
        .zip(tops)
        .map(|(slot, top)| {
            let front = (slot.shift_at(progress) != 0.0).then_some(slot.front);
            (&slot.key, (slot.grow_at(progress), top, front))
        })
        .collect();
    let keys = row_keys(rows);
    let staying: HashSet<&RowKey> = keys.iter().collect();
    let mut leaving = HashMap::<Option<&RowKey>, Vec<Slot>>::new();
    let mut anchor = None;
    for slot in old {
        let grow = slot.grow_at(progress);
        if staying.contains(&slot.key) {
            anchor = Some(&slot.key);
        } else if grow > 0.0 {
            leaving.entry(anchor).or_default().push(Slot {
                row: None,
                grow: (grow, 0.0),
                ghost: slot.ghost.clone().or_else(|| slot.row.and_then(&mut ghost)),
                block: (0, 1),
                ..slot.clone()
            });
        }
    }
    let mut slots = leaving.remove(&None).unwrap_or_default();
    for (row, key) in keys.iter().enumerate() {
        slots.push(Slot {
            key: key.clone(),
            row: Some(row),
            grow: (before.get(key).map_or(0.0, |&(grow, ..)| grow), 1.0),
            shift: 0.0,
            ghost: None,
            block: (0, 1),
            fades: false,
            front: false,
        });
        slots.extend(leaving.remove(&Some(key)).unwrap_or_default());
    }
    let mut top = 0.0;
    for slot in &mut slots {
        if let Some(&(_, shown, front)) = before.get(&slot.key) {
            slot.shift = shown - top;
            slot.front = front.unwrap_or(slot.shift > 0.0);
        }
        top += slot.grow.0;
    }
    slots
}

// The rows past each edge of the view that a move brings into it, up to a page or so.
fn overscan(slots: &[Slot]) -> usize {
    let furthest = slots
        .iter()
        .map(|slot| slot.shift.abs().ceil() as usize)
        .max();
    furthest.unwrap_or_default().min(MOVED_OVERSCAN)
}

const MOVED_OVERSCAN: usize = 32;
// Above every element inside the rows it crosses, below the scroll bar.
const FRONT_ROW_LAYER: i16 = 64;

// How far the rows that a change moves have slid, each in its slot. `disclosed` is the motion of a folder that has just
// opened or closed, and `ghosts` the rows last drawn, which one that leaves still shows.
fn use_row_motion(
    rows: &Rc<Vec<Vec<String>>>,
    animation: Animation,
    disclosed: &Cell<Option<Animation>>,
    ghosts: &RefCell<HashMap<usize, Element>>,
) -> Option<(f32, Rc<Vec<Slot>>)> {
    let motion = use_hook(|| {
        Rc::new(RefCell::new(RowMotion {
            rows: rows.clone(),
            slots: Rc::default(),
            start: now(),
            animation: Animation::None,
        }))
    });
    let mut serial = use_state(|| 0u32);
    let clock = use_animation_transition(serial, {
        let motion = motion.clone();
        move |_: u32, _| Clock::new(0.0, 1.0).time(motion.borrow().animation.duration_ms())
    });
    clock.get();
    if motion.borrow().rows == *rows {
        motion.borrow_mut().rows = rows.clone();
    } else {
        let disclosing = disclosed.take();
        let animation = transaction().map_or(Animation::None, |_| {
            effective(
                disclosing.unwrap_or(animation),
                crate::theme::resolved().reduced_motion,
            )
        });
        motion
            .borrow_mut()
            .change(rows.clone(), animation, disclosing.is_none(), |row| {
                ghosts.borrow_mut().remove(&row)
            });
        ghosts.borrow_mut().clear();
        if animation.duration_ms() > 0 {
            *serial.write() += 1;
        }
    }
    motion.borrow().frame()
}

struct RowMotion {
    rows: Rc<Vec<Vec<String>>>,
    slots: Rc<Vec<Slot>>,
    start: Instant,
    animation: Animation,
}

impl RowMotion {
    fn fraction(&self) -> f32 {
        match self.animation.duration_ms() {
            0 => 1.0,
            ms => (now().duration_since(self.start).as_secs_f32() * 1000.0 / ms as f32).min(1.0),
        }
    }

    fn change(
        &mut self,
        rows: Rc<Vec<Vec<String>>>,
        animation: Animation,
        fades: bool,
        ghost: impl FnMut(usize) -> Option<Element>,
    ) {
        if animation.duration_ms() > 0 {
            let progress = self.animation.progress(self.fraction());
            let old = match self.fraction() < 1.0 {
                true => self.slots.to_vec(),
                false => settled(&self.rows),
            };
            let mut slots = rearranged(&old, progress, &rows, ghost);
            slide_runs(&mut slots, fades);
            self.slots = Rc::new(slots);
        }
        self.rows = rows;
        self.start = now();
        self.animation = animation;
    }

    fn frame(&self) -> Option<(f32, Rc<Vec<Slot>>)> {
        let fraction = self.fraction();
        (fraction < 1.0).then(|| (self.animation.progress(fraction), self.slots.clone()))
    }
}

fn placed(row: Option<Element>, slot: &Slot, progress: f32, row_height: f32) -> Element {
    let height = slot.height_at(progress);
    let drawn = rect()
        .width(Size::fill())
        .height(Size::px(height * row_height))
        .offset_y((height - 1.0) * row_height)
        .maybe(slot.fades, |row| row.opacity(slot.grow_at(progress)))
        .maybe(height < 1.0, |row| row.overflow(Overflow::Clip))
        .maybe_child(row);
    rect()
        .width(Size::fill())
        .height(Size::px(height * row_height))
        .offset_y(slot.shift_at(progress) * row_height)
        .layer(if slot.front { FRONT_ROW_LAYER } else { 0 })
        .interactive(slot.row.is_some())
        .child(drawn)
        .into_element()
}

// Where a row lays out its first column, for the picture a drag of it shows.
struct RowLayout {
    places: RowPlaces,
    inset: f32,
    padding_x: f32,
    icon_size: f32,
    gap: f32,
    font: Font,
}

impl RowLayout {
    // Row `row`'s icon and `name` on a capsule, from the pointer `at` in the body's points; `lead` is
    // the space before the icon box (the cell's padding, the disclosure triangle and its indent).
    fn tile(
        &self,
        row: usize,
        name: &str,
        lead: f32,
        image: Option<Bytes>,
        at: (f32, f32),
    ) -> DragTile {
        let (top, row_height) = (self.places.top(row) - at.1, self.places.height);
        let line = self.font.line_height as f32;
        let icon_left = self.inset + lead.max(self.padding_x) - at.0;
        let text_left = icon_left + icon_box(self.icon_size) + self.gap;
        let width = measure_face(name, self.font);
        DragTile {
            icon: (
                icon_left + (icon_box(self.icon_size) - self.icon_size) / 2.0,
                top + (row_height - self.icon_size) / 2.0,
                self.icon_size,
            ),
            image,
            lines: vec![(name.to_owned(), width)],
            backing: (
                text_left - DRAG.row_label_inset,
                top + (row_height - line) / 2.0,
                width + 2.0 * DRAG.row_label_inset,
                line,
            ),
        }
    }
}

fn cell_text(
    rows: &[Vec<String>],
    values: &[(usize, Callback<usize, String>)],
    row: usize,
    column: usize,
) -> String {
    match values.iter().find(|(target, _)| *target == column) {
        Some((_, text)) => text.call(row),
        None => rows
            .get(row)
            .and_then(|cells| cells.get(column))
            .cloned()
            .unwrap_or_default(),
    }
}

fn dots_room(dots: &[Vec<(Rgba, Rgba)>], index: usize, column: usize, padding_x: f32) -> f32 {
    match dots
        .get(index)
        .filter(|dots| column == 0 && !dots.is_empty())
    {
        Some(dots) => {
            TagDots::width(dots.len())
                + TAG_DOTS.label_gap
                + (TAG_DOTS.trailing_inset - padding_x).max(0.0)
        }
        None => 0.0,
    }
}

// The first column's content with its tag dots at the end, Finder's trailing inset from the column's edge.
fn dotted(
    content: Element,
    dots: &[Vec<(Rgba, Rgba)>],
    index: usize,
    column: usize,
    padding_x: f32,
) -> Element {
    let Some(dots) = dots
        .get(index)
        .filter(|dots| column == 0 && !dots.is_empty())
    else {
        return content;
    };
    let after = (TAG_DOTS.trailing_inset - padding_x).max(0.0);
    rect()
        .width(Size::fill())
        .direction(Direction::Horizontal)
        .cross_align(Alignment::Center)
        .content(Content::flex())
        .child(rect().width(Size::flex(1.0)).child(content))
        .child(
            rect()
                .margin(Gaps::new(0.0, after, 0.0, TAG_DOTS.label_gap))
                .child(TagDots::new(dots.clone())),
        )
        .into_element()
}

fn disclosure_lead(disclosure: &Option<Disclosure>, index: usize, column: usize) -> f32 {
    match disclosure {
        Some((rows, _)) if column == 0 => {
            rows.get(index).map_or(0, |row| row.level) as f32 * TABLE.disclosure_indent
                + TABLE.disclosure_width
        }
        _ => 0.0,
    }
}

fn cursor_row(selected: &[usize], clicked: Option<usize>) -> Option<usize> {
    clicked
        .filter(|row| selected.contains(row))
        .or(selected.last().copied())
}

fn step_selection(selected: Option<usize>, rows: usize, down: bool) -> Option<usize> {
    let last = rows.checked_sub(1)?;
    Some(match (selected, down) {
        (None, true) => 0,
        (None, false) => last,
        (Some(row), true) => (row + 1).min(last),
        (Some(row), false) => row.saturating_sub(1).min(last),
    })
}

#[derive(PartialEq)]
struct HeaderCell {
    title: Cow<'static, str>,
    arrow: Option<Symbol>,
    on_press: Option<Callback<(), ()>>,
    style: Theme,
}

impl Component for HeaderCell {
    fn render(&self) -> impl IntoElement {
        let style: TableStyle = resolve(&self.style);
        let interaction = use_interaction();
        let state = control_state(interaction, false);
        let paints = Paints::current(state);
        let label = if self.arrow.is_some() {
            &style.sorted_header_label
        } else {
            &style.header_label
        };
        let ink = paints.color(label.resolve(state));
        let font = if self.arrow.is_some() {
            style.sorted_header_font
        } else {
            style.header_font
        };
        let on_press = self.on_press.clone();
        let cell = interaction
            .attach(rect(), on_press.is_some())
            .a11y_role(AccessibilityRole::ColumnHeader)
            .a11y_alt(&*self.title)
            .map(on_press, |el, on_press| {
                el.on_press(move |_| on_press.call(()))
            })
            .direction(Direction::Horizontal)
            .cross_align(Alignment::Center)
            .spacing(style.header_spacing)
            .child(text(self.title.clone(), font, ink))
            .maybe_child(self.arrow.map(|arrow| {
                let (size, stroke) = style.sort_arrow_size;
                let (inset, drop) = style.sort_arrow_offset;
                rect()
                    .position(
                        Position::new_absolute()
                            .right(inset)
                            .top((font.line_height as f32 - size) / 2.0 + drop),
                    )
                    .child(stroked_symbol(
                        arrow,
                        size,
                        stroke,
                        paints.color(style.sort_arrow.resolve(state)),
                    ))
            }));
        interaction.inner_focus_ring(cell)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn places(rows: usize, starts: &[usize]) -> RowPlaces {
        RowPlaces {
            rows,
            height: 24.0,
            inset: 10.0,
            starts: Rc::new(starts.to_vec()),
            header: 28.0,
            gap: 20.0,
        }
    }

    #[test]
    fn the_rows_on_screen_start_past_the_inset_and_end_at_the_last_row() {
        let (long, short) = (places(1000, &[]), places(3, &[]));
        assert_eq!(long.between(0.0, 100.0), 0..4);
        assert_eq!(long.between(58.0, 158.0), 2..7);
        assert_eq!(short.between(0.0, 100.0), 0..3);
        assert_eq!(short.between(0.0, 0.0), 0..0);
        assert_eq!(places(0, &[]).between(0.0, 100.0), 0..0);
    }

    #[test]
    fn the_rows_of_a_section_stand_under_its_header() {
        use RowItem::{Header, Row};
        // Two rows, a section without any, and one row; the last two headers stand a gap under what comes before.
        let places = places(3, &[0, 2, 2]);
        let items: Vec<RowItem> = (0..places.slots()).map(|slot| places.item(slot)).collect();
        let expected = [Header(0), Row(0), Row(1), Header(1), Header(2), Row(2)];
        assert_eq!(items, expected);
        let tops = [0, 1, 2].map(|row| places.top(row));
        assert_eq!(tops, [38.0, 62.0, 182.0]);
        let heights: f32 = (0..places.slots()).map(|slot| places.height_of(slot)).sum();
        assert_eq!(places.end(), 10.0 + heights);
        assert_eq!(
            (0..3).map(|row| places.slot(row)).collect::<Vec<_>>(),
            [1, 2, 5]
        );
        assert_eq!(
            [20.0, 40.0, 100.0, 190.0, 300.0].map(|y| places.row_at(y)),
            [None, Some(0), None, Some(2), None]
        );
        assert_eq!(places.between(0.0, 120.0), 0..2);
        assert_eq!(places.between(70.0, 190.0), 1..3);
        assert_eq!(places.span(2), (182.0 - 10.0 - 28.0, 206.0));
        assert_eq!([0, 1, 2].map(|row| places.run_start(row)), [0, 0, 2]);
    }

    #[test]
    fn columns_stand_in_their_order_and_a_moved_one_never_passes_the_fixed() {
        assert_eq!(super::arranged(&[0, 2, 1], &[], 3), vec![0, 2, 1]);
        assert_eq!(super::arranged(&[0, 2], &[1], 4), vec![0, 2, 3]);
        assert_eq!(super::arranged(&[], &[], 2), vec![0, 1]);
        assert_eq!(
            super::moved_column(&[0, 1, 2, 3], 3, 1, &[0]),
            vec![0, 3, 1, 2]
        );
        assert_eq!(
            super::moved_column(&[0, 1, 2, 3], 2, 0, &[0]),
            vec![0, 2, 1, 3]
        );
        assert_eq!(super::moved_column(&[0, 1, 2], 1, 9, &[0]), vec![0, 2, 1]);
    }

    #[test]
    fn a_divider_fits_a_later_column_with_the_shift_its_cells_start_with() {
        let fit = |position, icon| super::divider_fit(80.0, position, icon, (6.0, 4.0));
        assert_eq!(fit(0, None), 92.0);
        assert_eq!(fit(1, Some(20.0)), 96.0);
        assert_eq!(fit(0, Some(20.0)), 112.0);
    }

    #[test]
    fn a_band_selects_the_rows_it_crosses_either_way() {
        // Rows 24 high below a 10 inset: 10..34 is row 0, 34..58 row 1, and so on.
        let crossed = |from: f32, to: f32, rows: usize| {
            let band = RowBand {
                from: (0.0, from),
                to: (0.0, to),
                kept: Vec::new(),
                moved: true,
            };
            band.rows(&places(rows, &[]))
        };
        assert_eq!(crossed(40.0, 90.0, 10), [1, 2, 3]);
        assert_eq!(crossed(90.0, 40.0, 10), [1, 2, 3]);
        // The inset above the first row is no row's.
        assert!(crossed(0.0, 5.0, 10).is_empty());
        // A band below the last row reaches it but no further.
        assert_eq!(crossed(30.0, 900.0, 3), [0, 1, 2]);
        assert!(crossed(500.0, 900.0, 3).is_empty());
    }

    fn rows(names: &[&str]) -> Vec<Vec<String>> {
        names.iter().map(|name| vec![name.to_string()]).collect()
    }

    fn shown(slots: &[Slot], progress: f32) -> Vec<(String, f32, f32)> {
        let mut top = 0.0;
        slots
            .iter()
            .map(|slot| {
                let at = top + slot.shift_at(progress);
                top += slot.grow_at(progress);
                (slot.key.0[0].clone(), at, slot.grow_at(progress))
            })
            .collect()
    }

    #[test]
    fn inserted_row_grows_and_rows_below_start_where_they_were() {
        let slots = rearranged(
            &settled(&rows(&["a", "c"])),
            1.0,
            &rows(&["a", "b", "c"]),
            |_| None,
        );
        assert_eq!(
            shown(&slots, 0.0),
            [
                ("a".into(), 0.0, 1.0),
                ("b".into(), 1.0, 0.0),
                ("c".into(), 1.0, 1.0)
            ]
        );
        assert_eq!(shown(&slots, 1.0)[2], ("c".into(), 2.0, 1.0));
    }

    #[test]
    fn removed_row_stays_in_place_and_collapses() {
        let slots = rearranged(
            &settled(&rows(&["a", "b", "c"])),
            1.0,
            &rows(&["a", "c"]),
            |_| None,
        );
        assert_eq!(slots[1].row, None);
        assert_eq!(shown(&slots, 0.0)[2], ("c".into(), 2.0, 1.0));
        assert_eq!(shown(&slots, 1.0)[2], ("c".into(), 1.0, 1.0));
    }

    #[test]
    fn moved_rows_slide_from_their_old_place() {
        let slots = rearranged(
            &settled(&rows(&["a", "b", "c"])),
            1.0,
            &rows(&["c", "a", "b"]),
            |_| None,
        );
        let start: Vec<f32> = shown(&slots, 0.0).iter().map(|(_, at, _)| *at).collect();
        assert_eq!(start, [2.0, 0.0, 1.0]);
    }

    #[test]
    fn a_disclosed_run_slides_in_showing_its_last_rows_first() {
        let mut slots = rearranged(
            &settled(&rows(&["a", "d"])),
            1.0,
            &rows(&["a", "b", "c", "d"]),
            |_| None,
        );
        slide_runs(&mut slots, false);
        let heights: Vec<f32> = slots.iter().map(|slot| slot.height_at(0.5)).collect();
        assert_eq!(heights, [1.0, 0.0, 1.0, 1.0]);
    }

    #[test]
    fn of_two_rows_that_change_places_the_one_that_goes_up_is_in_front_until_they_stop() {
        let front = |slots: &[Slot]| -> Vec<(String, bool)> {
            slots
                .iter()
                .map(|slot| (slot.key.0[0].clone(), slot.front))
                .collect()
        };
        let old = settled(&rows(&["a", "b", "c"]));
        let down = rearranged(&old, 1.0, &rows(&["b", "c", "a"]), |_| None);
        assert_eq!(
            front(&down),
            [("b".into(), true), ("c".into(), true), ("a".into(), false)]
        );
        let back = rearranged(&down, 0.5, &rows(&["a", "b", "c"]), |_| None);
        assert_eq!(
            front(&back),
            [("a".into(), false), ("b".into(), true), ("c".into(), true)]
        );
    }

    #[test]
    fn a_moved_row_is_drawn_whole_and_an_inserted_one_only_below_the_row_before_it() {
        let clips = |slot: &Slot| {
            let slot = slot.clone();
            let (window, ()) = freya_testing::TestingRunner::new(
                move || {
                    placed(
                        Some(rect().height(Size::px(24.0)).into_element()),
                        &slot,
                        0.5,
                        24.0,
                    )
                },
                torin::prelude::Size2D::new(100.0, 100.0),
                |_| {},
                1.0,
            );
            window
                .find_many(|_, element| {
                    freya_core::elements::rect::Rect::try_downcast(element).map(|rect| {
                        rect.effect
                            .is_some_and(|effect| effect.overflow == Overflow::Clip)
                    })
                })
                .contains(&true)
        };
        let moved = rearranged(
            &settled(&rows(&["a", "b"])),
            1.0,
            &rows(&["b", "a"]),
            |_| None,
        );
        assert!(moved.iter().all(|slot| !clips(slot)));
        let mut inserted = rearranged(&settled(&rows(&["a"])), 1.0, &rows(&["a", "b"]), |_| None);
        slide_runs(&mut inserted, true);
        assert!(clips(&inserted[1]));
    }

    #[test]
    fn change_midway_starts_from_the_rows_shown() {
        let first = rearranged(
            &settled(&rows(&["a", "c"])),
            1.0,
            &rows(&["a", "b", "c"]),
            |_| None,
        );
        let second = rearranged(&first, 0.5, &rows(&["a", "c"]), |_| None);
        assert_eq!(shown(&second, 0.0), shown(&first, 0.5));
    }

    #[test]
    fn an_outline_tables_rows_are_outline_rows_an_assistive_app_can_select() {
        thread_local! {
            static OUTLINE: Cell<Option<State<bool>>> = const { Cell::new(None) };
            static SELECTION: Cell<Option<State<Vec<usize>>>> = const { Cell::new(None) };
        }
        fn files() -> impl IntoElement {
            let (outline, selection) = (use_state(|| false), use_state(|| vec![1]));
            OUTLINE.set(Some(outline));
            SELECTION.set(Some(selection));
            let table = Table::new("Files", ["Name"])
                .rows(vec![vec!["Fotos".into()], vec!["nota.txt".into()]])
                .selection(selection);
            let rows = vec![
                DisclosureTableRow {
                    level: 0,
                    expanded: Some(false),
                },
                DisclosureTableRow {
                    level: 0,
                    expanded: None,
                },
            ];
            match *outline.read() {
                true => table.disclosure_rows(rows, |_| {}),
                false => table,
            }
        }
        let (mut window, _) = freya_testing::TestingRunner::new(
            files,
            torin::prelude::Size2D::new(400.0, 300.0),
            |_| {},
            1.0,
        );
        window.sync_and_update();
        // An update names only what changed: turning the table into an outline renews it and its rows.
        let (mut outline, selection) = (
            OUTLINE.get().expect("the outline flag"),
            SELECTION.get().expect("the selection"),
        );
        window.run_in(|| outline.set(true));
        let update = window.sync_and_update();
        let found = |role| {
            update
                .nodes
                .iter()
                .filter(move |(_, node)| node.role() == role)
                .collect::<Vec<_>>()
        };
        assert_eq!(found(AccessibilityRole::Tree).len(), 1);
        let rows = found(AccessibilityRole::TreeItem);
        assert_eq!(rows.len(), 2);
        // AccessKit's macOS adapter turns a set of AXSelected into a click on an item-like node that can be
        // clicked and has a selected state (accesskit_macos `setAccessibilitySelected:`).
        assert!(rows.iter().all(|(_, row)| {
            row.is_selected().is_some() && row.supports_action(accesskit::Action::Click)
        }));
        // The folder and its chevron, named after it, say they are closed; a file says nothing.
        let mut open: Vec<_> = rows.iter().map(|(_, row)| row.is_expanded()).collect();
        open.sort();
        assert_eq!(open, [None, Some(false)]);
        let chevrons = found(AccessibilityRole::Button);
        let [(_, chevron)] = &chevrons[..] else {
            panic!("{} chevrons", chevrons.len());
        };
        assert_eq!(
            (chevron.label(), chevron.is_expanded()),
            (Some("Fotos"), Some(false))
        );
        let (unselected, _) = rows
            .iter()
            .find(|(_, row)| row.is_selected() == Some(false))
            .expect("the row not selected");
        window.send_accessibility_action(accesskit::ActionRequest {
            action: accesskit::Action::Click,
            target_tree: accesskit::TreeId::ROOT,
            target_node: *unselected,
            data: None,
        });
        window.sync_and_update();
        assert_eq!(*selection.peek(), vec![0]);
    }

    thread_local! {
        static SEEN: std::cell::RefCell<Vec<std::ops::Range<usize>>> =
            const { std::cell::RefCell::new(Vec::new()) };
        static ASKED: Cell<usize> = const { Cell::new(0) };
    }

    #[test]
    fn a_long_table_asks_values_and_reports_only_the_rows_on_screen() {
        fn files() -> impl IntoElement {
            Table::new("Files", ["Name", "Kind"])
                .rows((0..10_000).map(|row| vec![format!("{row}")]).collect())
                .value(1, |row| {
                    ASKED.set(ASKED.get() + 1);
                    format!("kind {row}")
                })
                .on_scroll_target_visibility_change(|rows: std::ops::Range<usize>| {
                    SEEN.with_borrow_mut(|seen| seen.push(rows))
                })
        }
        let (mut window, _) = freya_testing::TestingRunner::new(
            files,
            torin::prelude::Size2D::new(400.0, 300.0),
            |_| {},
            1.0,
        );
        for _ in 0..3 {
            window.sync_and_update();
        }
        let shown = SEEN
            .with_borrow(|seen| seen.last().cloned())
            .expect("a report");
        assert_eq!(shown.start, 0);
        assert!((1..20).contains(&shown.end), "{shown:?}");
        assert!(ASKED.get() < 100, "{} values asked", ASKED.get());
    }

    thread_local! {
        static RENAMED: std::cell::RefCell<Vec<usize>> = const { std::cell::RefCell::new(Vec::new()) };
    }

    #[test]
    fn a_band_that_rests_at_the_edge_goes_on_scrolling_and_choosing_until_its_release() {
        thread_local! {
            static CHOSEN: Cell<Option<State<Vec<usize>>>> = const { Cell::new(None) };
        }
        let files = || {
            let chosen = use_state(Vec::new);
            CHOSEN.set(Some(chosen));
            Table::new("Files", ["Name"])
                .rows((0..100).map(|row| vec![row.to_string()]).collect())
                .selection(chosen)
        };
        let (timers, queue) = crate::platform::Timers::for_tests();
        let (mut window, _) = freya_testing::TestingRunner::new(
            files,
            torin::prelude::Size2D::new(400.0, 300.0),
            move |runner| {
                runner.provide_root_context(move || timers);
            },
            1.0,
        );
        window.sync_and_update();
        window.sync_and_update();
        let count = || CHOSEN.get().expect("the selection").peek().len();
        let rest = |window: &mut freya_testing::TestingRunner| {
            std::thread::sleep(std::time::Duration::from_millis(
                DRAG.autoscroll_tick_ms as u64 + 10,
            ));
            let due: Vec<_> = queue.borrow_mut().drain(..).collect();
            for (_, callback) in due {
                window.run_in(|| callback());
            }
            window.sync_and_update();
            count()
        };
        window.press_cursor((300.0, 60.0));
        window.move_cursor((300.0, 298.0));
        window.sync_and_update();
        let moved = count();
        assert!(rest(&mut window).max(rest(&mut window)) > moved);
        window.release_cursor((300.0, 298.0));
        window.sync_and_update();
        let released = count();
        assert_eq!(rest(&mut window), released);
    }

    #[test]
    fn a_click_near_the_edge_that_trembles_chooses_its_row_and_scrolls_nothing() {
        thread_local! {
            static CHOSEN: Cell<Option<State<Vec<usize>>>> = const { Cell::new(None) };
        }
        let files = || {
            let chosen = use_state(Vec::new);
            CHOSEN.set(Some(chosen));
            Table::new("Files", ["Name"])
                .rows((0..100).map(|row| vec![row.to_string()]).collect())
                .selection(chosen)
        };
        let (timers, queue) = crate::platform::Timers::for_tests();
        let (mut window, _) = freya_testing::TestingRunner::new(
            files,
            torin::prelude::Size2D::new(400.0, 300.0),
            move |runner| {
                runner.provide_root_context(move || timers);
            },
            1.0,
        );
        window.sync_and_update();
        window.sync_and_update();
        let chosen = || CHOSEN.get().expect("the selection").peek().clone();
        window.click_cursor((300.0, 290.0));
        window.sync_and_update();
        let still = chosen();
        assert_eq!(still.len(), 1);
        window.press_cursor((300.0, 290.0));
        window.move_cursor((300.0, 291.0));
        window.sync_and_update();
        for _ in 0..3 {
            std::thread::sleep(std::time::Duration::from_millis(
                DRAG.autoscroll_tick_ms as u64 + 10,
            ));
            let due: Vec<_> = queue.borrow_mut().drain(..).collect();
            for (_, callback) in due {
                window.run_in(|| callback());
            }
            window.sync_and_update();
        }
        window.release_cursor((300.0, 291.0));
        window.sync_and_update();
        assert_eq!(chosen(), still);
    }

    #[test]
    fn the_cells_stay_mounted_when_a_band_starts() {
        use crate::elements::Counted;
        let files = || {
            let chosen = use_state(Vec::new);
            Table::new("Files", ["Name", "Tags"])
                .rows(
                    (0..5)
                        .map(|row| vec![row.to_string(), String::new()])
                        .collect(),
                )
                .cell(1, |_| Counted)
                .selection(chosen)
        };
        let (timers, _) = crate::platform::Timers::for_tests();
        let (mut window, ()) = freya_testing::TestingRunner::new(
            files,
            torin::prelude::Size2D::new(400.0, 300.0),
            move |runner| {
                runner.provide_root_context(move || timers);
            },
            1.0,
        );
        window.sync_and_update();
        window.sync_and_update();
        assert_ne!(Counted::take(), 0);
        window.press_cursor((300.0, 250.0));
        window.move_cursor((280.0, 200.0));
        window.sync_and_update();
        window.sync_and_update();
        assert_eq!(Counted::take(), 0);
    }

    #[test]
    fn a_band_at_rest_chooses_among_the_rows_there_are_now() {
        type Shown = (State<usize>, State<Vec<usize>>);
        thread_local!(static STATE: Cell<Option<Shown>> = const { Cell::new(None) });
        let files = || {
            let (count, chosen) = (use_state(|| 100), use_state(Vec::new));
            STATE.set(Some((count, chosen)));
            Table::new("Files", ["Name"])
                .rows(
                    (0..*count.read())
                        .map(|row| vec![row.to_string()])
                        .collect(),
                )
                .selection(chosen)
        };
        let (timers, queue) = crate::platform::Timers::for_tests();
        let (mut window, _) = freya_testing::TestingRunner::new(
            files,
            torin::prelude::Size2D::new(400.0, 300.0),
            move |runner| {
                runner.provide_root_context(move || timers);
            },
            1.0,
        );
        window.sync_and_update();
        window.sync_and_update();
        let (mut count, mut chosen) = STATE.get().expect("the table");
        window.press_cursor((300.0, 60.0));
        window.move_cursor((300.0, 298.0));
        window.sync_and_update();
        assert!(chosen.peek().iter().any(|row| *row >= 5));
        window.run_in(|| {
            count.set(5);
            chosen.set(Vec::new());
        });
        window.sync_and_update();
        std::thread::sleep(std::time::Duration::from_millis(
            DRAG.autoscroll_tick_ms as u64 + 10,
        ));
        let due: Vec<_> = queue.borrow_mut().drain(..).collect();
        assert!(!due.is_empty());
        for (_, callback) in due {
            window.run_in(|| callback());
        }
        assert_eq!(*chosen.peek(), [1, 2, 3, 4]);
    }

    #[test]
    fn a_right_press_on_the_sole_chosen_name_starts_no_rename() {
        use freya_core::integration::{MouseEventName, PlatformEvent};
        fn files() -> impl IntoElement {
            Table::new("Files", ["Name"])
                .rows(vec![vec!["uno".into()], vec!["dos".into()]])
                .selection(use_state(|| vec![0]))
                .rename_action(|row: usize| RENAMED.with_borrow_mut(|renamed| renamed.push(row)))
        }
        let (mut window, _) = freya_testing::TestingRunner::new(
            files,
            torin::prelude::Size2D::new(400.0, 300.0),
            |_| {},
            1.0,
        );
        window.sync_and_update();
        let name = (
            (TABLE.row_inset + TABLE.padding_x + 8.0) as f64,
            (TABLE.header_height + TABLE.body_inset + TABLE.row_height / 2.0) as f64,
        );
        // Without a timer context in the test runner, an armed rename panics on `Timers::get`.
        window.send_event(PlatformEvent::Mouse {
            name: MouseEventName::MouseDown,
            cursor: name.into(),
            button: Some(MouseButton::Right),
        });
        window.sync_and_update();
        assert!(RENAMED.with_borrow(|renamed| renamed.is_empty()));
    }

    thread_local! {
        static SPRUNG_DROPS: std::cell::RefCell<Vec<Option<usize>>> =
            const { std::cell::RefCell::new(Vec::new()) };
    }

    // Six folders; its first item lies under (SPRUNG_X, SPRUNG_Y).
    const SPRUNG_X: f64 = 30.0;
    const SPRUNG_Y: f64 = (TABLE.header_height + TABLE.body_inset + TABLE.row_height / 2.0) as f64;

    fn sprung_view() -> impl IntoElement {
        Table::new("Files", ["Name"])
            .rows((0..6).map(|index| vec![format!("{index}")]).collect())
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

    #[test]
    fn the_pointer_moves_and_widens_a_column_bands_rows_and_drags_one_from_where_it_was_pressed() {
        type Chosen = (
            State<Vec<usize>>,
            State<Vec<Option<f32>>>,
            State<Vec<usize>>,
        );
        thread_local! {
            static STATE: Cell<Option<Chosen>> = const { Cell::new(None) };
        }
        fn files() -> impl IntoElement {
            let (order, chosen) = (use_state(Vec::new), use_state(Vec::new));
            let widths = use_state(|| vec![Some(200.0), Some(100.0), Some(100.0)]);
            STATE.set(Some((order, widths, chosen)));
            Table::new("Files", ["Name", "Size", "Kind"])
                .rows(vec![vec!["uno".into(); 3]; 6])
                .column_order(order)
                .column_widths(widths)
                .selection(chosen)
                .draggable(|_| DragPayload::Files(Vec::new()))
        }
        let sent = Rc::new(RefCell::new(Vec::new()));
        let kit = KitSender(Rc::new({
            let sent = sent.clone();
            move |event| {
                if let crate::platform::Sent::Kit(event) = event
                    && let Ok(drag) = event.downcast::<StartDrag>()
                {
                    sent.borrow_mut().push(drag.picture);
                }
            }
        }));
        let (timers, _) = crate::platform::Timers::for_tests();
        let (mut window, _) = freya_testing::TestingRunner::new(
            files,
            torin::prelude::Size2D::new(600.0, 300.0),
            move |runner| {
                runner.provide_root_context(move || kit);
                runner.provide_root_context(move || timers);
            },
            1.0,
        );
        window.sync_and_update();
        window.sync_and_update();
        let (order, widths, chosen) = STATE.get().unwrap();
        let mut drag = |from: (f32, f32), to: (f32, f32)| {
            let at = |(x, y): (f32, f32)| (f64::from(x), f64::from(y));
            window.press_cursor(at(from));
            window.move_cursor(at(to));
            window.release_cursor(at(to));
            window.sync_and_update();
        };
        let title = TABLE.header_height / 2.0;
        let left = TABLE.row_inset;
        drag((left + 200.0, title), (left + 240.0, title));
        assert_eq!(*widths.peek(), [Some(240.0), Some(100.0), Some(100.0)]);
        drag((left + 290.0, title), (left + 400.0, title));
        assert_eq!(*order.peek(), [0, 2, 1]);
        let row =
            |index: f32| TABLE.header_height + TABLE.body_inset + (index + 0.5) * TABLE.row_height;
        drag((left + 150.0, row(1.0)), (left + 160.0, row(3.0)));
        assert_eq!(*chosen.peek(), [1, 2, 3]);
        assert!(sent.borrow().is_empty());
        let name = left + TABLE.padding_x + 4.0;
        drag((name, row(4.0)), (name + 20.0, row(4.0)));
        let sent = sent.borrow();
        let picture = sent[0].as_ref().unwrap();
        let line = picture.font.line_height as f32;
        let [tile] = &picture.tiles[..] else {
            panic!("one row is dragged");
        };
        assert!((tile.backing.1 + line / 2.0).abs() < 0.01);
    }
}
