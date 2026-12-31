# 18. Platform

**Goal:** know what the runner does under a window, and which protocols and
services it uses on Linux and macOS.
**Scope:** from `run_window` to the frame on screen. The window API is in
[8](08-windows.md), the desktop services an app calls in [13](13-app.md).
Shell surfaces are not part of the kit.
**Reader:** whoever works inside the kit, or debugs an app on a compositor
other than Malaysia.
**Input:** an app that runs a window ([2](02-first-app.md)).
**Output:** the knowledge to tell why a protocol or a frame is missing.

## Steps

1. To follow a window to the screen on Linux, read [The runner](#the-runner)
   and [The frame](#the-frame).
2. When a feature is missing, find its global in
   [Wayland protocols](#wayland-protocols) or its bus name in
   [Desktop services](#desktop-services).
3. On a Mac, read [The macOS runner](#the-macos-runner) and
   [Build and check on macOS](#build-and-check-on-macos). On Linux,
   `./dev.sh check` runs inside `nix develop`.
4. To compare both systems, read
   [Who provides what on each platform](#who-provides-what-on-each-platform).

## The runner

`run_window` and every scene share one runner (`platform::runtime::Runtime`).
It does this, in order:

1. Connects to `$WAYLAND_DISPLAY` with smithay-client-toolkit and binds the
   [globals](#wayland-protocols).
2. Creates the Vulkan device and the Skia context ([Vulkan](#vulkan-and-skia)).
3. Creates the surface: an `xdg_toplevel`, or a `zwlr_layer_surface_v1` per
   output for a `WindowLevel::DesktopIcon` scene
   ([8](08-windows.md#window-options)).
4. Runs a `calloop` loop with these sources:

| Source | Wakes up when | Then |
|---|---|---|
| Wayland | The compositor sends events | Input, configure, frame callbacks |
| Freya ping | A component changes state or asks for a redraw | Polls every surface, opens pending popups and windows, installs timers, requests frame callbacks |
| Wake ping | A `WakeHandle`, a D-Bus menu or another thread wakes the app | Runs the woken callbacks and menu actions, then polls |
| Preferences ([4](04-appearance-and-tokens.md#preferences)) | `Change::Appearance` | Applies the whole appearance at once, redraws every surface and bumps the defaults revision |
| The same source | `Change::Keys` of `window` or a domain `use_defaults`, `use_watched` or `use_app_storage` reads | Bumps the defaults revision; the title bar reads `window.domain` |
| Settings portal | `org.freedesktop.appearance` answers or changes `color-scheme`, `contrast` or `reduced-motion`; the first frame waits for it 250 ms at most; not in an app built with `shell` while it runs on Malaysia | Resolves the appearance and redraws every surface |
| Idle timer, every 10 s | From a drawing until 10 s pass without one | Releases Skia GPU resources unused for 10 s |

The loop ends when the last main window closes (utility windows do not
count), or when the Vulkan device is lost again after two recreations without a
presented frame. A lost device is destroyed and recreated with every surface;
a swapchain image not ready within one second counts as lost, and a presented
frame resets the count. Debug builds fake one loss after `n` draws with
`BARRIERKIT_LOSE_DEVICE_AT=n`.

## The frame

A surface draws only when something changed. A change requests a frame
callback, which steps the animations and draws. The runner requests the next
callback before it presents, so the request travels in the buffer's commit:
Mutter answers a request in a later, empty commit one refresh late. One draw:

1. Picks the background: the appearance's toplevel background for windows,
   `HUD_BACKGROUND` for a HUD, transparent for layer and popup surfaces.
2. Acquires the next swapchain image.
3. Lays out the tree with `torin` and settles the `on_sized` reactions, so a
   live resize paints the new layout.
4. Sends the sidebar glass panels and the opaque region (the background minus
   the panels), in the commit of the buffer they describe.
5. Opens, moves and closes the window's
   [chrome sub-surfaces](#glass-over-the-windows-content) and acquires their images.
6. Records the tree with Skia: chrome nodes on their sub-surfaces' canvases,
   the rest on the window's.
7. Submits and presents, the chromes first and the window last.

### The first frame

The first draw happens on the first configure, without a frame callback: an
acked size must arrive with a buffer, and a compositor may not send frame
callbacks to a surface without content. If it fails, the runner recreates the
swapchain and draws once more.

### Scale

With `wp_viewporter` and `wp_fractional_scale_manager_v1`, the buffer has the
fractional size and a viewport maps it to the logical size. Without them, the
runner uses the integer buffer scale.

## Vulkan and Skia

| Step | Detail |
|---|---|
| Loader | `libvulkan`, the system loader |
| Instance | `VK_KHR_surface`, `VK_KHR_wayland_surface`; with Vulkan 1.1, also `VK_KHR_get_surface_capabilities2` and `VK_EXT_surface_maintenance1` when present |
| Device | The first GPU with a graphics queue that can present; Mesa's device-select layer lists the compositor's GPU first |
| Device extensions | `VK_KHR_swapchain`; `VK_EXT_swapchain_maintenance1` when present fences are supported |
| Context | One Skia `DirectContext` per process, with a 128 MB resource cache |
| Swapchain | One per surface, chrome sub-surfaces included. `B8G8R8A8_UNORM`, sRGB. `MAILBOX` with 3 images when available, else `FIFO` with 2. Premultiplied alpha when supported |

Frame callbacks already pace the redraws, so the runner prefers `MAILBOX`
([freya#2260](https://github.com/marc2332/freya/issues/2260)). Why Vulkan:
[ADR 0056](../decisions.md).

## Wayland protocols

Every global but `wl_compositor`, `wl_shm` and `xdg_wm_base` is optional: the
runner continues without it. `sctk` means the range
smithay-client-toolkit 0.20 binds.

| Global | Version | What for | Without it |
|---|---|---|---|
| `wl_compositor` | sctk | Surfaces | `MissingGlobal("wl_compositor")` |
| `xdg_wm_base` | sctk | Toplevels and popups | `run_window` returns `MissingGlobal("xdg_wm_base")` |
| `wl_subcompositor` | sctk | The [chrome sub-surfaces](#glass-over-the-windows-content) | No compositor glass: the kit draws a flat fill |
| `wl_seat` | sctk | Pointer, keyboard and touch | No input |
| `wl_output` | sctk | Outputs | — |
| `zxdg_decoration_manager_v1` | 1 | The kit asks for client-side decoration; a server-side answer turns off edge resizing | Client-side |
| `wp_viewporter` + `wp_fractional_scale_manager_v1` | 1 | [Fractional scale](#scale) | Integer scale |
| `wl_shm` | sctk | The picture under a drag; the cursor without the next row | `MissingGlobal("wl_shm")` |
| `wp_cursor_shape_manager_v1` | sctk | The compositor draws the cursor of each component | The kit draws it from the cursor theme (`XCURSOR_THEME`, `XCURSOR_SIZE`) |
| `xdg_activation_v1` | 1 | Raising a window; giving the keyboard to a panel; `portal::activation_token` | The window stays where it is; a launched app may open behind |
| `xdg_wm_dialog_v1` | 1 | Marks a sheet window modal over its parent | The compositor does not know the sheet is modal |
| `zxdg_exporter_v2`, `zxdg_importer_v2` | 1 | Names a window for a portal's dialog; puts a window over another app's (`WindowControls::attach_to`) | The dialog is a window on its own |
| `wl_data_device_manager` | sctk | Clipboard and drag and drop | No clipboard |
| `zwp_keyboard_shortcuts_inhibit_manager_v1` | 1 | A field that records a shortcut gets the desktop's own (`WindowControls::inhibit_system_shortcuts`) | The desktop keeps its shortcuts |
| `zwp_text_input_manager_v3` | 1 | Input methods: preedit, which the focused field draws, and commit; `delete_surrounding_text` is not applied | Keys only |
| `org_kde_kwin_appmenu_manager` | 1 | Announces a window's D-Bus menu to the global menu bar | No global menu |
| `zwlr_layer_shell_v1` | sctk | The desktop scene | The desktop does not open |
| `limitless_focus_manager_v1` | 1–11 | Focus mode; from 2, `set_overlay` and the bar height; from 3, the wallpaper behind the window; from 4, the window's desktop; from 5, how light the glass under a popup is (`theme::over_glass`); from 6, the focused window's menu address, and from 7 its GTK menus and process id, which only the shell gets; from 8, `set_bar_top`, the bar's place in each frame; from 10, `click_wallpaper`, a click on the bare desktop; from 11, `move_focus`, the [focus shortcuts](#input-and-focus). The kit does not send 9's `close_window` | No focus mode notices, wallpaper tint or desktop |
| `limitless_window_style_v1` | 1–9 | `set_bar` with the `Titlebar`'s bar; `set_popover` (2) for popups; `set_panel` (3) for utility windows; `set_popover_shape` (7) for a `PopoverShape` popup; `set_knobs` (9) for a held [knob](#held-knobs); 4, 5 and 8 carry shell requests ([ADR 0091](../decisions.md)) | The kit frames and rounds the window itself ([8](08-windows.md#window-style)); below 2 it also draws each popup's outline and shadow ([7](07-menus-and-popovers.md#the-popup-surface-on-linux)) |
| `limitless_effects_v1` | 1–9 | Glass over and behind the window's content: the sidebar's `behind_window` visual effect; per chrome a `within_window` visual effect or a glass effect (with a container when glasses merge) and a scroll edge effect; the `inspector` and `alert` materials (2); capsule ids and overflow (3); a visual effect's opacity (4) and rotation (5); for a popup's glass, a corner and a clip per rect (6) and a clear or regular style per rect (9) ([ADR 0091](../decisions.md)) | The sidebar and chromes are a flat fill the kit draws |

The `limitless_*` protocols are Malaysia's, in `crates/limitless/protocols/`.
Focus and window style carry a fraction as thousandths in a `u32`
(`ctdesign::THOUSANDTHS`); effects carry an opacity, a rotation and a tint as `fixed`.
`limitless_expansion_v1`, `limitless_arrange_v1` and `limitless_backdrop_v1`
live there for Malaysia's own tools; the kit does not bind them.

### Held knobs

A held `Slider`, `LevelSlider` or `Switch` knob is glass the compositor draws
above the surface (`set_knobs`), on a window, a popup or a shell surface alike. Before each commit the control sends the
knob's rectangle in surface-local logical pixels, its `Knob` kind and its tint,
and fades its own knob out as it grows and back in as it shrinks; the compositor adds the border and the shadow. Without version 9 the knob is
the opaque `knob` paint. On macOS the lens is a native glass view, which fades in and out with it
([15](15-backdrops-and-media.md#on-macos)).

## Input and focus

- Keys go to the surface with keyboard focus; with none they are dropped.
- Before a key reaches the tree, the runner matches it against the window's
  `MainMenu` shortcuts ([13](13-app.md#actions-and-shortcuts)).
- On Linux, while Control or Super is held, a key that types another script
  counts as the Latin letter or digit of the user's Latin layout, or of a US
  keyboard without one: `Ctrl+C` copies with a Russian or Greek layout.
- `Escape` closes a utility window unless a text field has focus. A sheet gets
  the key: an `Alert` answers it with its cancel button.
- Key repeat follows the compositor's rate and delay. Before each repeat the
  kit asks the compositor to answer, as GTK does, so a compositor that falls
  behind does not turn one press into many letters.
- Tab and Shift+Tab move the focus to the next or previous node; Up and Down
  move it inside a group. A focus move shows the focus ring. Tab scrolls the
  least that shows the whole control.
- On Linux, with Malaysia's Keyboard Navigation off (`keyboard-navigation =
  false` in the `keyboard` domain), Tab and Shift+Tab move only between text
  fields and lists, as AppKit does with Full Keyboard Access off; a menu bar
  also keeps moving between its menus. A screen reader still reaches every
  control. macOS keeps moving to every control.
- On Malaysia, Control+F5 moves the focus to the first control of the
  window's `Titlebar`, and Control+Return opens the contextual menu of the
  focused element: the kit sends it a right click, on the selected row if it
  is a list. The compositor asks for both with `move_focus`. On Linux the Menu
  key and Shift+F10 open that menu too, as in GTK; over an open menu they do
  nothing.
- Touch events go to the surface where the touch started. Malaysia sends
  pointer and touch events over a chrome sub-surface to the window's surface,
  in window coordinates, so the runner maps nothing.
- The cursor is the one the topmost hovered element declares with
  `.cursor(icon)`; a view that drags declares it on its container while the
  drag lasts.

## Glass over the window's content

**Goal:** draw the glass of `TopGlass`, `Material` and the glass effects with
the compositor's blur, over the window's own content.
**Scope:** a window on a compositor that offers `limitless_effects_v1` and
`wl_subcompositor`; elsewhere the kit draws a flat fill
([15](15-backdrops-and-media.md#who-draws-the-blur)). The decision is
[ADR 0091](../decisions.md).
**Reader:** whoever changes the runner, or checks the glass on a real session.
**Input:** a laid-out tree with declared glass. **Output:** one sub-surface per
chrome, and the effect objects that describe it.

1. After each layout, the runner reads the tree for glass leaves
   (`platform::backdrop::collect`). The element that holds a leaf is a chrome;
   chromes that contain one another merge; a holder with nothing beside it is
   skipped.
2. For each chrome it opens a synchronized `wl_subsurface` above the window's
   surface, with its own `wp_viewport` and swapchain, and keeps its effect
   objects, changed before its buffer and only when they changed.
3. It draws the chrome nodes on the sub-surface's canvas, shifted by its
   origin, and the rest on the window's, then presents the sub-surfaces and the
   window last. The window's commit applies theirs.
4. A chrome that left the tree is emptied in that same commit and closes once
   it was shown: a destroyed sub-surface disappears at once, while the commit
   waits for the GPU to finish what replaces it.

A chrome that cannot be opened is dropped, and its glass stays transparent. A
lost Vulkan device closes every chrome; the next draw opens them again.

### Try it under Malaysia

Needs a Linux machine with a GPU and Vulkan, a Malaysia that serves
`limitless_effects_v1`, and the kit checked out beside it as `../barrierkit`.

1. Terminal 1, in Malaysia: `nix develop`, then `./dev.sh kit-local`,
   `./dev.sh build` and `./dev.sh lab`. Leave it running.
2. Terminal 2, in the kit: `nix develop`. Add `bk::init_tracing();` as the
   first line of `main` in `crates/bk/examples/glass_window.rs` (the examples
   install no logger; do not commit it). Open the window on the session's socket:

   ```sh
   socket=$(cd ../malaysia && ./dev.sh log | sed -n 's/.*listening on the Wayland socket socket=\(wayland-[0-9]*\).*/\1/p' | tail -n 1)
   WAYLAND_DISPLAY=$socket RUST_LOG=bk::chrome=debug cargo run -p bk --features tracy --example glass_window
   ```

3. Check the window of [`glass_window`](../../crates/bk/examples/glass_window.rs):
   - The log shows two `chrome surface opened` lines: the title bar and the
     card at the bottom right. Without `limitless_effects_v1` it shows none and
     the bar is a flat fill.
   - Scroll the list: under the title bar the rows are blurred and fade out
     toward the bar's bottom; the title and traffic lights stay sharp; the blur
     follows the scroll with no lag. The card shows the rows blurred behind its
     sharp label.
   - Drag the window by the bar, press the traffic lights, resize: nothing
     flickers. Scroll with the pointer over the bar.
   - Turn on `reduce_transparency` ([4](04-appearance-and-tokens.md#the-appearance-file)):
     the bar and the card become opaque, and the chromes stay open.
4. Send back the log, what looked wrong, and any protocol error in the
   compositor's log.

## The macOS runner

**Goal:** know what an app does on macOS arm64.
**Scope:** `run_window` on `aarch64-apple-darwin`.
**Reader:** whoever runs a kit app on a Mac.
**Input:** an app built with `cargo run -p bk --example <name>`.
**Output:** a window with the system frame or the kit's, and the kit's content.

`platform/macos/` replaces the Wayland runner. It draws with Skia on Metal into
a `CAMetalLayer` and wakes the kit's `calloop` pings from AppKit's run loop. A
window draws at once when it was idle, then at most once per display refresh,
driven by a `CADisplayLink` that pauses when nothing is due. A resize draws at
once. A window that other windows cover, or a minimized one, steps its
animations once a second.

| Works | Missing |
|---|---|
| An `NSWindow` with the system title bar and traffic lights, min and max size, title; `WindowStyle::HiddenTitleBar` keeps the native lights and the kit draws the bar beside them; `WindowStyle::Plain` is a borderless window with the kit's `Titlebar` and `TrafficLights`, moved and resized by AppKit ([8](08-windows.md#window-style)); window tabs | The menu bar over a `Plain` window in full screen |
| Popups (menus, pop-up buttons, tooltips, popovers) as child panels with a native material, placed by `xdg_positioner`'s rules; a grabbing popup takes the keyboard and closes when it loses it. A `PopoverShape` popup has its arrow (`arrow.rs`, [7](07-menus-and-popovers.md#other-popover-shapes)) | Glass drawn under other surfaces, continuous corners on a popover with an arrow |
| Sheets with `beginSheet`; utility windows as child windows; a scene's panel as a floating `NSPanel` | Dropping text or images onto a window |
| Input methods and dead keys through `NSTextInputClient`, in a window or a popup: the focused field draws the composing text, a click keeps it, a held key's accents replace its letter, a key the input method leaves reaches the app; candidates at the focused field | The text around the cursor, which Look Up and dictation's corrections read; a CJK input method (not run) |
| Mouse, scroll, keyboard (⌘ acts as Ctrl and ⌃ as Super), cursors | |
| The menu bar from the key window's `MainMenu` ([13](13-app.md#standard-menus)): ⌘ key equivalents, checkmarks, disabled items, symbol and bitmap icons, palettes; a change writes only the items it touches. A key that edits a focused text field goes to the field | Search fields, badges, SVG and swatch icons of a menu item; `Header` is a disabled item |
| Live resize, scale from `backingScaleFactor` (not run at 2x), close, ⌘Q | |
| `portal` as `NSOpenPanel`, `NSSavePanel`, `NSWorkspace`, `NSSharingService` and LaunchServices' print event (`panels.rs`) | |
| `Secrets` as the login Keychain (`keychain.rs`) | |
| `launch` as a lock and a socket in `$TMPDIR`; a second run forwards its files (`instance.rs`) | `ActivateAction` |
| `WindowOptions::status_item` as an `NSStatusItem` (`status.rs`) | A status item that changes after the window opens |
| `notifications::post` and `portal::notify` as `UNUserNotificationCenter` banners, for a bundled app; the click callbacks of the last 32 posts wait (`notifications.rs`) | Action buttons; a banner on screen (not run) |
| `Timers`, `WakeHandle`, the typed clipboard, dragging typed data out | `ShapeStyle::Material` blur (it paints the tint) |
| The sidebar glass, `Material`, `TopGlass`, the glass bars, toolbar controls, `glass_effect` and `GlassContainer` as native views on macOS 26 and later, with a Metal chrome above ([15](15-backdrops-and-media.md#on-macos)); under Reduce Transparency AppKit's solid; below 26 the kit's opaque fill | SwiftUI's lens over a pressed segment and its press glow on content buttons; `tint`, `interactive`, `glassEffectUnion`, a shape per corner; AppKit's title bar per column of a split view |

The window and its popups follow the system's light or dark live
([4](04-appearance-and-tokens.md#the-systems-light-or-dark)). Increase
Contrast and Reduce Motion add to the file's (`system.rs`) at launch and on
each change. Reduce Transparency is the system's alone, since the file's
default is solid. The `shell` feature builds on macOS and adds nothing:
`bk::extension` is empty.

### Build and check on macOS

**Goal:** build the kit and run `./dev.sh check` on a Mac.
**Reader:** whoever works on `platform/macos/`.
**Input:** the repository, Xcode's command line tools and `rustup`; no Nix
(the flake lists Linux systems only).
**Output:** the checks of `check()` in [`dev.sh`](../../dev.sh).

1. `rust-toolchain.toml` makes `rustup` fetch the toolchain with `rustfmt` and
   `clippy` on the first `cargo` run.
2. Run `./dev.sh check` from the repository root; on macOS it does not ask for
   `nix develop`. It runs what `check()` in [`dev.sh`](../../dev.sh) lists.
   Once `rustup target add aarch64-unknown-linux-gnu` has run, clippy also reads
   `platform/linux/`; building it and running its tests need Linux.
3. Optional: `./dev.sh macos-smoke` opens every example as an app
   ([Smoke test](#smoke-test-on-macos)).

### Smoke test on macOS

**Goal:** know that every example still opens a window on macOS.
**Reader:** whoever changes `platform/macos/` or an example.
**Input:** a logged-in, unlocked session; `./dev.sh macos-smoke [example...]`;
`SMOKE_SECONDS` (default 3) per example; `CAPTURE_DIR`, optional, for a PNG of
each window.
**Output:** one `PASS name` or `FAIL name: reason` line per example, with up to
three error lines of a failed log, a last `<n> failed` line, and exit status 1
when any failed.

1. Run one screen-driving script at a time: nothing serializes them.
2. The script builds the examples, wraps each in an ad-hoc signed app bundle in
   a temporary directory and opens it with `open -n`.
3. It waits up to ten seconds for a window of that process (the CoreGraphics
   window list, no permission needed), then `SMOKE_SECONDS`.
4. It fails the example when no window appeared, the process exited or the
   window went away; otherwise it ends the process.

### A window in a test

**Goal:** catch a crash of a whole window (a hook-order panic, a missing
context) in `cargo test`, without a screen.
**Reader:** an app or kit author who writes tests.
**Input:** `bk` with the `testing` feature under `[dev-dependencies]`.
**Output:** a `testing::TestWindow`, whose `runner` is Freya's `TestingRunner`.

1. `TestWindow::new(app, size)` opens the `Application`'s first window in the
   test runner and lays it out once.
2. It gives the window its `WindowControls`, `Timers` and menu actions. No
   system window backs it, so window commands go nowhere.
3. `perform(action)` sends a menu action to every `use_menu_action` of the
   window and updates it; `runner` clicks, types and reads the layout.
4. `run_for(time)` runs the window's timers and what other threads woke it
   for, as its event loop does; without it none of them arrives.
5. A `.sheet` or an `.alert` opens a window of its own, so it does not show here.
   Test its content as the view of another `TestWindow`.
6. Give the test the same `Application` as `main`, with its `.options(..)`. In an app
   that is translated, compare with `tr!("id")` and not with a text: the test runs in
   the language of the computer.

In the app's `Cargo.toml`, with the same source as in `[dependencies]`:

```toml
[dev-dependencies]
bk = { git = "https://github.com/ES-MRT/barrierkit", rev = "<commit on main>", features = ["testing"] }
```

For the [counter](examples/start.md#count-with-a-button), with its `Application` in a
function `app()`:

```rust
#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bk::freya_core::prelude::Label;
    use bk::testing::TestWindow;

    use super::*;

    #[test]
    fn add_one_counts() {
        let mut window = TestWindow::new(app(), Size2D::new(300., 200.));
        let add = window
            .runner
            .find(|node, element| {
                (element.accessibility().builder.label() == Some("Add one"))
                    .then(|| node.layout().area.center())
            })
            .unwrap();
        window.runner.click_cursor((f64::from(add.x), f64::from(add.y)));
        window.run_for(Duration::from_millis(20));
        let texts = window
            .runner
            .find_many(|_, element| Label::try_downcast(element).map(|label| label.text.to_string()));
        assert!(texts.contains(&"1".to_owned()), "{texts:?}");
    }
}
```

The runner also has `write_text`, `press_key`, `move_cursor`, `scroll` and
`render_to_file(path)`, which saves a picture of the window.

### Appearance matrix on macOS

**Goal:** know how far each surface is from SwiftUI or AppKit in light and
dark, with blur and with Reduce Transparency.
**Reader:** whoever changes a material, a glass or a popup.
**Input:** the SwiftUI probes (`BARRIERKIT_PROBES`), numpy and Pillow, and
`cargo build -p bk --examples`.
**Output:** per-element differences and their ceilings.

1. Run `scripts/appearance-matrix.py --transparency blur`.
2. With the system's Reduce Transparency on, run it with `--transparency rt`;
   the script never changes the setting.
3. Read the cells and causes in [the matrix](../research/appearance-matrix.md).

## Accessibility

Each toplevel window, layer surface and popup publishes its accessibility tree.
A popup's is a tree of its own, as a `QMenu`'s in Qt: on Linux a second window
of the app, on macOS the panel's. A tooltip and a Dock label publish none, since
the control they name carries the text.

A [menu](07-menus-and-popovers.md#menu-view) keeps the focus and names its lit
row as `active_descendant`, so a screen reader reads each row as the arrows
light it.

| Screen reader asks | Linux (AT-SPI, `accesskit_unix`) | macOS (`accesskit_macos`, `accessibility.rs`) |
|---|---|---|
| The tree | Sends the full tree on the next update | Builds it on the first query and sends it whole |
| `Focus` on a node | Moves the focus to that node | The same |
| `Click` | Reaches the node as Freya's `Click`, which `on_press`, table rows, collection items and the traffic lights take | The same, from `AXPress` or from `AXSelected` set on an item |
| `Increment`, `Decrement` | Moves a slider, a level, a stepper, a number field or a page control by one step | The same |

A client may send only the actions a node names. After the first tree, each update sends only the
nodes that changed or moved and the focus.

On macOS a `SubclassingAdapter` sits on each window's content view, and builds
nothing until VoiceOver or the AX API asks. A client reads each node's role,
title, value, help, identifier, frame and children. A table with disclosure
rows is an `AXOutline` of `AXRow`, so its rows take `AXSelected`; a plain
table's rows do not. The label is `AXTitle`, not `AXDescription`.

A tree whose views use `accessibility_element` or a text field is sent whole on
every change, because the kit folds subtrees and names the input node
([Accessibility modifiers](05-controls.md#accessibility-modifiers)).

## Desktop services

On Linux the kit shares one session-bus connection per process and gives every
method call 25 s, as libdbus and GDBus do. Each status item has a connection of
its own, and so do the search service, whose calls get 2 s, and each running
`MetadataQuery`; AccessKit opens its own to the accessibility bus.

| Service | Bus name | Used by |
|---|---|---|
| Settings portal | `org.freedesktop.portal.Desktop` (`Settings`, namespace `org.freedesktop.appearance`) | Light or dark, contrast and reduced motion; an app built with `shell` reads its files on Malaysia instead ([4](04-appearance-and-tokens.md#the-systems-light-or-dark)) |
| Notifications | `org.freedesktop.Notifications` | [`notifications`](13-app.md#notifications) |
| Secret Service | `org.freedesktop.secrets` | [`secrets`](13-app.md#secrets) |
| Desktop portal | `org.freedesktop.portal.Desktop` | [`portal`](13-app.md#portals) |
| Single instance | `org.freedesktop.Application` | [`Instance`](13-app.md#single-instance) |
| Global menu | `com.canonical.dbusmenu` | A window with a [`MainMenu`](13-app.md#menu-bar-menu) |
| Status icon | `org.kde.StatusNotifierItem-<pid>-<n>` | [`StatusItem`](13-app.md#status-item) |
| File search | `org.malaysia.Haibara1` | `search::{MetadataQuery, tags, folder_sizes}` |
| Accessibility bus | `org.a11y.Bus` | [The accessibility tree](#accessibility) |

## Who provides what on each platform

`platform/mod.rs` imports `linux` or `macos` as `sys` and re-exports the same
names from either: the `use sys::{..}` lists of that file; `run_window` and
`Bridge` are reached through `sys`.
Each name has one signature and two bodies. `zbus` is a Linux-only dependency;
the two types that cross the API are aliases (`keychain::{ItemPath, BusError}`,
`instance::Error`). Shared code calls `crate::platform::<name>` and holds no
`cfg(target_os)`: `scripts/check-platform-cfg.sh` fails on one outside
`platform/mod.rs`, `platform/linux/`, `platform/macos/` and `crates/ctappearance/`.

The kit has one API and one provider per system. Read a row left to right:
what the app calls, who answers on macOS (`crates/bk/src/platform/macos/`), who
answers on Linux (Wayland and D-Bus; what the compositor does goes through
`limitless`, [ADR 0091](../decisions.md)).

| Capability | macOS | Linux (Malaysia) | State |
|---|---|---|---|
| Window, popup, popover | `NSWindow` and child panels (`frame.rs`, `popups.rs`) | `xdg_toplevel` and `xdg_popup`; `set_popover` and `set_popover_shape` style the popup | both |
| Blur, glass, scroll edge | Core Animation layers (`blur.rs`) | The objects of `limitless_effects_v1` | both; without a system glass the kit draws a flat fill |
| Traffic lights, title bar | AppKit's; under `WindowStyle::Plain` the kit draws them ([9](09-titlebars.md#traffic-lights)) | The kit draws them; the `accent` and `wallpaper` tints are Linux-only; `set_bar` styles the bar | both |
| Frame pacing | One `CADisplayLink` per window | The surface's frame callback ([The frame](#the-frame)) | both |
| Full screen | `toggleFullScreen`, with the menu bar and the Dock hidden for a `Plain` window ([example](examples/windows.md#know-when-the-window-is-in-full-screen)) | `xdg_toplevel.set_fullscreen`; the compositor draws the bar | both |
| Clipboard | `clipboard.rs` and `pasteboard.rs` on `NSPasteboard`: text, HTML, PNG and TIFF, file URLs, private boards | `wl_data_device`: text, HTML and files; images and named boards report false | both; images and named boards on macOS only |
| Drag and drop | Out: an `NSDraggingSession` (`view.rs`, `pasteboard.rs`); in: the content view takes file URLs | `wl_data_device`; out offers text, `text/html`, `image/png` and `text/uri-list`; in accepts `text/uri-list` | both, files only inwards |
| Text input | `NSTextInputClient` (`view.rs`) | `zwp_text_input_v3` (`ime.rs`) | both, macOS partial |
| Accessibility | `accesskit_macos` ([Accessibility](#accessibility)) | AT-SPI through `accesskit_unix` | both |
| Menus | `NSMenu` (`menu.rs`) | `com.canonical.dbusmenu`, announced with `org_kde_kwin_appmenu_manager` | both |
| Status item | `NSStatusItem` (`status.rs`) | `StatusNotifierItem` | both |
| File dialogs | `NSOpenPanel` and `NSSavePanel` as a sheet, with extensions and a start folder (`panels.rs`) | The `FileChooser` portal with `filters` and `current_folder`; the window goes as `parent_window` through `xdg-foreign` (`panels.rs`, `portal.rs`, `foreign.rs`) | both |
| Documents | Dirty dot and `representedURL`, `windowShouldClose:`, the "Save changes?" `NSAlert` sheet, ⌘Q and `application(_:openURLs:)` (`panels.rs`, `delegate.rs`) | The close request and `WindowControls::close()` are vetoed; the kit's `Alert` asks with the same buttons; quit asks about each edited window in turn; `Application.Open` hands URIs to `on_open_url`; no dirty dot | both |
| Notifications | `UserNotifications` (`notifications.rs`) | `org.freedesktop.Notifications` and the portal | both |
| Secrets | Keychain (`security-framework`, `keychain.rs`) | Secret Service (`keychain.rs`) | both |
| Single instance | `instance.rs` | `org.freedesktop.Application` (`instance.rs`) | both |
| Appearance | `NSWorkspace` accessibility notifications (`system.rs`) and `ctappearance::preferences` | `ctappearance::preferences`, and `org.freedesktop.appearance` without the `shell` feature (`system.rs`) | both |

What is still missing for an app author is in
[the gap document](../research/swiftui-api-gap.md#what-an-app-author-still-needs).

To keep the table true:

1. A new capability gets its row in the commit that adds it.
2. The Linux cell names the request and the version that carries it. A client
   does not send a request above the version it bound: a client that binds 8
   cannot send `set_knobs` ([ADR 0091](../decisions.md)).
3. A function that needs a new request goes into `limitless` with a `since`
   number first; Malaysia serves it after it bumps its pin.
4. `cfg(target_os)` stays in `platform/` ([crates/AGENTS.md](../../crates/AGENTS.md)).

To check each row on Linux, follow [Linux verification](linux-verification.md).

## Errors

Each `RunError` variant and the runner step that raises it are in
[8](08-windows.md#errors). A draw that fails for another reason logs one
warning and retries on the next frame.

Next: [19. Profiling](19-profiling.md).
