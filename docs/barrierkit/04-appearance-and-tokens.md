# 4. Appearance and tokens

**Goal:** paint a view with the system's colors, type, symbols and sizes, follow
the user's appearance without a restart, and add a token when one is missing.
**Scope:** `style`, `theme`, `symbol`, fonts, `ctdesign` and `ctappearance`.
Backdrops are in [15](15-backdrops-and-media.md), traffic lights as a control
in [9](09-titlebars.md), the text's language in [17](17-languages.md), and how
`build.rs` reads the JSON in [Tengen](tengen.md).
**Reader:** anyone who designs an app or a component.
**Input:** an app from [2](02-first-app.md). **Output:** a view that uses only
tokens and the palette, and follows the user's appearance.

## Steps

1. Read the palette inside the component ([The palette](#the-palette)).
2. Write text with a type token ([Text, shapes and colors](#text-shapes-and-colors)).
3. Size and space with tokens ([Tokens](#tokens-ctdesign)).
4. Add symbols and images ([Symbols](#symbols),
   [Images and template rendering](#images-and-template-rendering)).
5. If Tengen lacks a value, add it ([Adding a token](#adding-a-token)).
6. Run `./dev.sh check`: `scripts/check-design-tokens.sh` rejects color
   literals and UI measurements outside `ctdesign`.

```rust
use bk::prelude::*;
use bk::style::continuous_corner;
use ctdesign::{BUTTON, SYMBOL};

fn storage_row() -> impl IntoElement {
    let palette = Palette::current();
    HStack::new()
        .padding(SPACE_3)
        .corner_radius(continuous_corner(BUTTON.radius))
        .background(color(palette.content_background))
        .child(
            Image::system(Symbol::Folder)
                .size(SYMBOL.grid)
                .color(palette.secondary_label),
        )
        .child(text("Storage", HEADLINE, palette.label))
}
```

## Where a value comes from

| Source | Who decides | Where it lives |
|---|---|---|
| **Tokens**: colors, spacing, type, durations, component metrics | The design system | `crates/ctdesign/tengen/tokens.json` and `components.json` |
| **Appearance**: scheme, accent, tints, contrast, motion | The user | `~/.config/malaysia/appearance.domain` |
| **Variants** and **styles** of a control | The app | The app's code ([styles](../../.claude/skills/barrierkit-app/styles.md)) |

The kit resolves the first two into a `Resolved` value
([Resolution](#resolution)) and the `Palette` that views paint with.

## The palette

`style::Palette` holds the semantic colors of the current context. A view
paints only with them.

| Method | Returns |
|---|---|
| `Palette::current()` | The palette of the enclosing `Backdrop` ([15](15-backdrops-and-media.md)), else `Palette::system()`. In an inactive window `accent` and `toggle_accent` become `accent_inactive`, `selected_content` becomes `selected_content_inactive`, and their inks follow. |
| `Palette::system()` | The palette of the resolved appearance, without backdrop and without the inactive-window rule. |

| Field | Use | AppKit |
|---|---|---|
| `label` | Primary text | `NSColor.labelColor` |
| `secondary_label` | Secondary text | `NSColor.secondaryLabelColor` |
| `tertiary_label` | Tertiary text and placeholders | `NSColor.tertiaryLabelColor` |
| `separator` | Separators | `NSColor.separatorColor` |
| `outline` | Hairline edge of a field, box, well or panel | — |
| `control_border` | Edge of a control | — |
| `window_background` | Window background | `NSColor.windowBackgroundColor` |
| `content_background` | Background of lists, tables and groups | `NSColor.controlBackgroundColor` |
| `control_background` | Face of a control at rest | `NSColor.controlColor` |
| `control_hover` | Face of a control under the pointer | — |
| `control_background_disabled` | Face of a disabled control | — |
| `selected_control` | Face of a selected control | `NSColor.selectedControlColor` |
| `accent` | Accent | `NSColor.controlAccentColor` |
| `accent_inactive` | Accent in an inactive window | — |
| `on_accent` | Ink on the accent | `NSColor.alternateSelectedControlTextColor` |
| `destructive` | Destructive actions | `NSColor.systemRed` |
| `raised_background`, `sunken_background` | Raised and sunken surfaces | — |
| `scrim` | Veil behind sheets and under an overlay sidebar | — |
| `card_border` | Edge of a card | — |
| `system_fill` | Track of an off checkbox, radio, switch or slider | `NSColor.systemFillColor` |
| `text_background` | Background of a text, search or token field | `NSColor.textBackgroundColor` |
| `toggle_accent`, `toggle_accent_disabled` | Fill of an on checkbox, radio, switch or slider, and of a disabled switch | — |
| `ring_accent` | Arc of a determinate ring | — |
| `selected_content`, `selected_content_inactive` | Selected rows in an active and an inactive window | `NSColor.selectedContentBackgroundColor`, `NSColor.unemphasizedSelectedContentBackgroundColor` |
| `on_selected_content` | Ink on a selected row | — |
| `separator_strong` | Grid lines of a table | — |
| `combo_button` | Face of a combo button | — |
| `segment_divider` | Divider between segments | — |

With `contrast = true` ([The appearance file](#the-appearance-file)) the
palette takes its theme's `ContrastPalette`
([evidence](../research/macos-control-metrics.md)). Outlines use the separator.

## Pixel grid

After each layout the kit rounds the edges of every area to the nearest device
pixel (a half rounds up), as SwiftUI does; Torin keeps fractions. A view
thinner than a pixel keeps one. Glyphs and symbol paths keep Skia's placement.

An animated length that carries other views is rounded before the layout
(`animation::pixel_aligned`): sidebar and inspector widths, a disclosure's
height and a `NavigationStack`'s page offset. Views centered in a pane that
resizes can still shift by a pixel.

## Text, shapes and colors

| Function | What it does |
|---|---|
| `style::text(content, face, ink) -> Label` | A one-line Freya `label` in a `Font` token and the color `ink`. For text that wraps, use `Text` ([2](02-first-app.md)). |
| `style::continuous_corner(radius) -> CornerRadius` | A corner with macOS's continuous curve, smoothed by `CORNER_SMOOTHING` ([Corners](#corners)). |
| `theme::color(rgba) -> Color` | Converts a Tengen `Rgba` to Freya's `Color`. |

## Symbols

`Image::system(symbol)` draws a line icon, like SwiftUI's
`Image(systemName:)`, at `BODY` size in SF points and in the palette's `label`.
`.size(f32)` and `.color(Rgba)` change them; `.font(Font)` takes the font's
size and weight, as SwiftUI's `.font(_:)` on a symbol. A symbol lays out in its
own SF frame, not a square, so stacks of symbols and text space as SwiftUI's.

```rust
Image::system(Symbol::Folder)
    .size(TITLE.size as f32)
    .color(Palette::current().accent)
```

On macOS the kit draws the system's symbol: `NSImage(systemSymbolName:)` with
the size, weight, scale and rendering mode, rasterized on device pixels and
tinted; it lays out in the image's own frame. Sidebar rows, toolbar
`IconButton`s, icon-only `MenuButton`s and `PathControl` draw it as Finder
does and center its cap-height box (`Symbol::cap_ratio`). Each raster is cached.

The SF Symbols license allows the symbols only on Apple platforms. On Linux,
and on macOS for the variants without a public SF name, the kit draws its own
glyph on the `SYMBOL.grid` grid with a stroke of `SYMBOL.stroke`
(`SYMBOL.fine_stroke` inside a `SymbolTile`). `Checkmark`, `Star`, `StarFill`,
`QuestionMark` and `Dot` keep their own shapes because controls are sized to
them. The SF inventory is in [Icons macOS uses](../research/macos-icons.md).

| Modifier | SwiftUI | Values | What the kit draws |
|---|---|---|---|
| `font_weight` | `.fontWeight(_:)` | `SymbolWeight`: `UltraLight` … `Black`; `Regular` by default | Stroke `SYMBOL.stroke` times `SYMBOL_WEIGHT_STROKE_<scale>[weight]` |
| `image_scale` | `.imageScale(_:)` | `ImageScale`: `Small`, `Medium` (default), `Large` | Box `size` times `SYMBOL_SCALE_SIZE` |
| `symbol_rendering_mode` | `.symbolRenderingMode(_:)` | `SymbolRenderingMode`: `Monochrome` (default), `Hierarchical` | Hierarchical dims a symbol's second layer by `SYMBOL_HIERARCHY` |

```rust
Image::system(Symbol::InfoCircle)
    .font_weight(SymbolWeight::Semibold)
    .image_scale(ImageScale::Large)
    .symbol_rendering_mode(SymbolRenderingMode::Hierarchical)
```

A weight and a scale apply to one `Image::system`, not to a subtree; controls
keep regular weight and medium scale. Palette and multicolor rendering are not
drawn. `Image`, `Symbol`, `SymbolWeight`, `ImageScale` and
`SymbolRenderingMode` are in the prelude. The variants of `Symbol` are listed
in the [glossary](20-glossary.md#symbol-variants).

`Image` draws from an `ImageStyle` (`size`, `stroke`, `foreground`; fields in
[`styles/image.rs`](../../crates/bk/src/styles/image.rs)). `.size` and
`.color` override it for one image, a theme for every image.

### How the kit's glyphs are drawn

The kit's glyphs are its own drawings on the 16 grid. Only numbers come from
the SF symbol: its frame per point, ink box, ink centroid and mass, and the
stroke per weight. No outline is traced or exported from SF Symbols.

To add a symbol:

1. Find the SF name in [Icons macOS uses](../research/macos-icons.md) and read
   its ink at 16 pt.
2. Draw the path on the 16 grid so its ink box is the SF's divided by 1.25, at
   stroke 1.0.
3. Compare it with `NSImage(systemSymbolName:)` drawn at 160 pt
   (`crate::platform::system_symbol`) until ink box, center and centroid agree
   within 0.5 pt and the mass within 10 %.
4. Add the variant to `Symbol` and its SF name to `Symbol::system_name`. If SF
   dims a layer in hierarchical mode, add it to `Symbol::dimmed`.
5. Add its row to the [glossary](20-glossary.md#symbol-variants).

## Images and template rendering

A symbol the kit does not have is an SVG, never a PNG: it stays sharp and
takes the theme's color.

| Item | What it does |
|---|---|
| `Image::data(bytes)` | Draws SVG, PNG or JPEG bytes in their own colors. |
| `Image::rgba(width, height, rgba)` | Draws straight-alpha pixels, such as a status item's `Pixmap` or a movie's frame. Drawn plain it is not cached, so each new frame costs only its own buffer. |
| `Image::deferred(key, fallback, load)` | Calls `load` only when the image is drawn and shows the `fallback` symbol when it gives none. Two with the same `key` are one image, so a list loads only the rows it mounts. |
| `.frame(width, height)` | A rectangle that is not a square, for an image in its own colors. An SVG rasterizes at the longer side. Template images and plates are square: use `.size`. |
| `symbol::pixel_size(bytes)` | A picture's size in pixels, or an SVG's `width` and `height` (else its view box). |
| `symbol::rotated_png(bytes, clockwise)` | The picture turned a quarter turn. |
| `symbol::overlay_text(image, side, text, center, size)` | A PNG `side` pixels square with `text` over it, centered at `center` (fractions of the side), `size` × the side tall. System fonts draw it, so an emoji keeps its colors. |
| `symbol::overlay_image(image, side, overlay, center, size, ink)` | `overlay` (SVG, PNG or JPEG) over the image in the one color `ink`, fitted in a `(width, height)` box of `size` × the side. |
| `symbol::icon_mode(image, side)` | A document's thumbnail as QuickLook's icon mode draws it in Finder: a `side` square with a white page `THUMBNAIL_PAGE.page` of it tall, the image fitted on it, corners rounded, the top-right corner folded and a soft shadow under it; measured on `QLThumbnailGenerator` icon-mode output (macOS 27), the same in light and dark. |
| `symbol::fit_png(image, side)` | Decodes PNG, JPEG, WebP, GIF, BMP or SVG and returns a PNG that fits in `side`, never enlarged. |

`.rendering_mode(TemplateRenderingMode::Template)` keeps only the alpha and
paints it in the foreground color, like SwiftUI's `.renderingMode(.template)`
and AppKit's `isTemplate`. The foreground is `label` unless `.color` changes
it, so it follows the appearance.

```rust
Image::data(include_bytes!("wifi-symbolic.svg").as_slice())
    .rendering_mode(TemplateRenderingMode::Template)
    .size(SYMBOL.grid)
```

| Image | Mode |
|---|---|
| `Image::system`, or an SVG drawn with `currentColor` | Always template |
| A one-color icon, such as a freedesktop `-symbolic` icon | `Template` |
| An app icon, a photo or an illustration | `Original`, the default |

A template image rasterizes at the window's scale and is cached by bytes,
size and color.

`FolderPalette` (in `ctdesign`, re-exported by `styles`) holds the folder
colors of the Malaysia icon theme's `folder-palette.json`. `.tint(svg, tint)`
recolors a light folder and keeps its shading. It deserializes with serde.

```rust
let palette: FolderPalette = serde_json::from_str(&json)?;
let red = palette.tint(&folder_svg, Rgba::rgb8(255, 56, 60));
Image::data(red.into_bytes())
```

### Icon styles

`.icon_style(IconStyle)` restyles an app icon as macOS does. `Tinted` maps
black and white to a dark and a light shade of the icon color; `Clear` turns
luminance into transparency over a gray; `Default` and `Dark` draw the icon
untouched. One icon serves every style; the ends of each ramp are the
`ICON_STYLE` tokens. A style does not apply to `Template` images or symbols.

`IconStyle::dark(tone, scheme_dark)` says whether icons draw their dark look:
`Default` never does; the others follow `icon_tone`. `Resolved::icon_dark`
holds the answer and `Resolved::icon_tint` the icon color.

```rust
Image::data(include_bytes!("app.svg").as_slice())
    .icon_style(theme::resolved().icon_style)
    .size(64.0)
```

### App icons

`.app_icon()` draws an app's icon as macOS draws one that does not fill the
squircle: on a plate, in the user's icon style and the current scheme. It
works on SVG and PNG and is cached with the icon style.

```rust
Image::data(include_bytes!("firefox.svg").as_slice())
    .app_icon()
    .size(64.0)
```

1. The plate's hue comes from the icon's colors, read in OKLCH
   (`ctappearance::icon_plate`); a bright gray icon gets `ICON_PLATE_SILVER`.
2. `icon_style` and `icon_dark` pick the plate's look.
3. The plate is a continuous-corner square with a drop shadow and a rim; the
   icon is scaled into it and recolored by `Clear` or `Tinted`.
4. An icon drawn on the macOS grid (its alpha differs from the grid's
   continuous-corner body, 824 of 1024 from 100, by at most
   `ICON_PLATE.grid_mismatch` of its area) fills the plate's body. Default
   keeps its colors, and so does dark when the icon's own plate is already
   dark; the other styles redraw the plate and keep only the art on it. A
   full-bleed square, a round or odd shape and a small glyph go on the plate.

The geometry and colors are the `ICON_PLATE*` and `ICON_LOGO_*` tokens.

### Icon Composer documents

`Image::contents_of_file(path)` opens a picture file or an Icon Composer
`.icon` document (a folder with `icon.json` and its layers in `Assets`).
`.app_icon()` draws a document on the kit's plate:

1. The appearance is light, dark (`icon_dark`) or, for `Clear` and `Tinted`,
   the document's tinted look; each property takes its specialization for it.
2. The document's fill covers the plate; `automatic` and `none` keep the
   kit's plate.
3. Groups and layers draw back to front on the 1024-point canvas with their
   fill, opacity, position and `blend-mode`.
4. Layers with `glass` get the group's `shadow`, `translucency` and
   `specular` (`ICON_PLATE.layer_shadow_*`, `specular_*`).
5. The plate's rim draws over the layers. `Clear` and `Tinted` drop the fill
   and recolor the layers as a logo.

```rust
Image::contents_of_file("/usr/share/icons/hicolor/scalable/apps/org.example.App.icon")
    .app_icon()
    .size(64.0)
```

Not drawn: `lighting`, `blur-material`, `refractivity`, `asset-mirroring`,
localizations and the watchOS circles. Without `.app_icon()` a document draws
its light background and layers, unplated.

## Fonts

`register_font(bytes) -> bool` adds a TrueType or OpenType typeface to text,
menus and the font panel of the current thread, and returns `false` when the
bytes are not a font. Call it on the window's thread before opening it:

```rust
bk::register_font(include_bytes!("../fonts/Display.otf"));
```

The type tokens name Adwaita Sans and Geist Mono ([Type](#type)), but text
shows the system's faces: SF and SF Mono on macOS, fontconfig's `sans-serif`
and `monospace` on Linux. A family the app names or registers stays as it is.

On macOS the kit lays out each size as CoreText does: the face at the optical
size (`opsz`) of the point size, and its `trak` value as letter spacing. Set a
size outside the text styles with `Text::font_size`: it takes SwiftUI's line
height for `.system(size:)` (`SYSTEM_SIZE_*`).

## Theme functions

`bk::theme` connects the resolved appearance with Freya.

| Function | What it does |
|---|---|
| `resolved() -> Resolved` | The appearance at this point of the tree: from `use_appearance`, else the window's, else the files. |
| `use_appearance(adjust)` | Hook. `adjust` edits a copy of the user's `AppearanceConfig` for this component and its children, and keeps following the user's changes. |
| `surface_background(resolved, kind) -> Rgba` | The window color for `SurfaceKind::Toplevel`; the bar color for `SurfaceKind::LayerShell` (a shell surface such as the menu bar), tinted when the tint covers the desktop. |
| `menu_palette(resolved, kind) -> MenuPalette` | Menu colors over that surface. |
| `popover_palette(resolved, kind) -> MenuPalette` | `menu_palette` with the pop-up menu metrics of `MENU_POPOVER`. |
| `apply_popover_metrics(palette) -> MenuPalette` | Replaces the metrics of a `MenuPalette` with `MENU_POPOVER`. |
| `over_glass(palette) -> MenuPalette` | The palette of a menu or popover over the compositor's glass: a transparent `bg` and translucent inks that follow the glass the compositor reports. It returns the palette unchanged with Increase Contrast, or where the system draws no popup surface ([7](07-menus-and-popovers.md#the-popup-surface-on-linux)). |

To force dark mode in one part of a window:

```rust
use bk::theme::use_appearance;
use ctappearance::ColorScheme;

fn dark_panel() -> impl IntoElement {
    use_appearance(|config| config.color_scheme = ColorScheme::Dark);
    storage_row()
}
```

## Custom colors in an app

An app picks a variant or changes a control's style
([Styles and themes](../../.claude/skills/barrierkit-app/styles.md)).

| To get | Use | Where |
|---|---|---|
| A system color that follows light and dark (SwiftUI's `.red`) | `.fill(ShapeStyle::System(SystemColor::Red))` | [Styles and themes](../../.claude/skills/barrierkit-app/styles.md#value-types) |
| A control in another color | `.tint(Tint::Color(ACCENT_SWATCHES[4].1))` on `Switch`, `Checkbox`, `Slider`, `LevelSlider`, `RadioGroup`, `ProgressView` | [5](05-controls.md) |
| A control filled with the backdrop gradient | `.tint(Tint::Backdrop)` inside a `Backdrop` | [15](15-backdrops-and-media.md) |
| Another accent for an area | `Backdrop::new(..).accent(Accent::Own(color))` or `Accent::FromBackdrop`; it holds only while the user's accent is automatic | [15](15-backdrops-and-media.md) |
| A color picker | `ColorWell::new("Color", &ACCENT_SWATCHES, chosen)`, `chosen: State<Option<usize>>` | [5](05-controls.md) |
| Light or dark in one area | `theme::use_appearance(..)` | [Theme functions](#theme-functions) |
| Any color, size or motion of a control that takes a style | `.style(\|s\| ..)`, `.control_style(\|s: SliderStyle\| ..)` or `Theme` | [Styles and themes](../../.claude/skills/barrierkit-app/styles.md#which-controls-take-a-style) |
| A view's text color, background or shadow | `.foreground_style(..)`, `.background_style(..)`, `.shadows(..)` | [Styles and themes](../../.claude/skills/barrierkit-app/styles.md#paint-on-views) |

In an inactive window every tint uses the inactive accent.

## User appearance: `ctappearance`

`ctappearance` reads the user's appearance, resolves it into colors and
watches it. The compositor, the portal and the kit share it. On Linux the
kit's runner watches the files and every window repaints when they change; on
macOS the system's appearance drives the repaint
([18](18-platform.md#the-macos-runner)).

### The system's light or dark

The system's light or dark wins over `color_scheme`
([ADR 0114](../decisions.md)). The runner records it with
`set_system_scheme`, and `load_appearance()` applies it, so every reader sees
it. An app does not choose its own scheme; `use_appearance` may still force
one in part of a window.

| System | Source | Live |
|---|---|---|
| macOS | `NSApp.effectiveAppearance`: Aqua or Dark Aqua | Key-value observing of `effectiveAppearance` |
| Linux | `org.freedesktop.appearance` `color-scheme` of the Settings portal: `1` dark, `2` light, `0` no preference | The portal's `SettingChanged` signal |

- A `dark_tint` file stays `dark_tint` when the system asks for dark.
- The system's scheme turns `automatic_scheme` off.
- With no preference, or no portal, `color_scheme` holds.
- The `shell` feature skips the portal: Malaysia's portal serves
  `color_scheme` from this file.
- On macOS the system's Increase Contrast and Reduce Motion add to the file's
  keys, and Reduce Transparency is the system's alone
  ([18](18-platform.md#who-provides-what-on-each-platform)).

### The appearance file

`appearance_path()` is `config_dir()/appearance.domain`. A missing key takes
its default; an invalid value takes its default and logs a warning; an unknown
key is ignored. A file that is not valid TOML logs a warning and keeps the
last values that parsed.

```toml
# ~/.config/malaysia/appearance.domain
color_scheme = "dark"
accent_color = [0.584, 0.239, 0.588]
window_color = "accent"
tint_parts = ["sidebars", "window", "groups", "controls", "menus"]
```

| Key | Type (`AppearanceConfig` field) | Values | Default |
|---|---|---|---|
| `color_scheme` | `ColorScheme` | `light`, `dark`, `dark_tint` (`auto` reads as `light`; `dark_tint` also sets `dark_tint`); [the system's](#the-systems-light-or-dark) wins | `light` |
| `dark_tint` | `bool` | Dark is Dark Tint; a light choice keeps it for the next dark | `false` |
| `automatic_scheme` | `bool` | Dark from `automatic_dark_from` until `automatic_dark_until`, local time; with `dark_tint` the night is Dark Tint | `false` |
| `automatic_dark_from`, `automatic_dark_until` | `u8` | Hours 0–23 | `19`, `7` |
| `accent_color` | `Option<[f32; 3]>` | RGB 0–1; one equal to a named accent's light `control` reads as that accent. Absent is Multicolor: controls are blue and apps keep their own accent | absent |
| `wallpaper_accent` | `bool` | The accent is the wallpaper's dominant color, graphite when it has none | `false` |
| `highlight_color` | `Option<[f32; 3]>` | RGB 0–1 of selected text, as `AppleHighlightColor`; absent is the accent | absent |
| `NSGlassTintAmount` | `f32` (`glass_tint`) | The Liquid Glass slider, 0 clear to 1 tinted; without it the old `liquid_glass_tint` is read | `0` |
| `contrast` | `bool` | Increase Contrast | `false` |
| `reduced_motion` | `bool` | Reduce Motion | `false` |
| `reduce_transparency` | `bool` | Reduce Transparency | `false` |
| `scroll_bars` | `ScrollBars` | `automatic`, `when_scrolling`, `always` | `automatic` |
| `scroll_bar_click` | `ScrollBarClick` | `next_page`, `clicked_spot` | `next_page` |
| `sidebar_icon_size` | `SidebarIconSize` | `small`, `medium`, `large`: sidebar rows, their text, symbol and tile, scaled by `SIDEBAR_TEXT_SIZES` | `medium` |
| `window_color` | `WindowColorMode` | `neutral`, `accent` | `neutral` |
| `tint_strength` | `TintStrength` | `subtle`, `normal`, `strong`, `intense` | `normal` |
| `tint_parts` | `TintParts` | List of `sidebars`, `window`, `groups`, `controls`, `menus`, `bars` (the menu bar and the Dock) | all but `bars` |
| `traffic_lights` | `TrafficLightStyle` | `standard` (`macos` reads as it), `accent`, `wallpaper` | `standard` |
| `wallpaper_tinting` | `bool` | Tint each window with the wallpaper behind it, as macOS does by default | `true` |
| `wallpaper_tinting_in_light` | `bool` | Also in light schemes | `false` |
| `show_borders` | `bool` | Accessibility › Display | `false` |
| `differentiate_without_color` | `bool` | Accessibility › Display | `false` |
| `prefer_non_blinking_cursor` | `bool` | Accessibility › Motion: the caret of `TextEditor` and `TextView` stays lit; `TextField` is Freya's `Input`, whose caret still blinks | `false` |
| `text_size` | `f32` | A value of `TEXT_SIZES` | `1.0` |
| `text_sizes` | `TextSizes` | Table with an optional `barrierkit`, a value of `TEXT_SIZES` | empty: `text_size` |
| `icon_style` | `IconStyle` | `default`, `dark`, `clear`, `tinted` (`monochrome` reads as `tinted` in graphite) | `default` |
| `icon_tone` | `IconTone` | `light`, `dark`, `automatic` (follows the scheme) | `automatic` |
| `icon_color` | `Option<[f32; 3]>` | RGB 0–1 for tinted icons and folders; absent is the accent | absent |

- `is_dark()` is true for `dark` and `dark_tint`.
- A number reads as the nearest value of its token list.
- `TintStrength::factor()` is its entry of `TINT_STRENGTH`; it multiplies the
  accent tint and the wallpaper tint.
- `scroll_bars = "automatic"` is macOS «Automatically based on mouse or
  trackpad». On macOS it follows `NSScroller.preferredScrollerStyle`; on Linux
  the bar stays after a mouse wheel and hides after a touchpad scroll.
- `traffic_lights = "wallpaper"` takes the wallpaper's dominant color, or the
  accent while there is none.
- `automatic_scheme` reads the hour from `local_time(SystemTime::now())`, the
  `localtime_r` fields of any time; `local_date` and `local_clock` give today
  and the time of day from it.
- The kit applies three accessibility keys: `show_borders` draws a
  `ControlBorder` around icon buttons and tool groups;
  `differentiate_without_color` keeps the traffic-light symbols on in a
  focused window; `text_size` scales `Text`, sidebar items and a `Button`'s
  text and symbol with `Font::scaled`. The other accessibility keys belong to
  the desktop.

### Reading and writing

| Function | What it does |
|---|---|
| `config_dir()`, `data_dir()` | `$MALAYSIA_CONFIG_DIR` or `$XDG_CONFIG_HOME/malaysia`; `$MALAYSIA_DATA_DIR` or `$XDG_DATA_HOME/malaysia`. They hold every `.domain`, the apps' included ([Preferences](#preferences)), and the wallpaper state. |
| `appearance_path()` | `config_dir()/appearance.domain`. |
| `wallpaper_state_path()` | `data_dir()/wallpaper.state`: the wallpaper's dominant color and the luma under the menu bar. |
| `load_appearance()` | The file's config, or the default on any error. |
| `load_dominant()` | `dominant` from `wallpaper.state`. |
| `load_bar_luma()` | `bar_luma` from `wallpaper.state`: the wallpaper's mean luma under the menu bar, 0 to 1. |
| `store_wallpaper_state(bar_luma, dominant)` | Writes `bar_luma` and, when the picture has one, `dominant` to `wallpaper.state` with `replace_file`. The wallpaper process calls it for each picture it shows. |
| `load_domain::<T>(domain)` | `preferences::read(domain)` as `T`, or `T::default()` when it does not fit, with a warning. |
| `replace_file(path, contents, mode)` | Writes `contents` to a new temporary file of permission `mode` beside `path`, syncs it, renames it over `path` and syncs the folder, creating it with `create_private_dir`. A reader never sees half a file. |
| `create_private_dir(dir)` | Creates `dir` and its parents with mode `0700`, as the XDG Base Directory specification asks. |

The writers of these files and the wallpaper's grid belong to the desktop's
`ctshell`, outside the kit.

### Resolution

`resolve(&config, dominant, native_lights) -> Resolved` turns the config and
the wallpaper's dominant color into colors. Each backend passes its
`NATIVE_LIGHTS` (true on macOS, where the system draws the traffic lights) and
its `dominant()` (`load_dominant` on Linux, `None` on macOS).

`palette(scheme)` is the base `ctdesign::Palette` of a scheme;
`palette_in(scheme, contrast)` adds its `ContrastPalette`;
`Resolved::palette()` is that of a resolved appearance.

| `Resolved` field | What it holds |
|---|---|
| `scheme` | The `ColorScheme`. |
| `accent_colors` | The `AccentColors` of the accent in this scheme and contrast ([Accents](#accents)); the accent fields below copy its members. |
| `control_accent` | `NSColor.controlAccentColor`: the fill of controls (`ShapeStyle::Accent`). |
| `toggle_accent`, `ring_accent`, `toggle_accent_disabled` | The fill of an on toggle, of a determinate ring, and of a disabled switch. |
| `accent`, `on_accent` | `NSColor.selectedContentBackgroundColor` for selected rows, and its ink (rule 3). |
| `automatic_accent` | True without `accent_color` or a wallpaper accent: `Accent::Own` and `Accent::FromBackdrop` apply. |
| `focus_ring` | `NSColor.keyboardFocusIndicatorColor` (rule 7). |
| `link` | The accent moved until it reaches 4.5:1 on the window and on content. |
| `text_highlight` | The selected-text background, `NSColor.selectedTextBackgroundColor`: the `selected_text` of the accent or of `highlight_color`. |
| `glass_tint` | The Liquid Glass slider; `GlassTint::applied` moves a glass look along it. |
| `window_tint` | Tint color and amount, or `None`. |
| `bar_tint` | The tint of the menu bar and the Dock when `tint_parts` has `bars`: the window tint, else the dominant color with the wallpaper tinting's chroma. |
| `wallpaper_tinting` | `backdrop::WallpaperTinting` (`chroma`, `lift`), or `None` when off. `Resolved::behind_window(color)` tints with the wallpaper behind a window (rule 4). |
| `traffic_lights` | The `TrafficLooks` of the user's style in this scheme and contrast. On macOS the style is `standard`, or `accent` with the graphite accent. |
| `contrast`, `reduced_motion`, `scroll_bars`, `scroll_bar_click`, `sidebar_icon_size`, `tint_parts`, `show_borders`, `differentiate_without_color`, `icon_style` | Copies of the config. |
| `reduce_transparency` | `AppearanceConfig::transparency_reduced()`: `reduce_transparency` or `contrast`. |
| `icon_dark`, `icon_tint` | `IconStyle::dark` for `icon_tone` and the scheme; `icon_color` or the accent. |
| `text_size` | `text_sizes.barrierkit`, else `text_size`. |
| `shell` | The `ShellPalette` of the menu bar and the Dock. |
| `menu`, `menu_parent` | The `MenuPalette` and the window color under a menu. `Resolved::menu_separator(panel_bg)` gives the separator over another background. |
| `sidebar` | `SidebarSurface`: `bg`, its `SidebarPalette` and `glass` (`SidebarGlass`: `base`, `solid`, `chroma`) ([Glass](10-sidebar.md#glass)). |
| `toolgroup` | `ToolgroupSurface`: `bg` and its `ToolgroupPalette`. |
| `surfaces` | `Surfaces`: `window`, `titlebar_inactive`, `toolbar`, `toolbar_line`, `sunken`, `surface`, `card` (a form's section, `LIST_GROUP.card`), `raised`, `control`, `hover`, `line`; all but `toolbar_line` and `control` are tinted. |

The rules `resolve` applies:

1. `reduce_transparency` or `contrast` picks the `_OPAQUE` shell, menu,
   sidebar and toolgroup colors.
2. A tint moves the tint color's OKLab chroma into each surface and keeps its
   lightness (`backdrop::take_chroma`). The amount is `WINDOW_TINT_ACCENT`
   times the strength factor, the layer's `LAYER_FACTOR_*` and, for an
   accent, `ACCENT_CHROMA_GAIN`. A part left out of `tint_parts` stays
   neutral.
3. `on_accent` is the light ink. A named accent keeps its `selected_content`.
   A color macOS has no name for is darkened until the ink reaches
   `ON_ACCENT_MIN_CONTRAST` (WCAG 2.2 §1.4.3).
4. Wallpaper tinting is on with `wallpaper_tinting`, a neutral
   `window_color`, no reduced transparency, and a dark scheme or
   `wallpaper_tinting_in_light`. `WallpaperTinting::shift` takes `chroma`
   (`WALLPAPER_TINTING`) of the wallpaper's chroma into a layer over the window background
   and moves its lightness `lift` (`WALLPAPER_TINTING_LIFT`) toward
   `WALLPAPER_TINTING_TARGET`, both times the strength factor. Every opaque
   part of `tint_parts` takes its own `TintShift`, the same one Malaysia's portal writes as CSS for libadwaita; the sidebar takes
   `WallpaperTinting::sidebar` (`WALLPAPER_TINTING_SIDEBAR*`).
5. The accent is, in order: `accent_color`; with
   `wallpaper_accent`, the dominant color or graphite; else Multicolor (blue).
6. Menu hover takes `control_accent`, and `accent` with Increase Contrast or
   a color macOS has no name for. Sidebar selection takes the accent's
   `sidebar_selection`.
7. The focus ring is the accent's `focus_ring`: translucent, opaque with
   `contrast`. With `contrast`, a ring of a color macOS has no name for moves
   until it reaches `ACCENT_MIN_CONTRAST_ON_WINDOW` on the window (WCAG 2.2
   §1.4.11).

### Accents

`ctdesign::ACCENTS` lists the eight named accents of System Settings in its
order, each with its colors in four looks: `light`, `dark`, `light_contrast`
and `dark_contrast` ([evidence](../research/macos-control-metrics.md#accent-and-selection)).
Multicolor is no entry: it is the absent `accent`.

`Accent::colors(dark, contrast)` returns the `AccentColors` of one look:

| Field | macOS | The kit draws with it |
|---|---|---|
| `control` | `controlAccentColor` | Controls (`Resolved::control_accent`), menu highlight, the chosen swatch's ring |
| `selected_content` | `selectedContentBackgroundColor` | Selected rows (`Resolved::accent`) |
| `selected_text` | `selectedTextBackgroundColor` | Selected text |
| `focus_ring` | `keyboardFocusIndicatorColor` | The keyboard focus ring |
| `toggle`, `toggle_disabled` | — | `Resolved::toggle_accent`, `toggle_accent_disabled` |
| `ring` | — | `Resolved::ring_accent` |
| `pressed`, `pressed_toggle` | — | `PressedPalette`: a pressed default button; a pressed on checkbox or radio |
| `segment_disabled` | — | `DisabledPalette`: the chosen segment of a disabled segmented control |
| `sidebar_selection` | — | `Resolved::sidebar.palette.selected_bg` |

For a color macOS has no name for, from `accent_color` or the wallpaper,
`ctappearance::accent::derived` gives the other colors from its `control` by
`ACCENT_RULE`, fitted to the named accents. With Increase Contrast the
`control` is first darkened until white text reaches `ON_ACCENT_MIN_CONTRAST`.

`ColorWell::accents(label, chosen)` is the accent picker of System Settings.
`MULTICOLOR` holds the stops of its Multicolor swatch.

### Glass over a backdrop

The compositor draws the glass of menus, the Dock and notifications.
`menu::dark_ink_over(luma)`, with the panel's `Rgba::luma`, is true above
`MENU_DARK_INK_ABOVE`: the panel takes dark ink, else light.

### Wallpaper behind a window

Each window takes the average color of the wallpaper behind it into the parts
of `tint_parts` (malaysia ADR 0065):

1. `malaysia-wallpaper` writes a grid of average colors to
   `wallpaper.state`.
2. The compositor averages the cells behind each window and sends the color
   with the `wallpaper` event of `limitless_focus_surface_v1`.
3. The kit keeps one `Resolved` per window, the global one passed through
   `behind_window(color)`, and fades to a new color over `DURATION_BASE`.
   Reduce Motion swaps it at once.

### Preferences

`ctappearance::preferences` is the one client of the desktop's preferences, as
`CFPreferences` is on macOS. A domain is a file stem: `appearance`, `dock`,
`window`, an app's id (`org.malaysia.Fushi`). Each lives in
`config_dir()/<domain>.domain`.

| Function | Does |
|---|---|
| `read(domain)` | The domain's `toml::Table`; empty when it is missing or invalid |
| `write(domain, key, value)`, `delete(domain, key)` | Saves or removes one key and keeps the others; `key` is a TOML key path (`apps."org.gnome.Nautilus".sound`), and a key that is not one stays literal |
| `domains()` | Every domain in the folder |
| `appearance()` | The `SystemAppearance`: `config`, `dominant`, `bar_luma`, read at once |
| `subscribe(on_change)` | Calls `on_change` with each `Change` for the rest of the process, on the watcher's thread |

`Change::Appearance` carries the whole new `SystemAppearance`, so a client
never applies half of a change; `Change::Keys { domain, keys }` lists only
the keys whose value changed (`changed_keys`).

1. On Linux the client asks the session bus for `org.malaysia.Preferences1`
   (Malaysia's `malaysia-prefs`, started by D-Bus activation). Writes go to
   its `Write` and `Delete`; changes come from its `Changed` signal and its
   `Appearance` property (`appearance_dict` gives the shape). When the daemon
   goes and cannot start again, writes go to the files and the client
   watches them itself (step 2).
2. Where that name cannot start (another desktop, macOS, a test) the client
   is its own writer: `files::write` holds an flock on the folder, removes
   the temporary files a killed writer left, reads the file, and replaces it
   whole (`replace_file`), then keeps that text in `<file>.bak`, as the
   watcher does with each change that parses, hand edits included. A file
   that does not parse reads as that last saved table; the next write first
   copies it to `<file>.broken` and saves over it from that table, or from an
   empty one when there is none. An empty key, or an empty part of a key path, is
   `InvalidInput`. `files::watch` watches the folder and `wallpaper.state`
   (inotify on Linux, once a second on macOS), reads again only the domains
   whose file changed, and wakes at each hour for the automatic scheme. A
   folder that is deleted or moved keeps the last values until another takes
   its path; the watcher never makes it again.
3. Reads always go to the file: its one writer replaces it whole, so a reader
   never sees half of it.
4. The daemon uses `files::*` and `files::watch` itself and sends what the
   watcher reports, so its own writes reach every client the same way.

The wallpaper tint turns neutral with the tint option off or with Increase
Contrast; Reduce Transparency keeps it on solid surfaces.

### Window behavior

`window::read_window_behavior()` reads `config_dir()/window.domain` into a
`WindowBehavior`:

| Key | Type | Values | Default |
|---|---|---|---|
| `double_click_titlebar` | `DoubleClickAction` | `fill`, `minimize`, `zoom`, `none` | `zoom` |
| `green_button` | `GreenButtonAction` | `focus` (also `fullscreen`), `zoom`, `none` | `focus` |

`green_action(action, fixed_width)` and `double_click_action(action, zoomable)`
turn them into a `TitlebarAction`: `Focus`, `Maximize`, `Minimize` or `None`.
A fixed-width window maximizes instead of entering focus mode; a double click
never enters focus mode ([9](09-titlebars.md)).

### Traffic-light geometry

`ctappearance::traffic` holds the geometry and look of the close, minimize
and zoom lights, shared by the kit and the compositor:

| Item | What it does |
|---|---|
| `inset(bar_height)` | Distance of the lights from a bar's left edge: `TITLEBAR.buttons.inset` in the server-side bar, `inset_compact` in the `TITLEBAR_CLIENT_HEIGHT` bar. The lights are centered vertically. |
| `button_rect(index) -> (x, y, size)` | Rectangle of light `index` in a server-side titlebar. |
| `TrafficInput` | `focused`, `group_hovered`, `pressed`, `zoom_supported`, `fullscreen`. |
| `visual(looks, input) -> [ButtonVisual; 3]` | Each light's look for that input. |
| `ButtonVisual` | `fill` (4 stops), `ring` (3 stops), `glyph` (`None` without hover), `scale`, `dodge`, `lit` (only a lit light has a halo). |
| `looks(style, standard, accent, dominant) -> TrafficLooks` | The `standard` look, or recolored for `accent` or `wallpaper`. |
| `Glyph` | `Close`, `Minimize`, `ZoomEnter`, `ZoomExit`, `Plus`; `Glyph::of(index, fixed_width, fullscreen)` picks a light's glyph. |
| `rounded(triangle) -> [Corner; 3]` | A zoom triangle's corners rounded on `TRAFFIC_GLYPHS.zoom_corner`. |
| `TrafficPointer` | Pointer state machine: `on_group_enter`, `on_button_enter`, `on_leave_button`, `on_press`, `on_release` (returns the clicked light), `on_leave`, `hovered`, `armed`, `pressed_visual`. |

```rust
// ✗ geometry computed again
let x = 8.0 + i as f64 * (12.0 + 8.0);
// ✓ the shared function
let (x, y, d) = ctappearance::traffic::button_rect(i);
```

### Corners

A corner has a nominal `radius` and a `smoothing` (0 is the circle,
`CORNER_SMOOTHING` the continuous curve of `cornerCurve = .continuous`). The
kit draws every `CornerStyle::Continuous` shape with `CORNER_SMOOTHING`, and a
nested shape whose radius was not measured concentric with its container; no
shape holds its own number. Each element's radius is a `CornerShape` or
`CORNER_CONTROLS` ([Windows and titlebars](#windows-and-titlebars)); the
measurements are in [macOS corners](../research/macos-corners.md#12-the-kit).

| Item | What it does |
|---|---|
| `ctappearance::corner::concentric(container, inset_x, inset_y, minimum) -> f32` | The radius of a nested corner (SwiftUI `ConcentricRectangle`): the container's radius minus the smaller inset, `minimum` outside `CORNER_CONCENTRIC_REGION`. |

Draw a window's silhouette with `CORNER_WINDOW.fitted`, not its API `radius`:

```rust
// ✗ the API radius for the silhouette
let radius = WINDOW_CORNER.titlebar as f32;
// ✓ the measured silhouette
let radius = ctdesign::CORNER_WINDOW.fitted;
```

### Backdrop colors

`ctappearance::backdrop` derives colors from an image, for tinted backdrops
([15](15-backdrops-and-media.md)) and the wallpaper's dominant color:

| Item | What it does |
|---|---|
| `palette_from_pixels(rgba8) -> Option<ImagePalette>` | Three representative colors (`colors`) and the most vivid (`vivid`), by k-means in OKLab. |
| `dominant_from_pixels(rgba8) -> Option<Rgba>` | The dominant chromatic color, its lightness kept in `DOMINANT_LIGHTNESS`; `None` for a gray image. |
| `Backdrop` | Three gradient `layers` and a `base`: `from_colors`, `solid`, `mix`, `average`, `ink`, `highlight(color)`, `highlights`. |
| `ink_on(background) -> Rgba` | The light or dark ink with more contrast on that background. |
| `Oklab` | A color in OKLab: `from_rgba`, `to_rgba`. |

### Language

`ctappearance::language` finds the language the user asked for
([17](17-languages.md)):

| Function | What it does |
|---|---|
| `read_language(domain)` | The `language = "…"` of a domain; empty is `None`. |
| `system_language()` | `read_language("language")`. |
| `requested_languages(app_language, preferred)` | The app's language, else the system's, else what `preferred` returns ([17](17-languages.md#how-the-language-is-chosen)). |
| `locale_languages()` | `LANGUAGE`, then the first of `LC_ALL`, `LC_MESSAGES`, `LANG`, as tags such as `es-MX`. The `C` locale requests nothing. |
| `select(loader, assets, languages)`, `load(loader, assets)` | The Fluent loader for the first of `languages` that `assets` translate; `load` asks `requested_languages(None, locale_languages)`. |

`ctappearance::localize!()` and `ctappearance::tr!` are the macros of
[17](17-languages.md#localize) without Skia: a process that draws its own
text, as the compositor, reads its `i18n/` with them.

### Directories

`ctappearance::xdg` follows the XDG Base Directory specification and ignores
relative paths:

| Function | Returns |
|---|---|
| `home()` | `$HOME` when it is absolute |
| `config_home()` | `$XDG_CONFIG_HOME` or `~/.config` |
| `data_home()` | `$XDG_DATA_HOME` or `~/.local/share` |
| `data_dirs()` | `$XDG_DATA_DIRS` or `/usr/local/share` and `/usr/share` |
| `cache_home()` | `$XDG_CACHE_HOME` or `~/.cache` |
| `config_dirs()` | `$XDG_CONFIG_DIRS` or `/etc/xdg` |
| `user_dirs()` | The user's `user-dirs.dirs` entries as (`DOWNLOAD`, path); one set to `$HOME` is left out |

### Icon themes

`ctappearance::icon_theme` finds a named icon's file as the
[Icon Theme specification](https://specifications.freedesktop.org/icon-theme/latest/)
does. `Icons::new(base_dirs()).find(names, size, scale, user_theme().as_deref())`
tries each name in the user's theme, then in its `Inherits` chain, then in
`hicolor`, then loose in the base dirs. `user_theme()` is GTK's
`gtk-icon-theme-name`; with none the lookup starts at `hicolor`, as the spec
asks. A `hicolor` without its `index.theme` (a Nix profile) is read with its
standard folders, as GTK does.

### Desktop entries

`ctappearance::xdg` also reads freedesktop key files: `key_file(text)` gives
each `[Group]` with its lines, `Group::localized` picks `Name[sr_RS@latin]`
down to `Name` with the forms of `locales`, and `unescape` and `list` undo the
value escapes.

`ctappearance::desktop_entry::DesktopEntry::parse` reads a `Type=Application`
file of the
[Desktop Entry specification](https://specifications.freedesktop.org/desktop-entry/latest/).
`comment` is the localized `Comment`, or `GenericName` when there is none.
`command_lines(files)` gives the argv of each process that opens `files`: the
`Exec` quoting is undone, so `app "%f"` passes `My File.txt` as one argument;
`%f`, `%u` run once per file, `%F`, `%U` once for all, and `%i`, `%c`, `%k`
expand. The argv goes to the program without a shell. `listed` drops `Hidden`,
`NoDisplay` and `OnlyShowIn`/`NotShowIn` entries. Only a file that
`is_authorized` (one in an `applications` folder of the data dirs) may launch:
any other `.desktop` file is a plain document (CVE-2017-14604).
`actions` holds the `[Desktop Action id]` groups that `Actions` names, as
`DesktopAction` (`id`, localized `name`, `exec`): a Dock or launcher lists
them, the Linux form of an app's Dock menu items.

## Tokens: `ctdesign`

`ctdesign` is Tengen in Rust: one constant per token, built from the JSON by
`build.rs` ([Tengen](tengen.md)). An app imports them from `ctdesign`; the
prelude re-exports the type and spacing tokens. Every constant has its row in
the [glossary](20-glossary.md#design-token-constants); values live only in the
JSON and in [`tengen.css`](tengen.css).

### Adding a token

A color, size or duration never goes into `bk`:

1. Add the key under its component in `components.json`, or as a base value
   in `tokens.json`. A color per theme goes under `themes.light` and
   `themes.dark`; `themes.dark-tint` holds only what differs from dark.
2. Add its constant and regenerate `tengen.css`
   ([Tengen](tengen.md#steps-to-add-a-constant)).
3. Use it: `SPLIT_VIEW.key_step`.
4. Add its row to the [glossary](20-glossary.md).
5. Run `./dev.sh check`.

### Token types

| Type | What it is |
|---|---|
| `Rgba` | sRGB color with straight alpha, channels 0–1: `TRANSPARENT`, `rgb8`, `rgba8`, `to_rgba8`, `premultiplied`, `mix` (keeps its own alpha), `blend` (with alpha, premultiplied), `darken`, `lighten`, `to_linear`, `from_linear`, `luma` (Rec. 709, `Rgba::LUMA`), `relative_luminance`, `contrast_ratio`, `to_hsl`, `from_hsl`. |
| `Font` | `family`, `size`, `line_height` (pixels), `weight`, `line_pitch`, `glyph_lift`. |
| `Palette` | Base colors of a theme: `titlebar_bg`, `hairline`, `inner_line`, `panel_inner_line`, `outer_border`, `title`, `row_title`, `text`, `ink_strong`, `ink_muted`, `ink_faint`, `line`, `line_strong`, `separator`, `accent`, `selected_content`, `accent_toggle`, `control`, `control_disabled`, `accent_inactive`, `on_accent`, `danger`, `scrim`, `selected_control`, `card_border`, `system_fill`, `text_background`, `separator_strong`, `selected_content_inactive`, `combo_button`, `segment_divider`, `accent_ring`, `accent_toggle_disabled`. |
| `ContrastPalette` | A theme's Increase Contrast colors; `Palette::contrasted` takes all but `focus_ring`. `CONTRAST_*`. |
| `DisabledPalette` | Fills of disabled controls: `off`, `on`, `slider_fill`, `switch_off`, `stepper_chevron`, `segment`, `segment_label`. `DISABLED_*`, `DISABLED_CONTRAST_*`. |
| `FrameLines` | The window's frame lines: `outer`, `inner`, `outer_inactive`, `inner_inactive`. `FRAME_LINES_*`, `FRAME_LINES_CONTRAST_*` ([9](09-titlebars.md#frame-lines-outside-malaysia)). |
| `PressedPalette` | Fills of pressed controls: `bezel`, `accent`, `toggle_accent`, `off`. `PRESSED_*`, `PRESSED_CONTRAST_*`. |
| `BezelPalette` | The square, textured and inline bezels of `ButtonStyle` and their pressed fills. `BEZEL_*`, `BEZEL_CONTRAST_*`. |
| `GaugeContrast` | `ring_track`, `level_track`, `level_border` under Increase Contrast. `GAUGE_CONTRAST_*`. |
| `RelevancyPalette` | `fill` and `line` of a relevancy indicator. `RELEVANCY_*`, `RELEVANCY_CONTRAST_*`; its track is `RELEVANCY_TRACK_*`. |
| `CalendarPalette` | A graphical date picker's card: `background`, `border`, `border_width`, `edge`, `separator`. `CALENDAR_*`, `CALENDAR_CONTRAST_*`. |
| `FocusPair` | A color for the focused window and one for the others. |
| `PanelLine` | Inner line of a focused panel, menu or dialog: `sides`, `edges`, `glow`. |
| `TrafficLooks` | A scheme's traffic lights: `close`, `minimize`, `zoom`, `inactive` (`TrafficLook`: `base`, `fill`, `ring`, `glyph`), `halo` (`TrafficHalo`: `color`, `blur`, `dy`) and the `backdrop` a pressed light brightens against. `TRAFFIC_LIGHTS_*`, `TRAFFIC_LIGHTS_CONTRAST_*`. |
| `ShellPalette` | Menu bar and Dock: `bar`, `full_screen_bar`, `dock`, `text`, `full_screen_text`, `tile`, `tile_active`, `tile_text_active`. |
| `MenuPalette` | Colors and metrics of a menu: background, padding, item size, inks, inks over glass, hover, separator, check mark, header and search field. |
| `SidebarPalette` | Sidebar inks: item, icon, selection, inactive selection, section, section chevron, count, line. |
| `ToolgroupPalette` | Toolbar group: `separator`, `rim`. |
| `ShadowLayer` | `blur`, `y_offset`, `opacity`, `color`. |
| `ShadowStyle` | `ambient` and `contact` layers. |
| `MaterialThickness` | `opacity` and `blur` of one material thickness. |
| `BoxShadow` | A blurred box moved down: `sigma`, `y_offset`, `opacity`, in points. |
| `WindowShadow` | The `BoxShadow` of the `main` window and of the others (`inactive`). |
| `WindowCorner` | Window radii (`titlebar`, `unified_compact`, `unified`, `utility`), curve `expansion` and superellipse `exponent`. |
| `CornerShape` | One element's `radius` (API or design value), `fitted` (the radius that draws the measured silhouette) and `smoothing`. |
| `CornerControls` | Each control's radius at mini, small, regular, large and extra large: `push`, `circular`, `help`, `text_field`, `popup`, `combo_button`, `checkbox`, `radio`, `segmented`, `segmented_square`, `slider_track`, `slider_knob`, `progress_bar`. |
| `WindowStyle` | `corner_radius` and `superellipse_exponent` of a dialog or pop-up. |
| `WindowResize` | Width of the resize band at an `edge` and a `corner`. |
| `Titlebar` | Server-side titlebar: `thickness`, `buttons`, `font`. |
| `TitlebarButtons` | `order`, `diameter`, `spacing`, `inset` (server-side bar), `inset_compact` (`TITLEBAR_CLIENT_HEIGHT` bar). |
| `Button`, `ButtonKind` | One traffic light's `kind`: `Close`, `Minimize`, `Maximize`. |
| `TrafficGlyphs` | Glyph geometry: `stroke`, `zoom_corner`, `close`, `minimize`, `zoom`, `zoom_exit`, `plus`. |
| `Segment`, `Triangle` | A line from `a` to `b`; three points. |
| `DoubleClick` | `interval_ms` and pointer `slop` of a double click. |
| `SettingsStrength` | Part of `SettingsMetrics`: the tint-strength scale. |
| `*Metrics` | Sizes of one component ([Control metrics](#control-metrics), [View metrics](#view-metrics)). |

### Spacing

| Constant | What it is |
|---|---|
| `SPACE_1`, `SPACE_2`, `SPACE_3`, `SPACE_4` | The spacing steps |
| `STACK_COLUMN_GAPS` | The gap in a `VStack` between a view of one kind and the next (text, symbol, label, checkbox, other control), as SwiftUI lays it out; `HStack` uses `SPACE_2` |
| `STACK_TEXT_SIZES`, `STACK_TEXT_ABOVE`, `STACK_TEXT_BELOW` | What a text of each size adds above and below beside a view that is not a text |
| `HAIRLINE` | The width of a separator |

### Type

| Constant | SwiftUI |
|---|---|
| `LARGE_TITLE` | `.largeTitle` |
| `TITLE`, `TITLE_2`, `TITLE_3` | `.title`, `.title2`, `.title3` |
| `HEADLINE` | `.headline` |
| `BODY` | `.body` |
| `CALLOUT` | `.callout` |
| `SUBHEADLINE` | `.subheadline` |
| `CAPTION` | The kit's own, between `.subheadline` and `.caption` |
| `FOOTNOTE` | `.footnote` and `.caption` |
| `CAPTION_2` | `.caption2` |
| `MONO` | `Font.monospaced()` |
| `TOOLBAR_TITLE` | The window title in a unified toolbar |
| `ABOUT_NAME` | The app name of `AboutView` |

Sizes and weights are `NSFont.preferredFont(forTextStyle:)`; the line height is
a SwiftUI `Text`'s. A wrapped `Text` advances each line by `line_pitch`;
`glyph_lift` raises the glyphs where Skia sets them lower than CoreText.

`SANS_FAMILIES` is the fallback list after the system's sans ([Fonts](#fonts)).
`TEXT_LINE_HEIGHT` turns a font size into a line height when the kit measures
text without laying it out.

### Motion

| Constant | What it is |
|---|---|
| `DURATION_FAST_MS`, `DURATION_BASE`, `DURATION_SLOW_MS` | The base durations |
| `THEME_FADE_WAIT_MS` | How long the compositor holds the picture of the old appearance, waiting for the windows to draw the new one, before it fades it out over `DURATION_SLOW_MS` |
| `LOCK_FADE_MS`, `LOCK_SETTLE_MS` | The compositor's lock: the wallpaper fades in over the desktop, then holds before the lock screen shows; Reduce Motion fades over `DURATION_BASE` and does not hold, and the unlock fades out over `DURATION_BASE` |
| `DURATION_LIST_ROW_MS` | Rows of a `List` inserted, removed or moved ([containers](../research/macos-motion.md#rows-selection-outline)) |
| `SPRING_SHEET_MS`, `SPRING_PUSH_MS` | The perceptual duration of the sheet (and tab-strip pill) spring and of a push or pop |
| `NAVIGATION_PARALLAX`, `NAVIGATION_DIM` | Shift and dim of the page below a push; 0, as SwiftUI on macOS |
| `SCROLL_POCKET_BLUR`, `SCROLL_POCKET_SCALE_*`, `SCROLL_POCKET_OFFSET_*` | The blur and tone of a scroll pocket ([Shader needs](../research/shader-needs.md)) |
| `SCROLL_EDGE` | The soft scroll edge, the full-screen sidebar pocket and the veil under an `OnHover` bar |
| `DESKTOP_SWITCH_OMEGA`, `DESKTOP_SWITCH_DAMPING`, `DESKTOP_GAP`, `DESKTOP_GAP_COLOR` | The compositor's Desktop switch: spring, gap and gap color ([evidence](../research/macos-measurements.md#3-animations)) |
| `DESKTOP_BACKGROUND`, `CURSOR_FALLBACK_SIZE`, `CURSOR_FALLBACK_COLOR` | Placeholders of the compositor: a Desktop without wallpaper and a cursor without an image |
| `CURSOR_SHAKE_*` | The compositor's shake to locate: the pointer grows to `CURSOR_SHAKE_SCALE` on a spring while it reverses direction `CURSOR_SHAKE_REVERSALS` times, each swing at least `CURSOR_SHAKE_MIN_SWING` points long and within `CURSOR_SHAKE_MAX_SWING_MS` of the last; steps under `CURSOR_SHAKE_MIN_STEP` points are ignored |
| `SCREENSHOT_DIM`, `SCREENSHOT_IDLE_DIM`, `SCREENSHOT_BORDER`, `SCREENSHOT_BORDER_WIDTH` | The compositor's ⇧⌘4 selection: the dim outside the area or the window, the lighter dim before a drag, and the outline |

### Materials

`MATERIAL: MaterialMetrics` holds one `MaterialThickness` per
`styles::Thickness` (`ultra_thin`, `thin`, `regular`, `thick`,
`ultra_thick`). A `ShapeStyle::Material` paints its context's glass tint (the
window color or the `Backdrop` base) at `opacity`, opaque with Reduce
Transparency. The kit blurs nothing; `blur` is for the compositor.

### Window materials

`ctappearance::material::Material` names the 14 materials of
`NSVisualEffectView.Material`. Their looks belong to the desktop
([research](../research/macos-materials.md#10-materials-in-windows-measured-2026-11-22));
the compositor's are the `MATERIAL_<NAME>_*` tokens of
[Windows and titlebars](#windows-and-titlebars).

### Liquid Glass

The compositor draws the glass a window asks for from the `LIQUID_GLASS_*`
tokens ([model](../research/macos-liquid-glass.md#6-the-model)):

| Constant | Type | What it is |
|---|---|---|
| `LIQUID_GLASS_REGULAR_LIGHT`, `_REGULAR_DARK`, `_CLEAR_LIGHT`, `_CLEAR_DARK` | `GlassSet` | One `GlassLook` per state (`active`, `inactive`, `reduced`, `increased_contrast`, `reduced_contrast`), the `GlassRim` table and the `GlassScale` size rules |
| `LIQUID_GLASS_TINT_*` | `GlassTint` | The knots of the Liquid Glass slider |
| `RIM_ANGLE_BIN`, `RIM_START`, `RIM_FINE_BINS`, `RIM_FINE_STEP`, `RIM_COARSE_STEP`, `RIM_SHADOW_FROM`, `RIM_REFERENCE` | `f32`, `usize` | The layout of the `GlassRim` tables |
| `LIQUID_GLASS_LENS` | `GlassLens` | The lens profile |
| `LIQUID_GLASS_BLUR_CAP` | `f32` | The largest blur sigma |
| `LIQUID_GLASS_UNION` | `f32` | The smooth union's `k` as a share of the spacing |
| `LIQUID_GLASS_SHADOW_OFFSET`, `LIQUID_GLASS_SHADOW_COLOR_*` | `[f32; 2]`, `Rgba` | The outer shadow |

The CPU reference a shader is checked against: `GlassSet::adapted` and
`GlassLook::adapted` apply the size rules, `GlassTint::applied` the
Liquid Glass slider, `GlassRim::adapted` the
shadow-opacity rule, `GlassRim::levels` the rim, and `smooth_union` joins two
shapes.

### Colors

| Constants | Type | What they are |
|---|---|---|
| `LIGHT`, `DARK`, `DARK_TINT` | `Palette` | Base palette of each theme |
| `BG_WINDOW_*`, `BG_SURFACE_*`, `BG_SUNKEN_*`, `BG_RAISED_*`, `BG_HOVER_*` | `Rgba` | Window, content, sunken, raised and hover backgrounds per theme |
| `LAYER_FACTOR_BG_SUNKEN`, `_SURFACE`, `_RAISED`, `_CONTROL`, `_LINE` | `f32` | Share of the window tint each layer takes |
| `WINDOW_TINT_ACCENT`, `ACCENT_CHROMA_GAIN`, `TINT_STRENGTH` | `[f32; 2]`, `f32`, `[f32; 4]` | Accent tint per scheme, its chroma gain, and the strength factors |
| `WALLPAPER_TINTING`, `WALLPAPER_TINTING_LIFT`, `WALLPAPER_TINTING_TARGET`, `WALLPAPER_TINTING_SIDEBAR`, `WALLPAPER_TINTING_SIDEBAR_LIFT` | `[f32; 2]`, `f32` | Wallpaper tinting (rule 4 of [Resolution](#resolution); malaysia ADR 0065) |
| `ACCENT_MIN_CONTRAST_ON_WINDOW`, `ON_ACCENT_MIN_CONTRAST` | `f32` | Minimum contrast of the accent on the window and of ink on the accent |
| `DOMINANT_LIGHTNESS`, `DOMINANT_MIN_CHROMA` | `[f32; 2]`, `f32` | Lightness range and minimum chroma of a wallpaper's dominant color |
| `ACCENTS`, `ACCENT_SWATCHES`, `ACCENT_RULE`, `MULTICOLOR` | | [Accents](#accents) |
| `SYSTEM_COLORS`, `SYSTEM_COLORS_DARK` | `[Rgba; 13]` | The system colors, red to gray |
| `TAG_COLORS`, `TAG_COLORS_DARK` | `[Rgba; 7]` | Finder's tag dots |
| `LEVEL_INDICATOR_COLORS`, `_DARK`, `_CONTRAST`, `_CONTRAST_DARK` | `[Rgba; 3]` | Normal, warning and critical colors of a level indicator |
| `SHELL_*`, `SHELL_*_OPAQUE` | `ShellPalette` | Menu bar and Dock |
| `THEME_SHADOW_OPACITY` | `f32` | Shadow opacity of a shell's theme |
| `MENU_*`, `MENU_*_OPAQUE` | `MenuPalette` | Menus |
| `SIDEBAR_*`, `SIDEBAR_*_OPAQUE` | `Rgba` | Sidebar background |
| `SIDEBAR_GLASS_BASE_*`, `SIDEBAR_GLASS_SOLID_*` | `Rgba` | The sidebar glass at rest and in an inactive window |
| `SIDEBAR_PALETTE_*` | `SidebarPalette` | Sidebar inks |
| `TOOLBAR_BG_*`, `TOOLBAR_LINE_*` | `Rgba` | The unified title bar beside a sidebar and the line under it (`Surfaces::toolbar`, `toolbar_line`) |
| `TOOLGROUP_BG_*`, `TOOLGROUP_BG_*_OPAQUE`, `TOOLGROUP_PALETTE_*` | `Rgba`, `ToolgroupPalette` | Toolbar group background and lines |
| `RING_TRACK_*`, `BAR_TRACK_*`, `LEVEL_TRACK_*`, `LEVEL_BORDER_*`, `SEARCH_CLEAR_*`, `TOKEN_FILL_*`, `DISCLOSURE_TRIANGLE_*`, `DATE_FIELD_*`, `DATE_FIELD_BORDER_*`, `STEPPER_DIVIDER_*` | `Rgba` | One control's color per theme; the last five have `_CONTRAST_*` twins |
| `TABLE_HEADER_SORTED_*`, `TABLE_HEADER_LINE_*` | `Rgba` | A `Table` header's sorted title and the second hairline under it |

`*` is `LIGHT`, `DARK` or `DARK_TINT`. `MENU_*_OPAQUE` are the translucent
menus painted over the window background; `SHELL_*_OPAQUE`,
`SIDEBAR_*_OPAQUE` and `TOOLGROUP_BG_*_OPAQUE` are the colors under Reduce
Transparency ([Tengen](tengen.md#what-the-build-writes)).

### Windows and titlebars

| Constant | Type | Read by |
|---|---|---|
| `WINDOW_MIN_SIZE`, `WINDOW_DEFAULT_SIZE` | `(u32, u32)` | `.min_size(Some(..))` and the default `WindowOptions::size` ([8](08-windows.md)) |
| `WINDOW_CORNER` | `WindowCorner` | The compositor |
| `CORNER_WINDOW`, `CORNER_SHEET`, `CORNER_ALERT`, `CORNER_MENU`, `CORNER_TOOLTIP`, `CORNER_SEARCH_SUGGESTIONS` | `CornerShape` | The kit and the compositor ([Corners](#corners)) |
| `CORNER_CONTROLS` | `CornerControls` | Control styles |
| `CORNER_SMOOTHING`, `CORNER_CONCENTRIC_REGION` | `f32` | `style::continuous`, `ctappearance::corner::concentric` |
| `WINDOW_RESIZE` | `WindowResize` | `platform` |
| `DIALOG_PADDING`, `DIALOG_ALERT_*`, `DIALOG_BUTTON_WIDTH`, `DIALOG_SHEET_WIDTH`, `DIALOG_SHEET_HEIGHT`, `DIALOG_SOLID_*` | `f32`, `u32`, `Rgba`, `[f32; 2]` | `views::feedback`, `styles` (`AlertStyle`, `SheetStyle`, `AboutViewStyle`) |
| `POPUP` | `WindowStyle` | The compositor's pop-up corners; `platform` (the macOS popover arrow) |
| `PANEL_GLOW_DEPTH` | `f32` | The compositor: depth of `PanelLine::glow` |
| `FRAME_LINE_WIDTH` | `f32` | The kit and the compositor: width of each `FrameLines` line |
| `SHADOW`, `SHADOW_DARK` | `ShadowStyle` | `styles` (`SheetStyle`) |
| `TITLEBAR` | `Titlebar` | The compositor's server-side titlebar, `ctappearance::traffic`, `traffic`, `styles` (`TitlebarStyle`) |
| `TITLEBAR_CLIENT_HEIGHT`, `TITLEBAR_PADDING_X` | `u32`, `f32` | `styles` (`TitlebarStyle`) |
| `TITLEBAR_EXPANDED_TITLE_HEIGHT`, `TITLEBAR_EXPANDED_TITLE_GAP`, `TITLEBAR_EXPANDED_TOOLBAR_BOTTOM` | `f32` | The expanded `Titlebar` (SwiftUI `.expanded`) |
| `TITLEBAR_PREFERENCE_TOOLBAR_HEIGHT` | `f32` | The preference `Titlebar` (AppKit `.preference`) |
| `TITLEBAR_TOOLBAR_START`, `TITLEBAR_FULLSCREEN_START` | `TitlebarToolbarStart` | Where the first toolbar item starts, with lights and in full screen |
| `TITLEBAR_SYSTEM_VEIL` | `Rgba` | What AppKit's title bar lays over the window material |
| `TITLEBAR_DOUBLE_CLICK` | `DoubleClick` | `titlebar`, the compositor |
| `FULLSCREEN_BAR`, `FULLSCREEN_GLASS` | `FullscreenBarMetrics`, `FullscreenGlassMetrics` | `platform`, `styles` (`TopGlassStyle`) |
| `HUD_BACKGROUND` | `Rgba` | `platform`: background of a HUD window |
| `MATERIAL_SIDEBAR_*` | `f32`, `Rgba` | The compositor's `sidebar` material behind a window; the kit reads `MATERIAL_SIDEBAR_BLEED_*` for the content `SplitView` lets into a pane ([macOS materials](../research/macos-materials.md)) |
| `MATERIAL_MENU_*`, `MATERIAL_POPOVER_*`, `MATERIAL_TOOL_TIP_*`, `MATERIAL_SHEET_*`, `MATERIAL_HUD_WINDOW_*` | `f32`, `Rgba` | The compositor: blur, saturation, veil, cap and floor of those `NSVisualEffectView` materials, with their `INACTIVE_*`, `REDUCED_*` and `REDUCED_CONTRAST_*` solids |
| `MATERIAL_ALERT_TINT_DARK` | `Rgba` | The compositor and `SheetStyle`: the fill of an `Alert`'s window in dark |

The compositor alone reads these, all evidence in
[macOS Mission Control](../research/macos-measurements.md#mission-control-full-screen-and-split-view) and
[macOS measurements](../research/macos-measurements.md#1-window-shadows):

| Constants | What they size |
|---|---|
| `WINDOW_SHADOW_LIGHT`, `WINDOW_SHADOW_DARK`, `WINDOW_SHADOW_SPREAD` | Window shadows |
| `WINDOW_CASCADE_STEP`, `WINDOW_CENTER_TOP`, `WINDOW_TILE_MARGIN` | Where a new or tiled window goes |
| `WINDOW_ZOOM_LONGEST_S`, `WINDOW_ZOOM_SECONDS_PER_LOG`, `WINDOW_ZOOM_LOG_STEP`, `TILE_OMEGA`, `TILE_DAMPING` | Zoom's duration rule and a tile's spring |
| `WINDOW_CLOSE_OMEGA`, `WINDOW_CLOSE_DAMPING`, `WINDOW_CLOSE_SCALE` | A titled window's fade and shrink on close |
| `EXPANSION_*` | Expansion (Mission Control): springs, margins, hover ring, title capsule, drag and App Exposé |
| `FULL_SCREEN_OMEGA`, `FULL_SCREEN_DAMPING`, `FULL_SCREEN_BACKGROUND` | The full-screen transition and what shows around a smaller window |
| `SPLIT_DIVIDER_WIDTH`, `SPLIT_HANDLE_*`, `SPLIT_MIN_TILE` | Split View |
| `SPACES_*` | The Spaces strip: heights, springs, material, shadow, thumbnails, labels, ring and buttons |
| `SWIPE_*` | Three-finger touchpad swipes, after gnome-shell's `swipeTracker.js` |

### Traffic lights

| Constant | Type | What it is |
|---|---|---|
| `TRAFFIC_GLYPHS` | `TrafficGlyphs` | Glyph geometry in the light's box |
| `TRAFFIC_RING_WIDTH`, `TRAFFIC_MARGIN` | `f32` | The ring along a light's edge, and the margin of its image around the disc |
| `TRAFFIC_GLYPH_FADE_MS` | `u64` | Cross-fade of the zoom glyph between enter and exit |
| `TRAFFIC_PRESS` | `TrafficPress` | Scale and `dodge` of a pressed light |
| `TRAFFIC_RELAX_MS`, `TRAFFIC_RELAX_CURVE`, `TRAFFIC_RELEASE_OUTSIDE_MS`, `TRAFFIC_RELEASE_OUTSIDE_CURVE` | `u32`, `[f32; 4]` | How a pressed light relaxes after a click, and after the pointer leaves it held |
| `TRAFFIC_LEAVE_OMEGA`, `TRAFFIC_LEAVE_DAMPING` | `f32` | The spring of the glyphs fading out when the pointer leaves the lights |
| `TRAFFIC_CLOSE_MINIMIZE_DARKEN`, `TRAFFIC_ZOOM_LIGHTEN` | `f32` | Shifts that derive tinted lights from one color |

### Control metrics

| Constant | Type | Read by |
|---|---|---|
| `BUTTON`, `BUTTON_DESTRUCTIVE_FILL` | `ButtonMetrics`, `f32` | `styles`, `font_panel` |
| `ICON_BUTTON` | `IconButtonMetrics` | `controls`, `styles` |
| `SWITCH` | `SwitchMetrics` | `styles` |
| `CHECKBOX` | `CheckboxMetrics` | `styles` |
| `SLIDER`, `SLIDER_FAT`, `SLIDER_KEY_STEP` | `SliderMetrics`, `SliderFatMetrics`, `f32` | `styles`, `level` |
| `KNOB_SHADOW` | `ShadowLayer` | `styles` |
| `KNOB_HELD_SHADOW_LIGHT`, `KNOB_HELD_SHADOW_DARK` | `BoxShadow` | Malaysia, under a held glass knob |
| `MATERIAL` | `MaterialMetrics` | `styles` ([Materials](#materials)) |
| `SEGMENTED` | `SegmentedMetrics` | `styles` |
| `STEPPER` | `StepperMetrics` | `styles` |
| `HELP_LINK` | `HelpLinkMetrics` | `styles` |
| `TOOLBAR_SEARCH_WIDTH` | `f32` | `styles` |
| `TEXT_FIELD`, `SEARCH_FIELD`, `TEXT_EDITOR` | `TextFieldMetrics`, `SearchFieldMetrics`, `TextEditorMetrics` | `styles` |
| `TOKEN_FIELD` | `TokenFieldMetrics` | `styles` |
| `SPELLING` | `SpellingMetrics` | `spelling` |
| `COMBO_BOX` | `ComboBoxMetrics` | `styles` |
| `PATH_CONTROL` | `PathControlMetrics` | `styles` |
| `ICON_PICKER` | `IconPickerMetrics` | `styles` |
| `THUMBNAIL_PAGE` | `ThumbnailPageMetrics` | `symbol::icon_mode` |
| `TAG_DOTS` | `TagDotsMetrics` | `adornments` |
| `DATE_PICKER` | `DatePickerMetrics` | `styles` |
| `IMAGE_WELL` | `ImageWellMetrics` | `styles` |
| `LEVEL_INDICATOR`, `GAUGE` | `LevelIndicatorMetrics`, `GaugeMetrics` | `styles`; `indicator` reads the number of stars |
| `LEVEL_BOTTOM`, `LEVEL_RING_RADII` | `[f32; 4]` | `styles` (the capacity indicator) |
| `PROGRESS` | `ProgressMetrics` | `styles` |
| `BADGE` | `BadgeMetrics` | `styles` (`BadgeStyle`) |
| `FOCUS_RING` | `FocusRingMetrics` | `interaction` |
| `SYMBOL`, `SYMBOL_SCALE_SIZE`, `SYMBOL_WEIGHT_STROKE_*`, `SYMBOL_HIERARCHY` | `SymbolMetrics`, `[f32; 3]`, `[f32; 9]` | `symbol`, `styles` ([Symbols](#symbols)) |
| `TOOLTIP` | `TooltipMetrics` | `tooltip`, `styles` (`ChartStyle`) |
| `POPOVER` | `PopoverMetrics` | `popover`, the compositor |
| `MENU_POPOVER` | `MenuPopoverMetrics` | `theme`, `popup_button`, `styles` |
| `MENU_MARK_TEXT_GAP`, `MENU_ICON_TEXT_GAP`, `MENU_SUBMENU_INTENT_MS`, `MENU_SCROLL_TICK_MS` | `f32`, `u64` | `menu` ([7](07-menus-and-popovers.md)) |
| `MENU_SEPARATOR_INK_MIX` | `f32` | `Resolved::menu_separator` |
| `DRAG` | `DragMetrics` | `drag` |
| `GESTURE` | `GestureMetrics` | `gesture` |
| `SCROLL_PHYSICS` | `ScrollPhysicsMetrics` | `scroll_physics` |

### View metrics

| Constant | Type | Read by |
|---|---|---|
| `GLASS` | `GlassMetrics` | The sidebar glass ([Glass](10-sidebar.md#glass)): per scheme (`_light`, `_dark`) the wallpaper chroma it takes and its cap, its blur passes, the wallpaper along its edges and its rim; shared, `accent_share` under an accent, the fade toward the content and the shadow in light. `glass_chroma` reads `chroma` per scheme |
| `SIDEBAR` | `SidebarMetrics` | `sidebar`, `styles` (the sidebar styles) |
| `TOOLGROUP` | `ToolgroupMetrics` | `compact`, `titlebar`, `views::split`, `styles` (`ToolGroupStyle`) |
| `SPLIT_VIEW` | `SplitViewMetrics` | `views::split`, `styles` |
| `SPLIT_PANES` | `SplitPanesMetrics` | `views::split_panes`, `styles` (`SplitPanesStyle`) |
| `TABLE` | `TableMetrics` | `views::table`, `styles` (`TableStyle`); includes the classic `NSTableView` styles |
| `COLLECTION` | `CollectionMetrics` | `styles` (`CollectionViewStyle`) |
| `LIST_GROUP` | `ListGroupMetrics` | `views::form` |
| `LIST_SECTION` | `ListSectionMetrics` | `views::list` |
| `GROUP_BOX` | `GroupBoxMetrics` | `styles` (`GroupBoxStyle`) |
| `COLOR_PICKER` | `ColorPickerMetrics` | `color_picker`, `styles` (`ColorPickerStyle`) |
| `CIRCULAR_SLIDER` | `CircularSliderMetrics` | `styles` (`CircularSliderStyle`) |
| `DISCLOSURE` | `DisclosureMetrics` | `font_panel`, `styles` (`DisclosureGroupStyle`, `OutlineViewStyle`, `RuleEditorStyle`); its `column_*` fields are Finder's column view |
| `TAB_VIEW` | `TabViewMetrics` | `views::tabs`, `styles` (`TabViewStyle`); arrays hold light, dark, then both with Increase Contrast |
| `TOOLBAR_TABS` | `ToolbarTabsMetrics` | `styles` (`TabViewStyle`) |
| `SCROLL_BAR` | `ScrollBarMetrics` | Scroll views, tables and outlines, `styles` (`ScrollViewStyle`); `opacity` and `track_opacity` hold light, dark, then both with Increase Contrast |
| `SETTINGS` | `SettingsMetrics` | `app`, `patterns::settings`, `platform`, `titlebar`, `styles` |
| `FONT_PANEL` | `FontPanelMetrics` | `font_panel` |
| `CHART` | `ChartMetrics` | `charts`, `styles` (`ChartStyle`) |
| `MEDIA` | `MediaMetrics` | `media`, `styles` |
| `BACKDROP` | `BackdropMetrics` | `backdrop`, `ctappearance::backdrop`, `styles` (`BackdropStyle`) |
| `BACKDROP_SCENES` | `BackdropScenes` | The preset gradient `dusk` |
| `LABEL_ICON_WIDTH`, `LABEL_ICON_HEIGHT`, `LABEL_ICON_FRAME`, `LABEL_GAP` | `f32` | `Label`: its symbol's box and frame per font point, and the gap before the title |
| `CONTENT_UNAVAILABLE_*` | `f32`, `Font` | `ContentUnavailableView`: symbol frame and line, gaps and fonts |

### Shell

The kit reads these shell values; the shell's own tokens belong to the
desktop.

| Constants | What they size |
|---|---|
| `MENUBAR_HEIGHT` | The menu bar's slim height, which the focus-mode bar takes |
| `MENUBAR_INSET_X` | The space between the screen's edges and the bar's first and last items |
| `MENUBAR_ITEM_PADDING_X` | The space on each side of a menu-bar title |
| `MENUBAR_MENU_GAP` | The space between the bar and a menu it opens ([macOS menu bar](../research/macos-menu-bar.md)) |
| `MENU_DARK_INK_ABOVE` | The luma above which a menu panel takes dark ink ([Glass over a backdrop](#glass-over-a-backdrop)) |
| `MENUBAR_INK_OVER_LIGHT`, `MENUBAR_INK_OVER_DARK`, `MENUBAR_DARK_INK_ABOVE` | The menu bar's text over the wallpaper: the bar has no fill unless Reduce Transparency is on, as on macOS 27, and takes the light-wallpaper ink only above `MENUBAR_DARK_INK_ABOVE` (`load_bar_luma`); macOS keeps white ink up to a far lighter top than a menu panel does |
| `MENUBAR_TITLE_OPEN_OUTSET_X`, `MENUBAR_TITLE_OPEN_OVER_LIGHT`, `MENUBAR_TITLE_OPEN_OVER_DARK` | The pill behind an open menu's title: it overhangs the title by the outset on each side and takes the fill of the bar's ink; its height and radius are `MenuPalette::bar_title_open_*` |
| `MENUBAR_STATUS_ITEM_WIDTH`, `MENUBAR_STATUS_ITEM_OPEN_HEIGHT` | A status item's slot in the bar, 36 (the mean pitch of macOS 27.2's items at 1x), and the height of the pill behind an open one, 23 |
| `MENUBAR_STATUS_GLYPH`, `MENUBAR_TRAY_ICON` | The frame a system item's glyph is drawn in, 22 px so its SVG's units are pixels, and a third-party icon's side, 16 |
| `MENUBAR_BATTERY_ICON`, `MENUBAR_BATTERY_BODY_WIDTH`, `MENUBAR_BATTERY_BODY_HEIGHT`, `MENUBAR_BATTERY_LEVEL_MIN`, `MENUBAR_BATTERY_TRACK`, `MENUBAR_BATTERY_LOW` | The battery status item as macOS 26 and 27 draw it: a 27 x 12 icon with a 24 x 12 body, its level filled from the left (never under 1.5), the rest of the body and the nub at the ink's alpha times the track, 0.5, and red at or under 20 % |
| `MENUBAR_BATTERY_DIGIT_PITCH`, `MENUBAR_BATTERY_DIGIT_HEIGHT`, `MENUBAR_BATTERY_HUNDRED_HEIGHT`, `MENUBAR_BATTERY_HUNDRED_GAP`, `MENUBAR_BATTERY_BOLT_GAP` | The percentage knocked out of the battery's body: a digit's advance and height, the smaller digits of 100 and their gap, and the gap before the charging bolt |
| `MENUBAR_CLOCK_TRACKING`, `MENUBAR_CLOCK_LIFT` | The clock's letter spacing and how far its baseline rises from the centred line, so it sits and spans as macOS 27.2's |
| `MENUBAR_STATUS_MENU_WIDTH`, `MENUBAR_STATUS_MENU_ROW`, `MENUBAR_STATUS_MENU_ICON` | The Wi‑Fi and Bluetooth menus of the bar: width, the height of the title and device rows, and a device's round icon |
| `CONTROL_CENTER_MODULE`, `CONTROL_CENTER_GAP`, `CONTROL_CENTER_PADDING`, `CONTROL_CENTER_CIRCLE`, `CONTROL_CENTER_LABEL_GAP`, `CONTROL_CENTER_SLIDER_RADIUS` | Control Center's grid of four columns, measured on macOS 27.2 at 1x: a square cell (a slider module is one cell tall), the gap between cells, the panel's padding, a toggle's circle, the gap from a circle or slider glyph to its label or track, and a slider module's corner |
| `CONTROL_CENTER_TOP_GAP`, `CONTROL_CENTER_SCREEN_MARGIN` | Control Center's panel place, measured on macOS 27.2 at 1x: its gap under the menu bar and its margin from the screen's right edge |
| `CONTROL_CENTER_{TINT,MODULE,OFF}_{LIGHT,DARK}`, `CORNER_CONTROL_CENTER` | Control Center's panel: the tint its content paints over the menu material, a module's fill, a circle that is off, and the panel's corner (`PopupSpec::control_center`) |
| `CONTROL_CENTER_GLYPH`, `CONTROL_CENTER_SMALL_GLYPH`, `CONTROL_CENTER_{LIT,SUBTITLE,OFF_GLASS}_DARK`, `CONTROL_CENTER_SLIDER_TOP`, `CONTROL_CENTER_OUTPUT_BUTTON`, `CONTROL_CENTER_ARTWORK`, `CONTROL_CENTER_ARTWORK_RADIUS` | Control Center's content, measured on macOS 27.2.1 at 1x in dark: the symbol in a 36 pt circle and in a one-cell module, a lit circle, a subtitle and an off circle on glass, a slider module's top inset, the Sound slider's output button, and Now Playing's artwork and its corner |
| `NOW_PLAYING_WIDTH`, `NOW_PLAYING_ARTWORK`, `NOW_PLAYING_PADDING` | The Now Playing panel of the bar: its width, the artwork's side and the padding around them |
| `NOTIFICATION_{WIDTH,RADIUS,PADDING,GAP,MARGIN,ICON,TEXT_GAP,CLOSE,BODY_LINES}` | A notification card and Notification Center's column: card width and corner, padding, the gap between cards, the margin to the screen's edge, the app icon, the gap between icon and text, the clear button and the body's lines |
| `NOTIFICATION_STACK_{PEEK,INSET,LAYERS}`, `NOTIFICATION_{MAX_BANNERS,KEPT,KEPT_PER_APP,BANNER_MS,SLIDE_IN_MS,SLIDE_OUT_MS}`, `NOTIFICATION_VEIL_{LIGHT,DARK}` | A stack's cards under the newest (how far each shows, its inset, how many), the banners on screen, the notifications kept in all and per app, a banner's time, the panel's slide in and out, and the tint over a card's glass |
| `WIDGET_SMALL`, `WIDGET_RADIUS`, `WIDGET_PADDING` | A small widget's side, a widget's corner and its content padding (provisional: half of Notification Center's column) |
| `DOCK_ICON`, `DOCK_TILE_SIZE`, `DOCK_HEIGHT`, `DOCK_EDGE_GAP`, `DOCK_END_PADDING`, `DOCK_RADIUS`, `DOCK_SEPARATOR_SLOT`, `DOCK_SEPARATOR_LENGTH`, `DOCK_DOT` | The Dock: icon, tile, bar height, gaps to the screen edge and the ends, corner radius, separator slot and length, running dot |
| `DOCK_LABEL_RADIUS`, `DOCK_LABEL_ARROW_*`, `DOCK_LABEL_PADDING_X`, `DOCK_LABEL_PADDING_Y`, `DOCK_LABEL_SUBTITLE_PADDING_Y` | The name label over a Dock icon, its arrow, and its padding with one line or with a subtitle (macOS 27 at 1x) |
| `DOCK_MENU_ARROW_TIP_RADIUS`, `DOCK_MENU_ARROW_FILLET`, `DOCK_MENU_GAP`, `DOCK_MENU_RADIUS`, `DOCK_MENU_MIN_WIDTH`, `DOCK_MENU_LEADING_COLUMN` | The arrow of an icon's menu, the gap from its tip to the icon's tile, and the menu's corner (12: `CORNER_MENU` reaches the compositor rounded to 13), width floor and checkmark column, which put its text 28 pt from its edge (macOS 27 at 1x) |
| `DOCK_REDUCED_MIX_*`, `DOCK_REDUCED_OUTLINE_*`, `DOCK_REDUCED_RIM_*`, `DOCK_REDUCED_SEPARATOR_*` | The Dock under Reduce Transparency, drawn by the compositor ([Reduce Transparency](../research/reduce-transparency.md)) |
| `DOCK_GLASS_FACE_LIGHT`, `DOCK_GLASS_FACE_DARK` | The face of the Dock's clear glass in light and in dark, drawn by the compositor: brighter in light, darker in dark |
| `SPOTLIGHT_*` | Malaysia's ⌘Space window, measured on macOS 27.2.1's Spotlight: the bar and its spot (`SPOTLIGHT_TOP_FRACTION` of the screen down), the results window, rows, chips and browse buttons, the Apps, Files and Clipboard views, the Quick Look panel and the open, grow, collapse and close timings |

## Helpers

| Item | What it does |
|---|---|
| `init_tracing()` | Installs the `tracing` subscriber: stdout filtered by `RUST_LOG` (default `info`), and Tracy with the `tracy` feature ([19](19-profiling.md)). Call it first in `main`. |
| `ProbeExt::probe(id)` | Sets the accessibility id of a `rect` so tests and tools find it: `rect().probe("sidebar-toggle")`. |

Next: [5. Controls](05-controls.md).
