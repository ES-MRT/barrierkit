# 15. Backdrops and media

**Goal:** paint a backdrop tinted from an image, place media pieces over it,
and merge glass shapes.
**Scope:** `bk::backdrop`, `media`, `glass_container`, `.glass_effect`, `group`
`MeshGradient`, `simple::thumbnailing` and `simple::sound`. Glass bars are in [9](09-titlebars.md), the palette in
[4](04-appearance-and-tokens.md), the controls that take a `Tint` in [5](05-controls.md).
**Reader:** anyone who makes apps with cover art or photos.
**Input:** a window and the bytes of an image. **Output:** a view whose
background, text and accent follow the image, with media controls.

## Steps

1. Move the content that sits on the backdrop into its own component, so it
   reads the palette below the [`Backdrop`](#backdrop):

   ```rust
   #[derive(PartialEq)]
   struct Player;

   impl Component for Player {
       fn render(&self) -> impl IntoElement {
           VStack::new()
               .child(Text::new(tr!("now-playing")).font(HEADLINE))
               .child(MediaButton::new(tr!("play")).symbol(Symbol::Play))
       }
   }
   ```

2. Wrap it: `Backdrop::new(BackdropSource::Image(cover), Player).accent(Accent::FromBackdrop)`.
3. Load the cover off the interface thread with [`use_artwork`](#media).
4. Blend the cover in with a `Scrim`, and put glass behind floating controls
   with `Material` or a [`GlassContainer`](#glass-that-merges).

## Backdrop

`Backdrop::new(source, child)` paints a color backdrop that fills its parent
and gives `child` a palette that is legible on it. `.accent(accent)` sets the
accent inside; default `Accent::System`.

| `BackdropSource` | Result |
|---|---|
| `Image(bytes)` | Decodes the image on a background thread, scales it to `BACKDROP.samples` a side and takes three colors with k-means in OKLab; `backdrop::image_palette(bytes)` gives that palette alone, on the thread that calls it |
| `Colors([a, b, c])` | The three colors given |
| `None` | The window surface color and the system palette |

1. It paints a base color and three dithered linear gradients at
   `BACKDROP.angles`.
2. It picks one ink, light or dark, from the average color; labels,
   separators and control backgrounds derive from it, the same in light and
   dark mode.
3. When the source changes, it fades over `DURATION_SLOW_MS`, or at once under
   reduced motion.
4. Inside it, a [`Titlebar`](09-titlebars.md#titlebar) has no background and a
   `ToolGroup` takes its fill, separator and rim from the backdrop's palette.

| `Accent` | The accent inside is… |
|---|---|
| `System` (default) | The system accent |
| `Own(color)` | The app's color |
| `FromBackdrop` | The most vivid color of the image, adjusted to the ink; with `Colors`, the first |

`Own` and `FromBackdrop` apply only while the user's accent is automatic, as
macOS keeps an app's accent only under Multicolor.

The content gets the palette through context, so code evaluated in the parent
still reads the system palette:

✗ `Backdrop::new(source, Text::new(title))`, built in the parent's render.
✓ `Backdrop::new(source, Player)`, with `Player` a `Component`.

`Backdrop::style(|s| ..)` changes the gradient layers and the fade
([`BackdropStyle`](../../crates/bk/src/styles/backdrop.rs)).

### Tint

`Slider`, `Switch`, `Checkbox`, `RadioGroup`, `ProgressView` and
`LevelSlider` take `.tint(Tint)`, which sets the `fill` of their style:

| `Tint` | The fill is… |
|---|---|
| `Accent` (default) | The accent of the palette in context |
| `Color(color)` | A fixed color, also in an inactive window |
| `Backdrop` | A horizontal gradient of the backdrop's three colors; the accent outside a `Backdrop` and in an inactive window |

## Media

`bk::media` has the pieces of a media view. Their colors and sizes are the
`MEDIA` tokens, fixed for a dark image behind them.

| Item | What it is |
|---|---|
| `MediaButton::new(label)` | A light button `MEDIA.button_height` high with `MEDIA.button_radius`; `.symbol(symbol)`, `.on_press(..)` |
| `RoundButton::new(symbol, label)` | A round icon button with a translucent `MEDIA.round_glass` fill and a rim; `label` is its accessible name; `.selected(true)` fills it light; `.on_press(..)` |
| `Scrim::new(edge)` | A gradient rect from the ground color to transparent, solid on `ScrimEdge::Leading` or `Bottom`; size and place it yourself |
| `ground()` | The color under the content: the backdrop's average inside a `Backdrop`, the window background outside |
| `Material::new(corner_radius)` | A layer that fills its parent with the compositor's material ([below](#who-draws-the-blur)), or an opaque `MEDIA.material_tint` fill and a hairline rim |
| `TopGlass::new()` | The progressive glass band along the top edge |
| `.safe_area_bar(VerticalEdge, bar)` | SwiftUI's `safeAreaBar(edge:)`: `bar` floats over the view's top or bottom on a hard scroll edge. The top bar shows its edge only while a `ScrollView` under it has scrolled or a `Table` pins its header under it. Every vertical `ScrollView` inside insets its content by the bar's height, so rows pass behind it; a scroll view inside that one does not inset again. `.inactive_band()` also shows the edge at rest while the window is inactive, as System Settings' title bar. A bottom bar stops at an inspector the detail lays out under (`SplitView::automatically_adjusts_safe_area_insets`). The bar takes the pointer over it. Without a compositor's material it paints `TopGlass`'s opaque fill |
| `use_artwork(path)` | Reads and decodes an image in the background; returns `State<Option<ImageHandle>>`, `None` until ready |

`use_artwork` loads again when its path changes. Loads share three reading and three decoding threads, and a
component that unmounts before its turn skips its load. `use_artwork` keeps the
last 32 decoded files, keyed by path and modification time.

`Material` and `TopGlass` are positioned absolutely: put them as the first
child of the element they sit behind, with what draws over the glass in that
same element.

Under reduced transparency (`reduce_transparency` or `contrast` in
`appearance.domain`, on by default; on macOS the system setting alone), the
glass is solid:
`Material` fills with `MEDIA.material_tint` and keeps its rim,
`GlassContainer` takes the window's opaque glass color, and `TopGlass` is a
band in the window color, `FULLSCREEN_GLASS.height` deep.

### Who draws the blur

The compositor draws the blur of `Material`, `TopGlass`, the glass bars of
[9](09-titlebars.md) and the sidebar ([ADR 0091](../decisions.md)). The kit blurs
nothing itself. It checks the compositor once per window:

| Compositor | `Material`, `TopGlass` and glass |
|---|---|
| `limitless_effects_v1` and `wl_subcompositor` | Paint nothing and declare themselves: `TopGlass` a soft scroll edge, `Material` a `within_window` backdrop of `MaterialStyle::material`, a glass a glass effect. The compositor draws the material and the glass's rim (`SYSTEM_GLASS_RIM`) |
| Another compositor | A flat fill: the opaque solid of Reduce Transparency; `GlassContainer` a rounded rectangle of its tint |
| Either, with `reduce_transparency` | Under Malaysia the same declarations, and the compositor draws each solid (`COMPOSITOR_DRAWS_REDUCED`); elsewhere the kit's opaque solid |

A `ShapeStyle::Material(Thickness)` paints its tint with no blur on both
systems.

With the compositor's glass, the element that holds the glass is the window's
chrome: it and everything inside it draw on a synchronized sub-surface above
the window, so they stay sharp over the blur
([18](18-platform.md#glass-over-the-windows-content)). Four rules follow:

1. Put the glass and what draws over it in one element, and give that element
   something beside it: a glass in the window's only top-level element has
   nothing to blur and declares nothing.
2. The chrome covers its element and its glass, cut to the window.
3. The chrome draws above the rest of the window. Popovers and menus are their
   own windows.
4. One chrome holds one material and one scroll edge: the first of each. A
   window opens at most `MOST_CHROMES` chromes, and one chrome's material does
   not blur another's. Put a second material in another element.

A scroll edge (`limitless_scroll_edge_effect_v1`) asks for the system's pocket
over the window's content, `depth` logical pixels in from the edge:

- **Hard** (`safe_area_bar`): an even blur over the whole depth that ends in a
  sharp step with a 1 px line.
- **Soft** (`TopGlass`): the same blur faded out toward the inner side, as the
  kit's fallback fades by `SCROLL_EDGE.fade_stops`.

The kit draws no tint there, so `tint` and `border` of `MaterialStyle` have no
effect. Toolbar capsules are marked (`limitless_glass_effect_v1.set_place`,
version 2), so the compositor draws them with `GLASS_TOOLGROUP_*`, or
`GLASS_TOOLGROUP_REDUCED_*` under Reduce Transparency. From version 3 each
capsule carries a stable layout id and the overflow capsule is marked
(`set_ids`, `set_overflow`), so the compositor can move its edges on a spring.
From version 7 a glass can take the shape of what its surface draws
(`set_mask`): a stroke drawn at `GLASS_MASK_ALPHA` becomes a tube of the same
glass, with its edge, lens and rim, as Malaysia's handwritten Hello.
From version 8 a glass can take a tint of its own in place of the user's
setting (`set_tint`), so a preview of the setting, as Malaysia's setup step,
moves the real glass without writing it.

On Linux the sidebar is a `behind_window` visual effect of the `sidebar`
material ([18](18-platform.md#wayland-protocols)); no split view of the system
draws it (`NATIVE_PANES`). The inspector's pane is a chrome of its own with the
`inspector` material (version 2), below the toolbar's chromes, so the
compositor blurs the detail laid out under it with `MATERIAL_INSPECTOR_*`.

### On macOS

WindowServer is the compositor, so the same declarations become native views
(`platform/macos/blur.rs`); SwiftUI on the same macOS is the reference
([ADR 0118](../decisions.md#0118--on-macos-appkit-composes-every-blur-and-glass-and-swiftui-is-the-reference)).
An app asks for none of it: the pieces that are Liquid Glass in SwiftUI are
glass in the kit ([which](../research/macos-liquid-glass.md#18-which-pieces-carry-liquid-glass-measured-2026-12-23)).
The kit draws only the content and the ink over the glass. Before macOS 26 a
glass is a flat fill the kit paints. The measurements are in
[macOS Liquid Glass](../research/macos-liquid-glass.md#17-controls-on-their-own-glass-measured-2026-11-23).

| Declaration | Native view |
|---|---|
| The sidebar's panel (`Sidebar`) | An `NSSplitViewController` with an empty `NSSplitViewItem(sidebarWithViewController:)` sized to the panel, the same glass as SwiftUI's `NavigationSplitView`; the rows are a chrome above it, and its split view passes every event to the kit. Under Reduce Transparency the kit paints the flat sidebar |
| `WindowGlass` | A behind-window `NSVisualEffectView` (`Sidebar`) under the whole content view |
| The inspector's pane (`SplitView::inspector`) | A second `NSSplitViewController` with an empty `NSSplitViewItem(inspectorWithViewController:)` above the content view, as SwiftUI's `.inspector`; the pane's view and separator are a chrome above it |
| `SplitView::background_extension` | Drawn in the content view under the panes, as SwiftUI's `.backgroundExtensionEffect()` |
| The window's background (`ShapeStyle::WindowBackground`) | Nothing in dark: a titled window keeps AppKit's background, the kit's color with the wallpaper's tint. In light AppKit's is white, so the kit paints SwiftUI's gray ([4](04-appearance-and-tokens.md#the-palette)), as it does for a theme that tints the window |
| `Material` | An `NSVisualEffectView`, `withinWindow`, of `MaterialStyle::material`, with the corner radius |
| `TopGlass` | An `NSVisualEffectView` of the `Titlebar` material along the edge, faded by a gradient mask |
| A hard scroll edge (`safe_area_bar`) | From macOS 26.1 the content view is the fixed document of an `NSScrollView` in a split view item that fills the window, so AppKit draws its scroll pockets over the kit's content. A top bar as tall as the title bar makes the title bar opaque; a bottom bar as wide as the window is the item's bottom `NSSplitViewItemAccessoryViewController` with `preferredScrollEdgeEffectStyle` `.hard`; that accessory spans the item, so a bottom bar that stops at an inspector takes an empty item's accessory on the window background instead. Other bars, full screen and untitled windows use an empty split item's accessory. A pocket stops at an inspector that reaches the window's top. Before 26.1 the edge is the `TopGlass` view without its mask |
| The glass of a `ToolGroup` | An `NSGlassEffectView` of the default style, with a `HAIRLINE` inset and the inner capsule's radius; two or more in one chrome sit in an `NSGlassEffectContainerView` and merge when near. On macOS 27 it is interactive (`effectIsInteractive`) and hands every event on to the kit; an `IconButton` on it draws `TOOLBAR_ITEM_HIGHLIGHT` |
| The chosen tab of `TabViewStyle::toolbar()` | One `NSGlassEffectView` at the tab's frame with `TOOLBAR_TABS.tab_radius`, interactive as above |
| A toolbar `SegmentedControl`, `ToolbarSearch` or `Button`, and `ButtonStyle::glass` or `glass_prominent` | One `NSGlassEffectView` at the control's frame, interactive; a toolbar item is a capsule `GLASS_CONTROL.height` high. A prominent one has the accent as `tintColor` while its window is active. The kit draws only the ink (`GLASS_CONTROL`) |
| A unified or preference `Titlebar` with no sidebar and no `ScrollView` reaching its bottom (`Effect::Titlebar`) | AppKit's own title bar material and separator, with the kit's bar row in an `NSTitlebarAccessoryViewController`; the hosting scroll view takes the bar's height as its top inset. Over a `ScrollView` and in full screen the title bar stays transparent |
| `GlassContainer` | One `NSGlassEffectView` per item in one `NSGlassEffectContainerView` whose `spacing` is the container's. `GlassContainerStyle::clear` makes them `.clear`. `tint` does not apply |
| The chrome of a glass | A second `CAMetalLayer` view above the effect, which takes no event |
| The field of `Sidebar::searchable` | One `NSGlassEffectView` at the field's frame, interactive ([10](10-sidebar.md#glass)) |
| A menu | An `NSGlassEffectView` that fills its panel, under `GLASS_MENU_VEIL_LIGHT` or `_DARK`; before macOS 26, for an arrowed panel and under Reduce Transparency, an `NSVisualEffectView` |
| An `Alert` | The sheet's window is clear and an `NSGlassEffectView` with `CORNER_ALERT` fills it. A `Sheet` keeps AppKit's opaque window |
| A `Popover` | An `NSPopover` whose content view is the kit's `CAMetalLayer`, drawn clear ([7](07-menus-and-popovers.md#popover)) |
| A held `Slider`, `LevelSlider` or `Switch` knob | An `NSGlassEffectView` of the clear style at the knob's frame, removed on release; the kit draws the track with no knob. Before 26 the knob stays the opaque `knob` paint |

The effect views read what the content layer drew with no frame of lag, and
the layers of a window present in one Core Animation transaction, so content
and glass move together. Reduce Transparency and Increase Contrast are
AppKit's. A `ToolGroup` over scrolling content is
[`glass_toolbar.rs`](../../crates/bk/examples/glass_toolbar.rs); its
`Titlebar` needs a clear background.

### Style

`MediaButton` and `RoundButton` take `.style(|s| ..)` with a
[`MediaButtonStyle`](../../crates/bk/src/styles/media_button.rs) and a
[`RoundButtonStyle`](../../crates/bk/src/styles/round_button.rs); `Material`,
`TopGlass` and `GlassContainer` with a
[`MaterialStyle`](../../crates/bk/src/styles/material.rs), a
[`TopGlassStyle`](../../crates/bk/src/styles/top_glass.rs) and a
[`GlassContainerStyle`](../../crates/bk/src/styles/glass_container.rs).
`MaterialStyle` has no blur: `MaterialStyle::material` is the
`NSVisualEffectView.Material` the compositor draws. `Scrim` has no style: its
gradient follows the ground color.

## Glass that merges

`GlassContainer` draws several glass shapes as one, like SwiftUI's
`GlassEffectContainer`; each item's `id` plays the role of `glassEffectID`.

```rust
GlassContainer::new(20.0)
    .gap(6.0)
    .item("add", 22.0, RoundButton::new(Symbol::Plus, tr!("add")))
    .item("remove", 22.0, RoundButton::new(Symbol::Minus, tr!("remove")))
```

| Item | What it is |
|---|---|
| `GlassContainer::new(spacing)` | Shapes closer than `spacing` merge |
| `.gap(gap)` | The layout gap between items; default `spacing` |
| `.item(id, radius, content)` | One shape around `content`, in a row; `radius` is capped at half its height |
| `GlassContainerStyle::clear` | `true` asks a system that draws the glass for the clear glass; a flat fill ignores it |

Where the system draws the glass (macOS 26 and later, or a compositor that
serves it), the container declares one glass per item and the system merges
the shapes. Elsewhere each item is a flat rounded rectangle of
`MEDIA.round_glass`, or the opaque glass color under Reduce Transparency, with
no morph.

## Glass on any view

`view.glass_effect(Glass::REGULAR, Shape::Capsule)` puts glass behind one view,
as SwiftUI's `glassEffect(_:in:)`. It is a `GlassContainer` of one item.

```rust
Text::new("Capsule").padding(14.0).glass_effect(Glass::REGULAR, Shape::Capsule)
```

| Item | What it is |
|---|---|
| `Glass::REGULAR`, `Glass::CLEAR` | The variant; the flat fallback ignores `CLEAR` |
| `.glass_effect(glass, shape)` | `Capsule` rounds to half the height; `Circle` is the largest centered circle; `RoundedRectangle` takes its radius; an uneven shape takes its largest corner |

- The view draws in the chrome above the glass, so a subtree works; hit
  testing is the view's.
- On macOS each glass is its own native view, so a glass inside another
  composes as in SwiftUI. Malaysia holds one radius and one variant per
  chrome. Sibling glasses are separate chromes, up to `MOST_CHROMES` per window
  counting the sidebar's and the inspector's; later ones get no glass.
- Under Reduce Transparency the system's glass draws its own solid; a glass the
  kit draws is the toolbar's plain fill. Unlike SwiftUI's, that fill does not
  take the colour of what lies under it, and Increase Contrast gets it too.
- Against SwiftUI on macOS 27.2.1 the native glass matches pixel for pixel in
  tone, tint, blur and lens. A frame is up to 1 px wider, because the chrome
  rounds out to whole logical pixels.
- Not built: `tint`, `interactive`, `glassEffectUnion`, `glassEffectID`;
  `GlassContainer` is the merge.

## Compositing groups

`CompositingGroup` draws its children into one layer and runs an effect over
it ([ADR 0103](../decisions.md)). The kit paints the tree with its own pass
instead of Freya's `RenderPipeline::render`, because Freya paints one node at a
time.

| Item | What it does |
|---|---|
| `CompositingGroup::new(effect).child(view)` | The group; its root is a plain container |
| `GroupEffect::Opacity(a)` | The layer at opacity `a`: overlapping children show no seam |
| `GroupEffect::Blur(radius)` | A Gaussian blur in points; the layer grows by three radii |
| `GroupEffect::ColorMatrix(m)` | A 4x5 row-major color matrix, as Skia reads it |
| `GroupEffect::ScrollEdge { depth, progress, dark }` | A toolbar's scroll pocket: the first `depth` points blurred (`SCROLL_POCKET_BLUR`) and toned (`SCROLL_POCKET_*`), with a hard edge, shown by `progress` |
| `GroupEffect::Shader(ShaderEffect::new(sksl, uniforms))` | An SkSL image filter: `uniform shader content;` is the layer; uniforms bind by name ([P2](../research/shader-needs.md#prerequisites)); `time` is the seconds since the group appeared |

- A group paints at its root's place; an overlay under it paints outside the
  layer. Groups nest.
- A node with a shadow takes an unbounded layer: Freya keeps a shadow's reach
  private.
- `progress` is the app's: animate it with `use_animated`
  ([14](14-animations.md#implicit-animation)). Reduced motion does not stop a
  `time` uniform.

✗ `Opacity` on each child: the overlap shows both colors.
✓ `CompositingGroup::new(GroupEffect::Opacity(0.5))` around both.

## Shader passes

A group's shader filters its children in one pass. For a simulation or a picture of several passes, draw on an
[`AnimatedCanvas`](05-controls.md#canvas) with the types of `bk::shader`
([`shader_passes.rs`](../../crates/bk/examples/shader_passes.rs)).

![A trail that fades behind a moving drop, drawn by a shader that reads its own last frame](assets/pieces/shader-passes.png)

| API | Effect |
|---|---|
| `ShaderFunction::new(sksl)` | Compiles SkSL; the error is the compiler's text |
| `function.shader(uniforms, children)` | A Skia `Shader` with its uniforms by name and its `uniform shader`s in order; `None`, logged, when one is missing, unknown or of another size |
| `Texture::new(canvas, width, height, format)` | Two surfaces that swap, on the GPU when `canvas` is. `ColorType::RGBAF16` holds any number, `RGBA8888` 0 to 1 |
| `texture.pass(shader)` | Writes every pixel; the shader may read this same texture as it was before. `None` writes nothing |
| `texture.draw(\|canvas\| ..)`, `texture.image()` | Draws over it in pixels, and its picture |
| `texture.sampler(filter)` | The texture as a child of the next pass, in its own pixels |
| `sampler(image, filter, tile, matrix)` | Any image as a child, without color management |

- Compile the functions and make the textures once, in the `Drawing`. Make the textures again when the canvas
  changes size.
- `main` gets the position where it is drawn: points on the canvas, pixels in a `Texture`.

## Mesh gradient

`MeshGradient::new(width, height, points, colors)` is SwiftUI's
`MeshGradient(width:height:points:colors:)`
([`mesh_gradient.rs`](../../crates/bk/examples/mesh_gradient.rs)). It fills its
parent with a grid of `width` by `height` colors. `points` and `colors` run row
by row; a point is in unit space, (0, 0) the top leading corner. A mesh whose
lists do not hold `width * height` items draws nothing.

1. Each cell blends its four colors in sRGB, eased with `smoothstep`;
   `.smooths_colors(false)` blends in straight lines.
2. The edges are straight: SwiftUI's Bézier control points are not offered
   ([shader needs](../research/shader-needs.md)).
3. To animate it, pass other points or colors each render with `use_timeline`
   ([8](08-windows.md#timers)).

## Thumbnails

`simple` is the crate of optional tools an app asks for by Cargo feature; it
does not depend on `bk`. Its `thumbnailing` feature makes document thumbnails
the way `QLThumbnailGenerator` does on macOS, with a PDF renderer written from
scratch on Skia, so an app needs neither poppler nor Papers.

```toml
simple = { git = "https://github.com/ES-MRT/barrierkit", branch = "main", features = ["thumbnailing"] }
```

1. `pdf::Document::new(bytes)`, `.page_count()` and `.page(i)?.thumbnail(size)`
   give a PNG of a page on white, its longer side `size`. An encrypted file
   opens with its empty user password; one that needs a password fails with
   `Error::Encrypted` until `Document::with_password(bytes, password)` gets
   the user or the owner password.
2. Never render in the app: a file is untrusted input. The renderer never
   panics on purpose and stops at the limits of `pdf/limits.rs` (512 MiB file,
   2²⁶ image pixels, 12 nested forms, 8 M operators, 20 s per page) with
   `Error::Limit`. `sandbox::render_pdf_page(program, file, page, size)` runs
   `program` again with `RENDER_PDF` in bubblewrap: the system dirs and the
   file read-only, a private output dir in `$XDG_CACHE_HOME`, no network, no
   home, only `PATH` and `FONTCONFIG_FILE` in the environment, 1 GiB of
   address space and 30 s. The program hands `RENDER_PDF`'s arguments to
   `render_pdf` before anything else in `main`. `sandbox::run` does the same
   for any `.thumbnailer` program; `sandbox::spawn` starts one in the same
   sandbox with its standard input and output piped to the app
   (`Stream::stdout`, or `Stream::pipes` to move both to other threads) and no
   timeout, as a player's frames, and kills it when the `Stream` drops.
   Without a working `bwrap` (macOS) nothing
   runs and the file keeps its type icon; an app that still runs its own child
   there bounds it with `sandbox::finished(&mut child)`, the same 30 s.
3. `thumbnailing::cache` names and checks the files of the freedesktop cache;
   `blank_page(width, height)` is a white PNG for an empty document.
4. `bk-thumbnailer -s SIZE INPUT OUTPUT` (`cargo build -p simple --features thumbnailing`)
   and `crates/simple/data/bk-thumbnailer.thumbnailer` serve any file manager:
   copy the binary to `PATH` and the entry to `$XDG_DATA_HOME/thumbnailers/`.
   It reads only the file's first KiB outside the sandbox: `%PDF-` there goes
   through `render_pdf_page`, an SVG root through `Kind::Svg`, a head with no
   NUL through `Kind::Text`, anything else through `Kind::Picture`.
5. The `pdf` feature alone (which `thumbnailing` turns on) builds the parser
   without Skia or libc, for a content index: `simple::pdf::Document::new(bytes)?.text(max_bytes)`
   gives every page's text in order, cut at `max_bytes` of UTF-8. It decodes
   strings by the font's `ToUnicode` CMap, else its `/Encoding` and
   `/Differences`, else StandardEncoding, follows Form XObjects up to 12 deep,
   and turns a line move into a newline and a word move or a `TJ` gap under
   −200 into a space. A Type0 font without `ToUnicode` gives no text. It stops
   quietly at 8 M operators or 512 MiB of decoded streams.

6. A reader selects and finds text and lists the table of contents.
   `page.text_layout()?` gives a `TextLayout`: the page's text and the bounds
   of each character in points from the page's top-left corner, taken from the
   renderer's own glyph positions. `character_index(x, y)` hits a character or
   the nearest on its line, `selection_bounds(range)` gives one rectangle per
   line, and `find(query)` gives the char ranges of a match, ignoring case.
   `document.outline()` gives the `Outline` entries with their pages; it stops
   at loops, 64 levels and 10,000 entries. Run both in the sandbox, as the
   thumbnail.
7. A reader zooms with tiles. `zoom_level(scale)` picks one of ten levels
   1.5× apart, `tile_count(size, level)` gives the 256-pixel tiles that cover
   a page, and `page.record(cancel)?` draws the page once (images decoded,
   limits applied) so `recorded.tile(level, column, row)` cuts any tile from
   it. A `CancelToken` stops a recording with `Error::Cancelled`.
   `TileCache::new(bytes)` keeps tiles up to a byte budget, the least recently
   used dropped first; `nearest_below(key)` gives a lower level's tile to draw
   scaled while the sharp one renders. `thumbnailing::reader::Reader::open(program, file, wake)`
   runs all of it in the sandbox: `program` hands `SERVE_PDF`'s arguments to
   `serve_pdf`, `request_tile`, `request_text` and `cancel(page)` go out, and
   `try_recv` gives each `Response` after `wake` runs. It checks every size
   the sandboxed side sends. `open` gives `Opened::Ready(reader)`,
   `Opened::Failed`, or `Opened::Locked(locked)` for a file that needs a
   password: `locked.unlock(password)` sends it to the sandbox, which tries it
   as the user's or the owner's password, and gives `Opened` again, `Locked`
   while it is wrong, as Quick Look and Preview ask again. `bwrap` runs with
   `--die-with-parent`, which follows the thread that spawned it: open the
   reader from a thread that lives as long as the reader does.
8. The `mime` feature gives a file's type as `UTType` does, by
   shared-mime-info 0.21, without Skia. `mime::Database::load(&mime::dirs())`
   reads `globs2`, `magic`, `aliases`, `subclasses`, `icons` and
   `generic-icons` of every `mime/` dir, `$XDG_DATA_HOME` first.
   `database.of_path(path)` gives `inode/*` for what is no regular file, else
   the spec's order: one glob wins, else magic on the first bytes, else
   `text/plain` or `application/octet-stream`. `lineage(mime)` gives the type
   and its parents nearest first, `is_a(mime, ancestor)` checks one,
   `icon_names(mime)` gives the theme icon and its generic one, and
   `mime::comment(xml, languages)` reads the translated `<comment>` of
   `mime/MEDIA/SUBTYPE.xml`.
9. `thumbnailing::queue` makes thumbnails in the background as
   `ThumbnailsAgent` does. `Generator::new(program)` loads the MIME database
   and `thumbnailer::installed()`, the `.thumbnailer` entries of
   `$XDG_DATA_HOME` and `$XDG_DATA_DIRS` whose program is on `PATH`.
   `generator.make(uri, mime, pixels)` returns the cached thumbnail, current by
   `Thumb::MTime`, or renders one: a PDF through `render_pdf_page`, a picture
   of `image::TYPES` or an SVG through `render_file`, any other
   type through `thumbnailer::find`, the entry for the type or its nearest
   parent, run with `sandbox::run`, and any other text as a text page. A renderer that fails leaves a record in
   `fail/bk-thumbnailer-<version>/`, so the file is not tried again until it
   changes. `Generator::with_renderer(render)` lets an app draw a type first
   (a movie's frame, a HEIF picture). `Queue::new(workers, make, events)` runs `make` on that many
   threads, so at most that many sandboxes at once. `push(requests, pixels,
   priority)` gives a handle: a `Visible` request goes before every
   `Background` one, and a URI already queued at that size joins its job.
   `dequeue(handle)` drops the jobs no other handle waits for. A run already
   going still ends in the cache. `events` gets `Started`, then `Ready` or
   `Failed` for each URI, then `Finished`. `cache::copy`, `rename`, `delete`
   and `cleanup` are `Cache1`'s operations. `cleanup(cache, base_uris,
   unused_since)` deletes the thumbnails under `base_uris` whose local file is
   gone or that were not read since then.
10. `bk-thumbnail-service` (`--features thumbnail-service`, which adds zbus
   to the binary and leaves the library free of D-Bus) serves
   `org.freedesktop.thumbnails.Thumbnailer1` and `Cache1` on the session bus,
   as tumbler does. It renders PDFs with the `bk-thumbnailer` in its own dir.
   Its `Error` signal uses tumbler's codes: 0 unsupported, 2 failed, 4 not
   saved. `Cleanup(base_uris, since)` reads `since` as the last read time,
   where tumbler reads it as `Thumb::MTime`.
11. `thumbnailing::image::thumbnail(bytes, pixels)` makes a picture's
   thumbnail as ImageIO does, for PNG, JPEG, GIF, WebP, BMP, ICO and WBMP
   (`image::TYPES`), with no codec but Skia's. It takes the EXIF thumbnail
   when its longer side covers `pixels`. Otherwise it decodes the first frame
   at the smallest size the codec gives that still covers `pixels` (JPEG
   scales by 1/2, 1/4 and 1/8 as it decodes), converted from its ICC profile
   to sRGB. It refuses a picture over 2²⁶ pixels, by `declared_pixels` before
   any codec and by the codec's own size. It turns the result upright by the
   EXIF Orientation and never enlarges it. `exif::Exif::find(bytes)` reads
   the EXIF of a JPEG, PNG or WebP. `sandbox::render_file(program, file,
   Kind::Picture, pixels)` runs it in the sandbox: `program` hands `RENDER`'s
   arguments to `sandbox::render`. HEIC and AVIF need a decoder Skia 0.104 does
   not have; an installed `.thumbnailer` that reads them serves them through
   the queue.
12. The `metadata` feature reads what Spotlight's importers read:
   `metadata::metadata(path, mime)` gives a `Metadata` with `width`, `height`,
   `pages`, `duration`, `title`, `author`, `album`, `genre`, `track`,
   `created` (ISO 8601) and `camera` (make, model, lens, exposure, f-number,
   ISO, focal length). A PDF gives its page count, its first page in points
   and `Document::info(key)`'s `Title`, `Author` and `CreationDate`. A
   picture gives its upright pixels and its EXIF. An MP3 gives its ID3v2 or
   ID3v1 tags and its length from the Xing or VBRI header, else from its
   bitrate. FLAC, Ogg Vorbis and Opus give their Vorbis comments and length,
   and a WAV its length. It reads a PDF whole up to 512 MiB, any other file's
   first 16 MiB and last 64 KiB, and cuts each text at 4 KiB.
   `metadata::read(program, file, mime)` runs it in the sandbox: `program`
   hands `READ_METADATA`'s arguments to `read_in_sandbox`, which prints
   `Metadata::encode`, and the app checks every value with
   `Metadata::decode`.
13. The `text` feature extracts a document's text for a content index, as
   Haibara does, without Skia: `text::extract(format, bytes)` gives the text
   of a `Format` (plain text, Markdown, HTML, RTF, PDF, DOCX, XLSX, PPTX,
   OpenDocument or EPUB), cut at `MAX_TEXT` (1 MiB). Give it at most
   `MAX_FILE` (64 MiB). `text::decode(bytes)` reads plain text by its byte
   order mark, else UTF-8, else Latin-1, and gives nothing for a binary file.
   A ZIP entry inflates to 16 MiB at most and a whole package to 64 MiB; XML
   stops at 256 levels and RTF at 256 groups.
14. `thumbnailing::page::text_page(bytes, pixels)` draws a text or code
   file's thumbnail as Quick Look does: the first 21 lines of 36 columns
   (`thumbnailer::page_text`) in the system's monospace face on a white 3:4
   page. `image::svg(bytes, pixels)` draws an SVG with Skia at its own
   proportions, on a clear background. `render_file` runs both in the
   sandbox, as `Kind::Text` and `Kind::Svg`; a text page reads only the
   file's first 4 KiB.

The renderer reads xref tables and streams, object streams, `/Prev` chains and
damaged files (it scans for objects); the filters Flate with predictors, LZW,
ASCIIHex, ASCII85, RunLength, CCITT G3/G4 and DCT (decoded by Skia); every
graphics, text, colour space, function, shading, pattern, form, Type3, image
and optional content operator; embedded TrueType, CFF and Type1 fonts, and the
standard 14 with their AFM widths over system faces; JPX and JBIG2 images
with `JBIG2Globals` through hayro's pure-Rust decoders, and the standard
security handler R2–R6 (RC4 and AES-128/256, with crypt filters). An image a
codec cannot read is a grey box. It skips mesh shadings and soft masks of
groups. Against poppler's `pdftoppm` on a corpus of 34 files it
matches 98 % of the pixels on average, 92.5 % at worst.

### How Linux makes thumbnails

| Piece | What it does | Source |
|---|---|---|
| Thumbnail Managing Standard 0.9 | Cache in `$XDG_CACHE_HOME/thumbnails/`: `normal` 128, `large` 256, `x-large` 512, `xx-large` 1024 px and `fail/<app>-<version>/`. The name is the MD5 of the file's URI plus `.png`; tEXt `Thumb::URI` and `Thumb::MTime` are required, `Thumb::Size` and `Thumb::Mimetype` optional. Directories 0700, files 0600, written to a temporary name and renamed. A failure is an empty PNG with the two keys | [directory](https://specifications.freedesktop.org/thumbnail/latest/directory.html), [creation](https://specifications.freedesktop.org/thumbnail/latest/creation.html), [saving](https://specifications.freedesktop.org/thumbnail/latest/thumbsave.html), [failures](https://specifications.freedesktop.org/thumbnail/latest/failures.html) |
| shared-mime-info 0.21 | A file's type by `globs2` (literal, then `*.ext`, then other globs; weight, then length) and the binary `magic`; `subclasses` and `aliases` give its parents; a dir in `$XDG_DATA_HOME` overrides one in `$XDG_DATA_DIRS` | [spec](https://specifications.freedesktop.org/shared-mime-info/latest/) |
| `.thumbnailer` entries | A `[Thumbnailer Entry]` in `share/thumbnailers/` of each data dir with `TryExec`, `Exec` and `MimeType`; `Exec` takes `%i` (input path), `%u` (URI), `%o` (output PNG), `%s` (size) and `%%` | [gnome-desktop-thumbnail-script.c](https://gitlab.gnome.org/GNOME/gnome-desktop/-/blob/master/libgnome-desktop/gnome-desktop-thumbnail-script.c) |
| GNOME (Nautilus) | `gnome-desktop` runs the entry in `bwrap --unshare-all --die-with-parent` with `/usr` read-only, the input bound read-only, a fresh `/tmp` for the output and a seccomp filter | the same file |
| D-Bus `org.freedesktop.thumbnails.Thumbnailer1` | `Queue(uris, mime_types, flavor, scheduler, handle_to_unqueue) → handle`, `Dequeue`, `GetSupported`, `GetSchedulers`, `GetFlavors`; signals `Started`, `Ready`, `Error`, `Finished`. `Manager1.Register` and `Cache1` (`Move`, `Copy`, `Delete`, `Cleanup`) | [tumbler's interfaces](https://gitlab.xfce.org/xfce/tumbler/-/tree/master/tumblerd) |
| Xfce (Thunar, Ristretto) | Call tumbler, which implements that service with plugins (poppler for PDF) and runs `.thumbnailer` entries through its desktop-thumbnailer plugin | [tumbler](https://docs.xfce.org/xfce/tumbler/start) |
| KDE (Dolphin) | `KIO::PreviewJob` loads `KIO::ThumbnailCreator` plugins from `kf6/thumbcreator`, chosen by the `MimeTypes` of their JSON metadata, and saves to the same cache | [ThumbnailCreator](https://api.kde.org/kio-thumbnailcreator.html) |

## Sound

The `sound` feature of `simple` gives the bars an audio visualizer draws from
what the system plays, as the waveform of macOS's Now Playing does. It has no
dependency.

```toml
simple = { git = "https://github.com/ES-MRT/barrierkit", branch = "main", features = ["sound"] }
```

1. `Listener::start(client)` runs `parec` on the default output's monitor, one
   channel at `RATE` (16 kHz), and stops it when it drops. `client` is the
   name the sound server shows for the stream. Without `parec` (macOS) it
   fails and the app draws its bars at rest.
2. `Spectrum::new(bars)` keeps the last 64 ms of sound.
   `listener.pour(&mut spectrum)` moves what was heard since the last call
   into it; `spectrum.hear(samples)` takes samples from any other source.
3. `spectrum.bars(now)` gives each bar's height from 0 to 1, the lowest pitch
   first. Call it once a frame, from a [`Drawing`](05-controls.md#canvas): it allocates
   nothing.

The bars split 60 Hz to 7 kHz in equal musical intervals, so music fills them
evenly. The loudest bar of the last seconds reaches 1 whatever the volume, the
others the square root of their share of it, and sound under −50 dB stays
low. A bar rises at once and falls under
gravity. Sound that stops arriving for 150 ms counts as silence.

Next: [17. Languages](17-languages.md).
