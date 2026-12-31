# 3. Layers

**Goal:** find the module of any piece of the kit and know which layer a new
piece belongs to.
**Scope:** the modules of `crates/bk/src/` and the rules between layers.
Which layer to start an app from is in
[1](01-what-is-barrierkit.md#which-level-to-use); the reasons are in
[ADR 0047](../decisions.md#0047--barrierkit-in-layers).
**Reader:** anyone who imports from the kit or adds a component to it.
**Input:** a name from the kit or a component to add. **Output:** its module,
its import and its layer.

## Steps

1. Try the prelude first: `use bk::prelude::*;` brings the names in
   [2, The prelude](02-first-app.md#the-prelude).
2. For any other name, find its module in [Modules by layer](#modules-by-layer)
   and import it by path, for example `use bk::views::table::Table;`.
3. To add a component, put it in the lowest layer that has everything it
   needs ([Rules](#rules)) and build it as in
   [What every component does](#what-every-component-does).

## The map

```text
┌───────────────────────────────────────────────────────┐
│ Layer 3 · Patterns    SettingsWindow, AboutView,       │
│                       LanguagePicker                   │
├───────────────────────────────────────────────────────┤  App (cross-cutting)
│ Layer 2 · Views       SplitView, Form, Table,          │  Application, Scene,
│                       CollectionView, TabView, Alert…  │  Action, launch,
├───────────────────────────────────────────────────────┤  defaults, restoration,
│ Layer 1 · Primitives  Text, VStack, Palette, Symbol,   │  UndoManager
│                       controls, Titlebar, Sidebar…     │
├───────────────────────────────────────────────────────┤
│ Layer 0 · Platform    run_window, popups, input,       │
│                       timers, portal, Vulkan, Metal    │
└───────────────────────────────────────────────────────┘
```

## Modules by layer

The public modules of [`lib.rs`](../../crates/bk/src/lib.rs); an app cannot
import the internal ones.

| Layer | Public modules | Internal |
|---|---|---|
| 0 · Platform | `platform`, `accessibility`, `i18n`, `portal`, `drag`, `pasteboard`, `notifications`, `secrets`, `search`, `spelling`, `theme`, `trash` | `fonts`, `logging` |
| 1 · Primitives | `elements`, `layout`, `shapes`, `style`, `styles`, `symbol`, `interaction`, `gesture`, `animation`, `transition`, `group`, `binding`, `environment`, `focus`, `file_dialog`, `document`, `controls`, `buttons`, `compact`, `choices`, `level`, `progress`, `indicator`, `adornments`, `popup_button`, `combo_box`, `popover`, `menu`, `password`, `text_editor`, `rich_text`, `caret`, `token_field`, `path_control`, `date`, `date_picker`, `color_picker` (feature `color-picker`), `image_well`, `rule_editor`, `charts` (feature `charts`), `canvas`, `mesh_gradient`, `shader`, `glass_container`, `backdrop`, `media`, `modifiers`, `titlebar`, `toolbar`, `traffic`, `sidebar`, `main_menu`, `status_item` | `chrome`, `sheet`, `disclosure`, `search_popover`, `scroll`, `scroll_physics`, `glass`, `glass_panel`, `styled_text`, `text_replacement`, `text_selection`, `traffic_raster`, `app_icon`, `icon_document`, `tab_bar`, `color_panel` (feature `color-picker`), `controlled`, `context_menu`, `tooltip` |
| 2 · Views | `views` (`banner`, `bottom_sheet`, `collection`, `feedback`, `form`, `group`, `list`, `navigation`, `navigation_stack`, `pages`, `search`, `split`, `split_panes`, `table`, `tabs`, `text_view`, `toast`, `tree`) and `font_panel` | — |
| 3 · Patterns | `patterns` (`about`, `language`, `settings`) | — |
| App | `app`, `prelude` and `testing` (feature `testing`) | `mockup` (feature `mockup`) |

Five items live at the crate root: `register_font`, `init_tracing` and
`ProbeExt` ([4](04-appearance-and-tokens.md#helpers)), `WindowGlass`
([10](10-sidebar.md#glass)) and `tr` ([17](17-languages.md)). So do three crates the kit
is built on: `freya_core`, `freya_engine` and `torin` ([2](02-first-app.md#the-prelude)).

## Rules

1. A module uses only its own layer and the ones below it.
   `scripts/check-layers.sh` reads the table above and fails on a use of a
   higher layer and on a module that the table does not place. The uses still
   to remove are listed in that script; nothing is added to the list.
2. `app` is cross-cutting: every layer may use it (actions, defaults,
   restoration).
3. `platform` runs every window, so the list has what it hosts, for example
   the window root (`app::windows::window_root`, `styles`), the menus and
   the status item (`menu`, `main_menu`, `status_item`), trackpad events
   (`gesture`), the close veto of `document` and its save alert
   (`views::feedback`).
4. Layer 3 composes only the public API of layer 2. What a pattern needs is
   added to layer 2, so every app gets it.
5. An app may use any layer
   ([Which level to use](01-what-is-barrierkit.md#which-level-to-use)).
6. Shell surfaces are not part of the kit. The hidden `shell` feature only
   gives a shell crate the runner's extension points.

## What every component does

| Rule | ✗ | ✓ |
|---|---|---|
| Values come from Tengen ([4](04-appearance-and-tokens.md#tokens-ctdesign)) | `.corner_radius(6.)` | `.corner_radius(BUTTON.radius)` |
| Colors come from the `Palette` ([4](04-appearance-and-tokens.md#the-palette)) | `Color::from_rgb(0, 0, 0)` | `color(Palette::current().label)` |
| Variants and styles, not paint on top ([ADR 0064](../decisions.md#0064--styles-and-themes)) | `.background(red)` on a kit control | `.style(ButtonStyle::bordered_prominent)`, `.tint(Tint::Color(..))`, `Slider::….style(\|s\| ..)` |
| The app holds the state | The control keeps the value | The control takes the `State` it edits: `Switch::new("Wi-Fi", wifi)` |
| Shared interaction | Own hover and focus code | `use_interaction()` for hover, press, focus and focus ring |
| Accessible | A control without a name | The accessible label is an argument of `new`: `Button::new("Save")` |
| Reactive | Read the appearance once | A change of mode, accent or tint repaints without a restart |

Next: [4. Appearance and tokens](04-appearance-and-tokens.md).
