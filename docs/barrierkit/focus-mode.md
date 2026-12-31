# Focus mode: a window in full screen

Focus mode is one window alone on the screen: no title bar buttons, no menu bar, nothing
around it. Both come back while the pointer rests at the top edge. Malaysia and macOS do
it the same way, and an app made with BarrierKit gets it without writing anything.

It is not the Focus that silences notifications; that one is a setting of the desktop.

| In a window | In full screen | The pointer at the top edge |
|---|---|---|
| ![The Full screen window over the wallpaper, with its three lights, under the menu bar](assets/focus-mode/window.webp) | ![The same window fills the display: its title and its buttons at the top, without lights or menu bar](assets/focus-mode/full-screen.webp) | ![The black menu bar has come down and the title bar lies under it, with its lights](assets/focus-mode/menu-bar.webp) |

The pictures show [`full_screen.rs`](../../crates/bk/examples/full_screen.rs) in Malaysia:

```sh
cargo run -p bk --example full_screen
```

## Use it

### Enter and leave

| | Malaysia | macOS |
|---|---|---|
| With the pointer | The green light | The green light |
| With the keyboard | Ctrl+Alt+F | ⌃⌘F |
| In the menu bar | View › Enter Full Screen | View › Enter Full Screen |
| From your code | `WindowControls::get().toggle_fullscreen()` | The same |

