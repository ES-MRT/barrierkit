# 12. Patterns

**Goal:** add a preferences window, an About window or a language choice, each
with one piece.
**Scope:** `bk::patterns`: `settings`, `about` and `language`. Their parts are
in [10](10-sidebar.md) (sidebar, split view) and [11](11-views.md) (form,
history, search); opening a second window from a menu is in [13](13-app.md).
**Reader:** anyone who makes a settings or About window.
**Input:** an app ([2](02-first-app.md)) and its settings as
[`Form`](11-views.md#form)s. **Output:** a preferences window with a sidebar,
search and saved state.

## Steps

The program is [`settings_window.rs`](../../crates/bk/examples/settings_window.rs).

1. Write each pane as a [`Form`](11-views.md#form). Give rows `keywords` so the
   search finds them by other words:

   ```rust
   let open_at_login = use_state(|| false);
   let startup = Form::new().section(
       Section::titled("Startup").row(
           Row::new("Open at login")
               .keywords(&["launch", "boot"])
               .control(Switch::new("Open at login", open_at_login)),
       ),
   );
   ```

2. Wrap each form in a [`Pane`](#pane) and group the panes in a
   [`PaneGroup`](#panegroup):

   ```rust
   let general = Pane::new("general", "General", Symbol::CircleHalf, ACCENT_SWATCHES[0].1, startup);
   let group = PaneGroup::new(None).pane(general);
   ```

3. Return a [`SettingsWindow`](#settingswindow) from the closure of
   `run_window`; it draws its own sidebar and bar. Steps 1 and 2 run inside the
   closure, because `use_state` needs a component:

   ```rust
   run_window(
       || SettingsWindow::new().restoration("com.example.notes").group(panes()),
       WindowOptions::new("Settings", "com.example.notes")
           .size((SETTINGS.window_width, SETTINGS.window_height)),
   )
   ```

   An `Application` window with `WindowStyle::HiddenTitleBar` adds no second
   bar either ([ADR 0115](../decisions.md#0115--standard-menus-by-default-edit-items-reach-the-focused-text-field-macos-menus-are-appkits)).

The names come from `bk::patterns::settings`, `bk::views::form`,
`bk::symbol::Symbol` and `ctdesign`.

## Preferences window

### `SettingsWindow`

A [`SplitView`](10-sidebar.md#splitview) with a sidebar of panes, a search
field, an optional account row, back and forward buttons, and the selected
pane's form. The app only declares the panes.

| Method | Default | Effect |
|---|---|---|
| `SettingsWindow::new()` | — | A window without panes |
| `.group(PaneGroup)` | — | Adds a group of panes to the sidebar |
| `.account(initials, name, detail)` | none | A [`SidebarAccount`](10-sidebar.md#sidebaraccount) under the search field |
| `.account_picture(Option<Bytes>)` | none | The bytes of a picture file for that row's avatar, instead of the initials |
| `.account_pane(Pane)` | none | The pane a press on that row opens, as System Settings' Apple Account; the search, the View menu and an address reach it too |
| `.notice(title, count, id)` | none | A row under the account with a count, that opens the pane or page `id`, as System Settings' "Software Update Available" |
| `.suggestions(&[pane ids])` | none | Panes that lead "Suggestions" under the empty search field until visits rank others above them; ids without a pane are skipped |
| `.help(callback)` | none | Ends every pane and page with a [`HelpLink`](05-controls.md#menu-buttons), under its last section at the trailing edge, as System Settings; a press calls back with the id of the pane or page shown |
| `.restoration(app_id)` | none | Saves and restores the open pane, the recent panes and the sidebar layout in `<app_id>.settings.state` ([Settings and restoration](13-app.md#settings-and-restoration)) |
| `.sidebar_range(Option<(min, max)>)` | `SplitView`'s | Passed to [`SplitView::sidebar_range`](10-sidebar.md#splitview) |
| `.sidebar_resizable(bool)` | `true` | Passed to `SplitView::resizable`; `false` keeps the sidebar at `SETTINGS.sidebar_width`, whatever width was saved |
| `.narrow_sidebar(NarrowSidebar)` | `Overlay` | Passed to `SplitView::narrow_sidebar` |
| `.sidebar_toggle(bool)` | `true` | With `false`, the bar has no [`SidebarToggle`](10-sidebar.md#hiding-sidebartoggle-and-toggle_sidebar) |
| `.style(f)` | Tengen | A [`SettingsWindowStyle`](#style) |

It opens the restored pane, or the first one, with the sidebar
`SETTINGS.sidebar_width` wide or as restored. An address handed to the app
(`on_open_url`) whose path after the scheme is a pane id opens that pane, as
`x-apple.systempreferences:` links do: `my-settings x-my-settings:bluetooth`
shows Bluetooth. Choosing a pane pushes it on the
[`History`](11-views.md#history); the bar shows its title, the toggle and
[`NavigationButtons`](11-views.md#navigationbuttons). The bar is a top
[`safe_area_bar`](15-backdrops-and-media.md) with `.inactive_band()`: at rest
it has the pane's color, and once the form scrolls under it, or while the
window is inactive, it is an even blurred band that ends sharp at its bottom,
as System Settings. The same band fades in over
`SCROLL_POCKET_HOVER_IN_MS` while the pointer is over the title bar, buttons
included, of an active window, and out over `SCROLL_POCKET_HOVER_OUT_MS` when
it leaves; the sidebar's top does not react. AppKit does so in every bar over a
detail that scrolls, even one too short to scroll
([measured](../research/macos-liquid-glass.md#inventory-scroll-edge-effect-under-the-bars)).

### `Pane`

`Pane::new(id, title, symbol, tint, form)`: one sidebar item and the form it
shows. `id` names it in the saved state; `symbol` and `tint`
draw its [`SymbolTile`](10-sidebar.md#symboltile). `id` and `title` are public
fields.

The form of each pane and page is mounted under its `id`: a component at the
same place in two forms starts again when the page changes, so its hooks never
show the page before.

`.page(Pane)` adds a page without a sidebar item, as macOS Accessibility ›
Display; pages nest. A `Row::page(title, id)` in the parent's form opens it: the
sidebar keeps the parent selected, the bar shows the page's title and the back
button returns. Search finds the page's rows.

`.toolbar(item)` adds an item to the title bar while the pane shows, as
[`Titlebar::toolbar`](09-titlebars.md#titlebar).

`PageLink::current()`, read while a pane renders, opens another pane or page
from a control: `link.open("accessibility")`, as Appearance's «More in
Accessibility Settings…». `link.replace("focus")` shows it in place of the page
shown, which leaves the history: for a page whose subject was just deleted, as
a Focus after «Delete Focus…».

### `PaneGroup`

`PaneGroup::new(Option<Cow<'static, str>>).pane(Pane)`: panes under a
[`SidebarSection`](10-sidebar.md#sidebarsection) with that title. With `None`
the panes go straight into the sidebar, `SETTINGS.sidebar_group_gap` below the
group above.

### The search field

The field is the sidebar's [`searchable`](10-sidebar.md#sidebar) field, pinned
above the rows, and keeps the keyboard. As in macOS
27 System Settings, while it holds text the sidebar lists what it finds in
place of the account and the panes, and the open pane stays. While the field
has the focus, the sidebar selection turns gray
([`SidebarItem::emphasized`](10-sidebar.md#sidebaritem)).

1. Typing searches the pane titles and the titles and `keywords` of every row,
   ignoring case and accents. With no match, the sidebar says "No Results".
2. Each result is a [`SidebarItem`](10-sidebar.md#sidebaritem) with its pane's
   symbol tile; a row result shows the pane's title as its `subtitle`.
3. A press, or ↑ and ↓ from the field, opens a result: its pane shows, the
   result is selected and the row is highlighted with
   [`Form::highlighted`](11-views.md#form). Return opens the first one.
4. Clearing the field brings the account and the panes back.
5. Focused and empty, as macOS 27's, the field opens a popup
   `SETTINGS.search_suggestion_gap` under it (`PopupSpec::search_suggestions`:
   the popover material, `CORNER_SEARCH_SUGGESTIONS`, no grab),
   `SETTINGS.search_popover_outset` wider on each side: "Suggestions", the
   `SETTINGS.search_suggestions` most visited panes (as Apple's help describes
   them, the settings used most often), the `.suggestions` panes first among
   equals; then "Recents", the last `SETTINGS.search_recents` panes shown,
   newest first. A pane can be in both, as on macOS; visits and recents are
   saved with `.restoration`. Each row is `SETTINGS.search_suggestion_height`
   tall with a `SETTINGS.search_suggestion_tile` tile. ↑ ↓ and Return choose; a
   choice opens the pane and leaves the field. Escape, or a press outside,
   closes it until the field takes the focus again; typing replaces it with
   the sidebar results.
6. `SEARCH` (View ▸ Search, Ctrl+F) moves the keyboard to the field.
7. `view_items()` is System Settings' View menu; the app puts it in its
   [`Commands`](13-app.md) with `CommandGroup::replacing(Toolbar, view_items())`.
   It holds `GO_BACK` and `GO_FORWARD`, enabled while there is a page to go to,
   `SEARCH` with its magnifying glass and, after a separator, one item per
   pane of the sidebar, sorted by title whatever the case. The shown pane's
   item is checked (the pane of a page, while a page shows) and a choice opens
   that pane.

### `index`

`index(&[&Pane]) -> SearchIndex<(&'static str, Option<Cow<'static, str>>)>`
builds the search over the panes: one entry per pane, keyed `(pane id, None)`,
and one per row, keyed `(pane id, Some(row title))`. See
[`SearchIndex`](11-views.md#searchindex).

### Style

`SettingsWindow::style` takes a `SettingsWindowStyle`: the gaps between its
parts and the search popup. Each part keeps its own style. The fields are in
[`styles/settings_window.rs`](../../crates/bk/src/styles/settings_window.rs).

```rust
SettingsWindow::new().group(group).style(|s| SettingsWindowStyle {
    suggestion_background: StateValue::new(ShapeStyle::Clear)
        .hovered(ShapeStyle::Role(Role::SelectedControl)),
    ..s
})
```

## About window

### `AboutView`

`AboutView::new(icon, name, copyright)`: the centered content of AppKit's
`orderFrontStandardAboutPanel(_:)`: the icon, the name in `ABOUT_NAME`, the
version in `BODY` and the copyright in `CAPTION`. `.version(text)` adds the
version line. Put it under a [`Titlebar`](09-titlebars.md#titlebar) in a small
window.

```rust
AboutView::new(Avatar::new("N"), "Notes", "© 2026 Jane Appleseed").version("Version 1.0")
```

### Style

`AboutView::style` takes an `AboutViewStyle`: the paints, fonts and gaps of the
three lines ([`styles/about_view.rs`](../../crates/bk/src/styles/about_view.rs)).

## Language picker

How the kit picks the language at launch is in [17](17-languages.md). These
pieces let the user choose it.

### `LanguagePicker`

A `PopUpButton` with "Automatic", "Español" and "English". It reads and writes
the `language` key of a domain; "Automatic" removes the key. It takes
`PopUpButtonStyle` ([`styles/popup_button.rs`](../../crates/bk/src/styles/popup_button.rs)).

| Constructor | File |
|---|---|
| `LanguagePicker::app(domain)` | The app's domain ([13](13-app.md#settings-and-restoration)): one app's language |
| `LanguagePicker::system()` | The `language` domain: every app's language |

### `write_language`

`write_language(domain, Option<&str>) -> io::Result<()>` sets or removes the
`language` key of `domain` and keeps its other keys.

Next: [13. App infrastructure](13-app.md).
