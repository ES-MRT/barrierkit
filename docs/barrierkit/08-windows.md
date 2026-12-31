# 8. Windows

**Goal:** open a window, set its options, read and change its state, open
other windows and popups, and run code later.
**Scope:** the window API of `bk::platform` and the scenes of `bk::app`.
`Application` is in [2](02-first-app.md), the title bar and traffic lights in
[9. Titlebars](09-titlebars.md), the runner's internals in [18. Platform](18-platform.md).
**Reader:** anyone who builds the window of an app.
**Input:** an app that runs with `Application` ([2](02-first-app.md)).
**Output:** an app that controls its own windows.

## Steps

1. Open the window with `Application`
   ([2](02-first-app.md#what-application-does-for-you)); declare more windows
   as [scenes](#scenes).
2. Describe it with `WindowOptions` in `.options(..)` ([Window options](#window-options)):

   ```rust
   Application::new("com.example.notes")
       .window(tr!("notes"), || {
           rect()
               .expanded()
               .child(Titlebar::new().title(tr!("notes")))
       })
       .options(|window| {
           window
               .size((760, 520))
               .min_size(Some(WINDOW_MIN_SIZE))
               .window_style(WindowStyle::HiddenTitleBar)
       })
       .run()
   ```

3. Inside any component, read the state and send commands through
   [`WindowControls`](#window-controls):

   ```rust
   use bk::platform::WindowControls;

   let controls = WindowControls::get();
   let fullscreen = controls.status.read().fullscreen;
   controls.set_title(tr!("notes-draft"));
   ```

4. Open [popups](#popups), [utility windows](#utility-windows) or
   [timers](#timers) from event handlers.

## Running a window

`run_window(app, options) -> Result<(), RunError>` opens one window (an
`xdg_toplevel` on Linux, an `NSWindow` on macOS) and runs the event loop until
the last main window closes. `app` is a closure that returns a view, or an
`AppComponent`.

Every component of the window reads these root contexts with `get()`:

| Context | For |
|---|---|
| `WindowControls` | The window's state and commands ([Window controls](#window-controls)) |
| `Popups` | Opening [popups](#popups) |
| `Timers` | Running code later ([Timers](#timers)) |

A popup's content gets `Popups`, `Timers` and its own
[`PopupHandle`](#popups), but no `WindowControls`. `WindowControls::get()`
panics where there is none; `try_consume_root_context::<WindowControls>()`
returns `None` instead.

## Window options

`WindowOptions::new(title, app_id)` starts with the defaults below; each
method sets one public field.

| Method | Default | Effect |
|---|---|---|
| `new(title, app_id)` | — | The title and the reverse-DNS `app_id`; `app_name` is its last part |
| `.size((width, height))` | `WINDOW_DEFAULT_SIZE` | The initial size of the whole window, as SwiftUI's `defaultSize`. On Linux a size saved on close wins |
| `.min_size(Some((w, h)))`, `.max_size(..)` | `None` | Limits of the content below the window's bar, as SwiftUI's `.frame(minWidth:minHeight:)`. The window adds `SETTINGS.toolbar_height` for `HiddenTitleBar`, `TITLEBAR_CLIENT_HEIGHT` for a `TitleBar` the kit draws, and nothing for `Plain`. Equal limits make the window fixed-size; a 0 in the maximum leaves that dimension unbounded |
| `.menu(MainMenu)` | none | The menu bar menu ([13](13-app.md)) |
| `.status_item(StatusItem)` | none | A status icon in the menu bar ([13](13-app.md)) |
| `.window_style(WindowStyle)` | `TitleBar` | Who frames the window ([Window style](#window-style)) |
| `.window_resizability(WindowResizability)` | `Automatic` | `ContentSize` sizes a scene's window to its view and keeps it there, as SwiftUI's `.windowResizability(.contentSize)`; the view must not fill. Full screen overrides it |
| `.window_toolbar_full_screen_visibility(..)` | `Automatic` | `OnHover` keeps a `HiddenTitleBar` window's bar out of full screen until the pointer reaches the top edge ([9](09-titlebars.md#onhover)); Linux ignores it |
| `.standard_window_buttons_hidden(bool)` | `false` | Hides the traffic lights, as AppKit's `standardWindowButton(_:)?.isHidden`; a panel can draw [its own buttons](09-titlebars.md#a-panels-own-buttons) |
| `.tabbing_identifier(id)` | `None` | Windows with the same id can be [tabs](#tabs) of one window |
| `.hud(bool)` | `false` | The [HUD panel](#hud-windows) look |
| `.panel(PanelBehavior)` | `None` | Makes a scene's window a [panel](#utility-windows) |
| `.level(WindowLevel)` | `Normal` | `DesktopIcon` makes an `Application` scene the desktop, as AppKit's `.desktopIcon` level: under every window, with no frame or background, and not a main window. On Linux it is a `zwlr_layer_shell_v1` surface per output and needs layer shell; on macOS one borderless window over the main display |
| `.theme(Theme)` | `Theme::tengen()` | The [`Theme`](../../.claude/skills/barrierkit-app/styles.md#levels) of every control of the window. `Application::theme` sets it |
| `scene` (field) | `None` | The scene id that names the saved size. `Application` sets it |

On Linux the size and the maximized state are saved on close in
`<data>/<app_id>/<app_id>.window.state`, or `<app_id>.window.<scene>.state`
([13](13-app.md#settings-and-restoration)). A window closed in full screen
saves nothing. macOS saves no size.

## Window controls

`WindowControls::get()` returns the controls of the component's window.

| Command | Effect |
|---|---|
| `close()` | Closes the window. The last main window ends the process on Linux; on macOS the app keeps running ([13](13-app.md#quit)) |
| `minimize()`, `toggle_maximize()`, `toggle_fullscreen()` | As named |
| `grow_height(points)` | Grows (or, negative, shrinks) the window with its top edge fixed, on `GLASS_STATUS_BAR_RESIZE_MS` and `_CURVE`, for a bar added at its foot. On Linux a maximized, full-screen or tiled window keeps its size |
| `set_content_size((width, height))` | Sizes the window, top edge fixed, without fixing its size. For a view that sizes the window and still follows a user resize; ignored in full screen and, on Linux, while maximized or tiled |
| `move_window()` | Starts a move with the last pointer press; on macOS only a `Plain` window moves this way |
| `resize(WindowEdge)` | Starts a resize from that edge ([Resizing from the edges](#resizing-from-the-edges)); macOS ignores it |
| `set_title(title)` | Changes the title the compositor and the menu bar show |
| `set_bar(Bar)` | Declares the bar the window draws ([9](09-titlebars.md#corner-radius)); on macOS it sets the style of a `HiddenTitleBar` window's `NSToolbar` |
| `present(token)` | Activates the window with an xdg-activation token, such as one from a second launch; macOS activates the app |
| `make_key_and_order_front()` | Brings the window to the front with the keyboard |
| `click_wallpaper()` | On the desktop scene, tells Malaysia that a click hit no item: it shows the desktop, or brings the windows back. macOS and other compositors ignore it |
| `inhibit_system_shortcuts(on)` | While on, the desktop's own shortcuts reach this window as key presses (`keyboard-shortcuts-inhibit`), for a field that records a shortcut; turn it off when the field stops recording. macOS ignores it |
| `open_window(app, options)` | Opens another main window in the process; [scenes](#scenes) use it |

| Query | Returns |
|---|---|
| `status` | `State<WindowStatus>` ([Window state](#window-state)) |
| `title`, `fixed`, `fixed_width` | The initial title; fixed size; equal minimum and maximum widths |
| `hud`, `panel`, `toolbar_on_hover` | A HUD window; a utility window; `OnHover` in its options |
| `ime_preedit` | `State<String>` with the input method's composition, which the kit's fields draw themselves; committed text arrives as `Key::Character` |
| `focus_bar`, `focus_bar_progress`, `focus_bar_height`, `focus_overlay` | Malaysia's focus mode ([9](09-titlebars.md#full-screen-and-focus-mode)) |
| `traffic_lights_shown()` | `false` in full screen while the compositor bar is up |
| `titlebar_overlaid()`, `titlebar_overlay_top()` | Whether the title bar lies over the content in full screen, and its top while it shows |

## Window state

`WindowStatus` arrives with every compositor configure:

| Field | Meaning |
|---|---|
| `activated` | The window has focus; `true` before the first configure |
| `maximized` | The compositor maximized it |
| `fullscreen` | Full screen, Malaysia's focus mode included ([how to use it](focus-mode.md#know-when-it-happens)) |
| `decoration` | `DecorationResponse::Client` (the app draws bar and lights), `Server` (the system does; `Titlebar` takes no space) or `Hybrid` (the system draws the lights, the app the bar) |
| `fixed` | Minimum size equals maximum size |

A file drag held over an inactive window brings it to the front after
`DRAG.spring_delay_ms`; on Wayland the compositor decides. macOS has no public
tiled state ([window designs](../research/csd-window-designs.md#2-designs-against-states)).
The bar's look in each state is in [9](09-titlebars.md#full-screen-and-focus-mode).

### Window style

`WindowStyle`, like SwiftUI's `windowStyle`, says who frames a main window on
macOS. On Linux the compositor frames it; the style sets only the bar the size
limits add and whether `Application` adds its `Titlebar`. Utility windows and
sheets are always `TitleBar`. Which style copies which SwiftUI design is in
[9, Window designs](09-titlebars.md#window-designs).

| Variant | `NSWindow` | `decoration` |
|---|---|---|
| `TitleBar` | Titled, native bar and lights | `Server` |
| `HiddenTitleBar` | Titled, `fullSizeContentView`, transparent bar with no title or separator. Once a `Titlebar` draws, an empty `NSToolbar` in its `toolbar_style` puts the native lights where the kit's row expects them: (18, 18) `Unified`, (11, 12) `UnifiedCompact`, (9, 9) `Expanded`, `Preference` and the titled bar, (8, 8) with no `Titlebar` | `Hybrid` |
| `Plain` | Borderless with a shadow and `CORNER_WINDOW.fitted`; the kit draws the `Titlebar` and lights, with no wallpaper tint | `Client` |
| `Borderless` | Style mask 0, clear, no shadow: SwiftUI's `.windowStyle(.plain)`. Only the content shows; it never becomes key, resizes or enters full screen | `Client` |

```rust
WindowOptions::new("Notes", "com.example.notes").window_style(WindowStyle::Plain)
```

- In an `Application`, a `HiddenTitleBar` or `Plain` window gets no kit
  `Titlebar`: the view draws its own, and the app keeps its scenes and
  [standard menus](13-app.md#standard-menus). With no `Titlebar` or sidebar,
  `TITLEBAR.thickness` stays free above the view, as SwiftUI's safe area.
- A `Plain` window moves with `move_window` from a press on its `Titlebar`
  (AppKit's `performWindowDragWithEvent` does not begin there) and resizes from
  AppKit's edges. It has no Move & Resize menu on the green light: no public
  API shows it.
- A `Plain` window enters AppKit's full screen with square corners and with the
  menu bar and Dock hidden, since AppKit would lay its own title strip over the
  top. Its lights hide, so the app offers a way out that calls
  `toggle_fullscreen()`.
- How a `HiddenTitleBar` window's bar behaves in full screen is in
  [9, Full screen](09-titlebars.md#full-screen).
- Under a compositor without `limitless_window_style_v1`
  ([18](18-platform.md#wayland-protocols)) the kit draws the frame lines,
  rounds the window and leaves its corners transparent, except on a
  `Borderless`, HUD, maximized or full-screen window.

The program is [`notes_sidebar.rs`](../../crates/bk/examples/notes_sidebar.rs).

### Resizing from the edges

On Linux, with `Client` decoration, the runner reserves a band inside the
window, `WINDOW_RESIZE.edge` on each side and `WINDOW_RESIZE.corner` along each
corner. Over it the cursor shows the edge's arrow and the app gets no motion;
a left press starts `xdg_toplevel.resize`. There is no band when the window is
maximized, full screen, fixed-size or server-decorated, nor while a button is
held.

`WindowEdge` is `Top`, `Bottom`, `Left`, `Right`, `TopLeft`, `TopRight`,
`BottomLeft` or `BottomRight`. A grip of your own calls
`WindowControls::get().resize(edge)` from a press.

## Scenes

An `Application` declares its windows as scenes. `.window(title, content)` is
the first, `.scene(..)` adds others, and `.options(..)` changes the scene
declared last. The first scene that is not `Settings` opens at launch. Each
window gets an id, so the app can open, front, close and list it.

| Type | SwiftUI | What it is |
|---|---|---|
| `WindowGroup::new(id, title, content)` | `WindowGroup(id:)` | Any number of windows with the same content. `.window(..)` declares one with the id `MAIN_WINDOW` |
| `WindowGroup::for_value(id, title, \|value: T\| view)` | `WindowGroup(id:for:)` | One window per value; `T: Clone + PartialEq + 'static` |
| `Window::new(id, title, content)` | `Window(id:)` | One window |
| `Settings::new(content)` | `Settings` | One window with the id `SETTINGS_WINDOW`; `content` draws its own title bar, as [`SettingsWindow`](12-patterns.md#settingswindow) |

Each converts into `Scene`. A `WindowGroup` or `Window` window gets the
background and `Titlebar` of `Application::window`. `Application::theme`
reaches every scene; to give one scene another theme or size, call
`.options(..)` right after its `.scene(..)`, or on the scene type.
The program is [`scenes.rs`](../../crates/bk/examples/scenes.rs).

From a component of a scene window
([example](examples/windows.md#open-more-windows)):

| Hook | Returns | Methods |
|---|---|---|
| `use_open_window()` | `OpenWindowAction` | `open(id)`; `open_value(value)` finds the group by the value's type; `open_value_in_tab(value)` opens it as a [tab](#tabs) of this window |
| `use_dismiss_window()` | `DismissWindowAction` | `dismiss()` closes this window; `dismiss_id(id)` every window with that id |

Both panic without an `Application` above. An unknown id or value type logs a
warning.

1. `open(id)` fronts an open `Window` or `Settings` and opens it otherwise; on
   a `WindowGroup` it opens a new window. `open_value` fronts the window whose
   value is equal, or opens one.
2. On Linux each window is another `xdg_toplevel` with the app's `app_id`,
   made by the kit's runtime, not `freya-winit` ([ADR 0033](../decisions.md)),
   and each scene saves its own size.
3. Wayland has no window list and cannot raise another window, so the kit
   keeps a list and fronts with `make_key_and_order_front`. The
   [Window menu](13-app.md#the-window-menu) shows it.
4. No window is restored at launch and no scene sets a position: xdg-shell
   gives a client neither.

Not built: `defaultLaunchBehavior`, `openSettings`, `SettingsLink`,
`openWindow(id:value:)`, `dismissWindow(value:)`, `handlesExternalEvents`,
restoring a `Codable` value, and a Window menu title that follows `set_title`.

## Tabs

Windows whose scenes share a `tabbing_identifier` can be tabs of one window,
as AppKit's window tabbing. Tabbing is opt-in, so Settings, About and utility
windows never become tabs.

1. `open_value_in_tab(value)` opens like `open_value`, but a new window joins
   this window's tabs, last and selected, as Finder's New Tab. `NEW_TAB` and
   the tab bar's "+" open the new-window scene that way.
2. Every tab is a window of its scene, with its own component tree and state.
3. On macOS the tab bar, overview, dragging and tab actions are AppKit's
   ([13](13-app.md#standard-menus)). While the tab bar shows, the `Titlebar`
   grows to AppKit's `contentLayoutRect`, so a `safe_area_bar` keeps clear.
4. On Linux one `xdg_toplevel` shows one tab's view and keeps the others. The
   `Titlebar` draws the kit's tab bar (`ctdesign::TAB_BAR`) while there is more
   than one tab or Show Tab Bar is on; its track and "+" are Liquid Glass where
   the compositor composes it. A file drag held over a tab selects it after
   `DRAG.spring_delay_ms`; files dropped on a tab or the "+" go through
   `app::use_tab_drop` (`(paths, false)` for the tab, `(paths, true)` for the
   "+"). Not built on Linux: the tab overview, dragging tabs, and keeping Show
   Tab Bar for new windows.

## Utility windows

A utility window is a floating panel, as SwiftUI's `UtilityWindow` or an
inspector. `UtilityWindow` (`bk::app`) is in the prelude:

```rust
UtilityWindow::new(tr!("inspector"), "com.example.notes", || Inspector)
    .options(|window| window.size((260, 360)))
    .open();
```

`content` draws its own `Titlebar` if it wants one: unlike
`Application::window`, it gets no title bar or background.

1. Call `.open()` from a component of the window that owns the panel.
2. On Linux it is an `xdg_toplevel` with `set_parent` towards that window and
   its `app_id`; on macOS a titled child window kept above it. It saves no size.
3. On Linux it declares itself a panel (`limitless_window_style_v1.set_panel`,
   version 3) with its `PanelBehavior`: while it holds the keyboard its parent
   stays active. Without version 3 it is a normal window.
4. Its `Titlebar` turns `close_only`. Where the kit draws the bar, it is
   AppKit's utility bar: `TITLEBAR_UTILITY_HEIGHT` tall, the close button alone
   (`TrafficLights::utility(true)`) sized `TRAFFIC_UTILITY_SIZE` at
   `TRAFFIC_UTILITY_ORIGIN`, on `toolbar-bg` over a `toolbar-line` hairline,
   the title in `UTILITY_TITLE` and secondary ink.
5. On Linux, Esc closes it when no text field is focused, and menu shortcuts
   go to its parent's menu, as in an `NSPanel`.
6. Closing it removes only the panel.

| `PanelBehavior` field | AppKit | Effect |
|---|---|---|
| `hides_on_deactivate` | [`hidesOnDeactivate`](https://developer.apple.com/documentation/appkit/nswindow/hidesondeactivate) | Hidden while another app is active |
| `floating` | [`isFloatingPanel`](https://developer.apple.com/documentation/appkit/nspanel/isfloatingpanel) | Above every window of its app |
| `key_only_if_needed` | [`becomesKeyOnlyIfNeeded`](https://developer.apple.com/documentation/appkit/nspanel/becomeskeyonlyifneeded) | A press takes the keyboard only on a text field or a title bar drag (with an [xdg-activation](https://wayland.app/protocols/xdg-activation-v1) token) |
| `utility_bar` | `.utilityWindow` | The short utility bar |
| `toolbar` | `toolbar`, `titlebarAppearsTransparent` | The top row joins the bar with no separator; minimize (greyed, as a panel is not `.miniaturizable`) and zoom sit beside close |

`PanelBehavior::UTILITY` sets the first four, as SwiftUI's `UtilityWindow`;
`PanelBehavior::COLOR` adds `toolbar` and drops `key_only_if_needed`, as
`NSColorPanel`, which becomes key when shown while its app's window stays
main. A utility window applies them on Linux only: on macOS the color panel
is AppKit's own `NSColorPanel`, not a window of the kit ([5](05-controls.md#color-picker)).

A scene window with `.panel(..)` (a value group, as Finder's View Options) is
a panel with no parent: on Linux the steps above without `set_parent`; on
macOS an `NSPanel` with the utility bar, ordered front without the keyboard so
the opener keeps the menu bar. It does not keep the app running. On macOS a
press on its text fields does not take the keyboard.

### HUD windows

`WindowOptions::hud(true)` gives a window the HUD look of `NSPanel`, which the
HIG keeps for photo, video and slide apps
([Panels](https://developer.apple.com/design/human-interface-guidelines/panels)):

1. On macOS it is an `NSPanel` with `.hudWindow` and `.utilityWindow` and the
   behavior of `PanelBehavior::UTILITY`. On Linux it clears with the
   translucent `HUD_BACKGROUND`, an approximation of the unpublished material,
   and the compositor blurs what is behind it.
2. Its content uses the dark scheme and should paint no background.
3. Its `Titlebar` turns `close_only`.

## Popups

A popup is a surface attached to the window: an `xdg_popup` on Linux; on macOS
a child `NSPanel`, or an `NSPopover` for a `Popover`. Menus, pop-up buttons,
popovers and tooltips use one ([7](07-menus-and-popovers.md)). For your own:

```rust
use bk::platform::{PopupAnchor, PopupGravity, PopupSpec, Popups};

let spec = PopupSpec {
    anchor_rect: (x, y, width, height),
    anchor: PopupAnchor::Bottom,
    gravity: PopupGravity::Bottom,
    size: (200, 120),
    grab: true,
    ..PopupSpec::default()
};
let id = Popups::get().open(spec, AppComponent::new(MyPopup));
Popups::get().close(id);
```

`PopupSpec` maps to `xdg_positioner`:

| Field | Default | What it is |
|---|---|---|
| `anchor_rect` | `(0, 0, 0, 0)` | The anchor rectangle in the parent's logical pixels |
| `anchor` | `TopLeft` | The point of the rectangle the popup attaches to |
| `gravity` | `TopLeft` | The direction the popup grows from that point |
| `offset` | `(0, 0)` | A shift from that point |
| `size` | `(100, 100)` | The popup size in logical pixels |
| `constraint_adjustment` | all off | `PopupConstraintAdjustment`: `flip_x`, `flip_y`, `slide_x`, `slide_y`, `resize_y` |
| `grab` | `false` | Takes the pointer and keyboard; a click outside dismisses it |
| `sheet` | `false` | A sheet's corners over the popover material, as Finder's Customize Toolbar sheet; drawn by AppKit or Malaysia, elsewhere by the content |
| `on_dismissed` | `None` | Runs when the popup closes |

`PopupAnchor` and `PopupGravity` have the same eight values: `TopLeft`,
`Top`, `TopRight`, `Left`, `Right`, `BottomLeft`, `Bottom`, `BottomRight`.

1. `open` called inside a popup opens a child of it; from a window, a child of
   the window.
2. A popup grabs only if its parent popup grabbed too.
3. Closing a popup closes its children first; closing a window closes its
   popups.
4. One top-level grabbing popup exists at a time: opening another closes it.
5. `open` returns a `PopupId` at once; the surface appears on the next turn of
   the event loop.
6. `reposition(id, spec)` moves an open popup; `open_popover(spec, content,
   shape, metrics)` opens one [with an arrow](07-menus-and-popovers.md#other-popover-shapes).

Inside the popup, `PopupHandle::get()` gives the popup itself:

| Method | Effect |
|---|---|
| `id()` | Its `PopupId` |
| `close()` | Closes it |
| `reposition(spec)` | Moves it (`xdg_popup.reposition`) |
| `glass_effect(shapes)` | On Linux, Liquid Glass under each rect, each rounded at its own corner radius and, when a scroll view's edge cuts it, shown only inside its clip, clear or regular glass each, in place of its material, as Control Center's modules (32) and Controls gallery (12); an empty list brings the material back |
| `content_shape(rects)` | On Linux, takes pointer input only inside these rects, as SwiftUI's `contentShape`; an empty list takes it over the whole panel |
| `open_child(spec, content)` | Opens a child popup |
| `opens_left()` | `true` when it was flipped to the left of its anchor |
| `placed()` | Its top left in the parent window after any slide |
| `scroll_shift()`, `set_scroll_shift(f32)` | How far its content is scrolled, so children anchor to the visible row |

## Timers

`Timers::get()` runs code on the UI thread later; the runner redraws after each
callback. Get it in a component, hook or handler and move it into the
callback: `Timers::get()` panics outside the component tree.

| Method | Effect |
|---|---|
| `after(delay, f)` | Calls `f` once after `delay` |
| `every(interval, f) -> Timer` | Calls `f` every `interval` until `invalidate()` |
| `wakeup(f) -> WakeHandle` | Registers `f` until `invalidate()` |

`WakeHandle` is `Send`: another thread calls `wake()` to run `f` on the UI
thread.

```rust
let wake = Timers::get().wakeup(move || result.set(take_result()));
std::thread::spawn(move || {
    compute();
    wake.wake();
});
```

To redraw at a steady pace, call `use_timeline(active, every)` (`bk::app`) on
every render, as SwiftUI's `TimelineView(.periodic(from:by:))`
([example](examples/files-and-menus.md#measure-time)):

```rust
// ✗ an `after` that schedules the next `after`
// ✓
use_timeline(running, Duration::from_millis(10));
```

To redraw on every frame the display shows, as `TimelineView(.animation)`, call
`use_animation_timeline(active)`: it renders after each frame callback (Linux)
or display-link tick (macOS), at the display's rate, and stops waking when
`active` is false. Read the time with `Instant::now()` in the render, so motion
follows real elapsed time.

## Input helpers

`inserts_text(modifiers)` is `true` when a key press types text: no Control,
Alt or Super held. `modifier_flags()` returns the modifiers held now, for a
pointer handler.

## Menu address

`MainMenuAddress { service, path }` is the D-Bus address of a window's menu
bar menu, which the runner publishes with `org_kde_kwin_appmenu`. On Linux
`ObjectId` (from `wayland-backend`) identifies a surface.

## Documents and file dialogs

The kit's forms of SwiftUI's `.fileImporter`, `.fileExporter`,
`.fileDialogDefaultDirectory` and `.onOpenURL`, and of AppKit's `NSOpenPanel`
and `NSSavePanel`. The programs are
[`file_dialogs.rs`](../../crates/bk/examples/file_dialogs.rs) and
[`documents.rs`](../../crates/bk/examples/documents.rs).

1. **Choose files.** `.file_importer(is_presented, types, multiple,
   on_completion)` and `.file_exporter(is_presented, "Name.png", types,
   on_completion)` take a `State<bool>`, as `sheet` does. `types` is a
   `Vec<ContentType>` (`ContentType::extension("png")`, `ContentType::Folder`);
   empty allows every file. `on_completion` runs only when the user chose.
2. **Start folder.** `.file_dialog_default_directory(path)` applies to the
   views below it. A dialog of your own is `FileDialog::open()` or
   `FileDialog::save(name)`, `.directory(path)` and
   `.present(&WindowControls::get()).await`; `.try_present(..)` returns `None`
   when there is no file chooser (no FileChooser portal).
3. **Where it opens.** A sheet of the window on macOS; the FileChooser portal on
   Linux, which gets the window as its parent when the compositor has
   `xdg-foreign`. The program that draws the portal's dialog puts it over that
   window with `WindowControls::attach_to(parent_window)`.
4. **Make a window a document.** `use_document(|path| write(path))` in the
   window's component returns a `Document`.
5. **Keep it dirty.** `document.set_edited(bool)`. An edited window shows the
   dot in its close button (macOS only).
6. **Save.** `document.save().await` writes through your closure, asking for a
   file first when `document.url()` is `None`. When your closure returns an
   error, an alert says so, as `NSDocument` does, and `save` gives `false`.
7. **Close.** Closing an edited window asks to save with Save, Cancel and
   Don't Save; a failed write shows that alert and keeps it open. Quit asks for the first edited
   window. The sheet is an `NSAlert` on macOS and the kit's `Alert` on Linux.
8. **Open.** `.on_open_url(|url: OpenedUrl| ..)` runs for each file
   (`OpenedUrl::File`) or address (`OpenedUrl::Other`) handed to the app. The
   app declares `CFBundleDocumentTypes` and `CFBundleURLTypes` in its own
   `Info.plist`.

Not built: `UTType` filters, `FileDocument`, `DocumentGroup`, autosave and
versions, and a recent-documents menu. The kit does not use `NSDocument`: it
would be a second owner of the file and the window.

## Errors

`run_window` returns `RunError` when the window cannot run:

| Variant | Raised when |
|---|---|
| `NoDisplay(String)` | The Wayland connection fails, or breaks before the compositor lists its globals; the text names the error, `$WAYLAND_DISPLAY` and `$XDG_RUNTIME_DIR` |
| `MissingGlobal(name)` | A [needed global](18-platform.md#wayland-protocols) is missing, or one a layer surface needs |
| `Vulkan(reason)` | No `libvulkan`, no GPU that can present, or no swapchain format |
| `Skia` | Skia cannot create its GPU context (Vulkan on Linux, Metal on macOS) |
| `DeviceLost` | The GPU device cannot be recreated, or is lost again before a frame is presented |
| `SurfaceLost` | Never returned: the runner recreates the surface |
| `LayerSize` | A layer surface has a 0 size without anchoring both opposite edges |
| `NoWindow` | `Application::run` finds no scene to open at launch |
| `EventLoop(reason)` | The event loop cannot start |
| `Disconnected(cause)` | The compositor quits, or refuses a request; the text is its protocol error or the socket's |
| `Io` | The appearance watcher cannot start |

On macOS only `EventLoop`, `Skia` and `NoWindow` occur.

Next: [9. Titlebars](09-titlebars.md).
