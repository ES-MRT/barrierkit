# 8. Windows

**Goal:** open a window, set its options, read and change
its state, open utility windows and popups, and run code later.
**Scope:** the window API of `bk::platform`: `run_window`,
`WindowOptions`, `WindowControls`, `WindowStatus`, scenes (`WindowGroup`,
`Window`, `Settings`, `openWindow`, `dismissWindow`), utility windows, popups,
timers, input helpers and `RunError`. `Application` is in
[2. Your first app](02-first-app.md). The title bar and the traffic lights are
in [9. Titlebars](09-titlebars.md). How the runner works inside (Vulkan,
Wayland protocols) is in [18. Platform](18-platform.md).
**Reader:** anyone who builds the window of an app.
**Input:** an app that runs with `Application` ([2](02-first-app.md)).
**Output:** an app that controls its own window.

## Steps

1. Open the window with `Application`
   ([2](02-first-app.md#what-application-does-for-you)). A window that draws
   its own title bar (a sidebar, toolbar items) sets `WindowStyle::HiddenTitleBar`
   and gets no kit `Titlebar` ([ADR 0115](../decisions.md#0115--standard-menus-by-default-edit-items-reach-the-focused-text-field-macos-menus-are-appkits)).
   An app with more than one window declares [scenes](#scenes) on the
   `Application`.
2. Describe the window with `WindowOptions` in `.options(..)`:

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
   `WindowControls`:

   ```rust
   use bk::platform::WindowControls;

   let controls = WindowControls::get();
   let fullscreen = controls.status.read().fullscreen;
   controls.set_title(tr!("notes-draft"));
   ```

4. Open popups, utility windows or timers from event handlers
   ([Popups](#popups), [Utility windows](#utility-windows),
   [Timers](#timers)).

## Running a window

`run_window(app, options) -> Result<(), RunError>` opens one window (an
`xdg_toplevel` on Linux, an `NSWindow` on macOS) and runs the event loop until
the last main window closes. `app` is anything that converts into an `AppComponent`: a
closure that returns a view, or `AppComponent::new(component)`.

The runner provides these root contexts to every component of the window,
each read with `get()`:

| Context | For |
|---|---|
| `WindowControls` | The window's state and commands ([Window controls](#window-controls)) |
| `Popups` | Opening popups ([Popups](#popups)) |
| `Timers` | Running code later ([Timers](#timers)) |

The content of a popup gets `Popups`, `Timers` and its own
[`PopupHandle`](#popups), but no `WindowControls`. `WindowControls::get()`
panics where there is none (a popup, a test without a runner);
`try_consume_root_context::<WindowControls>()` returns `None` instead.

## Window options

`WindowOptions::new(title, app_id)` starts with the defaults below; each
method changes one field (the fields are also public).

| Method | Default | Effect |
|---|---|---|
| `new(title, app_id)` | — | Visible title and the reverse-DNS `app_id` (`com.example.notes`); `app_name` is its last part |
| `.size((width, height))` | `WINDOW_DEFAULT_SIZE` (640 × 420) | Initial size of the whole window, AppKit's title bar included, as SwiftUI's `defaultSize`. On Linux a size saved on close wins, clamped to the limits |
| `.min_size(Some((w, h)))`, `.max_size(..)` | `None` | Limits of the content below the window's bar, as SwiftUI's `.frame(minWidth:minHeight:)`: the window adds 52 for `HiddenTitleBar`, the native bar for `TitleBar` (40 on Linux) and 0 for `Plain`, so the window stops where its SwiftUI twin does. Equal limits make the window fixed-size (`WindowStatus::fixed`); a 0 in the maximum leaves that dimension unbounded |
| `.menu(MainMenu)` | none | The window's menu bar menu ([13. App](13-app.md)) |
| `.status_item(StatusItem)` | none | A status icon in the menu bar ([13. App](13-app.md)) |
| `.window_style(WindowStyle)` | `TitleBar` | Who frames the window on macOS ([Window style](#window-style)). On Linux it only sets the bar the limits add and whether `Application` adds its `Titlebar`. An `Application` window with `HiddenTitleBar` and no `Titlebar` or sidebar keeps the title bar's height (`TITLEBAR.thickness`, 32) free above its view, SwiftUI's safe area under `.hiddenTitleBar` |
| `.window_resizability(WindowResizability)` | `Automatic` | `ContentSize` sizes a scene's window to its view and keeps it there, as SwiftUI's `.windowResizability(.contentSize)`; the view gives the size, so it should not fill. In full screen the screen sizes it instead, and it fits its view again once it leaves. For an `Application` window |
| `.window_toolbar_full_screen_visibility(WindowToolbarFullScreenVisibility)` | `Automatic` | `OnHover` keeps a `HiddenTitleBar` window's bar out of full screen until the pointer reaches the top edge, where it comes down with the menu bar, as SwiftUI's `.windowToolbarFullScreenVisibility(.onHover)` (AppKit's `.autoHideToolbar`); Linux ignores it |
| `.standard_window_buttons_hidden(bool)` | `false` | Hides the traffic lights, as AppKit's `standardWindowButton(_:)?.isHidden`: AppKit's on macOS, the kit's on Linux. SwiftUI has no modifier for it; Finder's Quick Look panel draws its own close and full-screen buttons instead, `WindowButton` ([9](09-titlebars.md#a-panels-own-buttons)) |
| `.tabbing_identifier(id)` | `None` | Windows with the same id can be tabs of one window ([Tabs](#tabs)); a window without one never becomes a tab |
| `.hud(bool)` | `false` | The HUD panel look ([Utility windows](#utility-windows)) |
| `.panel(PanelBehavior)` | `None` (a utility window: `PanelBehavior::UTILITY`) | Makes a scene's window a panel that floats and need not take the keyboard ([Utility windows](#utility-windows)) |
| `.level(WindowLevel)` | `Normal` | `DesktopIcon` makes an `Application` scene the desktop, as AppKit's `.desktopIcon` level, Finder's desktop: over the wallpaper, under every window, with no frame, bar or background. It opens once the app runs and is no main window: New Window, Activate and the Window menu skip it, yet it keeps a service (`--gapplication-service`) from idling out. On Linux it is a `zwlr_layer_shell_v1` surface per output (layer Bottom, namespace `desktop`, all four edges, keyboard on demand) that opens and closes with its output, takes popups, drags and drops, and exports the menu bar; without layer shell it does not open. On macOS it is one borderless window over the main display |
| `.theme(Theme)` | `Theme::tengen()` | The [`Theme`](../../.claude/skills/barrierkit-app/styles.md#levels) of every control of the window, its title bar and full-screen band included. `Application::theme` sets it |
| `scene` (field) | `None` | The scene id that names the saved size. `Application` sets it for every scene but `MAIN_WINDOW` |

On Linux the size and the maximized state are saved on close in the app's
state folder ([13](13-app.md#settings-and-restoration)):
`<data>/<app_id>/<app_id>.window.state`, or `<app_id>.window.<scene>.state`
for a `scene`. A window closed in full screen saves nothing; a maximized one
keeps its last normal size and reopens maximized. macOS saves no size.

## Window controls

`WindowControls::get()` returns the controls of the window the component lives
in.

| Command | Effect |
|---|---|
| `close()` | Closes the window. The last main window ends the process on Linux; on macOS the app keeps running ([13](13-app.md#quit)) |
| `minimize()` | Minimizes it |
| `toggle_maximize()` | Maximizes or restores it |
| `toggle_fullscreen()` | Enters or leaves full screen |
| `grow_height(points)` | Grows the window by that height (shrinks it when negative) with its top edge fixed, on Finder's status bar curve (`GLASS_STATUS_BAR_RESIZE_MS`, `_CURVE`): a bar added at the window's foot. On Linux a maximized, full-screen or tiled window keeps its size |
| `set_content_size((width, height))` | Sizes the window, its top edge fixed, without fixing its size: the user can still resize it. A view that wants the window at its size and also follows a resize (Quick Look's panel) calls it when that size changes and fills the window, where `ContentSize` would fix the window. Ignored in full screen; on Linux also while maximized or tiled |
| `move_window()` | Starts a compositor move (`xdg_toplevel.move`) with the last pointer press; on macOS it moves only a `Plain` window ([Window style](#window-style)) |
| `resize(WindowEdge)` | Starts a compositor resize from that edge with the last pointer press; macOS ignores it |
| `set_title(title)` | Changes the title the compositor and the menu bar show |
| `set_bar(Bar)` | Tells the compositor which bar the window draws ([9](09-titlebars.md#corner-radius)); on macOS it sets the style of a `HiddenTitleBar` window's `NSToolbar` |
| `set_background_alpha(alpha)` | Multiplies the alpha of the window background, clamped to 0…1 (1 is opaque); macOS ignores it |
| `present(token)` | Activates the window with an xdg-activation token, for example one received from a second launch; macOS ignores the token and activates the app |
| `make_key_and_order_front()` | Brings the window to the front and gives it the keyboard with the last key or button press, for example from a shortcut in another window of the same process |
| `open_window(app, options)` | Opens another main window in the same process. [Scenes](#scenes) use it |
| `set_ime_cursor_area(x, y, width, height)` | Tells the input method where the text cursor is, in logical pixels |
| `primary_selection()` | Clipboard ([13. App](13-app.md)) |

| Query | Returns |
|---|---|
| `status` | `State<WindowStatus>` ([Window state](#window-state)) |
| `title`, `fixed`, `fixed_width` | The initial title; whether the window is fixed-size; whether its minimum and maximum widths are equal |
| `hud`, `panel`, `toolbar_on_hover` | Whether it is a HUD window; whether it is a utility window; whether its options ask for `WindowToolbarFullScreenVisibility::OnHover` |
| `ime_preedit` | `State<String>` with the input method's composition text, empty when there is none. Committed text arrives as `Key::Character` events |
| `focus_bar`, `focus_bar_progress`, `focus_bar_height`, `focus_overlay` | Malaysia's focus mode: whether the compositor bar is down, its animation progress (0…1), its height, and whether the window draws its title bar over the content ([9](09-titlebars.md#full-screen-and-focus-mode)) |
| `traffic_lights_shown()` | `false` in full screen while the compositor bar is up |
| `titlebar_overlaid()` | `true` in full screen when the title bar is drawn over the content |
| `titlebar_overlay_top()` | The top of the overlaid title bar while it shows |
| `fullscreen_content_top()` | The space to leave at the top of content that sits under the overlaid title bar ([9](09-titlebars.md#what-the-app-does)) |

## Window state

`WindowStatus` arrives with every compositor configure. Read it with
`WindowControls::get().status.read()`:

| Field | Meaning |
|---|---|
| `activated` | The window has focus. `true` before the first configure |
| `maximized` | The compositor maximized it |
| `fullscreen` | It is in full screen (Malaysia's focus mode included) |
| `decoration` | `DecorationResponse::Client` (the app draws the title bar and the lights), `Server` (the compositor does; `Titlebar` then takes no space) or `Hybrid` (the system draws the lights and the app the bar) |
| `fixed` | Minimum size equals maximum size |

A file drag held over a window that is not `activated` brings it to the front
after `DRAG.spring_delay_ms`, as Finder's windows spring to the front; on
Wayland the compositor decides whether to grant it.

macOS has no public tiled state: a tiled window only moves and resizes
([window designs](../research/csd-window-designs.md#2-designs-against-states)).

The look of the title bar in each state is in
[9. Titlebars](09-titlebars.md#full-screen-and-focus-mode).

### Window style

`WindowStyle` (like SwiftUI's `windowStyle`) says who frames a main window on
macOS. The compositor frames it on Linux, where the style only sets the bar
that the size limits add ([Window options](#window-options)). Under a
compositor without `limitless_window_style_v1`
([18](18-platform.md#wayland-protocols)), the kit draws the frame's outer and
inner lines itself, rounds the window and leaves its corners transparent,
except on a `Borderless`, HUD, maximized or full-screen window.
Utility windows and sheets are always `TitleBar`.

| Variant | `NSWindow` | `WindowStatus::decoration` | Use |
|---|---|---|---|
| `TitleBar` | titled, native lights | `Server` | Apps that look like any Mac app |
| `HiddenTitleBar` | titled with `fullSizeContentView`, transparent title bar, and, once a `Titlebar` is drawn, an empty `NSToolbar` whose style follows its `toolbar_style`, so the native lights sit where the kit draws its own: (18, 18) under `Unified`, (11, 12) under `UnifiedCompact`, (9, 9) under `Expanded`, `Preference` and the titled bar of a `Titlebar` with no items, (8, 8) with no `Titlebar`, as SwiftUI's `.hiddenTitleBar` | `Hybrid` | Any window with a `Titlebar`: the kit draws it and the sidebar beside the native lights, with AppKit's wallpaper tint |
| `Plain` | borderless, shadow, corner `CORNER_WINDOW.fitted` | `Client` | A frame drawn as on Linux: the kit draws the `Titlebar` and `TrafficLights`, with no wallpaper tint and the limits below |
| `Borderless` | style mask 0, clear, no shadow, `.fullScreenNone` | `Client` | SwiftUI's `.windowStyle(.plain)`: only the content shows, with no background, corners or lights; the window never becomes key or main, never resizes and never enters full screen |

In an `Application`, a `HiddenTitleBar` or `Plain` window gets no kit
`Titlebar`: the app draws its own and keeps the scenes and the standard menus
([13](13-app.md#standard-menus)).

A `Plain` window moves with `WindowControls::move_window` (a press on the
`Titlebar`): the view moves it while the button is down, because
`performWindowDragWithEvent` does not begin on macOS 27.2. It resizes from the
edge AppKit gives a resizable window. A double click on the `Titlebar` does
what `double_click_titlebar` says. Only the titled styles have the system's
shadow and the Move & Resize menu on the green light; no public API shows that
menu, so the kit's green light has none.

A `Plain` window enters AppKit's full screen (`.fullScreenPrimary` and
`toggleFullScreen`): a Space of its own and the transition of a titled window,
with square corners. The menu bar and the Dock stay hidden, because with the
menu bar AppKit lays its own title strip and dimmed lights over the window's
top edge. The kit hides its lights in full screen, so the app offers a way out
that calls `toggle_fullscreen()`.

```rust
WindowOptions::new("Notes", "com.example.notes").window_style(WindowStyle::Plain)
```

The program is [`recipes/notes_sidebar.rs`](../../crates/bk/examples/notes_sidebar.rs).

In full screen a `HiddenTitleBar` window keeps its empty `NSToolbar`, icons
only as in SwiftUI, and makes AppKit's full-screen bar clear. The kit's
`Titlebar` row and the sidebar keep their windowed place. When the pointer
reaches the top edge, AppKit brings the menu bar down with a 52 pt bar that
holds the lights. While the menu bar is shown, the window moves the glass
controls of the title bar row into that bar, in an
[`NSTitlebarAccessoryViewController`](https://developer.apple.com/documentation/appkit/nstitlebaraccessoryviewcontroller).
They ride in one row beside the lights, as in SwiftUI, and still take clicks;
a popover opened from them follows the row, and with the sidebar hidden the row
makes room for the lights. Under `WindowToolbarStyle::Expanded` the toolbar row
rides instead, in a row of its own under the lights, as SwiftUI's `.expanded`
does. Under the bar, a `Sidebar` gets a soft blurred edge as deep as the bar
reaches, as SwiftUI's sidebar does; the content beside it is left as it is.
The content does not move
([Full screen](09-titlebars.md#full-screen)).

### Resizing from the edges

On Linux, with `Client` decoration, the runner reserves a band inside the window:
`WINDOW_RESIZE.edge` (5 px) on each side and `WINDOW_RESIZE.corner` (16 px)
along each corner.

1. Over the band, the cursor shows the arrow for that edge or corner and the
   app stops receiving the motion.
2. A left-button press starts a compositor resize (`xdg_toplevel.resize`).
3. There is no band when the window is maximized, in full screen, fixed-size
   or server-decorated, nor while a button is held.

`WindowEdge` names the edge: `Top`, `Bottom`, `Left`, `Right`, `TopLeft`,
`TopRight`, `BottomLeft`, `BottomRight`. An app that draws its own grip calls
`WindowControls::get().resize(edge)` from a press.

## Scenes

An `Application` declares its windows as scenes. `.window(title, content)` is
the first, `.scene(..)` adds the others, and `.options(..)` changes the
`WindowOptions` of the scene declared last. The first scene that is not
`Settings` opens at launch; the rest open when the app asks. A scene gives each window an id, so the
app can open, front, close and list its windows, and on Linux each keeps its own saved size.

| Type | Like | What it is |
|---|---|---|
| `WindowGroup::new(id, title, content)` | `WindowGroup(id:)` | Any number of windows with the same content. `.window(..)` declares one with the id `MAIN_WINDOW` |
| `WindowGroup::for_value(id, title, \|value: T\| view)` | `WindowGroup(id:for:)` | One window per value; `T` is `Clone + PartialEq + 'static` |
| `Window::new(id, title, content)` | `Window(id:)` | One window with that id |
| `Settings::new(content)` | `Settings` | One window with the id `SETTINGS_WINDOW`. `content` draws its own title bar, as [`SettingsWindow`](12-patterns.md#settingswindow) does |

`Scene` is what `.scene(..)` takes: each type above converts into it. A
`WindowGroup` or `Window` window gets the same background and `Titlebar` as
`Application::window`.

`.scene(..)` gives each scene the app's id and name, and `Application::theme`
gives its `Theme` to every scene, declared before or after. To give one scene
another theme or size, call `Application::options` right after its
`.scene(..)` and after `Application::theme`, or `.options(..)` on the scene
type itself.

The program is [`recipes/scenes.rs`](../../crates/bk/examples/scenes.rs).

Open and close from a component of a scene window
([recipe 25](../../.claude/skills/barrierkit-app/recipes.md#25-several-windows)):

| Hook | Returns | Methods |
|---|---|---|
| `use_open_window()` | `OpenWindowAction` | `open(id)`; `open_value(value)` finds the group by the type of `value`; `open_value_in_tab(value)` opens it as a tab of this window ([Tabs](#tabs)) |
| `use_dismiss_window()` | `DismissWindowAction` | `dismiss()` closes this window; `dismiss_id(id)` closes every open window with that id |

Both panic where there is no `Application` above (a test, a `run_window` app).
A value in `open_value` or an id that no scene declares logs a warning and does
nothing.

Rules the runner applies:

1. `open(id)` on a `Window` or `Settings` fronts the window if it is open and
   opens it otherwise. On a `WindowGroup` it opens a new window each time. On a
   value group, `open_value` fronts the window whose value is equal, or opens
   a new one.
2. Opening sends `WindowControls::open_window` from the calling window. On
   Linux the runner makes another `xdg_toplevel` with smithay-client-toolkit
   (`Runtime::create_window`, as `run_window` does for the first window), so
   `freya-winit` is not involved ([ADR 0033](../decisions.md)).
3. Every scene window shares the app's `app_id`.
4. Wayland has no list of windows and no way to raise another window. The kit
   keeps its own list: a scene window adds its `WindowControls` when it mounts
   and removes it when it closes. Fronting is `make_key_and_order_front` on the
   listed controls, which asks the compositor with the last input serial.
   The [Window menu](13-app.md#the-window-menu) shows that list.
5. On Linux each scene saves its own size (`WindowOptions::scene`).
6. The app is not restored with the windows that were open, and no scene
   sets its position: xdg-shell gives a client neither.

Not built: `defaultLaunchBehavior`, `openSettings` and `SettingsLink`,
`openWindow(id:value:)`, `dismissWindow(value:)`, `handlesExternalEvents`, a
`Codable` value that restores the window, and a Window menu title that follows
`set_title` (the list keeps the title the scene declared).

## Tabs

Windows whose scenes share a `tabbing_identifier` can be tabs of one window, as
AppKit's window tabbing. SwiftUI has no modifier: it gives each `WindowGroup`
an identifier of its own and makes a single `Window` `.disallowed`. In the kit
tabbing is opt-in, so Settings, About and utility windows never become tabs,
and an app gives the same id to the scenes whose windows tab together.

1. `open_value_in_tab(value)` opens like `open_value`, but a new window joins
   the calling window's tabs, last and selected, as Finder's New Tab and
   ⌘-double-click. `NEW_TAB` opens the new-window scene that way, and so does the
   tab bar's "+".
2. Every tab is a window of its scene, with its own component tree and state.
3. On macOS the tab bar, the tab overview, dragging a tab out or into another
   window, reordering, the close buttons and all their motion are AppKit's.
   The tab actions are AppKit's own items, which validate and retitle themselves
   ([13](13-app.md#standard-menus)). AppKit saves the Show Tab Bar choice per
   identifier in the app's defaults (`NSWindowTabbingShoudShowTabBarKey-<id>`).
4. While the tab bar shows, the window's `Titlebar` grows to the top of the
   content AppKit gives (`contentLayoutRect`: 88 under a unified bar, the 28 pt
   tab bar and its 8 pt margin), so a `safe_area_bar`'s content keeps clear of it
   as Finder's does.
5. On Linux the kit keeps the tabs: a window is one `xdg_toplevel` that shows
   one tab's view and keeps the others with their state, and nothing new is
   declared to the compositor. Each tab has an id of its own (a region the
   compositor forgets at once), so it keeps it when it moves. The `Titlebar`
   draws the kit's tab bar under its row while the window has more than one
   tab or Show Tab Bar: equal tabs, the selected one a darker capsule, a lighter
   hovered one with its close button, a "+", and Finder's springs as a tab comes
   and goes (`ctdesign::TAB_BAR`). The track and the "+" are Liquid Glass: they
   declare their shapes to the compositor through limitless, as the toolbar's
   capsules do, and fall back to their tint where it composes no glass. Previous and Next Tab wrap around; Move Tab to New
   Window gives the tab a toplevel of its own; Merge All Windows brings the
   tabs of every window with the same identifier into this one, last. A file
   drag held over another tab selects it after `DRAG.spring_delay_ms`, so the
   drop lands in its view, as Finder's tabs spring open. Files dropped on a tab
   go to that tab's window, which comes to the front, and files dropped on the
   "+" open in new tabs: each window says what to do with `app::use_tab_drop`
   (`(paths, false)` for its tab, `(paths, true)` for its "+"). Not built
   there: the tab overview (Show All Tabs stays disabled), dragging tabs, and
   keeping Show Tab Bar for new windows.

## Utility windows

A utility window is a floating panel, like SwiftUI's `UtilityWindow` or an
inspector. `app::UtilityWindow` is in the prelude:

```rust
UtilityWindow::new(tr!("inspector"), "com.example.notes", || Inspector)
    .options(|window| window.size((260, 360)))
    .open();
```

`UtilityWindow::new(title, app_id, content)` builds the `WindowOptions` from
`title` and `app_id`, as `WindowOptions::new` does. `content` is a closure that
returns the view. `.options(|window| ..)` changes those options. Unlike
`Application::window` ([13](13-app.md)), it adds no title bar and no
background: `content` draws its own `Titlebar` if it wants one.

1. Call `.open()` from a component of the window that owns the panel.
2. On Linux the runner creates another `xdg_toplevel` with `set_parent`
   towards that window, so the compositor keeps it on top and groups it with
   it. On macOS it is a titled child window of that window, kept above it.
3. It neither saves nor restores its size. On Linux it takes the parent's
   `app_id`.
4. On Linux, before its first commit it declares itself a panel
   (`limitless_window_style_v1.set_panel`, version 3) with
   `WindowOptions::panel`. A panel is never the main window: while it holds
   the keyboard, its parent stays active. Without version 3 it behaves like a
   normal window.
5. A `Titlebar` inside it switches to `close_only`: a panel does not minimize.
   Where the kit draws the bar (Linux without server decorations), it is
   AppKit's utility bar: `TITLEBAR_UTILITY_HEIGHT` (24) tall, the close button
   alone (`TrafficLights::utility`), its disc `TRAFFIC_UTILITY_SIZE` (10) wide
   at `TRAFFIC_UTILITY_ORIGIN` (8, 8), as Finder's View Options measures on
   macOS 27.2, the bar filled with `toolbar-bg` (#262626 in dark) over the
   `toolbar-line` hairline at y 24, and the title in `UTILITY_TITLE`, secondary
   ink, as Finder's View Options. A titled window's kit bar lies over the
   content, which starts below it.
6. On Linux, Esc closes it when no text field is focused, and menu shortcuts
   pressed in it go to its parent's menu, as in an `NSPanel`.
7. Closing it removes only the panel; the app keeps running.

`PanelBehavior` has three flags and `utility_bar`; `PanelBehavior::UTILITY` sets all four, as
SwiftUI's `UtilityWindow` does. `PanelBehavior::COLOR` keeps the full title bar, as
`NSColorPanel`. A utility window applies them on Linux only.
A scene's window given `.panel(..)` (a `WindowGroup` the app opens by value,
like Finder's View Options) is a panel with no parent on both systems: on
Linux the steps above without `set_parent`; on macOS an `NSPanel` with the
utility title bar and no minimize button, ordered front without the keyboard,
so the window that opened it keeps the menu bar. It does not keep the app
running. On macOS a press on a text field in it does not ask for the keyboard
yet.

| Field | Like | Effect |
|---|---|---|
| `hides_on_deactivate` | [`NSWindow.hidesOnDeactivate`](https://developer.apple.com/documentation/appkit/nswindow/hidesondeactivate) | The compositor hides it while another app is active |
| `floating` | [`NSPanel.isFloatingPanel`](https://developer.apple.com/documentation/appkit/nspanel/isfloatingpanel) | It stays above every window of its app |
| `key_only_if_needed` | [`NSPanel.becomesKeyOnlyIfNeeded`](https://developer.apple.com/documentation/appkit/nspanel/becomeskeyonlyifneeded) | A press does not give it the keyboard. The kit asks for it, with an [xdg-activation](https://wayland.app/protocols/xdg-activation-v1) token from that press, only when the press lands on a text field or starts a title bar drag |

`WindowOptions::hud(true)` gives a window the HUD look of `NSPanel`
(`hudWindow`), which the HIG keeps for photo, video and slide apps
([Panels](https://developer.apple.com/design/human-interface-guidelines/panels)):

1. On macOS it is an `NSPanel` with `.hudWindow` and `.utilityWindow`, which
   only a panel takes, and the behavior of `PanelBehavior::UTILITY`. On Linux
   the window clears with `HUD_BACKGROUND`, which is translucent, so
   it declares no opaque region and the compositor blurs what is behind it.
   Apple does not publish the material color; `#1e1e1e` at 85 % is an
   approximation.
2. All its content uses the dark scheme, whatever the app's is.
3. Its `Titlebar` switches to `close_only`.
4. The content should not paint its own background, so the material shows.

## Popups

A popup is a surface attached to the window (an `xdg_popup` on Linux; on
macOS a child `NSPanel`, or an `NSPopover` for a `Popover`): menus, pop-up
buttons, popovers and tooltips use one
([7. Menus and popovers](07-menus-and-popovers.md)).
For your own:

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
// later
Popups::get().close(id);
```

`PopupSpec` fields map to `xdg_positioner`:

| Field | Default | What it is |
|---|---|---|
| `anchor_rect` | `(0, 0, 0, 0)` | `(x, y, width, height)` of the anchor rectangle, in the parent's logical pixels |
| `anchor` | `TopLeft` | The point of the anchor rectangle the popup attaches to (`PopupAnchor`) |
| `gravity` | `TopLeft` | The direction the popup grows from that point (`PopupGravity`) |
| `offset` | `(0, 0)` | A shift from the attachment point |
| `size` | `(100, 100)` | The popup size in logical pixels |
| `constraint_adjustment` | all off | What the compositor may do when the popup does not fit |
| `grab` | `false` | Takes the pointer and keyboard grab. A click outside then dismisses it |
| `sheet` | `false` | A sheet's corners over the popover material, which blurs what lies behind it as Finder's Customize Toolbar sheet does (AppKit's sheet material does not blur): AppKit's on macOS, Malaysia's on Linux, as the toolbar's customization palette; elsewhere the content paints its surface |
| `on_dismissed` | `None` | Called when the popup closes, by `close` or by the compositor |

`PopupAnchor` and `PopupGravity` have the same eight values: `TopLeft`,
`Top`, `TopRight`, `Left`, `Right`, `BottomLeft`, `Bottom`, `BottomRight`.

`PopupConstraintAdjustment` has five flags: `flip_x`, `flip_y` (mirror to the
other side), `slide_x`, `slide_y` (move along the edge) and `resize_y` (shrink
the height).

Rules the runner applies:

1. `Popups::get().open` called from inside a popup opens a child of that
   popup; from a window, a child of the window.
2. A popup can only grab if its parent popup grabbed too (`xdg_popup.grab`).
3. Closing a popup closes its children first. Closing a window closes its
   popups.
4. One top-level grabbing popup exists at a time in the app: opening another
   closes it first, as macOS and xdg-shell do; on macOS a secondary click does
   not move the key window, so the open menu would otherwise stay.
5. `open` returns a `PopupId` at once; the surface is created on the next
   turn of the event loop.
5. `open_popover(spec, content, shape)` opens a popup with a popover's
   corner and arrow ([7. Menus and popovers](07-menus-and-popovers.md#other-popover-shapes)).
   `reposition(id, spec)` moves an open popup with a new `PopupSpec`.

Inside the popup's content, `PopupHandle::get()` gives the popup itself:

| Method | Effect |
|---|---|
| `id()` | Its `PopupId` |
| `close()` | Closes it |
| `reposition(spec)` | Moves it with a new `PopupSpec` (`xdg_popup.reposition`) |
| `open_child(spec, content)` | Opens a child popup |
| `opens_left()` | `true` when the compositor placed it to the left of its anchor (a flipped submenu) |
| `placed()` | Its top left in the parent window as the system placed it, after a slide that keeps it on screen (the toolbar's customization palette measures drags from it) |
| `scroll_shift()`, `set_scroll_shift(f32)` | How far its content is scrolled, so children anchor to the visible row |

## Timers

`Timers::get()` runs code on the UI thread later. The runner polls and redraws
after each callback. Call it in a component, a hook or an event handler, and
move a clone into a callback that needs it: a timer callback runs outside the
component tree, where `Timers::get()` panics.

| Method | Effect |
|---|---|
| `after(delay, f)` | Calls `f` once after `delay` |
| `every(interval, f) -> Timer` | Calls `f` every `interval` until `invalidate()` on the `Timer` it returns |
| `wakeup(f) -> WakeHandle` | Registers `f` until `invalidate()` on the handle it returns |

`WakeHandle` is `Send`: another thread calls `wake()` to make the UI thread
run the `wakeup` callback of that handle. Use it to show the result of
background work:

```rust
let wake = Timers::get().wakeup(move || result.set(take_result()));
std::thread::spawn(move || {
    compute();
    wake.wake();
});
```

To draw again at a steady pace while something runs, call `use_timeline(active, every)`
from `bk::app` on every render, like SwiftUI's `TimelineView(.periodic(from:by:))`. It
renders the component every `every` while `active` is `true` and stops when it is `false`
([recipe 9](../../.claude/skills/barrierkit-app/recipes.md#9-a-stopwatch)).

```rust
// ✗ an `after` that schedules the next `after`
// ✓
use_timeline(running, Duration::from_millis(10));
```

## Input helpers

`inserts_text(modifiers)` is `true` when a key press with those modifiers
types text: neither Control, Alt nor Super is held. Shift alone still types.

`modifier_flags()` returns the modifier keys held now, for a pointer handler:
a pointer event carries none.

## Menu address

`MainMenuAddress { service, path }` is the D-Bus address of a window's menu
bar menu. The runner publishes it to the compositor with
`org_kde_kwin_appmenu`; a shell reads it back for each window.
On Linux `ObjectId` is the Wayland object id
(re-exported from `wayland-backend`) that identifies a surface in those
lists.

## Documents and file dialogs

SwiftUI: `.fileImporter`, `.fileExporter`, `.fileDialogDefaultDirectory`, `.onOpenURL`
and `DocumentGroup`; AppKit: `NSOpenPanel`, `NSSavePanel` and `NSDocument`. The programs are
[`recipes/file_dialogs.rs`](../../crates/bk/examples/file_dialogs.rs) and
[`recipes/documents.rs`](../../crates/bk/examples/documents.rs).

1. **Choose files.** `.file_importer(is_presented, types, multiple, on_completion)` and `.file_exporter(is_presented, "Name.png", types, on_completion)` take a `State<bool>`, as `sheet` does. `types` is a `Vec<ContentType>`: `ContentType::extension("png")` or `ContentType::Folder`. An empty list allows every file. `on_completion` runs only when the user chose.
2. **Start folder.** `.file_dialog_default_directory(path)` wraps a view; the dialogs of the views below it start there. For a dialog of your own use `FileDialog::open()` or `FileDialog::save(name)`, `.directory(path)` and `.present(&WindowControls::get()).await`; `.try_present(..)` returns `None` instead when the system has no file chooser (a Linux desktop without the FileChooser portal), so the app can say so.
3. **Where it opens.** On macOS the dialog is a sheet of the window. On Linux the FileChooser portal opens it without a parent; the extensions become its filters, in any case, and the start folder its `current_folder`.
4. **Make a window a document.** Call `use_document(|path| write(path))` in the window's component. It returns a `Document`.
5. **Keep it dirty.** `document.set_edited(true)` when the content differs from the file, `false` when it matches. An edited window shows the dot in its close button.
6. **Save.** `document.save().await` writes through your closure, asking for a file first when `document.url()` is `None`. Use it for the Save command.
7. **Close.** Closing an edited window (its close button, the compositor's close request, `WindowControls::close()`) shows the "Do you want to save the changes made to the document “name”?" sheet with Save, Cancel and Don’t Save. Save writes and closes; a write that fails keeps the window open. Quit asks for the first edited window first. On macOS the sheet is an `NSAlert`; Cmd-W and Cmd-Q go through the same delegate methods but were not run. On Linux it is the kit's `Alert` in a sheet window, and there is no dirty dot.
8. **Open.** `.on_open_url(|url: OpenedUrl| ..)` runs for each file (`OpenedUrl::File(path)`) or address (`OpenedUrl::Other(text)`) that Finder, `open` or a link hands to the app. The app declares `CFBundleDocumentTypes` and `CFBundleURLTypes` in its `Info.plist`; the kit does not generate it.

Not built: `UTType` filters, `FileDocument`, `DocumentGroup`, autosave and versions, and a recent-documents menu. The kit does not use `NSDocument`: it would be a second owner of the file and of the window.

## Errors

`run_window` returns `RunError` when the window cannot run:

| Variant | Raised when |
|---|---|
| `NoDisplay` | `$WAYLAND_DISPLAY` names no reachable socket |
| `Wayland`, `Registry` | The connection or the registry fails |
| `MissingGlobal(name)` | A [needed global](18-platform.md#wayland-protocols) is missing, or one a shell surface needs |
| `Vulkan(reason)` | No `libvulkan`, no GPU that can present, or the surface lacks the swapchain format |
| `Skia` | Skia cannot create its GPU context: Vulkan on Linux; on macOS, no Metal device, queue or context |
| `DeviceLost` | The GPU device cannot be recreated, or is lost again after two recreations without a presented frame; a swapchain image not ready within one second counts as a loss |
| `SurfaceLost` | Never returned: the runner creates a new Vulkan surface and swapchain |
| `LayerSize` | A shell `LayerSpec` leaves a size at 0 without anchoring both opposite edges |
| `NoWindow` | `Application::run` finds no scene to open at launch (only `Settings`, or none) |
| `EventLoop(reason)` | A `calloop` source cannot be created or the loop fails |
| `Io` | The appearance watcher cannot start |

On macOS the runner returns only `EventLoop` and `Skia`, and
`Application::run` `NoWindow`; the other variants are Linux's.

Next: [9. Titlebars](09-titlebars.md).
