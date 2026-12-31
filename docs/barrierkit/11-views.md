# 11. Views

**Goal:** compose a window's content from the kit's containers: layout views,
forms, tables, grids, trees, tabs, panes, alerts and navigation.
**Scope:** `bk::layout` and every module of `bk::views` except `split`
([10](10-sidebar.md)) and `toolbar` ([9](09-titlebars.md#toolbar-items)). Single
controls are in [5](05-controls.md), framed text editing in
[6](06-text-and-editing.md), complete windows in [12](12-patterns.md).
**Reader:** anyone who assembles full screens.
**Input:** a window ([2](02-first-app.md)) or the detail of a `SplitView`.
**Output:** a content view that shows data and reports what the user picks.

## Steps

The task: a file list that shows an empty state, sorts, selects and asks
before deleting.

1. Keep the data, the order and the selection in state:

   ```rust
   let mut files = use_state(Vec::<Vec<String>>::new);
   let sort = use_state(|| None::<SortOrder>);
   let selected = use_state(Vec::<usize>::new);
   ```

2. With no data, return a [`ContentUnavailableView`](#contentunavailableview):

   ```rust
   if files.read().is_empty() {
       return ContentUnavailableView::new("No files", Symbol::Folder).into_element();
   }
   ```

3. Otherwise, build a [`Table`](#table) bound to the order and the selection.
   The table never changes the data: the app sorts `files` when `sort` changes.

   ```rust
   let table = Table::new("Files", vec!["Name", "Size"])
       .rows(files.read().clone())
       .sort_order(sort)
       .selection(selected);
   ```

4. To ask before a destructive action, draw an [`Alert`](#alert) while a flag
   is set and clear the flag in both callbacks:

   ```rust
   let mut confirming = use_state(|| false);
   let alert = confirming.read().then(|| {
       Alert::new("Delete these files?", "You cannot undo this action.")
           .destructive()
           .confirm("Delete", move |_| {
               files.write().clear();
               confirming.set(false);
           })
           .cancel("Cancel", move |_| confirming.set(false))
   });
   ```

5. Put both in the view:

   ```rust
   rect().expanded().child(table).maybe_child(alert).into_element()
   ```

## Layout

`bk::layout` holds what a `VStack` or an `HStack` cannot say: `Spacer`,
`Frame`, `LazyVGrid`, `Grid`, `ZStack`, `Layout` and `ViewThatFits`. The
prelude exports them. Torin, Freya's layout engine, sets the limits each
section lists.

### `Spacer`

`Spacer::new()` takes the space the other children of its `HStack` or `VStack`
leave; two spacers share it equally. `.min_length(f32)` is the least it takes
(default `SPACE_2`). A stack that holds a `Spacer` fills its own axis unless it
has a size. In a `rect()` of your own, a `Spacer` grows along both axes and the
`rect()` needs `.content(Content::flex())`.

```rust
HStack::new()
    .child(Button::new("Reset"))
    .child(Spacer::new())
    .child(Button::new("Save"))
```

### `Frame`

`view.frame()` wraps the view in a `Frame`, a `rect()` with Freya's size
methods. `.alignment(ContentAlignment)` places the view inside it (`CENTER` by
default). `ContentAlignment` is SwiftUI's `Alignment` with its nine constants,
from `TOP_LEADING` to `BOTTOM_TRAILING`; `HorizontalAlignment` and
`VerticalAlignment` are its axes. Leading and trailing swap
[right to left](#right-to-left).

```rust
// SwiftUI: Text("Name").frame(width: 100, alignment: .trailing)
Text::new("Name").frame().width(Size::px(100.0)).alignment(ContentAlignment::TRAILING)
```

`frame(maxWidth: .infinity)` is `.width(Size::fill())` in a column. In a row,
`Size::fill()` overflows the siblings after it: use `.width(Size::flex(1.0))`.
A stack shares its space among `Size::flex` children as among spacers, and fills
its axis. Two lists in one column each go in a `rect().height(Size::flex(1.0))`
([`list_rows.rs`](../../crates/bk/examples/list_rows.rs)): a `List`, a `Table` or a
`Form` alone takes all the space there is and pushes out what follows.

### `LazyVGrid`

`LazyVGrid::new(GridItem::adaptive(minimum))` is SwiftUI's
`LazyVGrid(columns: [GridItem(.adaptive(minimum:))])`: as many columns as fit
at `minimum`, sharing the row's width. `GridItem::spacing` is the gap between
columns and `LazyVGrid::spacing` between rows (both `SPACE_2`). It builds every
cell, not only the visible ones.

```rust
// SwiftUI: LazyVGrid(columns: [GridItem(.adaptive(minimum: 120), spacing: 12)], spacing: 12)
LazyVGrid::new(GridItem::adaptive(120.0).spacing(12.0))
    .spacing(12.0)
    .children(photos.iter().map(|photo| photo.view().width(Size::fill())))
```

### `Grid` and `GridRow`

`Grid::new()` lines up the cells of its rows. `Grid::row` adds a `GridRow`,
which holds the cells of one row (`.child`, `.children`). Each column is as wide
as its widest cell, each row as tall as its tallest. The program is
[`layout_grid.rs`](../../crates/bk/examples/layout_grid.rs).

| Method | Effect |
|---|---|
| `Grid::alignment(ContentAlignment)` | Where each cell sits in its slot (`CENTER` by default) |
| `Grid::horizontal_spacing(f32)`, `Grid::vertical_spacing(f32)` | The gaps between columns and between rows (`SPACE_2`) |
| `GridRow::alignment(VerticalAlignment)` | The vertical alignment of that row |
| `Grid::child(view)` | A view outside a row that spans every column |
| `view.grid_cell_columns(n)` | The cell spans `n` columns, which share the extra width equally |
| `view.grid_column_alignment(HorizontalAlignment)` | Aligns the whole column of that cell; a spanning cell ignores it |

Limits:

1. Cells are content-sized. A cell with `Size::fill()` or `Size::flex` takes the
   Grid's width, not its column's: give a separator a width.
2. Torin places a Grid by its height before it arranges the cells. A parent
   that centers or ends its children misplaces it when the tallest cells of
   different rows are in different columns: put the Grid in a parent aligned
   `Start`, or give it a `.height`.
3. There is no `gridCellAnchor`, no hidden row and no baseline alignment.

### `ZStack`, `overlay` and `background_view`

`ZStack::new()` draws its children on top of one another, the last on top. It
is as large as its largest child; `.alignment(ContentAlignment)` places the
others (`CENTER` by default). `view.overlay(alignment, content)` and
`view.background_view(alignment, content)` draw `content` over or behind the
view; the view alone sizes the result. The example is
[`layout_layers.rs`](../../crates/bk/examples/layout_layers.rs).

```rust
// SwiftUI: Image(systemName: "bell").overlay(alignment: .topTrailing) { badge }
Image::system(Symbol::Bell).overlay(ContentAlignment::TOP_TRAILING, badge)
```

Limits ([Custom layout](#custom-layout)):

1. A parent that centers a `ZStack` places it by its first child: put the
   largest child first.
2. A child with `Size::fill()` fills what the container was offered, not the
   base view: give the container or the base a width, or use
   `background_style` for a plain fill.
3. A `ZStack` with its own `.width` keeps its children at its start.

### Custom layout

`Layout` is SwiftUI's protocol in one method: `place_subviews(proposal, sizes)`
gets the space offered and each subview's size, and returns a `Placement` with
the container's size and each subview's origin.
`LayoutContainer::with_layout(layout).child(..)` is the view; `ZStack` is the
one of `ZStackLayout`. `layout_layers.rs` writes a flow layout.

Torin measures each subview once, so a layout cannot propose several sizes
(`sizeThatFits`), nor read `layoutValue` or `spacing` preferences. The subview
that `sizing_subview()` returns (the first by default) sizes the container for
its parent, as in a `ZStack`.

### `FlowLayout` and `AnimatedLayout`

`FlowLayout::new(spacing)` is a `Layout` for tags: subviews side by side, centred in their line,
that go on in a new line when one does not fit. SwiftUI has no such view; its samples write one.
Give the container a width.

`AnimatedLayout::new(layout, animation).child(..)` is the view of any `Layout` whose subviews
spring to their new places, as SwiftUI's `.animation(_:value:)` on a layout. It fills the width it
is offered. Give each subview a `.key(..)`: one that comes later fades in, and one that goes fades
out where it was. The example is [`flow_layout.rs`](../../crates/bk/examples/flow_layout.rs).

![Four frames of a tag that leaves while the others spring to their new places](assets/pieces/flow-layout.webp)

### `ViewThatFits`

`ViewThatFits::new(Axis::Horizontal)` takes `.candidate(extent, view)` and shows
the first candidate whose `extent` fits the width (or height) offered, or the
last one. It fills the axis it watches. Each candidate states its extent
because Torin cannot measure a view before choosing it, and a `Text` would wrap
to fit. The first frame shows the last candidate.

### Right to left

`view.layout_direction(LayoutDirection::RightToLeft)` is SwiftUI's
`.environment(\.layoutDirection, .rightToLeft)`. The default is `LeftToRight`;
the kit does not read the locale. The example is
[`right_to_left.rs`](../../crates/bk/examples/right_to_left.rs). These views
mirror under it:

| Views | How |
|---|---|
| `HStack`, `Label`, `VStack`, `Frame`, `Text` | A row runs from the right; leading and `Alignment::Start` are the right edge; a `Text` with a width aligns right |
| `Grid`, `ZStack`, `LayoutContainer` | Columns and placed origins flip |
| `Form`, `Row` | The row runs from the right and the chevron points left |
| `Switch`, `Checkbox`, `RadioGroup`, `Slider`, `LevelSlider`, `Stepper` | With their labels |

Limits:

1. A view mirrors when it is built under the direction, or when it is already
   built in the view the modifier wraps. A raw `rect()` mirrors only in the
   second case; `List`, `Table`, the sidebar and the title bar do not mirror.
2. Padding, margins and absolute positions are physical: swap them yourself.
3. Freya never sets Skia's text direction, so the punctuation of a
   right-to-left sentence sits on the wrong side.
4. Symbols do not flip, except the `Form` chevron.

## Forms

### `Form`

SwiftUI's `Form` with the grouped style: sections of rows in rounded cards.
Outside a `ScrollView` it puts itself in one, so the bar over it treats it as
content that scrolls under.
A form in a [`Sheet`](#sheet)'s window takes the height of its rows, and the
sheet's buttons follow it; one that may be longer than the window goes in a
`ScrollView` with a height of its own.

```rust
let zoom = use_state(|| true);
Form::new()
    .section(
        Section::titled("Windows")
            .row(Row::toggle("Zoom", zoom))
            .row(Row::value("Status", "Normal · 87 %"))
            .row(Row::navigation("Advanced", |_| {}).with_value("Off")),
    )
    .highlighted(Some("Status".into()))
```

| Method | Effect |
|---|---|
| `Form::new()` | An empty form |
| `.section(Section)` | Adds a section |
| `.pinned(Section)` | In a `SettingsWindow` pane, keeps that section under the bar while the rest scrolls; both share a band that shades down to a line, as System Settings › Displays |
| `.highlighted(Option<Cow<'static, str>>)` | Tints the row with that title with the accent at `LIST_GROUP.highlight` |
| `.style(FormStyle::columns)` | SwiftUI's `.columns`: no cards, labels right-aligned in one column, controls `LIST_GROUP.columns_gap` after it |

`sections` is a public field, which
[`SettingsWindow`](12-patterns.md#settingswindow) reads for its search. The
form is inset `LIST_GROUP.padding`, its cards are at most `LIST_GROUP.max_width`
wide, centered and `LIST_GROUP.section_spacing` apart. A row is its content plus
`LIST_GROUP.row_padding_y` above and below, at least `LIST_GROUP.row_min_height`.
The control stays at the trailing edge at any width.

A detail sits `LIST_GROUP.detail_gap` under its title.

A row keeps its state and the focus by the title of its section and its own title, so rows can come
and go around it. Give two rows of a section different titles, or their order tells them apart.

With `FormStyle::columns`, rows are `LIST_GROUP.columns_spacing` apart,
centered vertically, and reach the edges: give the form a padding for a margin,
as in SwiftUI. Text fields
look as they do outside a form. It draws the title of each row and its control or value, and nothing
else: no section titles, headers, footers or pinned sections, and no detail, icon, check, status,
navigation or destructive action of a row. A row with an empty title and
a `Checkbox` starts the checkbox at the control column:

```rust
Form::new().style(FormStyle::columns).section(
    Section::new()
        .row(Row::new("").control(Checkbox::new("Toggle", toggle)))
        .row(Row::new("Name").control(TextField::new(name, "Name"))),
)
```

### `Section`

| Method | Effect |
|---|---|
| `Section::new()` | A card without a title |
| `Section::titled(title)` | A card with a `HEADLINE` title at `LIST_GROUP.header_weight` above it |
| `.row(Row)` | Adds a row; a line separates rows |
| `.child(view)`, `.children(views)` | Adds rows that are any view, with the paddings and lines of a `Row` |
| `.header(view)` | A view in place of the title; a section with only a header draws no card |
| `.illustration(view)` | A full-width view at the top of the card |
| `.footer(text)` | A `CAPTION` note below the card |

`title` and `rows` are public fields.

### `Row`

| Constructor | The row shows |
|---|---|
| `Row::new(title)` | The title; `.control(view)` adds a control |
| `Row::value(title, value)` | Read-only text at the end |
| `Row::navigation(title, on_press)` | A chevron; the whole row is a button |
| `Row::page(title, pane_id)` | A chevron that opens that page of a [`SettingsWindow`](12-patterns.md#pane) |
| `Row::destructive(title, on_press)` | The title in red; the whole row is a button |
| `Row::button(title, on_press)` | A bordered `Button` at the start, as a SwiftUI `Button` in a `Form` |
| `Row::toggle(title, State<bool>)` | A mini [`Switch`](05-controls.md#switch-and-checkbox) at the end, with the title as its label |

| Method | Effect |
|---|---|
| `.control(view)` | The control at the end, at the middle of a title without a detail and otherwise aligned with the title's first line. Controls take a `Form` row's look: a `TextField` or a `SecureField` fills the row with no border, ends its text at the end of the row and shows only its [`.prompt`](05-controls.md#text-fields), a `PopUpButton` has no bezel, a `Slider` takes `LIST_GROUP.slider_share` of the row, a `Checkbox` takes the whole row, a `ProgressView` and a `CapacityIndicator` go under a `.stacked()` title. In dark, the accent of a `Switch`, `Checkbox`, `RadioGroup`, `SegmentedControl` or `Slider` lifts by `LIST_GROUP.dark_accent_lift` |
| `.detail(text)` | An explanation under the title |
| `.status(SystemColor)` | A dot of that system color before the detail, as Network's "Connected" in System Settings (`LIST_GROUP.status_dot`, `status_gap`) |
| `.prominent_status(SystemColor)` | The same with a larger dot and a detail as large as the title, as Wi-Fi's current network (`LIST_GROUP.status_dot_large`, `status_gap_large`) |
| `.symbol(symbol, tint)` | A [`SymbolTile`](10-sidebar.md#symboltile) before the title |
| `.icon(view)` | Any view before the title; it replaces `.symbol` |
| `.hover_control(view)` | A control that shows only while the pointer is over the row, as «Connect» in a Wi-Fi list |
| `.context_menu(items, on_activate)` | A secondary click anywhere on the row opens the menu at the pointer, as a user's «Advanced Options…» in System Settings; `on_activate` gets the chosen id. A text field in the row keeps its own menu |
| `.with_value(text)` | The value of any row, as large as the title and on its line. In a `Row::navigation` or `Row::page` row it is `LIST_GROUP.value_gap` before the chevron, as «Focus Status  Off ›» in System Settings; the whole row stays the button, and its accessibility name is the title and the value. In a row with a `.control` it goes before the control |
| `.badge(text)` | A count in a `Row::navigation` or `Row::page` row, as SwiftUI's `.badge` on a `NavigationLink`: the value color and `CAPTION_2`, `SPACE_2` before the chevron. It joins the accessibility name too |
| `.check(checked)` | A checkbox before the icon, labelled by the title, with the row centred on one line and its separator from the row's edge, as macOS's Menu Bar settings; `None` keeps the checkbox's room empty, as their Clock row |
| `.stacked()` | The control goes under the title at any width |
| `.keywords(&[..])` | Extra words for the `SettingsWindow` search |

Long titles and details wrap without clipping the control.

### Style

`Form::style` takes a `FormStyle`: cards, rows and texts
([`styles/form.rs`](../../crates/bk/src/styles/form.rs)).

```rust
Form::new().section(section).style(|s| FormStyle { section_spacing: 32.0, ..s })
```

## Groups

### `GroupBox`

`GroupBox::new(Option<Cow<'static, str>>).child(view)`: a rounded box with a
faint fill and a hairline border, and the label above it. It groups controls
without a form. The box hugs its children, centered; one with
`.width(Size::fill())` widens it. For `NSBox`'s title row:
`.style(|s| GroupBoxStyle { label_height: 12.0, label_inset: 10.75, ..s })`.

### `DisclosureGroup`

`DisclosureGroup::new(label).expanded(bool).child(view)`: a header row with a
chevron that shows or hides its children, unindented as SwiftUI's. `.expanded`
is the starting state, which the user then owns; `.is_expanded(State<bool>)`
gives the state to the app. The children unroll on
`DisclosureGroupStyle::animation` ([14](14-animations.md#what-animates-in-the-kit)),
centered in the width, or from the leading edge in a `List`.

### Style

`GroupBox::style` and `DisclosureGroup::style` take a
[`GroupBoxStyle`](../../crates/bk/src/styles/group_box.rs) and a
[`DisclosureGroupStyle`](../../crates/bk/src/styles/disclosure_group.rs).

## Tables

### `Table`

`NSTableView`: rows of text, or of views, in columns under a header.

| Method | Effect |
|---|---|
| `Table::new(label, columns)` | `label` names it for accessibility; `columns` are the header titles |
| `.rows(Vec<Vec<String>>)` | One `Vec` of cells per row |
| `.value(column, \|row\| text)` | `column`'s text, as `TableColumn(_:value:)`, in place of its strings in `rows`. The table asks it for the rows it draws, and for every row only when a divider's double click fits the column |
| `.cell(column, \|row\| view)` | Draws `column` as a view: [views in rows and cells](#views-in-rows-and-cells) |
| `.sort_order(State<Option<SortOrder>>)` | Shows the arrow on the sorted column; a click on a header writes the [`SortOrder`](#sortorder) asked for |
| `.selection(State<Vec<usize>>)` | The selected rows; without it rows do not select |
| `.selection_disabled(\|row\| bool)` | As in [`CollectionView`](#collectionview) |
| `.icons(\|row\| image)` | The image before the first column's title, at the style's `icon_size`, asked only for the rows drawn. A symbol takes the row's ink; `Image::data` keeps its colors |
| `.tag_dots(dots)` | Each row's [`TagDots`](05-controls.md#adornments) at the end of the first column |
| `.column_width(column, width)` | The starting width, as `TableColumn.width(ideal:)` |
| `.column_min_width(column, width)` | The narrowest a column gets, as `TableColumn.width(min:)`; below the sum the table scrolls sideways |
| `.column_widths(State<Vec<Option<f32>>>)` | The widths, kept by the app: a divider's drag sets one, a double click fits it to its widest cell; `None` shares the rest |
| `.column_customization(State<Vec<usize>>)` | The hidden columns, kept by the app, as `Table(columnCustomization:)` |
| `.disabled_customization(column)` | Keeps that column shown and in place, as `.disabledCustomizationBehavior(.visibility)` |
| `.column_order(State<Vec<usize>>)` | The column order, kept by the app: a header dragged past `DRAG.threshold` moves its column |
| `.disclosure_rows(Vec<DisclosureTableRow>, \|(row, option)\| ..)` | A hierarchical table, as `DisclosureTableRow`: each row's `level` indents the first column by `TABLE.disclosure_indent`, and `expanded: Some(..)` adds a chevron. A press calls the closure with the row and whether Option was held; the app inserts or removes the children, which slide over `TABLE.disclosure_open_ms` and `TABLE.disclosure_close_ms` |
| `.truncation_mode(column, TruncationMode)` | `Middle` shortens the text in the middle; `Tail` is the default |
| `.editing(row, FieldEditor)`, `.rename_action(\|row\| ..)` | As in [`CollectionView`](#collectionview), on the first column |
| `.primary_action(\|rows: Vec<usize>\| ..)` | Runs on a double click, with the selection, as `NSTableView.doubleAction` |
| `.on_selection_frame(\|frame\| ..)` | As in [`CollectionView`](#collectionview), for the last selected row's icon |
| `.context_menu(\|rows: Vec<usize>\| menu, on_activate)` | As in [`CollectionView`](#collectionview) |
| `.prefers_default_focus(true)` | SwiftUI's `prefersDefaultFocus`: the table takes the focus when the window opens with nothing focused |
| `.tab_selects(true)` | Tab and ⇧Tab select the next or previous row by the first column and the focus stays, as Finder's list view |
| `.draggable(\|rows\| payload)`, `.drop_destination(\|row\| accepts, \|(paths, row)\| ..)`, `.drag_preview(\|row\| png)` | As in [`CollectionView`](#collectionview), with rows |
| `.scroll_bar(bool)` | `false` hides the scroll bar |
| `.on_scroll_target_visibility_change(\|rows: Range<usize>\| ..)` | SwiftUI's `onScrollTargetVisibilityChange`: the rows on screen, from the scroll offset, the row height and the body's height, each time they change; every row when an outer scroll moves the table. The program is [`visible_rows`](examples/lists.md#show-a-hundred-thousand-rows) |

1. A click on a header asks for a new order: the same column flips its
   direction, another one starts ascending. The app sorts its rows.
2. A click selects by [`select`](#select). ↑ and ↓ move the selection and Shift
   extends it; → and ← open and close a disclosure row; ⌘↓ runs
   `primary_action`; ⌥↑ and ⌥↓ select the first and last row; Home, End, Page
   Up and Page Down scroll. Typed letters select by the first column, as in
   `CollectionView`. The table is one stop for the focus: Tab and ⇧Tab move it
   on, as `NSTableView`, unless `.tab_selects(true)` gives them to the rows.
3. A header's right edge (`TABLE.resize_handle` wide) drags the column's width,
   down to `TABLE.min_column_width`.
4. A run of selected rows is one block, rounded at its ends.
5. A secondary click on the header opens a menu with a checkbox per column;
   one column always stays.

Without `.column_widths` and `.column_customization` the table keeps the widths
and hidden columns itself and does not report them. Rows are
`TABLE.row_height` high and striped, only the visible ones are built, and a
text that does not fit ends in "…".

Inside a [`safe_area_bar`](15-backdrops-and-media.md) the header stays under the
top bar and the last row above the bottom bar, and over the window material the
header takes `TableStyle::header_background`. When the rows overflow, the
table draws the [`ScrollView`](05-controls.md#scrolling) bar the user's setting
picks, as `List` and `OutlineView` do.

The selection is gray until the table has focus; then it takes the selection
color with `OnSelectedContent` ink, as `NSTableView`. `OutlineView` and
`Browser` do the same.

### `List`

SwiftUI's `List` with the `.inset`, `.plain` or `.bordered` style: one column of
rows without a header. It is a `Table` with another `TableStyle`.

| Method | Effect |
|---|---|
| `List::new(label, rows)` | `rows` are the rows' strings; the style is inset |
| `.row(\|index\| view)` | Draws every row as a view: [views in rows and cells](#views-in-rows-and-cells). A `Label` row is `TABLE.label_row_height` high with an accent symbol, which takes the selection's ink on a selected row while the list has focus; a symbol wider than its box stays centered on it and whole, as SwiftUI's |
| `.selection(State<Vec<usize>>)` | The selected rows; without it rows do not select |
| `.section(title, rows)` | A `LIST_SECTION.header_height` header over `rows`, as SwiftUI's `Section`: its title starts where the rows' text does; sections are `LIST_SECTION.gap` apart, or touch in `plain_list`, whose header lines run edge to edge, and `.selection` and the closures number rows across them. The arrows, a rubber band and Shift go from one section to the next, and only the rows in view are built, with or without sections. Start from `List::new(label, Vec::new())` |
| `.style(\|_\| TableStyle::plain_list())` | `inset_list`, `plain_list` (full width) or `bordered_list` (a hairline border) |
| `.style(TableStyle::striped)` | Alternating rows without separators, as `.inset(alternatesRowBackgrounds: true)` |
| `.scroll_bar(bool)` | `false` hides the scroll bar |
| `.drop_destination(accepts, action)` | Files dropped on the list go to `action` with the accepted row under the pointer, numbered across sections, as SwiftUI's `.dropDestination(for: URL.self)` and [`CollectionView`'s](#collectionview) |

A hairline separates rows from the start of the text to the row's end; a
selected row and its neighbors have none. The last row of the list has none
either; the last row of a section that another follows does.

### Rows inserted, removed and moved

A `List` or `Table` whose rows change inside
[`with_animation`](14-animations.md#implicit-animation) animates the change;
outside it the rows jump.

```rust
Button::new("Add").on_press(move |_| with_animation(Animation::Ease { duration_ms: DURATION_BASE }, || names.write().insert(0, "New".into())))
```

1. A row is identified by its strings, as `ForEach(.., id: \.self)`; equal rows
   count by order.
2. Inserted rows fade in and slide out from under the row before them, as one
   block; removed rows leave the same way. A moved row slides, whole, from where
   it was, under the rows it passes on its way down and over them on its way up.
3. The motion is always `TableStyle::animation`, whatever `with_animation`
   names, as SwiftUI's list. Reduced motion and `set_animation_speed` apply.
4. A row off screen does not animate, and a sectioned list changes its section
   heights at once.

### Views in rows and cells

`List::row(|index| view)` and `Table::cell(column, |row| view)` draw a view where
the table would draw text, as SwiftUI's `List { ForEach(..) { Row($0) } }` and
`TableColumn { row in .. }`. The program is
[`list_rows`](examples/lists.md#draw-each-row-your-way).

1. The closure takes the row index and returns any view; the app keeps the data
   (an `Rc`, or a `Copy` struct of `State`s). The table runs it for the visible
   rows only; a sectioned list runs it for every row.
2. The strings of `rows` set the row count and stay each cell's accessible name
   ([Common rules](05-controls.md#common-rules)); a column's `.value` takes the
   place of its strings. A column without `.cell` draws its string.
3. `Text`, `Label` and a Freya `label()` in the view take the table's font and
   the row's ink, `OnSelectedContent` on a selected row of a focused table;
   `Role::SecondaryLabel` text then takes it at `TABLE.selected_secondary_alpha`.
   An `Image::system` and an `IconButton` take the same two inks.
4. A `Table` row keeps `TableStyle::row_height`; set it for taller rows. A
   `List` gives every row its first row's height plus one line's padding:
   Freya's `VirtualScrollView` needs one height for all rows.
5. A press on the view selects the row. A control must stop it:

   ```rust
   // ✗ a click on the switch also selects the row
   .cell(1, |row| Switch::new("On", on[row]))
   // ✓ the wrapper stops the press
   .cell(1, |row| {
       rect()
           .on_press(|event: Event<PressEventData>| event.stop_propagation())
           .child(Switch::new("On", on[row]))
   })
   ```

6. A closure never compares equal, so a table with views redraws with its
   parent, as a [button with a label](05-controls.md#buttons). A `State` read in
   the closure redraws that view alone.

### `SortOrder`

`SortOrder { column: usize, ascending: bool }`.

### List row modifiers

`List` and `Table` take the `ListRowModifiers` of SwiftUI's `listRow*`. Each
closure gets the row index, counted across sections. The program is
[`list_rows.rs`](../../crates/bk/examples/list_rows.rs).

| Method | Effect |
|---|---|
| `.list_row_insets(\|row\| f32)` | The row's horizontal cell padding instead of `TableStyle::padding_x` |
| `.list_row_separator(\|row\| Visibility)` | `Visible` or `Hidden` forces the line under the row; `Automatic` keeps the style's |
| `.list_row_background(\|row\| ShapeStyle)` | Fills the row; a selected row keeps its selection color |

### Table helpers

| Function | Returns |
|---|---|
| `shown_columns(hidden, count)` | The indices in `0..count` not in `hidden` |

### Style

`Table::style` takes a `TableStyle`: header, stripes and selection
([`styles/table.rs`](../../crates/bk/src/styles/table.rs)). Its `background` fills the whole view white over the window's gray
([4](04-appearance-and-tokens.md#the-palette)); `ShapeStyle::Clear` shows what is behind. The presets are the
styles of `NSTableView`
([measurements](../research/macos-control-metrics.md#classic-tables-and-outlines)):

| Preset | `NSTableView.Style` | What changes |
|---|---|---|
| `TableStyle::tengen()` | `.inset`, `.automatic` | Rows inset `TABLE.row_inset`, rounded selection |
| `TableStyle::full_width()` | `.fullWidth` | Rows and stripes edge to edge, square selection |
| `TableStyle::plain()` | `.plain` | `full_width` with `TABLE.plain_row_height` rows |
| `TableStyle::source_list()` | `.sourceList` | No header, `TABLE.source_list_inset`, accent icons |

```rust
Table::new("Files", vec!["Name", "Kind"])
    .rows(rows)
    .icons(|_| Image::system(Symbol::Document))
    .style(|_| TableStyle::full_width())
```

## Collections

### `CollectionView`

`NSCollectionView` as in Finder's icon view: a wrapping grid of icons with
names, `COLLECTION.tile` apart both ways and `COLLECTION.inset` from the edges.
It scrolls itself, so do not put it in a `ScrollView`. Only the rows in view,
and one more each way, mount their tiles, and the view asks their icons, tag
dots and info only then, so a folder of 100,000 items keeps their names alone.

```rust
CollectionView::new("Documents")
    .items(["Notes", "Invoices"])
    .icons(|_| Image::system(Symbol::Document))
    .selection(selection)
```

| Method | Effect |
|---|---|
| `CollectionView::new(label)` | An empty grid; `label` names it for accessibility |
| `.items(names)` | A tile per name, after those added before, with the name under the icon, or beside it with the style's `label_position: Edge::Trailing` (`COLLECTION.trailing_*`) |
| `.icons(\|index\| view)` | An item's icon, an `Image` without a size of its own at the style's `icon_size`, as `NSCollectionViewDataSource`'s item for an index path: asked only for the items mounted |
| `.tag_dots(\|index\| dots)` | An item's [`TagDots`](05-controls.md#adornments) before its name, asked only for the items mounted |
| `.item_info(\|index\| Option<String>)` | A line under an item's name in the style's `info_font` and `info` ink, as Finder's «Show item info», asked only for the items mounted |
| `.selection(State<Vec<usize>>)` | The selected items; without it items do not select |
| `.selection_disabled(\|index\| bool)` | SwiftUI's `selectionDisabled(_:)` per item: one it holds for is drawn at `COLLECTION.unselectable_*_opacity`, and neither the pointer nor the keyboard selects or opens it, as a file an open panel does not allow |
| `.on_selection_frame(\|frame\| ..)` | The last selected item's icon frame, in window points, each time it is laid out, so a popover can point at it |
| `.primary_action(\|items: Vec<usize>\| ..)` | SwiftUI's `primaryAction`: runs on a double click or ⌘↓, with the selection |
| `.section(title)` | SwiftUI's `Section`: the items added next start under a `COLLECTION.header_height` header. A section is one sideways row; with more items than fit, «Show All (N)» opens it into rows |
| `.editing(index, FieldEditor)` | Draws the [`FieldEditor`](#fieldeditor) in place of the item's name |
| `.tab_selects(true)` | Tab and ⇧Tab select the next or previous name alphabetically ([`tab_select`](#select)) and the focus stays, as Finder's icon view |
| `.rename_action(\|index\| ..)` | SwiftUI's `renameAction`: runs on Return with one item selected and no name in edit |
| `.background_action(\|()\| ..)` | Runs when a primary click on empty space ends where it began, so not for a rubber band |
| `.context_menu(\|items: Vec<usize>\| menu, on_activate)` | SwiftUI's `contextMenu(forSelectionType:menu:)`: a secondary click builds the menu for the selection, the clicked item alone when it is not selected, or no items on empty space; `on_activate` gets the chosen id |
| `.draggable(\|items: Vec<usize>\| payload)` | A press that moves past `DRAG.threshold` starts a [system drag](05-controls.md#drag-source) of the selection |
| `.drag_preview(\|index\| png)` | The PNG or SVG bytes a drag shows for an item; without it, the system's file icon on macOS and none on Linux |
| `.drop_destination(\|index\| accepts, \|(paths, index)\| ..)` | SwiftUI's `dropDestination`: dropped files reach the closure with the item under the pointer when `accepts` takes it, or `None` |
| `.free_positions(positions, \|positions\| ..)` | Finder's free arrangement: each tile at its `(column, row)` in grid cells, as `f32` |
| `.snaps_to_grid(true)` | A moved item lands in the nearest free cell |
| `.on_scroll_target_visibility_change(\|items: Range<usize>\| ..)` | SwiftUI's `onScrollTargetVisibilityChange`: the first to the last item mounted, the rows in view and one more each way, each time they change, so the app reads what those items show and nothing else. The program is [`visible_rows`](examples/lists.md#show-a-hundred-thousand-rows) |

1. **Press.** A press on an icon or a name selects by [`select`](#select). A
   press on the name of the only selected item runs `rename_action` once the
   double-click pause (`TITLEBAR_DOUBLE_CLICK.interval_ms`) passes; `Table`
   does the same on the first column. A press on empty space clears the
   selection and starts a rubber band (Shift, Ctrl or Super keep the
   selection); `Table` starts one below its rows. A band at the top or bottom
   edge scrolls the view, also while the pointer rests there. A release on one
   of several selected items selects it alone, as in `Table` and `Browser`.
2. **Keys.** The arrows move the selection and Shift extends it; ⌥ with an
   arrow selects the first or last item; Home, End, Page Up and Page Down
   scroll. Typed letters select by name ([`type_select`](#select), reset after
   `COLLECTION.type_select_ms`). Tab and ⇧Tab move the focus on, unless
   `.tab_selects(true)` gives them to the items.
3. **Names.** A name takes `COLLECTION.label_lines` lines of `CALLOUT`, broken
   as Finder breaks it: the last line keeps its start and end
   around "…".
4. **Selection.** The selected icon sits on a backing `COLLECTION.icon_inset`
   larger with `COLLECTION.icon_radius` corners, both at `COLLECTION.icon` and
   growing with the icon as Finder's (icon / 16); the name sits on one
   `COLLECTION.label_inset_x` wider; the name's backing is the selection color
   while the view has focus in the active window, else gray. The rename field
   has `COLLECTION.editor_radius` corners.
5. **Bars and focus.** The grid scrolls under its `safe_area_bar`s, and the
   view takes the focus when the window opens with nothing focused.
6. **Drag and drop.** A drag held over an accepted item draws it selected and,
   after `DRAG.spring_delay_ms` or at once on Space, runs `primary_action` on
   it. The closure runs once per drop, and reads
   `platform::modifier_flags()` for the keys held. A drag within
   `DRAG.autoscroll_edge` of the top or bottom scrolls the grid, also while the
   pointer rests there. The drag picture is Finder's: the items at `DRAG.picture_opacity` with a
   `DRAG.badge_size` count badge for several items.
7. **Free positions.** With `.free_positions`, tiles may overlap and the last
   takes a click. An item without a position takes the next free cell in
   reading order. Dragging the view's own items moves them by the pointer's
   offset and reports every position; ⌥ drops them as usual.
   `views::collection::clean_up(positions, cleaned, pitch)` is Finder's Clean
   Up. Sections are ignored, and a move stops at the last column that fits.

### `FieldEditor`

`FieldEditor::new(value, on_commit, on_cancel)`: the name of an item in edit,
drawn by `.editing` of `CollectionView`, `Table` and `Browser` as a focused
[`TextView`](#textview). Return and a click elsewhere run `on_commit`; Escape
runs `on_cancel`. `.selection(characters)` sets the selected characters (the
whole name by default). `.text_input_suggestions(names)` lists `names` under
the field; a choice fills the field, which stays open.

### `select`

`select(current, index, held: Modifiers) -> Vec<usize>` is the click rule of
`Table`, `CollectionView` and `OutlineView`. `type_select` and `tab_select` in `views::collection` are the key rules.

| Held | Result |
|---|---|
| Nothing | Only `index` |
| Ctrl or Super (⌘ or ⌃ on macOS) | `current` with `index` added or removed |
| Shift | The range from the anchor (the last item of `current`) to `index` |

### Style

`CollectionView::style` takes a `CollectionViewStyle`
([`styles/collection_view.rs`](../../crates/bk/src/styles/collection_view.rs)). Its `background` fills the whole view white over the window's gray
([4](04-appearance-and-tokens.md#the-palette)); `ShapeStyle::Clear` shows what is behind.

## Trees

### `TreeNode`

`TreeNode::new(title)`: one node of a tree, with `.icon(Image)`,
`.expanded(bool)` (starts open), `.child(TreeNode)` and `.expandable(true)`,
which gives a node a chevron before its children are known, as
`outlineView(_:isItemExpandable:)`. `.tag_dots(dots)` ends a `Browser` row with
its [`TagDots`](05-controls.md#adornments). `title`, `icon`, `expanded`,
`expandable` and `children` are public fields. A path lists the child indices
from the root: `[0, 1]` is the second child of the first node.

### `OutlineView`

`OutlineView::new(label, nodes)`: the tree as indented rows with chevrons, as
SwiftUI's `OutlineGroup` in an inset `List`. Rows are `DISCLOSURE.row_height`
high, `DISCLOSURE.tall_icon_room` more under a symbol as tall as a line of text,
as a document; inset `DISCLOSURE.inset`, and each level indents
`DISCLOSURE.indent`. Titles of one level start at one point, whatever the width
of their symbols. The
view keeps which nodes are open. `.selection(State<Vec<Vec<usize>>>)` binds the
selected paths; Ctrl+click and Shift+click follow [`select`](#select) over the
visible rows. `.scroll_bar(false)` hides the scroll bar.

As in `NSOutlineView`, the rows of a folder slide out from under it and back on
`OutlineViewStyle::animation`; a press midway turns them from where they are.
The chevron changes at once.
`OutlineViewStyle::classic()` is `NSOutlineView` with the default cell views:
gray icons and no hairlines; `OutlineViewStyle::full_width()` adds square rows
from edge to edge.

### `Browser`

`Browser::new(label, nodes)`: the tree as columns, as `NSBrowser` in Finder's
column view.

| Method | Effect |
|---|---|
| `.selection(State<Vec<usize>>)` | The chosen path; without it the view keeps its own |
| `.multiple_selection(State<Vec<usize>>)` | `NSBrowser.allowsMultipleSelection`: the rows chosen in the column of the path's last node. ⌘-click and ⇧-click act in that column; ⇧↑, ⇧↓ and ⌘A extend. Several rows open no further column |
| `.preview(\|paths\| view)` | A last column with the view when the path ends on a leaf, or several rows are chosen |
| `.sizes_columns_to_fit(true)` | Each column takes its longest name's width within `DISCLOSURE.fitted_column_width`; a dragged divider still wins |
| `.on_selection_frame(\|frame\| ..)` | The chosen node's icon frame, as in [`CollectionView`](#collectionview) |
| `.editing(path, FieldEditor)` | A field over the node's title |
| `.rename_action(\|path\| ..)` | SwiftUI's `renameAction`: Return with one node chosen, or a second press on its name after the double-click pause |
| `.primary_action(\|path\| ..)` | Runs on a double click or ⌘↓, as `NSBrowser.doubleAction` |
| `.context_menu(\|column, row\| menu, on_activate)` | Builds the menu from the column's node path and the clicked row, and chooses that row first; empty space gives no row and chooses the column's node |
| `.drag_preview(\|path\| png)` | As in `CollectionView`: a drag shows each chosen node's image and name; without it, the system's own picture on macOS and none on Linux |
| `.draggable(\|paths\| ..)`, `.drop_destination(accepts, \|(files, path)\| ..)` | As in `CollectionView`: a drop goes to the row it fell on when `accepts` takes it, else to the column's node; a held folder row springs open |
| `.prefers_default_focus(true)` | Takes the focus when the window opens with nothing focused |
| `.tab_selects(true)` | Tab and ⇧Tab choose the next or previous node of the column by title and the focus stays, as Finder's column view |

1. Choosing a node with children, or one marked `expandable`, opens the next
   column. Columns are `DISCLOSURE.column_width` wide and scroll sideways; a new
   path scrolls the last column into view.
2. A column builds only its rows near the page in view.
3. Each column ends in a divider strip (`DISCLOSURE.column_divider`). Dragging
   it sets the column's width, down to `DISCLOSURE.min_column_width`. A double
   click fits the column, ⌥ with a double click or a drag acts on every
   column.
4. Only the last chosen row takes the accent; the folders before it stay gray.
   Titles that do not fit are shortened in the middle.
5. The arrows move within and between columns, ⌥↑, ⌥↓, Home and End go to the
   column's ends, and typed letters pick among siblings. When the path ends on an open folder with no row chosen, these
   keys act in that folder's column.

A browser shows only the children of the nodes on the chosen path, so an app
that reads a disk fills only those and marks the other folders `expandable`.

### Tree helpers

| Function | Returns |
|---|---|
| `visible_rows(nodes, expanded)` | `(path, depth)` for each row shown when the paths in `expanded` are open |

### Style

`OutlineView::style` and `Browser::style` take the same `OutlineViewStyle`
([`styles/outline_view.rs`](../../crates/bk/src/styles/outline_view.rs)). Its `background` fills the whole view white over the window's gray
([4](04-appearance-and-tokens.md#the-palette)); `ShapeStyle::Clear` shows what is behind.

```rust
Theme::tengen().style(|s: OutlineViewStyle| OutlineViewStyle { row_shape: Shape::Capsule, ..s })
```

## Tabs

### `TabView`

SwiftUI's `TabView` and `NSTabView`: pages chosen from a segmented strip
centered on the top edge of a box that holds the page. Each tab is its title
plus `TAB_VIEW.strip_padding_x` on each side; the chosen one is raised.

```rust
TabView::new("Preferences")
    .tab(Symbol::MagnifyingGlass, "Search", search_page)
    .tab(Symbol::SpeakerWave, "Sound", sound_page)
    .selection(tab)
```

| Method | Effect |
|---|---|
| `TabView::new(label)` | An empty tab view; `label` names the strip for accessibility |
| `.tab(Symbol, title, content)` | Adds a tab and its page; the icon shows only in `TabType::Toolbar` and `TabType::TabBar` |
| `.selection(State<usize>)` | The selected tab, for the app to remember or choose it; without it the view keeps its own |
| `.size(ControlSize)` | Small and mini strips, as `controlSize` |

The view switches pages by itself and fills the space it is given.

### Style

`TabView::style` takes a `TabViewStyle`
([`styles/tab_view.rs`](../../crates/bk/src/styles/tab_view.rs),
[measurements](../research/macos-control-metrics.md#tab-views)). Its `tab_type`
sets where the tabs are, as `NSTabView.tabViewType`:

| `TabType` | AppKit | Look |
|---|---|---|
| `Automatic` | SwiftUI's `TabView` in a window | A glass segmented control centered on the window's bar, the title hidden: `TabViewStyle::automatic()` in a `HiddenTitleBar` window |
| `Top` | `.topTabsBezelBorder` | The strip on the box's top edge (default) |
| `Bottom` | `.bottomTabsBezelBorder` | The strip on the bottom edge |
| `Toolbar` | `NSTabViewController` `.toolbar` | Icon over title in the window's `Preference` bar: `TabViewStyle::toolbar()` in a `HiddenTitleBar` window |
| `TabBar` | SwiftUI's `.tabBarOnly` | The window tab bar's glass track (`TAB_BAR`), as wide as the view, with equal tabs of icon and title: `TabViewStyle::tab_bar_only()`, for the parts of a sheet or a page. The kit asks for the glass by itself; where nothing composes it, the track is flat |
| `NoTabsBezelBorder` | `.noTabsBezelBorder` | The box without a strip |
| `NoTabsLineBorder` | `.noTabsLineBorder` | A square line, no fill |
| `NoTabsNoBorder` | `.noTabsNoBorder` | The page alone |

On a `Top` or `Bottom` strip the chosen pill slides on
`TabViewStyle::animation`; the page changes at once. Left and right strips are
not drawn.

```rust
TabView::new("Settings").style(|_| TabViewStyle::toolbar())
```

A `Toolbar` tab view takes its page's size, bar included. In a `Settings` scene
with `.window_resizability(WindowResizability::ContentSize)` the window takes
each page's size, its top edge fixed, as a classic preferences window
([example](examples/windows.md#open-more-windows)).
Its tabs are `TOOLBAR_TABS.tab_min_width` wide at least; the chosen one stands
on Liquid Glass (`TOOLBAR_TABS.tab_glass_height`, `TOOLBAR_TABS.tab_radius`)
with its icon and title in the accent. The glass jumps to a new tab without
animation, as Finder's.

### `PageView`

`views::pages`. SwiftUI's `TabView` with `.tabViewStyle(.page)`:
`PageView::new(label, State<usize>).page(view)` puts pages side by side and shows an indicator for
each. A swipe, a drag, a turn of the wheel and, with the indicators focused, the arrow keys turn
them; writing the `State` springs to a page. The example is
[`pages.rs`](../../crates/bk/examples/pages.rs).

![The first of three pages over its dots](assets/examples/pages.webp)

| Method | Effect |
|---|---|
| `.axis(Axis::Vertical)` | Pages over one another, the indicators at the side |
| `.scroll_wheel(false)` | A mouse wheel turns no page |
| `.long_swipes(true)` | One swipe goes past several pages |
| `.style(PageViewStyle::lines)` | Lines in place of the dots |

The pages do not mirror under a right-to-left direction.

## Split panes

### `SplitPanes`

`NSSplitView`: panes in a row or a column with dividers the user drags. A pane
can be another `SplitPanes`.

```rust
SplitPanes::new("Panes", Direction::Horizontal)
    .pane(list)
    .pane(preview)
    .ratios(ratios.read().clone())
    .on_ratios(move |next: Vec<f32>| ratios.set(next))
```

| Method | Default | Effect |
|---|---|---|
| `SplitPanes::new(label, Direction)` | — | `Horizontal` places panes side by side, `Vertical` stacks them |
| `.pane(view)` | — | Adds a pane |
| `.ratios(Vec<f32>)` | equal | Each pane's share; a list of the wrong length means equal shares |
| `.on_ratios(callback)` | none | Receives the new shares on every pointer move of a drag |
| `.style(f)` | Tengen | A `SplitPanesStyle` ([`styles/split_panes.rs`](../../crates/bk/src/styles/split_panes.rs)) |

The ratios are controlled: store what `on_ratios` reports and pass it back, or
the divider does not move. A drag changes the two panes beside the divider,
neither below `SPLIT_PANES.pane_min`. Dividers are `SPLIT_PANES.divider` thick
and grab over `SPLIT_PANES.grab`; one takes the accent under the pointer, and a
double click gives its two panes equal shares. A divider that falls halfway
between two device pixels goes to the right one, or to the upper one between
stacked panes, as in `HSplitView` and `VSplitView`. Tab reaches a divider that `on_ratios`
moves: the arrows along its axis take it `SPLIT_VIEW.key_step`, and Home and End to its limits.
A side-by-side divider starts below the `safe_area_bar`s over the panes, so a
toolbar runs unbroken over both, as Fushi's split view under Finder's toolbar.

## Text view

### `TextView`

Multi-line editable text without a frame or scrolling, as an `NSTextView` in a
custom view. For a framed field with find and spelling, see
[6](06-text-and-editing.md).

```rust
TextView::new(text, MONO.family, 13.0, 16.0, color(Palette::current().label))
    .auto_focus(true)
    .on_key(|press: KeyPress| press.key == Key::Named(NamedKey::Tab))
```

| Method | Default | Effect |
|---|---|---|
| `TextView::new(value, family, size, line_height, ink)` | — | `value: State<String>` holds the text; `ink` is a `Color` |
| `.cursor(Color)` | accent | Caret color |
| `.width(Size)`, `.height(Size)` | fill, auto | Size |
| `.auto_focus(bool)` | `false` | Takes the focus when mounted |
| `.on_focus_change(callback)` | none | Receives `true` on focus and `false` on blur |
| `.on_key(callback)` | none | Sees each key first; returning `true` consumes it |
| `.selection(Range<usize>)` | none | The characters selected when the view appears, as `NSTextView.selectedRange` |

Enter breaks the line; Escape and a click outside release the focus. Ctrl or
Super with a letter types nothing, except the editing keys A, C, X, V, Z and Y.

### `KeyPress`

What `on_key` receives: `key`, `modifiers` and `cursor_utf16`, the caret
position in UTF-16 units.

### Style

`TextView::style` takes a `TextViewStyle`: the paint of the text and the caret, and `padding_x`, the 5 pt that an
`NSTextView` leaves at both sides of its text (`lineFragmentPadding`). Set it to `0.0` in a box that has its own padding.
`ink` and `.cursor` override it
([`styles/text_view.rs`](../../crates/bk/src/styles/text_view.rs)).

## Feedback

`views::feedback`. `ContentUnavailableView` is a rect and takes Freya's layout
and style methods; `Sheet` is a component and takes none
([modifiers on controls](05-controls.md#modifiers-on-controls)).

### `ContentUnavailableView`

SwiftUI's `ContentUnavailableView`: `ContentUnavailableView::new(title, symbol)`
draws a large faint symbol over a line of text. It fills its space and centers
its content.

| Call | Adds |
|---|---|
| `ContentUnavailableView::search(query)` | SwiftUI's `.search(text:)`: a magnifying glass, "No Results for …" and a hint, in the app's language |
| `.description(text)` | A second line under the title |
| `.actions(element)` | A row under the description, such as a `Button` |

These and `.style` rebuild the view, so call Freya's methods after them. The
sizes are the `CONTENT_UNAVAILABLE_*` tokens.

### `Sheet`

`Sheet::new(content)` shows `content` in a dialog over the window, as an AppKit
sheet; its fill, corner, padding, scrim and shadow are `SheetStyle`'s. Draw it
while it should show; remove it to close it.

1. **In a window:** the sheet is a child window, sized to its content and
   marked modal with `xdg-dialog-v1`; the compositor keeps it centered on its
   parent. It takes the keyboard, so the parent deactivates. Under
   `limitless_effects_v1` the compositor draws its `sheet` material, and the
   sheet takes the wallpaper's tint as any other window; AppKit leaves it neutral.
2. **On macOS:** an AppKit sheet (`beginSheet`), which AppKit places and veils.
3. **Elsewhere** (a panel, or Linux where the kit frames the window): it draws inside
   the surface over the `Palette::scrim` veil. In a [`TestWindow`](18-platform.md#a-window-in-a-test)
   it does not show.

An [`Alert`](#alert) on a surface that is no window, such as a layer surface,
is a popup in the middle of that surface where the compositor draws a popup's
material. The veil stays in the surface below, and the popup takes the surface's
keys but no grab, so a click outside does not close it.

While a sheet or an [`Alert`](#alert) shows, its window is modal: the content
takes no clicks, minimize and zoom still work, and the close light is disabled.
Only removing the sheet closes it.

Three modifiers present a view from a `State<bool>`.
None has `onDismiss` or `item:`. For one item, keep a `State<Option<T>>` and draw the
`Alert` or the `Sheet` with `.maybe_child(..)` while it holds a value. The example is
[`presentations`](examples/messages.md#ask-before-deleting).

| Modifier | SwiftUI | Closes when |
|---|---|---|
| `.sheet(is_presented, \|\| content.into())` | `sheet(isPresented:content:)` | The app writes `false`, from a button of the sheet |
| `.alert(is_presented, \|\| Alert::new(..))` | `alert(_:isPresented:actions:message:)` | Any button, Enter or Escape writes `false` after its callback |
| `.popover(is_presented, size, content)` | `popover(isPresented:content:)` | A click outside writes `false`, or the app writes it. It opens a [`Popover`](07-menus-and-popovers.md#popover) of `size` pointing at the view once the view has a size; it uses a hook, so call it unconditionally |

### `Alert`

`NSAlert`: a [`Sheet`](#sheet) with a title, a message and two buttons. With
three or more buttons, or a title too long for half the row, the buttons stack,
as `NSAlert` and `.confirmationDialog`.

```rust
Alert::new("Forget this network?", "You will have to type the password again.")
    .confirm("Forget", move |_| forget())
    .cancel("Cancel", move |_| close())
```

| Method | Default | Effect |
|---|---|---|
| `Alert::new(title, message)` | — | A `HEADLINE` title and the message; an empty message takes no room |
| `.confirm(label, callback)` | "OK", nothing | The primary button, on the right; Enter presses it unless it is `.destructive()` |
| `.cancel(label, callback)` | "Cancel", nothing | The other button; Escape presses it |
| `.single_button()` | off | Only the confirm button, across the alert; Escape still dismisses |
| `.no_default_button()` | off | No button is the default, for an alert that destroys nothing and still asks for a choice, as the macOS license sheet: the confirm button stays plain and the keyboard acts as with `.destructive()` |
| `.destructive()` | off | The primary button takes `ButtonStyle::destructive`, as `hasDestructiveAction`, and is not the default: the alert opens with the focus ring on Cancel, Space presses it, Enter presses nothing and Escape still cancels. A field of the accessory view with `auto_focus` keeps the focus |
| `.icon(view)` | none | A `DIALOG_ALERT_ICON` square above the title, the app icon of `NSAlert` |
| `.critical()` | off | With `.icon`, `NSAlert.Style.critical`: a caution triangle with the icon as a `DIALOG_ALERT_BADGE` badge |
| `.accessory_view(view)` | none | A view under the message, as `accessoryView` |
| `.suppression_toggle(State<bool>)` | none | A "Don’t ask again" checkbox above the buttons, as `showsSuppressionButton` |
| `.add_button(label, callback)` | none | An extra button between confirm and cancel; the buttons stack |

The alert is `DIALOG_ALERT_WIDTH` wide and wraps its texts. The icon, the title
and the message are centered while each text takes one line and the alert has no
accessory view or checkbox; otherwise they start at the left. `AlertStyle`
holds its gaps; `max_width: DIALOG_ALERT_MAX_WIDTH` lets it grow with its texts,
as Finder's rename alerts. Built by
hand, it does not close itself: the callbacks stop drawing it. On macOS 26 and
later, and under a compositor that draws glass, it is Liquid Glass, as
`NSAlert`, over a window or any other surface; a `Sheet` stays opaque
([15](15-backdrops-and-media.md#on-macos)).

Assistive apps read it as a modal alert dialog named by its title, with the
message as its description. A default confirm button has the `DefaultButton` role
and Enter, the cancel button Escape; AccessKit's macOS and AT-SPI adapters still
show both as plain buttons.

### `SheetButtons`

The buttons at the foot of a [`Sheet`](#sheet) that holds a form: Cancel and
the default button on the right.

```rust
SheetButtons::new("Cancel", move |_| close(), "Save", move |_| save())
    .confirm_disabled(name.is_empty())
    .leading(Button::new("Delete").style(|s| s.borderless()).on_press(move |_| delete()))
```

| Method | Default | Effect |
|---|---|---|
| `SheetButtons::new(cancel, on_cancel, confirm, on_confirm)` | — | Cancel in the plain style and confirm as `ButtonStyle::bordered_prominent`, `SPACE_2` apart |
| `.confirm_disabled(bool)` | `false` | Dims the confirm button and ignores its presses |
| `.leading(view)` | none | A view at the left, such as a Delete button |
| `.large()` | off | Both buttons `ControlSize::Large`, `DIALOG_BUTTON_WIDTH` wide |
| `.equal_width()` | off | The buttons split the row evenly, as in an `Alert`; `.leading` does not show |

Escape presses the cancel button, unless the focused view takes the key.
Unlike an `Alert`, the row does not close the sheet: the callbacks do. Nor does it bind
Enter; `.keyboard_shortcut(Shortcut::DEFAULT_ACTION)` on the row does.

### Style

`Sheet::style`, `Alert::style` and `ContentUnavailableView::style` take a
[`SheetStyle`](../../crates/bk/src/styles/sheet.rs), an
[`AlertStyle`](../../crates/bk/src/styles/alert.rs) and a
[`ContentUnavailableViewStyle`](../../crates/bk/src/styles/content_unavailable_view.rs).
An `Alert` also draws on the theme's `SheetStyle`.

### `BottomSheet`

`views::bottom_sheet`. SwiftUI's `.sheet` with `.presentationDetents(_:)`, inside the view:
`BottomSheet::new(label, State<bool>, sheet).child(view)` slides `sheet` over the bottom of `view`.
It opens at its lowest detent; a drag moves it between them and past the lowest closes it, as a
press outside does. For Escape, give the sheet's close button `Shortcut::CANCEL_ACTION`. The example
is [`bottom_sheet.rs`](../../crates/bk/examples/bottom_sheet.rs).

![Three frames of a sheet that rises from its bar at the bottom](assets/pieces/bottom-sheet.webp)

| Method | Effect |
|---|---|
| `.presentation_detents([..])` | `PresentationDetent::Medium`, `Large` (the default), `Fraction(f32)` or `Height(f32)` |
| `.bar(title)` | A bar stays at the bottom while the sheet is closed; a press or a drag up opens it |

### `Banner`

`views::banner`. A message in a bar with an optional button, as GNOME's `AdwBanner`; put it in
`.safe_area_bar(VerticalEdge::Top, ..)`. `.is_presented(bool)` slides it in and out, `.icon(view)`
goes before the message, `.button(title, on_press)` after it, and `.prominent(true)` fills the
button with the accent. A screen reader says the message of a banner or a toast when it appears,
without moving the focus (a polite live region).

### `Toasts`

`views::toast`. `Toasts::new(view)` shows short messages in a glass capsule over the bottom of
`view`, one at a time. A view inside takes the queue with the hook `use_toasts()`:

| Method | Effect |
|---|---|
| `.show("Saved")`, `.show(Toast)` | Shows it after those that wait; a `Toast` with the id of a queued one takes its place |
| `.interrupt(..)` | Shows it at once; the one it covers comes back |
| `.dismiss(id)`, `.dismiss_all()`, `.contains(id)` | Take toasts away, or ask for one |

`Toast::new(title).button("Undo", on_press)` adds a button. A toast leaves after
`ToastStyle::duration_ms`, which stops while the pointer is over it, or with Escape or its close
button. The example of both is [`toasts.rs`](../../crates/bk/examples/toasts.rs).

![A banner at the top of a window and a toast at its bottom](assets/examples/toasts.webp)

## Navigation

### `History`

`History<T>` keeps a back-and-forward list of pages.

| Method | Effect |
|---|---|
| `History::new(root)` | A history at `root` |
| `.current()` | The page shown |
| `.push(page)` | Goes to `page` and drops the forward pages; pushing the current page does nothing |
| `.replace(page)` | Puts `page` in place of the current one and drops the forward pages; when `page` is the one before, it only goes back |
| `.back()`, `.forward()` | Move one step if possible |
| `.can_go_back()`, `.can_go_forward()` | Whether a step is possible |
| `.back_list()`, `.forward_list()` | The pages before the current one, oldest first, and after it, nearest first (`WKBackForwardList`) |
| `.go(offset)` | Moves `offset` pages, back when negative; past either end it does nothing |

### `NavigationButtons`

`NavigationButtons::new(State<History<T>>)` draws ‹ and › in a
[`ToolGroup`](05-controls.md#toolbar-controls) capsule, as the navigation items
of an `NSToolbar`
([measures](../research/macos-control-metrics.md#toolbar-items-and-navigation-buttons)).
Each button is disabled at its end of the history, and the pair answers
`GO_BACK` and `GO_FORWARD`.

```rust
let mut history = use_state(|| History::new(Page::Home));
let open_settings = move |_| history.write().push(Page::Settings);
Titlebar::new().left(NavigationButtons::new(history))
```

### `GO_BACK` and `GO_FORWARD`

Two [`Action`](13-app.md#actions-and-shortcuts)s: `go-back` ("Back", Alt+←)
and `go-forward` ("Forward", Alt+→).

### Style

`NavigationButtons` has no style of its own: its group takes `ToolGroupStyle`
and its arrows `IconButtonStyle`
([which controls take a style](../../.claude/skills/barrierkit-app/styles.md#which-controls-take-a-style)).

### `NavigationStack`

`NavigationStack::new(path, root, |route| page)` is SwiftUI's
`NavigationStack`: the root page and one page per route of a
`NavigationPath<R>` the app keeps in a `State`. The program is
[`navigation_stack.rs`](../../crates/bk/examples/navigation_stack.rs).

| Item | Effect |
|---|---|
| `NavigationPath::new()`, `push`, `pop`, `truncate(len)`, `len`, `is_empty` | The routes over the root, last on top |
| `NavigationLink::new(label, route)` | A button that pushes `route` onto the stack above |
| `use_navigation_path::<R>()` | The path of the stack above, for a page that pushes or pops from code |

A `NavigationLink` and a change of the path show the new page at once, as in
SwiftUI. Inside [`with_animation`](14-animations.md#implicit-animation) a push slides
the new page in from the right, with no parallax (`NAVIGATION_PARALLAX`) or dimming
(`NAVIGATION_DIM`); a pop reverses it, from where the page is if it was still
coming in. Under Reduce Motion the pages cross-fade in place on the same animation.
A page smaller than the stack is centered; one that should fill it takes
`.expanded()`. Once the stack settles only the top page
is mounted, so a page rebuilds its state when the path pops back to it.

## Search

### `SearchIndex`

`SearchIndex<K>`: entries searched by title and keywords, ignoring case and
accents. `K` is any `Clone` key.

```rust
let mut index = SearchIndex::new();
index.add("wifi", "Wi-Fi", &["network", "wireless"]);
let hits = index.search("WIREL");
```

| Method | Effect |
|---|---|
| `SearchIndex::new()` | An empty index |
| `.add(key, title, keywords)` | Adds an entry |
| `.search(query)` | The entries whose folded title or keyword contains the folded query, in the order added; a blank query finds nothing |

[`SettingsWindow`](12-patterns.md#index) builds one from its panes.

### `Entry`

`Entry { key, title, keywords }`: one result of `search`.

### Search helpers

| Function | Returns |
|---|---|
| `fold(text)` | `text` in lowercase without accents: combining marks dropped, `ß` → `ss`, `ø` → `o`, `ł` → `l` and similar |
| `word_start(name, query)` | `true` if `query` starts a word of `name` other than the first |

Next: [12. Patterns](12-patterns.md).
