# 9. Titlebars

**Goal:** give a window the title bar of a SwiftUI window design, in every
window state.
**Scope:** `Titlebar`, its toolbar items, `TrafficLights`, and the bar on
macOS, on Linux and in Malaysia's focus mode. `WindowStyle` and the window
state are in [8. Windows](08-windows.md), the sidebar in
[10](10-sidebar.md). To port a Mac design step by step, read
[Hidden and transparent title bars](hidden-title-bars.md).
**Reader:** anyone who designs the window of an app.
**Input:** a window opened with `Application` ([8](08-windows.md#running-a-window)).
**Output:** a window whose bar matches its SwiftUI twin.

## Steps

1. Pick the design in [Window designs](#window-designs). `WindowStyle::TitleBar`,
   the default, needs nothing more.
2. For any other design, open the window as `WindowStyle::HiddenTitleBar` and
   put a [`Titlebar`](#titlebar) at the top of the root view, with its
   [toolbar items](#toolbar-items).
   Do not forget `HiddenTitleBar`: with the default style the window has a bar of its
   own too. The two bars write the same height, so the content jumps when the title
   changes, and a click can fall on another row.
3. Choose the bar with `.toolbar_style(..)` and `.shows_title(..)`.
4. With a sidebar, pass `.with_sidebar(true)` and `Sidebar::traffic_lights(true)`
   ([10](10-sidebar.md)).

## Window designs

Each SwiftUI design has one kit form. The program that opens every one is
[`window_designs.rs`](../../crates/bk/examples/window_designs.rs)
([example](examples/windows.md#see-every-kind-of-window)).
Each was compared with its SwiftUI twin in every window state
([the comparison](../research/csd-window-designs.md#2-designs-against-states)).

| SwiftUI | Kit | Bar height |
|---|---|---|
| `.windowStyle(.titleBar)` | `WindowStyle::TitleBar`, no `Titlebar` | AppKit's, `TITLEBAR.thickness` |
| `.windowStyle(.hiddenTitleBar)`, no toolbar | `HiddenTitleBar`, no `Titlebar` | None: the lights over the content |
| `.hiddenTitleBar` and `.ignoresSafeArea()` | `HiddenTitleBar`, a clear `Titlebar` over the content ([full-size content](hidden-title-bars.md#full-size-content)) | None |
| `titlebarAppearsTransparent`, title shown | `HiddenTitleBar`, `Titlebar::new()` with no items and `.toolbar_background_visibility(Hidden)` | `TITLEBAR.thickness`, clear |
| `.toolbar { }`, `.unified` | `HiddenTitleBar`, `Titlebar` with items or `.toolbar_style(Unified)` | `SETTINGS.toolbar_height` |
| `.unified(showsTitle: false)` | `Unified` and `.shows_title(false)` | `SETTINGS.toolbar_height` |
| `.unifiedCompact` | `.toolbar_style(UnifiedCompact)` | `TITLEBAR_CLIENT_HEIGHT` |
| `.unifiedCompact(showsTitle: false)` | `UnifiedCompact` and `.shows_title(false)` | `TITLEBAR_CLIENT_HEIGHT` |
| `.expanded` | `.toolbar_style(Expanded)` | `TITLEBAR_EXPANDED_TITLE_HEIGHT` over `TITLEBAR_CLIENT_HEIGHT` |
| `Settings { TabView { } }` (AppKit's `.preference`) | `.toolbar_style(Preference)`, or a `TabView` with `TabViewStyle::toolbar()` ([11](11-views.md#style)) | `TITLEBAR.thickness` over `TITLEBAR_PREFERENCE_TOOLBAR_HEIGHT` |
| `NavigationSplitView` with a `.toolbar` | `SplitView`, `Sidebar::traffic_lights(true)`, `Titlebar::with_sidebar(true)` | `SETTINGS.toolbar_height` over the detail |
| `UtilityWindow`, `NSPanel` `.hudWindow` | [`UtilityWindow`](08-windows.md#utility-windows), [`hud(true)`](08-windows.md#hud-windows) | `TITLEBAR_UTILITY_HEIGHT`, or close-only `TITLEBAR.thickness` |
| `.windowStyle(.plain)` | `WindowStyle::Borderless` | None, and no lights |
| `.windowToolbarFullScreenVisibility(.onHover)` | `window_toolbar_full_screen_visibility(OnHover)` | As windowed; none at rest in full screen ([`OnHover`](#onhover)) |

`WindowStyle::Plain` is no SwiftUI design: a borderless frame drawn as on
Linux, with the kit's own lights ([8](08-windows.md#window-style)).

### Each design and its code

Each picture is its program on Malaysia, in Light
([where the images come from](assets/README.md)). The base is the unified
window; each design changes only the lines shown:

```rust
Application::new("com.example.window_designs")
    .window("Hello", || {
        rect()
            .expanded()
            .child(
                Titlebar::new()
                    .toolbar_style(WindowToolbarStyle::Unified)
                    .toolbar(ToolbarItem::new(
                        ToolbarItemPlacement::PrimaryAction,
                        ToolGroup::new().child(IconButton::new(Symbol::Plus, "Add")),
                    )),
            )
            .child(
                rect()
                    .expanded()
                    .center()
                    .child(Text::new("Hello, World").font(TITLE)),
            )
    })
    .options(|window| {
        window
            .size((480, 300))
            .window_style(WindowStyle::HiddenTitleBar)
    })
    .run()
```

#### Title bar

![A window with the kit's title bar](assets/window-designs/title-bar.webp)

`cargo run -p bk --example window_designs -- title-bar`

Drop the `Titlebar` and the `.window_style(..)` line. On Linux `Application`
draws the titled bar unless the compositor does.

```rust
.options(|window| window.size((480, 300)))
```

A `Titlebar` with no items draws the same bar in a `HiddenTitleBar` window;
hide its background for AppKit's `titlebarAppearsTransparent`
([`document_window.rs`](../../crates/bk/examples/document_window.rs)):

```rust
Titlebar::new().toolbar_background_visibility(Visibility::Hidden)
```

#### Hidden title bar

![A window with no bar](assets/window-designs/hidden-title-bar.webp)

`cargo run -p bk --example window_designs -- hidden-title-bar`

Drop the `Titlebar` and keep `HiddenTitleBar`. On Linux an `Application`
draws the kit's lights at the titled bar's place, in a `TITLEBAR.thickness`
strip that moves the window, until a `Titlebar` or a sidebar takes the top.

#### Unified

![A bar with the title at the start and a toolbar item](assets/window-designs/unified.webp)

`cargo run -p bk --example window_designs`

The base as it is.

#### Unified without a title

![A bar whose item follows the lights](assets/window-designs/unified-no-title.webp)

`cargo run -p bk --example window_designs -- unified-no-title`

```rust
Titlebar::new()
    .toolbar_style(WindowToolbarStyle::Unified)
    .shows_title(false)
```

#### Compact

![A compact bar with the title at the start](assets/window-designs/compact.webp)

`cargo run -p bk --example window_designs -- compact`

```rust
Titlebar::new().toolbar_style(WindowToolbarStyle::UnifiedCompact)
```

#### Compact without a title

![A compact bar whose item follows the lights](assets/window-designs/compact-no-title.webp)

`cargo run -p bk --example window_designs -- compact-no-title`

```rust
Titlebar::new()
    .toolbar_style(WindowToolbarStyle::UnifiedCompact)
    .shows_title(false)
```

#### Expanded

![A title row over a toolbar row](assets/window-designs/expanded.webp)

`cargo run -p bk --example window_designs -- expanded`

```rust
Titlebar::new().toolbar_style(WindowToolbarStyle::Expanded)
```

#### Sidebar

![A sidebar that holds the lights, beside the bar over the detail](assets/window-designs/sidebar.webp)

`cargo run -p bk --example notes_sidebar`

The root view is a `SplitView`; the sidebar takes the lights and the
`Titlebar` sits over the detail:

```rust
SplitView::new(
    Sidebar::new()
        .traffic_lights(true)
        .child(SidebarItem::new("All Notes").symbol(Symbol::DocText)),
    rect()
        .expanded()
        .direction(Direction::Vertical)
        .child(Titlebar::new().title("Notes").with_sidebar(true))
        .child(detail),
)
.sidebar_width(220.0)
```

#### On hover

`cargo run -p bk --example window_designs -- on-hover`

Windowed it is the unified design. Add the option:

```rust
.options(|window| {
    window
        .size((480, 300))
        .window_style(WindowStyle::HiddenTitleBar)
        .window_toolbar_full_screen_visibility(WindowToolbarFullScreenVisibility::OnHover)
})
```

## Titlebar

`Titlebar` (`bk::titlebar`, in the prelude) is the bar the kit draws: the
traffic lights or room for the native ones, a left item, the toolbar items and
the title.

| Method | Default | Effect |
|---|---|---|
| `Titlebar::new()` | — | A bar that reads the title and state from `WindowControls` |
| `.title(text)` | the window title | The title shown, which also becomes the window's title, as SwiftUI's `navigationTitle` |
| `.subtitle(text)` | none | SwiftUI's `navigationSubtitle`: a unified bar sets the title in `TOOLBAR_TITLE_SUBTITLED` over the subtitle in `SUBHEADLINE`; an expanded bar reads "title – subtitle" |
| `.shows_title(bool)` | `true` | `false` drops the title and lays the trailing items after the lights |
| `.toolbar(content)` | none | Adds one `ToolbarItem` or `ToolbarSpacer` ([Toolbar items](#toolbar-items)) |
| `.toolbar_style(WindowToolbarStyle)` | `Unified` with a sidebar, a `.left` view or items; else the titled bar | `Unified`, `UnifiedCompact`, `Expanded` or AppKit's `Preference`. In a `HiddenTitleBar` window it also moves the native lights ([8](08-windows.md#window-style)) |
| `.with_sidebar(bool)` | `false` | Aligns the bar with a sidebar: the title at the start of the detail, the lights in the sidebar |
| `.left(view)` | the `SidebarToggle` under a `SplitView` | Items before the navigation items |
| `.title_menu(items, on_activate)` | none | The menu of a secondary click or a Command click on the title, as Finder's path menu |
| `.title_icon(icon)` | none | An icon `SPACE_1` before the title while the pointer is over it, as AppKit's proxy icon |
| `.title_draggable(\|\| payload)` | none | The title icon drags `payload` instead of moving the window |
| `.title_drop_destination(\|paths\| ..)` | none | Takes files dropped on the title |
| `.toolbar_removing(ToolbarDefaultItemKind::SidebarToggle)` | the toggle shows | SwiftUI's `toolbar(removing: .sidebarToggle)` |
| `.spacing(px)` | 0; `SETTINGS.toolbar_gap` beside a sidebar | Gap between the bar's items; beside a sidebar, the gap before the title |
| `.close_only(bool)` | `false` | A clear `TITLEBAR.thickness` bar where only close works, for dialogs and panels |
| `.hairline(bool)` | `false`; beside a sidebar, a titled bar with no toolbar items draws it and a hard scroll edge, as SwiftUI's split view on macOS 27 | Draws `TitlebarStyle::line()` under the bar, as `NSTitlebarSeparatorStyle.line` |
| `.toolbar_background_visibility(Visibility)` | `Automatic` | `Hidden` leaves no fill and no hairline, as `.toolbarBackgroundVisibility(.hidden, for: .windowToolbar)` |
| `.toolbar_id(id)` | none | Lets the user [change the bar](#display-modes-and-the-context-menu) |
| `.toolbar_allowed_items(ids)` | every item with an id | The cells of [Customize Toolbar](#customize-toolbar) |
| `Titlebar::preview(status, title, fixed)` | — | The bar for a given `WindowStatus` without a window, for previews and tests |

`Visibility` is in the prelude.

Layout:

- **Unified:** the title `SETTINGS.toolbar_lights_gap` after the lights in
  `TOOLBAR_TITLE`. The first item starts `TITLEBAR_TOOLBAR_START.unified`
  after the lights, and the title follows it `SETTINGS.toolbar_gap` later.
- **Titled** (no items, no `.toolbar_style`): AppKit's titled bar, the title
  `TITLEBAR_EXPANDED_TITLE_GAP` after the lights in the `row_title` ink.
- **Compact:** the title in `TITLEBAR.font` at
  `TITLEBAR_TOOLBAR_START.compact` after the lights.
- **Expanded:** a title row in `row_title` ink over a toolbar row whose
  `Navigation` and `PrimaryAction` items sit together from
  `TITLEBAR_TOOLBAR_START.expanded`, `SETTINGS.toolbar_gap` apart, in a
  `TOOLGROUP.expanded_*` group, `TITLEBAR_EXPANDED_TOOLBAR_BOTTOM` above the
  row's bottom.
- **Preference:** the title centered over a row that centers the `Principal`
  items; other placements do not show, the separator shows at rest and only
  close works, as SwiftUI's `Settings`. On macOS AppKit draws the title row and
  the kit's row sits in a bottom titlebar accessory.
- **Beside a sidebar:** the title at the start of the detail in
  `TOOLBAR_TITLE`. The lights live in the sidebar and keep their place while
  it folds.
- A `.close_only(true)` bar centers its title, and every bar centers a
  `Principal` item on the window. `TitlebarStyle::title_alignment` overrides
  the title's place on the titled, compact and close-only bars.
- A press on the bar, not on one of its items, moves the window; a double
  click does what `double_click_titlebar` says ([Color](#color)).
- Beside a sidebar, over a view that scrolls and has not scrolled yet, the
  band and line of scrolled content fade in over `SCROLL_POCKET_HOVER_IN_MS`
  while the pointer is over the bar, buttons included, of an active window, and
  out over `SCROLL_POCKET_HOVER_OUT_MS` when it leaves. The sidebar's top and a
  bar over still content do not react, as AppKit's scroll pocket
  ([measured](../research/macos-liquid-glass.md#inventory-scroll-edge-effect-under-the-bars)).
- Under a system title bar (`DecorationResponse::Server`) the bar takes no
  space, its items do not show, and the kit warns once in the log.

### Toolbar items

`.toolbar(content)` is SwiftUI's `.toolbar { }`: it takes a
`ToolbarItem::new(placement, view)` or a `ToolbarSpacer` (`bk::toolbar`,
in the prelude). Items keep the order of the calls. Adjacent items whose view
is a bare `IconButton` or `MenuButton` share one `ToolGroup` glass; a spacer or
another view starts a new one. A bar with items is unified.

```rust
Titlebar::new()
    .toolbar(ToolbarItem::new(ToolbarItemPlacement::Navigation, back_and_forward))
    .toolbar(ToolbarItem::new(ToolbarItemPlacement::Principal, Text::new(page)))
    .toolbar(ToolbarSpacer::flexible())
    .toolbar(ToolbarItem::new(ToolbarItemPlacement::PrimaryAction, new_button))
```

The example is [`toolbar_items.rs`](../../crates/bk/examples/toolbar_items.rs).

| `ToolbarItemPlacement` | Where it goes |
|---|---|
| `Navigation` | The left zone, after the sidebar toggle |
| `Principal`, `Status` | The title's place, centered on the window |
| `PrimaryAction` | The right zone |
| `Automatic` | The right zone; before a flexible spacer, the left zone |

The placements follow SwiftUI on macOS, where `.primaryAction` trails even
though Apple's page says "leading edge".

- `ToolbarSpacer::flexible()` ends the left side. `ToolbarSpacer::fixed()`
  only ends the glass group, adding no width.
- Items in a zone are `SETTINGS.toolbar_item_gap` apart; the bar's ends keep
  `sidebar_padding_x`. A `.left` view comes first and replaces the sidebar
  toggle.
- `ToolbarItem::help(text)` is `NSToolbarItem.toolTip`.
- On toolbar glass an `IconButton` lights SwiftUI's `TOOLBAR_ITEM_HIGHLIGHT`
  circle under the pointer and a press. An app styled as AppKit sets
  `Theme::tengen().style(IconButtonStyle::bordered)` on its `Application`
  for Finder's `TOOLBAR_ITEM_HIGHLIGHT_BORDERED` capsule, and
  `.style(MenuButtonStyle::bordered)` for its menus'
  `TOOLBAR_MENU_ITEM_HIGHLIGHT_BORDERED` disc. A `MenuButton` keeps its
  pressed look while its menu is open, as AppKit's.
- `ToolbarItem::group_style(restyle)` restyles the shared glass of adjacent
  bare buttons, as `ToolGroup::style`; the first member's restyle wins.
- A glass edge moves on `GLASS_TOOLGROUP_MORPH_MS` and `_BOUNCE` when its
  group gains or loses a member, and the «»» capsule splits off the Search
  circle on `GLASS_OVERFLOW_EDGE_MS` and `_BOUNCE` while its glyph grows on
  `GLASS_OVERFLOW_GLYPH_SCALE_CURVE` and slides `GLASS_OVERFLOW_GLYPH_SLIDE`
  into place. While the search field opens, the item that leaves for it
  keeps the room the field does not need yet, so its glass and glyph shrink
  into the field; while it closes, items grow back the same way and their
  glyphs fade in over `GLASS_TOOLGROUP_RETURN_GLYPH_MS`. Otherwise items
  come and go in one frame, as Finder's
  ([micro-animations.md §1, §5](https://github.com/ES-MRT/fushi/blob/main/docs/finder-behavior/micro-animations.md)).
- `.shared_background_visibility(Visibility::Hidden)` draws one item without
  the toolbar glass, apart from its neighbours, as Quick Look's bar.
- A secondary click on an item with an id adds Remove Item above the bar's
  menu.

**Overflow.** `ToolbarItem::menu_form(rows, on_activate)` (AppKit's
`menuFormRepresentation`) lets an item leave a unified bar whose title would
get narrower than `TITLEBAR_TITLE_MIN_WIDTH`:

1. Items leave from the right, one per layout pass; a «»» `MenuButton` in a
   glass circle takes the first one's place and lists their rows in toolbar
   order.
2. Items that share a glass leave one at a time. `Navigation` items leave
   last; then the title takes their place.
3. Items without a menu form and the `.left` view never leave. When nothing
   more can leave, the title shrinks to 0 and the trailing items run past the
   bar's end, never over the sidebar or the lights.
4. An item comes back when it fits again.

**Collapsed forms.** `ToolbarItem::collapsed(view)` (`NSToolbarItemGroup`'s
collapsed representation) shows `view` while the title would keep less than
`TITLEBAR_TITLE_MIN_WIDTH` plus `TITLEBAR_TITLE_RESERVE`. Item frames reach
`TITLEBAR_ITEM_OUTSET` past their capsules, as Finder measures them.

**Search.** A collapsed `ToolbarSearch` stays open once the title keeps its
minimum, the reserve and the circle beside a `TOOLBAR_SEARCH_MIN_WIDTH` field,
then takes `TOOLBAR_SEARCH_SHARE` of each further point up to
`TOOLBAR_SEARCH_WIDTH`. Opened from its circle it grows to
`TOOLBAR_SEARCH_OPEN_WIDTH` and items overflow for it, each shrinking into the
field while it grows; an open field leaves only whole items. `fit_bar` in
`titlebar.rs` decides all of this in one pass. A hidden item comes back only
with an `item_gap` to spare, because a button frees more than its width and
the gap when it leaves its glass group; so the bar cannot oscillate.

### Style

`Titlebar::style` takes a `TitlebarStyle`: heights, paddings, background,
title color, font and position, and the hairline
([fields](../../crates/bk/src/styles/titlebar.rs)).

```rust
Titlebar::new().style(|s: TitlebarStyle| TitlebarStyle {
    title_font: HEADLINE,
    ..s
})
```

### Display modes and the context menu

With `Titlebar::toolbar_id(id)` (SwiftUI's `toolbar(id:)`), a secondary click
on the unified bar, or on the sidebar strip beside the lights, opens Finder's
menu: Icon and Text, Icon Only, Text Only, then Customize Toolbar…. The choice
is a `ToolbarDisplayMode` (`NSToolbar.DisplayMode`), saved in the app's
storage under `id`, as AppKit's `autosavesConfiguration`.

| Mode | What each item shows |
|---|---|
| `IconOnly` (default) | Its view |
| `IconAndLabel` | Its view on its own capsule with its label under it (`TOOLBAR_LABEL_SIZE`, `TOOLBAR_LABEL_GAP`); the bar is `TOOLBAR_ICON_AND_LABEL_HEIGHT` and the sidebar starts lower |
| `LabelOnly` | Its menu form's title on a `TOOLBAR_PILL_HEIGHT` glass pill that runs the action or opens the submenu |

The label is `ToolbarItem::label(text)`, else the menu form's title. A
`ToolbarSearch` uses its placeholder.

### Customize Toolbar

Customize Toolbar…, or `titlebar::run_customization_palette()` for a menu
command, opens Finder's palette under the bar. It holds:

- a cell per item with a `ToolbarItem::id(_)`, in the order of
  `toolbar_allowed_items` when given (the spaces are `ToolbarSpacer::SPACE`
  and `FLEXIBLE_SPACE`); an item in the bar shows at
  `TOOLBAR_PALETTE_IN_BAR_OPACITY` and `TOOLBAR_PALETTE_IN_BAR_LABEL_OPACITY`;
- Space and Flexible Space;
- the default set drawn as a bar, Show with the display mode, and OK.

Each cell shows the item's enabled view without glass on
`TOOLBAR_PALETTE_CELL_DARK` in Dark, with its label wrapped under it. Cells
fill rows `TOOLBAR_PALETTE_CELL_GAP` apart and `TOOLBAR_PALETTE_ITEMS_INSET`
in from the edges. The palette is `TOOLBAR_PALETTE_SHEET_WIDTH` wide and as
tall as its rows, on the popover material with `TOOLBAR_PALETTE_VEIL_DARK` in
Dark.

| Drag | Effect |
|---|---|
| A cell onto the bar | The bar parts where it would land; the drop inserts it |
| An entry along the bar | Moves it |
| An entry off the bar | Removes it |
| The default set onto the bar | Restores it |

| Key | Effect |
|---|---|
| ←, →, Home, End | Mark another cell, the default set after the last, or another entry of the bar |
| ↑, ↓ | Mark the bar's first entry, the palette's first cell |
| Space | Adds the marked cell's item at the bar's end, or removes it when the bar has it; on the default set, restores it |
| Option or Alt with ←, → | Moves the marked entry along the bar |
| Delete, Backspace | Removes the marked entry |
| Return, Escape | Closes the palette; Escape during a drag only cancels it |

These are the keys of ARIA's
[rearrangeable listbox](https://www.w3.org/WAI/ARIA/apg/patterns/listbox/examples/listbox-rearrangeable/).
The mark is the focus ring, and a screen reader hears its name. An assistive
press on a cell or on the default set does what Space does.

Spaces drag any number of times. Items without an id keep their place, ahead
of the arranged ones. `ToolbarItem::shows_by_default(false)` (SwiftUI's
`showsByDefault`) leaves an item out of the default set. The arrangement is
saved with the display mode.

The palette is a popup without a grab, with `PopupSpec::sheet`, so a drag that
starts in it carries on over the live bar. Meanwhile the window takes no other
input.

## On macOS: window, full screen and top edge

A `HiddenTitleBar` window keeps AppKit's frame, so AppKit gives it the native
lights, the wallpaper tint, the inactive look and the full-screen strip, as it
does a SwiftUI window. The kit draws only the rows AppKit does not.

### Windowed

- **Unified and compact.** Over still content the bar lies on AppKit's own
  title bar and separator; over a scroll view it has no line at rest.
- **Preference.** AppKit draws the bar over a pane whose scroll view starts at its foot too, as
  SwiftUI's `Settings`.
- **Expanded.** AppKit draws the title row and its separator; the kit draws
  the toolbar row.
- **Beside a sidebar.** The detail's bar is the window material under white at
  `TITLEBAR_SYSTEM_VEIL`, unless a scroll view reaches under it. Under Reduce
  Transparency it takes no veil, and over a scroll view the kit draws the line
  of AppKit's pocket, as it does under Malaysia.
- **Beside an inspector.** While the `SplitView`'s inspector is presented, the
  bar keeps its veil and a line at rest, over any content, as SwiftUI's
  `.inspector` and Finder's preview pane (macOS 27.3). On macOS the line stops
  at the pane, which draws its own.
- **Inactive.** AppKit grays the lights and dims the tint; the title takes the
  inactive ink.

### Full screen

The bar stays pinned at the top, and the window's empty `NSToolbar` shows
icons only, as in SwiftUI. Without lights the title and the first item start
`TITLEBAR_FULLSCREEN_START` from the edge. The expanded bar keeps a short
title row over its toolbar row. Beside a sidebar the detail's bar takes the
toolbar background. The content does not move.

With the pointer at the top edge, AppKit brings the menu bar down with a strip
that holds the lights. The kit hides AppKit's opaque fills of that strip,
which no public setting clears, and carries the title bar row into it in an
[`NSTitlebarAccessoryViewController`](https://developer.apple.com/documentation/appkit/nstitlebaraccessoryviewcontroller):
its glass controls ride beside the lights and take clicks, and a popover
opened from them follows the row. Under `Expanded` the toolbar row rides in a
row of its own under the lights. A `Sidebar` gets a soft blurred edge as deep
as the strip reaches.

### `OnHover`

`WindowToolbarFullScreenVisibility::OnHover` is AppKit's `.autoHideToolbar`.
In full screen there is no bar at rest: the content and the sidebar's rows
start at the top. At the top edge the row comes down with the menu bar over
the content, which does not move; the scroll pocket spans the window, and over
the detail the row lays the window color with a hard edge, as SwiftUI's.
Windowed it changes nothing.

## Traffic lights

Close, minimize and zoom, drawn as macOS 27 draws them
([measurement](../research/macos-control-metrics.md#traffic-lights-macos-27)).
`Titlebar` and `Sidebar::traffic_lights(true)` place them with
`TrafficLights::for_window(focused, fixed)`, wired to `WindowControls` and the
user's settings. With Option held, close and minimize act on every window of
the app. In a fixed-width window the zoom glyph is a plus and zooms to full
height. A `HiddenTitleBar` window shows AppKit's own lights instead. Use
`for_window` when a view covers the title bar ([What the app does](#what-the-app-does)).

In a bar the kit draws (Linux, `Plain`), the lights sit
`TITLEBAR.buttons.inset_compact` from the left on a `TITLEBAR_CLIENT_HEIGHT`
bar and `TITLEBAR.buttons.inset` on a `TITLEBAR.thickness` bar, centred
vertically. `ctappearance::traffic::inset(bar_height)` is that rule for the
`Titlebar` and the compositor alike. macOS's taller toolbar title bar has no
form in the kit ([macOS windows](../research/macos-windows.md)).

For a standalone set, `TrafficLights` (`bk::traffic`):

```rust
use bk::traffic::TrafficLights;
use ctdesign::ButtonKind;

TrafficLights::new()
    .focused(true)
    .on_action(|(kind, option_held): (ButtonKind, bool)| { /* Close, Minimize or Maximize */ })
```

| Method | Default | Effect |
|---|---|---|
| `.focused(bool)` | `true` | Unfocused lights are gray until the pointer hovers them |
| `.zoom_supported(bool)` | `true` | Without zoom the green light is gray, has no glyph and does nothing |
| `.fixed_width(bool)` | `false` | The zoom glyph is a plus |
| `.close_only(bool)` | `false` | Only close is colored and clickable |
| `.utility(bool)` | `false` | AppKit's utility window: the close button alone |
| `.fullscreen(bool)` | `false` | The full-screen [state](#states); `for_window` reads it |
| `.input(TrafficInput)` | — | Draws a fixed focus, hover or press state and ignores the pointer, for previews |
| `.on_action(f)` | — | Receives the `ButtonKind` pressed and whether Option was held |
| `.style(..)` | — | A `TrafficLightsStyle` ([fields](../../crates/bk/src/styles/traffic_lights.rs)) |

Each light is an accessible button named "Close", "Minimize" or "Zoom". The
lights that `for_window` places take the theme's style:

```rust
Theme::tengen().style(|s: TrafficLightsStyle| TrafficLightsStyle {
    spacing: 12.0,
    ..s
})
```

### States

| State | Look |
|---|---|
| Focused window | The lit discs, no glyph |
| Pointer over any light | The three discs with × − and the full-screen arrows (a plus in a fixed-width window) |
| Pressed | The light grows and brightens |
| Full screen | Minimize disabled; zoom shows its exit glyph, cross-faded in `TRAFFIC_GLYPH_FADE_MS` (none with Reduce Motion) |
| Unfocused window | Translucent gray discs tinted by what is behind them; the pointer lights them |
| Disabled | The unfocused gray, no glyph, no press |

With `differentiate_without_color` the glyphs show without the pointer.

### A panel's own buttons

A window with `WindowOptions::standard_window_buttons_hidden` can put
`WindowButton::close()` and `WindowButton::full_screen()` in its bar, as
Finder's Quick Look panel: gray `PANEL_WINDOW_BUTTON` discs with the light's
glyph cut out, which close the window or toggle full screen by themselves.

### Color

The appearance key `traffic_lights` (`standard`, `accent`, `wallpaper`) is in
[4](04-appearance-and-tokens.md#the-appearance-file). `standard` is the
measured look of each light in light, dark and Increase Contrast. `accent` and
`wallpaper` tone close and minimize with the accent (or the wallpaper's
dominant color) darkened by `TRAFFIC_CLOSE_MINIMIZE_DARKEN`, and zoom lightened
by `TRAFFIC_ZOOM_LIGHTEN`. `ctappearance::traffic::looks` takes the tone's hue,
keeps each stop's alpha, lightness and saturation, and keeps the glyph at 3:1
(WCAG 2.2, 1.4.11). The gray unfocused look does not change.

The behavior keys live in `~/.config/malaysia/window.domain`
([4](04-appearance-and-tokens.md#window-behavior)); the compositor's own title
bars use the same functions.

| `green_button` | Normal window | Fixed size |
|---|---|---|
| `focus` (default; alias `fullscreen`) | Full screen | Maximizes |
| `zoom` | Maximizes | Maximizes |
| `none` | Nothing; the light is gray and has no glyph | Nothing |

With `focus`, Option over the lights turns the green glyph into a plus that
zooms, as AppKit does.

| `double_click_titlebar` | Normal window | Fixed size |
|---|---|---|
| `zoom` (default), `fill` | Maximizes | Nothing |
| `minimize` | Minimizes | Minimizes |
| `none` | Nothing | Nothing |

A double click is two presses within `TITLEBAR_DOUBLE_CLICK.interval_ms` and
`slop`. `use_window_drag(fixed)` is the press handler that moves the window or
runs the double-click action; put it on your own draggable areas.

## Linux and Malaysia

On Linux the kit draws the whole bar and its lights. The designs keep their
layout; focus mode and the hidden bars follow Malaysia.

### Corner radius

The `Titlebar` declares its bar with `limitless_window_style_v1.set_bar`, and
Malaysia rounds the window with that bar's `WINDOW_CORNER` radius
([Malaysia ADR 0059](https://github.com/ES-MRT/malaysia/blob/main/docs/decisions.md)).
The app does nothing:

| `Titlebar` | `Bar` |
|---|---|
| In a panel (`UtilityWindow`) | `Utility` |
| Titled, `.close_only(true)`, HUD, `Expanded` or `Preference` | `Titlebar` |
| `Unified` | `Unified` |
| `UnifiedCompact` | `UnifiedCompact` |

`Bar` (`bk::platform`) names an AppKit window kind: `Titlebar` (no toolbar),
`UnifiedCompact`, `Unified` or `Utility`. macOS gives every kind the same
radius; the silhouette is `CORNER_WINDOW.fitted`
([Corners](04-appearance-and-tokens.md#corners)). An app that draws its own bar
without `Titlebar` declares it with `WindowControls::get().set_bar(Bar::Titlebar)`;
otherwise Malaysia uses `unified`. The user can force one radius with
`corner_radius` in `window.domain`.

### Frame lines outside Malaysia

A window's frame is an outer line outside it and an inner line inside it,
`FRAME_LINE_WIDTH` wide, whose colors change with focus (`FRAME_LINES_LIGHT`,
`FRAME_LINES_DARK`, `FRAME_LINES_DARK_TINT` and their `_inactive` pair).
Malaysia draws them compositor-side; under a compositor without
`limitless_window_style_v1` the kit draws them
([8](08-windows.md#window-style)). No code reads `FRAME_LINES_CONTRAST`, so
Increase Contrast keeps the standard lines.

### Full screen and focus mode

[Focus mode](focus-mode.md) tells the whole story, step by step, on both systems; this section is about
the title bar.

The state comes from [`WindowStatus`](08-windows.md#window-state).

- **Maximized:** the bar stays; the edges stop resizing. Malaysia keeps the
  corners and shadow.
- **Full screen on another compositor:** the bar stays; the lights hide.
- **Malaysia focus mode**
  ([Malaysia ADRs 0051 and 0054](https://github.com/ES-MRT/malaysia/blob/main/docs/decisions.md)):
  the kit asks for `limitless_focus_surface_v1.set_overlay` (version 2), so the
  window does not move and `titlebar_overlaid()` is true. The bar stays pinned
  at the top without lights ([research](../research/fullscreen-titlebars.md)).
  When the pointer nears the top, the compositor's bar slides down and the
  `Titlebar` slides `bar_height` with it over the content, on an opaque
  `FullscreenBarStyle::tint` band; the sidebar's lights fade in, and its rows
  slide down with the bar so they stay below the lights. With `OnHover`
  the bar leaves the layout and comes down over the content. Both move on the
  `FULLSCREEN_BAR.omega` and `damping` spring. Each frame tells the compositor
  where the bar is (`set_bar_top`, version 8), so Malaysia's menu bar moves with
  it as one piece.

## What the app does

1. With `Titlebar`, `Sidebar` or `SettingsWindow`, nothing: every state above
   works.
2. If a view covers the title bar (a video that fills the window), add its own
   traffic lights, so the window can leave full screen:

   ```rust
   TrafficLights::for_window(WindowControls::get().status.read().activated, false)
   ```

3. For behavior of its own (an immersive mode), read the state:

   ```rust
   let immersive = WindowControls::get().status.read().fullscreen;
   rect().maybe_child((!immersive).then(tool_panel))
   ```

4. To offer maximize or full screen in a menu, call `toggle_maximize()` or
   `toggle_fullscreen()` from an action ([13](13-app.md)).

## Helpers

| Function | Returns |
|---|---|
| `titlebar::sidebar_bar_height()` | Height of the title bar row beside a sidebar |
| `titlebar::use_window_drag(fixed)` | The move and double-click handler of the title bar ([Color](#color)) |

Next: [10. Sidebar and split view](10-sidebar.md).