The menu item is in every `Application`; you do not write it
([standard menus](13-app.md#standard-menus)).

### Know when it happens

The event is a value that changes. It is `true` from the moment the window is in full
screen until it leaves, whoever asked for it: the green light, a key, a menu or your code.

**To draw something different**, read it. The view runs again at each change:

```rust
let controls = WindowControls::get();
let status = *controls.status.read();
Text::new(if status.fullscreen { "In full screen" } else { "In a window" })
```

**To do something once**, such as pausing a download or writing a line, read it in
`use_side_effect`. It runs when the window opens and again at each change:

```rust
let controls = WindowControls::get();
use_side_effect(move || eprintln!("full-screen: {}", controls.status.read().fullscreen));
```

**To enter or leave**, call the method. Do not keep a `bool` of your own: it would be
wrong as soon as the person presses the green light.

```rust
Button::new("Toggle Full Screen").on_press(move |_| controls.toggle_fullscreen())
```

`status` also says whether the window has the keyboard (`activated`) or is zoomed
(`maximized`): [Window state](08-windows.md#window-state).

### Hide the title bar too

For a reader, a player or a game, the bar can leave at rest and come down with the menu
bar:

```rust
Application::new("com.example.reader")
    .window("Reader", Page::new)
    .options(|window| {
        window
            .window_style(WindowStyle::HiddenTitleBar)
            .window_toolbar_full_screen_visibility(WindowToolbarFullScreenVisibility::OnHover)
    })
```

### Hide your own things

Side panels and tools are yours to hide:

```rust
let immersive = WindowControls::get().status.read().fullscreen;
rect().maybe_child((!immersive).then(tool_panel))
```

If a view of yours covers the title bar, draw the lights over it, so the person can leave
([What the app does](09-titlebars.md#what-the-app-does)).

## How it is built

### What happens, side by side

| Step | Malaysia | macOS |
|---|---|---|
| 1. Someone asks | The compositor gets `set_fullscreen` from the window, or the green light or the keys | AppKit gets `toggleFullScreen` |
| 2. The window is told | An xdg `configure` with the size of the display and the state `fullscreen` | `windowWillEnterFullScreen:`; the kit moves its bar to AppKit's strip |
| 3. A place of its own | Once the window has drawn at that size, it moves to a new Space beside its Desktop | AppKit makes the Space |
| 4. The movement | The window grows from where it was, on a spring | AppKit's animation |
| 5. **The app learns** | `WindowStatus` changes with the configure of step 2 | `windowDidEnterFullScreen:` → `WindowStatus` changes, at the end of the animation |
| 6. At rest | No menu bar and no lights; the title bar stays pinned | The same |
| 7. The pointer at the top | The event `bar_height`, then `bar(1)` | The strip with the menu bar moves down, and the kit follows it |
| 8. The bar comes down | The kit slides its title bar under the menu bar, over the content | AppKit slides both |
| 9. Leaving | The window goes back to its Desktop and its size, and the Space goes away | `windowWillExitFullScreen:`, `windowDidExitFullScreen:` → `WindowStatus` changes |

Step 5 is the only difference an app can notice: in Malaysia the value changes at the
start of the movement, and in macOS at its end.

### In Malaysia

```mermaid
sequenceDiagram
    participant P as Person
    participant C as Compositor
    participant K as Kit
    participant A as Your app
    P->>C: Green light, or Ctrl+Alt+F
    C->>K: configure: size of the display, fullscreen
    K->>A: status.fullscreen = true
    K->>C: The window, drawn at the new size
    C->>C: New Space, the window grows into it
    P->>C: The pointer rests at the top edge
    C->>K: bar_height, bar(1)
    loop Each frame of the slide
        K->>C: set_bar_top: where the title bar is
        C->>C: The menu bar, right above it
    end
    P->>C: The pointer goes down
    C->>K: bar(0)
```

The language is [`limitless_focus_v1`](../../crates/limitless/protocols/limitless-focus-v1.xml).
Three of its parts explain the look:

- **`set_overlay`.** The kit asks to draw its title bar itself, over the content. Without it,
  Malaysia moves the whole window down to make room for the menu bar, and the page jumps.
  An app of another toolkit works that way.
- **`set_bar_top`.** The kit says in each frame where its bar is, and Malaysia hangs the
  menu bar from there. That is why both move as one piece.
- **A pause before the bar.** The pointer must reach the first 4 points of the screen and
  stay 180 ms, so a quick move to the top does not bring the bar. It leaves once the
  pointer is 36 points below it, but never while one of its menus is open. The numbers are
  `FULLSCREEN_BAR` in `ctdesign`.

Only the app knows where its title bar ends and its page begins. That is why the
compositor sends notices and the kit draws, and not the other way around
([Malaysia ADRs 0051 to 0054](https://github.com/ES-MRT/malaysia/blob/main/docs/decisions.md)).

### In macOS

AppKit does the work, as for any app of the Mac. The kit adds three things:

1. While the window enters, it puts its title bar row in an
   `NSTitlebarAccessoryViewController`, so AppKit carries it down with the menu bar.
2. While the window is in full screen, it follows that strip and tells the view how far
   down it is, with the same values as in Malaysia (`focus_bar`). So one title bar works
   for both systems.
3. A window of fixed size becomes resizable first; otherwise AppKit would leave it small in
   the middle of a black screen.

[Titlebars › Full screen](09-titlebars.md#full-screen) says how each kind of bar looks there.

### In another desktop

There are no notices, so the kit looks at the pointer itself: at the top edge, after the same
pause, it shows the lights in the title bar. There is no menu bar to come down.

### Where the code is

| File | What it does |
|---|---|
| [`platform/window.rs`](../../crates/bk/src/platform/window.rs) | `WindowControls` and `WindowStatus` |
| [`chrome.rs`](../../crates/bk/src/chrome.rs) | The spring of the bar, and the pointer at the edge in another desktop |
| [`titlebar.rs`](../../crates/bk/src/titlebar.rs) | `place_overlaid`: the bar over the content |
| [`platform/linux/focus.rs`](../../crates/bk/src/platform/linux/focus.rs) | Receives `bar` and `bar_height`, sends `set_bar_top` |
| [`platform/macos/view.rs`](../../crates/bk/src/platform/macos/view.rs) | AppKit's five notices |
| `workspaces/full_screen.rs` and `layers.rs` in [Malaysia's compositor](https://github.com/ES-MRT/malaysia/blob/the-culling-branch/docs/windows.md#full-screen) | The Space, the growth and the menu bar |

[`scripts/macos-fullscreen.sh`](../../scripts/macos-fullscreen.sh) opens the example on a
Mac, enters and leaves, and reads the lines it writes.

## Limits

- A window of fixed width does not enter in Malaysia: green zooms it.
- A `Plain` window has no lights in full screen on macOS, and no menu bar. Give the person a
  button that calls `toggle_fullscreen()`.
- `set_content_size` does nothing while the window is in full screen.
- The pictures are of Malaysia. macOS was checked in the code and in the
  [measurements](../research/fullscreen-titlebars.md), not photographed here.

## See also

- [Know when the window is in full screen](examples/windows.md#know-when-the-window-is-in-full-screen):
  the example, step by step.
- [Full screen and focus mode](09-titlebars.md#full-screen-and-focus-mode): what the title bar does.
- [Fill the screen with one window](https://github.com/ES-MRT/malaysia/blob/the-culling-branch/docs/windows.md#fill-the-screen-with-one-window):
  Malaysia's own page, with Split View.
