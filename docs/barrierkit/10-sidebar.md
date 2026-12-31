# 10. Sidebar and split view

**Goal:** build a window whose sidebar selects what the detail shows, and
control how the sidebar resizes, hides and collapses.
**Scope:** from the sidebar's rows (`bk::sidebar`) to the container that places
them beside the detail (`bk::views::split`). The bar over the detail is in
[9](09-titlebars.md#titlebar), the views in the detail in [11](11-views.md), a
settings window with a sidebar in [12](12-patterns.md).
**Reader:** anyone who builds an app with side navigation.
**Input:** a window that draws its own bar: `run_window`, or `Application` with
`WindowStyle::HiddenTitleBar` ([8](08-windows.md#window-style)).
**Output:** a sidebar app whose page follows the selected item.

## Steps

1. Keep the selected page in a `State` and build one [`SidebarItem`](#sidebaritem)
   per page; `.tag(page, index)` selects the row while `page` holds `index`,
   and scrolls it into view when the app sets `page`:

   ```rust
   let page = use_state(|| 0);
   let item = |index: usize, title: &'static str, glyph: Symbol| {
       SidebarItem::new(title).symbol(glyph).tag(page, index)
   };
   ```

2. Put the items in a [`Sidebar`](#sidebar), grouped in
   [`SidebarSection`](#sidebarsection)s:

   ```rust
   let sidebar = Sidebar::new()
       .traffic_lights(true)
       .child(item(0, "Home", Symbol::House))
       .child(
           SidebarSection::new("Library")
               .child(item(1, "Recent", Symbol::Clock))
               .child(item(2, "Downloads", Symbol::ArrowDownCircle)),
       );
   ```

3. Build the detail: a `Titlebar` with `.with_sidebar(true)`, which adds the
   [`SidebarToggle`](#hiding-sidebartoggle-and-toggle_sidebar), then the page:

   ```rust
   let detail = rect()
       .expanded()
       .direction(Direction::Vertical)
       .child(Titlebar::new().with_sidebar(true).title("Home"))
       .child(VStack::new().expanded().child(Text::new("Home")));
   ```

4. Return a [`SplitView`](#splitview) from the window's closure. To restore the
   layout on the next launch, save what [`on_layout`](#sidebarlayout) reports
   and pass it back with `.sidebar_width` and `.sidebar_visible`:

   ```rust
   SplitView::new(sidebar, detail)
       .on_layout(move |layout: SidebarLayout| saved.set(Some(layout)))
   ```

5. Optional: add a [content column](#content-column) or an
   [inspector](#inspector).

`Sidebar`, `SidebarItem` and `SidebarSection` come from `bk::sidebar`;
`SplitView`, `SidebarToggle` and `SidebarLayout` from `bk::views::split`; the
rest is in the prelude. Every component here takes `.key(key)`, Freya's diff key.

## Sidebar content

### `Sidebar`

The column of navigation rows, in a [`ScrollView`](05-controls.md), with the
accessibility role of navigation.

| Method | Default | Effect |
|---|---|---|
| `Sidebar::new()` | — | An empty sidebar |
| `.child(view)`, `.children(views)` | — | Adds rows: items, sections, an account or any view |
| `.searchable(view)` | none | Pins `view`, a search field, below the traffic lights; the rows that scroll past it fade away behind it. A `SearchField` in it takes `SEARCH_FIELD.sidebar`, System Settings' own magnifier and text positions, and stands on its own regular [glass](#glass) |
| `.traffic_lights(bool)` | `false` | Holds the window's traffic lights in the sidebar's top corner ([9](09-titlebars.md#window-designs)); the first row starts below them |
| `.style(f)` | Tengen | A `SidebarStyle` ([Style](#style)) |

The sidebar is flat and full height: it starts at the window's left edge, with
no inset, corner, rim or line. Only its fill (`SidebarStyle::background`) sets
it apart from the detail. The unified bar ([9](09-titlebars.md)) runs over the
detail only. The strip above the first row moves the window when dragged.
With `.traffic_lights(true)` the rows scroll on under that strip, as Finder's,
and a soft scroll edge ([15](15-backdrops-and-media.md)) blurs them away there
over `SCROLL_EDGE.pocket_ramp`; the scroll bar lies on the sidebar's edge and
starts below the strip, as AppKit's.
Under Reduce Transparency, or without a compositor's scroll edge, the strip
stays solid and the rows stop below it. With a `.searchable` field nothing
scrolls under the strip: as in macOS 27 System Settings, the rows fade over the
`SIDEBAR_SEARCH_EDGE.ramp` above the field's foot, so a row's edge still shows
beside the field's round corners, and what is left of them shows blurred
through the field. Under Reduce Transparency
the sidebar's line (`GLASS_SIDEBAR_REDUCED_LINE_*`, full width) lies
`SidebarStyle::search_gap` below the field and the rows stop there, at rest and
scrolled.

| Part | Token |
|---|---|
| Width | `SIDEBAR.width` |
| Under the `.searchable` field | `SidebarStyle::search_gap`, Tengen: `SETTINGS.sidebar_search_gap` |
| Row | `SIDEBAR.item_height`, by Sidebar icon size `SIDEBAR_ROW_HEIGHTS`; the selection is inset `SIDEBAR.padding_x` on each side |
| Symbol, tile or image | `SIDEBAR.app_icon`, by Sidebar icon size `SIDEBAR_ICON_WIDTHS`: the labels after them start together at 42, 46 or 48 |
| Label inset | `SIDEBAR.item_padding_x` before a symbol, `SIDEBAR.item_text_padding_x` before a label without one |
| Section header | `SIDEBAR.section_height`, `SIDEBAR.section_margin_bottom` between sections |
| Gray selection over glass | `SIDEBAR_GLASS_SELECTION_LIGHT` and `_DARK`, a veil the glass shows through; over a flat sidebar it stays opaque |

#### Glass

The app does nothing to get the glass ([ADR 0091](../decisions.md#0091--the-compositor-composes-every-blur-and-glass)):

- **Compositor with `limitless_effects_v1` (Malaysia):** the kit leaves the
  sidebar transparent and declares a `behind_window` panel of the `sidebar`
  material ([18](18-platform.md#wayland-protocols)), again whenever its area
  changes. The compositor draws the material and the rim. With Reduce
  Transparency it draws the material's solid (`COMPOSITOR_DRAWS_REDUCED`).
- **macOS:** the panel is AppKit's sidebar, the glass of SwiftUI's
  `NavigationSplitView` ([15](15-backdrops-and-media.md#on-macos)); the kit
  draws the rows in a layer above it.
- **Otherwise** (another compositor, over a [`Backdrop`](15-backdrops-and-media.md),
  the accent as window color, or macOS with Reduce Transparency): the sidebar
  paints its own solid fill.

The `.searchable` field is a glass of its own on the sidebar's, as SwiftUI's
`.searchable(placement: .sidebar)`: the kit declares it where the platform
draws glass and paints the field's fill elsewhere. A `SearchField` in the
content has no glass, as in SwiftUI.

`WindowGlass::new(content)` makes a window without a sidebar one material, as
Finder's Quick Look panel: one panel with the window's corner. Without
compositor glass it paints `surfaces.window`.

#### Style

`Sidebar`, `SidebarItem`, `SidebarSection`, `SidebarAccount` and `SymbolTile`
take `.style(f)` with a `SidebarStyle`, `SidebarItemStyle`,
`SidebarSectionStyle`, `SidebarAccountStyle` and `SymbolTileStyle`. The fields
are in [`styles/sidebar.rs`](../../crates/bk/src/styles/sidebar.rs) and its
siblings `sidebar_item.rs`, `sidebar_section.rs`, `sidebar_account.rs` and
`symbol_tile.rs`.

```rust
Theme::tengen().style(|s: SidebarItemStyle| SidebarItemStyle {
    shape: Shape::Capsule,
    ..s
})
```

### `SidebarItem`

A row with an optional symbol and a one-line label that truncates with "…";
with a subtitle both lines wrap.

| Method | Default | Effect |
|---|---|---|
| `SidebarItem::new(label)` | — | A row with that text. Selected, a row with a symbol turns `SIDEBAR.item_label_selected_weight`, as SwiftUI's `Label` |
| `.symbol(Symbol)` | none | A bare glyph in the accent before the label |
| `.symbol_tile(Symbol, tint)` | none | A [`SymbolTile`](#symboltile) of color `tint` before the label, as System Settings |
| `.image(Image)` | none | SwiftUI's `Label` with an image as its icon, such as an app's icon, `SidebarItemStyle::tile_size` wide |
| `.title(\|\| view)` | the label's text | SwiftUI's `Label { title } icon:`: the view draws in place of the text, in the row's font and ink; the row takes its height plus `SIDEBAR.item_subtitle_padding_y` above and below, and the label stays the accessible name |
| `.subtitle(text)` | none | A second line in the secondary label color; the row grows by `SIDEBAR.item_subtitle_padding_y` above and below and the symbol aligns with the first line, as a System Settings search result |
| `.tag(selection, value)` | not selected | Selected while `selection`, a `State<T>` or a [`Binding`](16-swiftui-to-the-kit.md#state-and-bindings), holds `value`; a press stores `value` (SwiftUI's `List(selection:)` with `.tag`) |
| `.badge(count)` | none | SwiftUI's `.badge`: a count in a gray capsule at the row's end; its ink fades in an inactive window |
| `.on_eject(\|_\| ..)` | none | Finder's eject button (`Symbol::EjectFill`, `SIDEBAR.item_eject_glyph`) at the row's end; a press runs the callback, not the row's |
| `.drop_destination(\|paths: Vec<PathBuf>\| ..)` | none | SwiftUI's `dropDestination`: files dropped on the row reach the callback. A drag held over the row selects it after `DRAG.spring_delay_ms`, as Finder's spring-loaded sidebar |
| `.draggable(\|\| payload, \|end: DragEnd\| ..)` | none | SwiftUI's `.draggable`: the row drags out the payload as a reference, and the callback hears how the drag ended ([`DragEnd`](05-controls.md#drag-source)) |
| `.emphasized(bool)` | `true` | With `false` the selection is gray and a symbol keeps its tint. Inside a `Sidebar` the selection is gray while the keyboard focus is outside it, as in AppKit; `sidebar::is_emphasized()` says which, for what an app draws on the row itself |
| `.style(f)` | Tengen | A `SidebarItemStyle` |

A press stores the tag, then closes the sidebar if it floats over the detail
([Narrow windows](#narrow-windows)). With the keyboard focus on a row, ↑ and ↓
select the row above or below it, across sections, and Home and End the first
and the last; Tab stops at each row. Under `.disabled(true)` a row, a section's
title and an account keep their place and take no press, key or drop. The selected row has the accent fill with
white text; hover changes nothing; an inactive window turns the selection gray.
What an app draws on the row asks `sidebar::is_emphasized()`
([`sidebar_badge.rs`](../../crates/bk/examples/sidebar_badge.rs)):

![A sidebar whose dots are blue, and white on the selected row](assets/pieces/sidebar-badge.png)

### `SidebarSection`

A titled group of rows. A press on the title folds or unfolds it on
`SidebarSectionStyle::animation` ([14](14-animations.md#what-animates-in-the-kit));
a chevron shows on hover or with the keyboard focus. The rows of a folded
section are not mounted: they take no focus and a screen reader skips them.

| Method | Effect |
|---|---|
| `SidebarSection::new(title)` | A section with that title |
| `.child(view)`, `.children(views)` | Adds rows |
| `.on_insert(\|(index, paths)\| ..)` | SwiftUI's `onInsert`: files dropped between rows reach the callback with the index they land before, marked by a `SIDEBAR_INSERTION_LINE` accent line. The rows of the section share one height. Over a row's middle half the row's own `drop_destination` takes the drop |
| `.is_expanded(State<bool>)` | SwiftUI's `Section(isExpanded:)`: the state folds and opens it. Without it the section starts open and keeps its own state |
| `.style(f)` | A `SidebarSectionStyle` |

### `SidebarAccount`

The account row at the top of a sidebar: an avatar with the initials, the name
in bold and a detail line. `.picture(Option<Bytes>)` draws the bytes of a
picture file in the avatar instead of the initials. `.tag(selection, value)`
makes it a row to press and focus, selected while `selection` holds `value`, as
`SidebarItem`'s; without it the row reports nothing. `.emphasized(bool)` is
`SidebarItem`'s and `.style(f)` takes a `SidebarAccountStyle`.

```rust
SidebarAccount::new("JA", "Jane Appleseed", "Local account")
```

### `SymbolTile`

`SymbolTile::new(glyph, tint)` draws the square tile of a sidebar item:
`SIDEBAR.app_icon` wide, radius `SIDEBAR.item_tile_radius`, a plate in the
user's icon style ([app icons](04-appearance-and-tokens.md#app-icons),
`ctappearance::icon_plate::tile`). The plate ramps around `tint` from a lighter
top to a darker bottom, with a light on its top and bottom edges and a soft
shadow under it, as System Settings draws it
([measures](../research/macos-icons.md#23-system-settings)); a `tint` near
black takes a ring instead. The glyph is drawn about the tile's centre at the
size System Settings gives that symbol on a tile
([sizes](../research/macos-icons.md#23-system-settings)), 1 for a symbol not
measured there. The glyph is `Resolved::on_accent`; with dark icons
the plate is near black and the glyph `tint`. `.rim(color)` adds a 1 px inner border and `.style(f)` takes a
`SymbolTileStyle`; both rebuild the tile, so call them right after `new`. It is
a rect and takes Freya's layout and style methods.

### `SidebarControl`

`sidebar_control() -> Option<SidebarControl>` gives any view inside a
`SplitView` a handle on its sidebar; outside one it returns `None`.

| Method | Returns or does |
|---|---|
| `.toggle()` | Shows the sidebar if it is hidden, hides it if it is shown |
| `.dismiss()` | Hides it only if it floats over the detail |
| `.occupied()` | The width the docked sidebar takes now, animated; `0.0` while it floats |
| `.settled()` | `true` when it is shown and fully open |

```rust
if let Some(control) = sidebar_control() {
    control.toggle();
}
```

## Split view

### `SplitView`

SwiftUI's `NavigationSplitView`: the sidebar on the left, an optional content
column, the detail, and an optional inspector on the right. It paints the
window background.

| Method | Default | Effect |
|---|---|---|
| `SplitView::new(sidebar, detail)` | — | Both panes |
| `.content(view)` | none | A [content column](#content-column) |
| `.sidebar_width(f32)` | `SPLIT_VIEW.sidebar_width` | Width on the first render, clamped to the range; after it the user owns the width |
| `.sidebar_visible(bool)` | `true` | Visibility on the first render; a new value shows or hides the sidebar at once, or on `SplitViewStyle::animation` when set inside `with_animation`, as SwiftUI's `columnVisibility` |
| `.sidebar_range(min, max)` | `SPLIT_VIEW.sidebar_min`, no maximum | Width limits; a new range clamps the current width |
| `.resizable(bool)` | `true` | With `false` there is no grip |
| `.sidebar_toggle_trailing(bool)` | `false` | With `true`, [`SidebarToggle`](#hiding-sidebartoggle-and-toggle_sidebar) stands at the sidebar's trailing edge while it shows |
| `.narrow_sidebar(NarrowSidebar)` | `Push` | See [Narrow windows](#narrow-windows) |
| `.inspector(view, presented)` | none | See [Inspector](#inspector) |
| `.inspector_column_width(min, max, width)` | fixed | See [Inspector](#inspector) |
| `.automatically_adjusts_safe_area_insets(bool)` | `false` | See [Inspector](#inspector) |
| `.background_extension(view)` | none | See [Background extension](#background-extension) |
| `.on_layout(callback)` | none | Reports [`SidebarLayout`](#sidebarlayout) |
| `.style(f)` | Tengen | A `SplitViewStyle`: inspector width, grip, background, scrim, inspector line and animations ([`styles/split_view.rs`](../../crates/bk/src/styles/split_view.rs)) |

### Resizing

The grip is a `SPLIT_VIEW.grip` strip on the sidebar's right edge, present with
`.resizable(true)` while the sidebar is fully open.

1. Over the grip the cursor turns `col-resize`; nothing else changes.
2. A drag moves the width 1:1 within the range. Below half the minimum the
   sidebar hides; above it, it shows again.
3. A double click sets the minimum width.
4. Tab focuses the grip, which shows a `SPLIT_VIEW.grip_line` accent line;
   ← and → change the width by `SPLIT_VIEW.key_step`.
5. On release, `on_layout` receives the new width.

### Hiding: `SidebarToggle` and `TOGGLE_SIDEBAR`

`SidebarToggle` is an icon button with `Symbol::SidebarLeft` on a `ToolGroup`
platter that calls `SidebarControl::toggle`; it takes `IconButtonStyle` and is
disabled outside a `SplitView`. The unified `Titlebar` puts it in its left zone;
`.left(view)` replaces it. It sits after the traffic lights, over the sidebar
while it shows, as `NavigationSplitView`'s on macOS 27. With
`SplitView::sidebar_toggle_trailing(true)` it stands `SIDEBAR.toggle_end_inset`
from the shown sidebar's trailing edge and goes back after the lights as the
sidebar folds, as Print Center's on macOS 27.3.

`TOGGLE_SIDEBAR` is the [`Action`](13-app.md#actions-and-shortcuts)
`toggle-sidebar`, Ctrl+Alt+S. `SplitView` answers the shortcut itself; add the
action to a menu to show it there. A toggle animates on
`SplitViewStyle::animation`; inside `with_animation(Animation::None, ..)` it is
instant.

### Narrow windows

`NarrowSidebar` sets what the sidebar does when the window is narrower than
`SPLIT_VIEW.collapse_below`:

| Variant | The sidebar |
|---|---|
| `Push` (default) | Stays docked and narrows the detail, as `NavigationSplitView` on macOS |
| `Overlay` | Hides by itself. `SidebarToggle` or Ctrl+Alt+S opens it floating over the detail, above the `Palette::scrim` veil; a click on the veil, Escape or a press on an item closes it. When the window widens again it comes back docked, as [`AdwOverlaySplitView`](https://gnome.pages.gitlab.gnome.org/libadwaita/doc/1.4/class.OverlaySplitView.html) without `pin-sidebar` |

The window never gets narrower than the docked sidebar plus
`SPLIT_VIEW.detail_min` plus a presented inspector, nor than its scene's
`min_size`: `SplitView` raises the window's minimum width as panes show, and
widens a window too narrow for a pane that opens, as Finder.

### `SidebarLayout`

`SidebarLayout { width: f32, visible: bool }` is what `on_layout` reports when
the width or the visibility changes, never during a drag. It is `Serialize` and
`Deserialize`. A sidebar that hid by itself in a narrow window counts as
visible.

### Content column

`.content(view)` is the middle column of
`NavigationSplitView(sidebar:content:detail:)`; the recipe is
[`three_columns.rs`](../../crates/bk/examples/three_columns.rs).

- It starts `SPLIT_VIEW.content_width` wide and has the sidebar's grip, keys and
  limits (`.sidebar_range`, `.resizable`). A 1 px line divides it from the
  detail.
- It never hides, as SwiftUI's `doubleColumn`; `on_layout` does not report it.
- The detail's `Titlebar` runs over it. Its first `List` or `Table` takes the
  keyboard focus at launch, as AppKit's first responder.

### Inspector

`.inspector(view, presented)` adds a `SPLIT_VIEW.inspector` wide right pane after
a 1 px line, SwiftUI's `.inspector(isPresented:content:)`. Changing `presented`
opens or closes it on `SplitViewStyle::animation`. On a view without a sidebar,
the `.inspector(view, presented)` modifier of `ViewModifiers` builds that
`SplitView` itself.

`.inspector_column_width(min, max, width)` is SwiftUI's
`inspectorColumnWidth(min:ideal:max:)` with the ideal in a `State<f32>` the app
keeps. A grip at the pane's leading edge drags it between `min` and `max`; the
arrows step it by `SPLIT_VIEW.key_step`. The pane leaves the detail at least
`SPLIT_VIEW.inspector_detail_min`: a narrower window narrows the pane first,
down to `min`. A pane dragged far below `min` does not collapse.

`.automatically_adjusts_safe_area_insets(true)` is AppKit's
`NSSplitViewItem.automaticallyAdjustsSafeAreaInsets`. The detail lays out under
the inspector and gets its width as `SafeAreaInsets.trailing`: scroll bars,
`Table` columns, `CollectionView` grids and a bottom `safe_area_bar`, with its
edge and fill, stay clear of it. The pane shows the content under it through
`MATERIAL_INSPECTOR_BLUR`, `MATERIAL_INSPECTOR_SATURATION` and
`MATERIAL_INSPECTOR_TINT_LIGHT` or `_DARK`; on Linux the compositor draws the
effects protocol's `inspector` material instead
([15](15-backdrops-and-media.md)).

The inspector starts below the bar and its tab bar, and both run over it to
the window's edge, as Finder's preview pane under its tabs. A `Form` in it is inset `SPLIT_VIEW.inspector_form_padding`, with
`LIST_GROUP.inspector_card` cards and headers `SPLIT_VIEW.inspector_header_gap`
above them. Where the sidebar is AppKit's glass, the inspector is the same
split-item glass, with its view and line in a layer above it; elsewhere it is
the window background.

### Background extension

`.background_extension(view)` paints `view` under the docked sidebar, as
`.backgroundExtensionEffect()`. The view is laid out as wide as the detail and
its first pixel column is stretched to the window's edge, where Apple mirrors
the view. It is not drawn while the sidebar floats. Under AppKit's glass panes
the glass shows it, and its last column also stretches under an open inspector.

Next: [11. Views](11-views.md).
