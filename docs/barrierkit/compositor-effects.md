# Glass comes from the compositor

A window made with BarrierKit does not draw its own blur or its own Liquid Glass. It
says «here goes a glass, this big, with these corners», and the **compositor** draws
it. The compositor is the program that puts all the windows together on the screen:
Malaysia on Linux, WindowServer on macOS.

![The Notes window over a wallpaper with blue and yellow ink; the colors show through its sidebar, very soft](assets/compositor/sidebar.webp)

The blue at the top of this sidebar is the ink of the wallpaper behind it. The app never
saw that wallpaper.

## Use it

### Pick the effect

| You want | Write | More |
|---|---|---|
| A sidebar that lets the wallpaper through | [`Sidebar`](10-sidebar.md); nothing else to write | [Add a sidebar](examples/toolbars-and-sidebars.md#add-a-sidebar) |
| A whole window of one material | `WindowGlass::new(content)` | [Sidebar › Glass](10-sidebar.md#glass) |
| A button of Liquid Glass | `.style(ButtonStyle::glass)` | [Button styles](examples/interactive-elements.md#button-styles) |
| Buttons on one glass in the title bar | `ToolGroup::new().child(..)` | [Toolbar controls](05-controls.md#toolbar-controls) |
| Glass behind any view | `.glass_effect(Glass::REGULAR, Shape::Capsule)` | [Put glass behind a view](examples/glass.md#put-glass-behind-a-view) |
| Pieces that melt together when they are near | `GlassContainer::new(20.0)` | [Join buttons in one glass](examples/glass.md#join-buttons-in-one-glass) |
| A card that blurs what is under it | `Material::new(12.0)` | [Put glass over a list](examples/glass.md#put-glass-over-a-list) |
| A bar that the page scrolls under | `TopGlass::new()` or `.safe_area_bar(..)` | [Let the content pass under a toolbar](examples/glass.md#let-the-content-pass-under-a-toolbar) |

Menus, popovers, tooltips, alerts and the held knob of a switch or a slider have theirs
already.

### Write a glass button

```rust
rect()
    .expanded()
    .child(Image::contents_of_file("photo.jpg"))
    .child(
        rect()
            .position(Position::new_absolute().bottom(16.0).right(16.0))
            .child(
                Button::new("Share")
                    .style(ButtonStyle::glass)
                    .on_press(|_| share()),
            ),
    )
```

1. Put something **beside** the glass, under it: here, a photo. Glass blurs what is behind
   it, so alone in a window it has nothing to show.
2. Put the glass and what is written on it in the **same** `rect()`. That `rect()` becomes a
   layer of its own, and the text stays sharp over the blur.
3. Do not add a blur, a border or a shadow. They come with the glass.

### See it without the compositor

The same program, without a line changed, in Malaysia and in another desktop:

| In Malaysia | In a desktop without these effects |
|---|---|
| ![Four pieces of glass over bands of color; the colors bend and glow inside them](assets/compositor/glass-malaysia.webp) | ![The same four pieces, now flat and see-through, with the bands sharp behind them](assets/compositor/glass-elsewhere.webp) |
| ![Bands of color that go on, blurred, under the title bar](assets/compositor/toolbar-malaysia.webp) | ![The same window with a solid gray title bar over the bands](assets/compositor/toolbar-elsewhere.webp) |

Nothing breaks: the kit paints a plain color. It does the same for a person who turns on
Reduce Transparency.

## Why the compositor and not the app

Most toolkits blur inside the app. BarrierKit does not, for these reasons
([ADR 0091](../decisions.md#0091--the-compositor-composes-every-blur-and-glass),
[ADR 0118](../decisions.md#0118--on-macos-appkit-composes-every-blur-and-glass-and-swiftui-is-the-reference)):

| | If the app drew it | With the compositor |
|---|---|---|
| What is behind the window | The app cannot see it: Wayland never shows an app the pixels of another one. A sidebar could only fake the wallpaper | The compositor has every window and the wallpaper, so the color is the real one |
| When something moves behind | The app would have to know, and draw again | The compositor draws the new blur. The app sleeps |
| The look | Each app has its own radius, tint and edge, and they drift apart | One place holds the numbers (`ctdesign`), so all apps match |
| Reduce Transparency | Each app must obey it | It is turned off in one place, for all |
| A new look of the system | Each app has to be built again | The compositor changes, and every open app with it |
| macOS | A copy of Liquid Glass, never the same and old at each release | Apple's own glass (`NSGlassEffectView`) |

The price is in [Limits](#limits).

An app still draws effects **on its own content**: a blurred photo, a shader or a gradient
([compositing groups](15-backdrops-and-media.md#compositing-groups),
[`MeshGradient`](15-backdrops-and-media.md#mesh-gradient)). The rule is
only about glass: what lets you see something that is behind.

## How it is built

What happens from `ButtonStyle::glass` to the screen:

```mermaid
flowchart TD
    A["Your view<br/>Button with ButtonStyle::glass"] --> B["The kit draws only the text<br/>and leaves a mark: a glass, its size, its corners"]
    B --> C["backdrop::collect<br/>finds the marks after the layout"]
    C --> D{"Which system?"}
    D -->|Linux| E["A surface of its own for the text<br/>(wl_subsurface)"]
    E --> F["limitless_effects_v1<br/>create_glass_effect, set_shape, set_style"]
    F --> G["Malaysia blurs what is under,<br/>adds lens, rim and tint, and puts the text over it"]
    D -->|macOS| H["A layer of its own for the text<br/>(CAMetalLayer)"]
    H --> I["NSGlassEffectView in the same place"]
    I --> J["WindowServer draws the glass"]
    D -->|"Another desktop"| K["The kit paints a flat color"]
```

1. **The view declares.** The button paints its text and, behind it, an invisible mark
   that says what glass goes there. It paints no glass.
2. **The kit collects.** After each layout, `collect` looks for the marks. The view that
   holds one becomes a **chrome**: a part that needs a surface over the rest of the window.
3. **The kit asks.** On Linux it opens a surface for the chrome and sends its shape: a
   list of rectangles and a radius. The request carries **no blur strength and no
   color**; the compositor knows them for each material, in light and in dark.
4. **Everything lands together.** The chrome's surface waits for the window's, so text,
   glass and content change in the same frame and the glass never lags behind.
5. **The compositor draws, from the back to the front:** the wallpaper and the windows
   behind, the window's own content, the blur of all that inside the shape, the rim, and
   last the text of the chrome, sharp.

There are two ways to look through, and the kit picks for you:

| Mode | It blurs | Used by |
|---|---|---|
| `behind_window` | The wallpaper and the other windows | The sidebar, `WindowGlass` |
| `within_window` | The content of the same window | Bars, `Material`, glass buttons |

### Where the code is

| File | What it does |
|---|---|
| [`crates/bk/src/glass.rs`](../../crates/bk/src/glass.rs) | `Material`, `TopGlass` and the flat color for when nobody composes |
| [`crates/bk/src/platform/backdrop.rs`](../../crates/bk/src/platform/backdrop.rs) | The marks, `collect`, and what to ask for each chrome |
| [`crates/bk/src/platform/linux/chrome_surface.rs`](../../crates/bk/src/platform/linux/chrome_surface.rs) | Opens, stacks and closes the surfaces on Linux |
| [`crates/bk/src/platform/linux/glass.rs`](../../crates/bk/src/platform/linux/glass.rs) | Sends the requests |
| [`crates/bk/src/platform/macos/blur.rs`](../../crates/bk/src/platform/macos/blur.rs) | Puts AppKit's views in the same places |
| [`limitless-effects-v1.xml`](../../crates/limitless/protocols/limitless-effects-v1.xml) | The language between the kit and Malaysia: every request, explained |
| `crates/compositor/src/effects/blur/` in [Malaysia](https://github.com/ES-MRT/malaysia/blob/the-culling-branch/docs/windows.md#materials-and-glass) | The blur, the lens and the rim |

## Limits

- Glass needs Malaysia, or macOS 26 or later. Anywhere else it is a flat color, so check
  that your window can be read without it.
- A window has at most eight chromes (`MOST_CHROMES`). The ones over the limit show no
  glass. Join buttons in a `ToolGroup` or a `GlassContainer`: they count as one.
- A chrome draws over the rest of the window. A menu or a popover is no problem, because it
  is a window of its own.
- One glass does not blur another one of the same window.
- A test window and the [mockup](ai-tools.md) have no compositor, so they show the flat color.

## See also

- [Glass](examples/glass.md): four programs to run and change.
- [Backdrops and media](15-backdrops-and-media.md#who-draws-the-blur): every rule, and the
  AppKit view of each piece.
- [Platform](18-platform.md#glass-over-the-windows-content): the surfaces, step by step, and
  how to check them in a real session.
