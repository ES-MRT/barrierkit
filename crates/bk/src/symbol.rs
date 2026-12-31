use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, SystemTime};

mod glyphs;
mod named;

pub use ctappearance::icon_style::IconStyle;
use ctdesign::{
    DIALOG_ALERT_CAUTION_BOTTOM, DIALOG_ALERT_CAUTION_RIM, DIALOG_ALERT_CAUTION_RIM_BOTTOM,
    DIALOG_ALERT_CAUTION_RIM_TOP, DIALOG_ALERT_CAUTION_TOP, Font, Rgba, SYMBOL, SYMBOL_HIERARCHY,
    SYMBOL_SCALE_SIZE, SYMBOL_WEIGHT_STROKE_LARGE, SYMBOL_WEIGHT_STROKE_MEDIUM,
    SYMBOL_WEIGHT_STROKE_SMALL, THUMBNAIL_PAGE,
};
use freya_components::svg_viewer::SvgViewer;
use freya_core::elements::image::{ImageHandle, SamplingMode};
use freya_core::prelude::*;
use freya_engine::prelude::{
    AlphaType, BlendMode, BlurStyle, Canvas as SkCanvas, ClipOp, ColorType, EncodedImageFormat,
    FontMgr, FontStyle, ImageInfo, MaskFilter, Paint, PaintStyle, ParagraphBuilder, ParagraphStyle,
    PathBuilder, RRect, SkColor, SkData, SkImage, SkRect, TextStyle, color_filters,
    raster_from_data, raster_n32_premul, svg,
};
use futures_util::FutureExt;
use futures_util::future::{LocalBoxFuture, Shared};
use torin::prelude::Size;

use crate::icon_document::{Appearance, IconDocument};
use crate::rich_text::FontChoice;
use crate::styles::{
    ControlState, ControlStyle, ImageStyle, Paints, ShapeStyle, StateValue, Theme, resolve,
};
use crate::transition::{ContentTransition, ContentTransitioned};
use glyphs::nearest;

// An SF symbol at 16 pt fills the kit's 20 px frame on the 16 grid (docs/research/macos-icons.md).
pub(crate) const SF_POINT: f32 = 20.0 / 16.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SymbolWeight {
    UltraLight,
    Thin,
    Light,
    #[default]
    Regular,
    Medium,
    Semibold,
    Bold,
    Heavy,
    Black,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ImageScale {
    Small,
    #[default]
    Medium,
    Large,
}

impl ImageScale {
    fn weight_strokes(self) -> [f32; 9] {
        match self {
            Self::Small => SYMBOL_WEIGHT_STROKE_SMALL,
            Self::Medium => SYMBOL_WEIGHT_STROKE_MEDIUM,
            Self::Large => SYMBOL_WEIGHT_STROKE_LARGE,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SymbolRenderingMode {
    #[default]
    Monochrome,
    Hierarchical,
}

// The variants are listed once; `name` and `from_name` come from the same list, so they cannot drift from the enum.
macro_rules! symbols {
    ($($variant:ident),* $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Symbol {
            $($variant,)*
            /// Any SF Symbol by its Apple name; without SF Symbols, or one of that name, the kit's nearest glyph.
            Named(&'static str),
        }

        impl Symbol {
            const DRAWN: &[Self] = &[$(Self::$variant),*];

            /// The variant's name, as the menu bar's `x-bk-symbol` sends it.
            pub fn name(self) -> &'static str {
                match self {
                    $(Self::$variant => stringify!($variant),)*
                    Self::Named(name) => match named::glyph(name) {
                        Some(_) => name,
                        None => nearest(name).name(),
                    },
                }
            }

            pub fn from_name(name: &str) -> Option<Self> {
                match name {
                    $(stringify!($variant) => Some(Self::$variant),)*
                    _ => named::glyph(name).map(|glyph| Self::Named(glyph.name)),
                }
            }
        }
    };
}

symbols! {
    MagnifyingGlass,
    XMark,
    SpeakerWave,
    Plus,
    Minus,
    Ellipsis,
    ChevronUpDown,
    ChevronRight,
    ChevronLeft,
    ChevronUp,
    ChevronDown,
    TriangleLeft,
    TriangleRight,
    TriangleUp,
    TriangleDown,
    DiamondFill,
    Dot,
    CircleHalf,
    Play,
    Pause,
    Shuffle,
    ChevronLeftForwardSlashChevronRight,
    Backward,
    Forward,
    ListBullet,
    SquareGrid,
    SquareGrid3x3,
    SquareGrid3x1BelowLineGrid1x2,
    SlidersVertical,
    SidebarLeft,
    RectangleSplit3x1,
    House,
    Tv,
    Film,
    Star,
    Clock,
    Bookmark,
    ArrowDownToLine,
    Checkmark,
    Captions,
    Expand,
    Contract,
    GoBackward,
    GoForward,
    StarFill,
    Folder,
    Document,
    DocumentFill,
    ChevronDoubleRight,
    Accessibility,
    Display,
    MenubarDockRectangle,
    SquaresLeadingRectangle,
    Photo,
    Flower,
    Moon,
    MoonFill,
    Bell,
    Bed,
    Person,
    Briefcase,
    Printer,
    Phone,
    Iphone,
    SquareOnSquare,
    Wifi,
    Bluetooth,
    Network,
    Vpn,
    Lock,
    Bolt,
    Battery,
    Keyboard,
    QuestionMark,
    EllipsisCircle,
    Square,
    Circle,
    CircleFill,
    CapsuleOnRectangle,
    CapsuleOnRectangleFill,
    ICloud,
    ArrowDownCircle,
    MusicNote,
    InternalDrive,
    ExternalDrive,
    Trash,
    Tag,
    TagSlash,
    FaceSmiling,
    SquareAndArrowUp,
    SquareAndArrowDown,
    ArrowUpArrowDown,
    Line3HorizontalDecrease,
    InfoCircle,
    PlusCircle,
    MinusCircle,
    XMarkCircle,
    CheckmarkCircle,
    ExclamationMarkCircle,
    QuestionMarkCircle,
    ExclamationMarkTriangle,
    NoSign,
    ArrowLeft,
    ArrowRight,
    ArrowUp,
    ArrowUpForward,
    Heart,
    Key,
    Mic,
    Camera,
    Envelope,
    Eye,
    Calendar,
    Flag,
    PaperPlane,
    Scissors,
    XMarkCircleFill,
    PlusCircleFill,
    MinusCircleFill,
    CheckmarkCircleFill,
    ExclamationMarkCircleFill,
    InfoCircleFill,
    QuestionMarkCircleFill,
    ExclamationMarkTriangleFill,
    GearShape,
    ArrowClockwise,
    ArrowCounterclockwise,
    RotateLeft,
    RotateRight,
    TextAlignLeft,
    TextAlignCenter,
    TextAlignRight,
    TextJustify,
    MacWindow,
    SidebarRight,
    DocOnDoc,
    ArrowUturnBackward,
    ArrowUturnForward,
    ArrowshapeTurnUpRightFill,
    DesktopComputer,
    LaptopComputer,
    MacMiniFill,
    HifiSpeakerFill,
    Headphones,
    PersonCropCircle,
    Eject,
    EjectFill,
    AppStore,
    ArrowDown,
    Link,
    Pencil,
    Eyedropper,
    SquareAndPencil,
    LockOpen,
    LockFill,
    StopFill,
    SpeakerSlash,
    SpeakerWave1,
    SpeakerFill,
    SpeakerWave1Fill,
    SpeakerWave2Fill,
    SpeakerWave3Fill,
    SpeakerSlashFill,
    Repeat,
    CheckmarkSquare,
    Tray,
    DocText,
    XMarkRectangle,
    PlusRectangle,
    RectangleOnRectangle,
    RectangleDashed,
    MacWindowOnRectangle,
    ArrowRightCircle,
    ArrowLeftCircle,
    ArrowUpCircle,
    ChevronRightCircle,
    ChevronLeftCircle,
    PlayCircle,
    PauseCircle,
    HeartFill,
    CameraFill,
    Bold,
    Italic,
    TextFormatSize,
    GearShape2,
    Gear,
    SquaresBelowRectangle,
    WrenchAndScrewdriver,
    Person2,
    Person2Fill,
    OpticalDisc,
    Bonjour,
    Pc,
    CircleBadge2,
    Info,
    ListBulletIndent,
    FolderBadgePlus,
    SunMaxFill,
    SunMinFill,
    LightMax,
    Timer,
    Waveform,
    Switch2,
    Robot,
    GameController,
    BellBadgeFill,
    Hourglass,
    HandRaisedFill,
    LockScreen,
    ComputerMouseFill,
    KeyboardFill,
    SquareStack3dUpFill,
    Square2Layers3dFill,
    BookClosedFill,
    Safari,
    StarCircleFill,
    ListBulletCircleFill,
    ArrowTriangleUpFill,
    ArrowTriangleDownFill,
    Globe,
    Appearance,
    AppearanceInverse,
    Power,
    Restart,
    PersonCropCircleFill,
    GraphicsCard,
    GearBadge,
}

type SourceKey = (Symbol, u32, SymbolRenderingMode, Option<u32>);

thread_local! {
    static CACHE: RefCell<HashMap<SourceKey, Bytes>> = RefCell::new(HashMap::new());
}

fn subpaths(path: &str) -> Vec<&str> {
    let starts: Vec<usize> = path.match_indices('M').map(|(start, _)| start).collect();
    starts
        .iter()
        .enumerate()
        .map(|(index, &start)| &path[start..starts.get(index + 1).copied().unwrap_or(path.len())])
        .collect()
}

fn layer(path: &str, symbol: Symbol, stroke: f32, level: usize) -> String {
    let opacity = SYMBOL_HIERARCHY[level];
    format!(
        r#"<path d="{path}" fill="{fill}" fill-rule="{rule}" stroke="{paint}" stroke-width="{stroke}" stroke-linecap="round" stroke-linejoin="round"{opacity}/>"#,
        rule = if symbol.parts_join() {
            "nonzero"
        } else {
            "evenodd"
        },
        fill = if symbol.is_filled() {
            "currentColor"
        } else {
            "none"
        },
        paint = if symbol.is_solid() {
            "none"
        } else {
            "currentColor"
        },
        opacity = if opacity < 1.0 {
            format!(r#" opacity="{opacity}""#)
        } else {
            String::new()
        },
    )
}

/// `span` is the side, in grid units, of a square view centred on the grid; without one the view is the grid.
fn source(symbol: Symbol, stroke: f32, mode: SymbolRenderingMode, span: Option<f32>) -> Bytes {
    let symbol = symbol.glyph();
    CACHE.with(|cache| {
        cache
            .borrow_mut()
            .entry((symbol, stroke.to_bits(), mode, span.map(f32::to_bits)))
            .or_insert_with(|| {
                let path = symbol.path();
                let parts = subpaths(path);
                let fills: String = symbol
                    .fills()
                    .iter()
                    .map(|&(part, level)| {
                        format!(
                            r#"<path d="{}" fill="currentColor" opacity="{}"/>"#,
                            parts[part], SYMBOL_HIERARCHY[level]
                        )
                    })
                    .collect();
                let layers = match (mode, symbol.dimmed()) {
                    (SymbolRenderingMode::Hierarchical, Some((dimmed, level))) => {
                        let pick = |keep_dimmed: bool| {
                            parts
                                .iter()
                                .enumerate()
                                .filter(|(index, _)| dimmed.contains(index) == keep_dimmed)
                                .map(|(_, part)| *part)
                                .collect::<String>()
                        };
                        let primary = pick(false);
                        layer(&pick(true), symbol, stroke, level)
                            + &layer(&primary, symbol, stroke, 0)
                    }
                    _ if symbol.fills_take_no_stroke() => {
                        let filled = |index: &usize| symbol.fills().iter().any(|(part, _)| part == index);
                        let stroked = parts.iter().enumerate().filter(|(index, _)| !filled(index));
                        let stroked: String = stroked.map(|(_, part)| *part).collect();
                        layer(&stroked, symbol, stroke, 0)
                    }
                    _ => layer(path, symbol, stroke, 0),
                };
                let (left, width) = (-symbol.overhang(), SYMBOL.grid * symbol.grids_wide());
                let grid = SYMBOL.grid;
                // A translucent ink would be darker where a filled part lies under the stroke; SF tints one flat coverage.
                let drawn = match fills.is_empty() {
                    true => layers,
                    false => format!(
                        r##"<mask id="m"><g color="#fff">{fills}{layers}</g></mask><rect x="{left}" width="{width}" height="{grid}" fill="currentColor" mask="url(#m)"/>"##
                    ),
                };
                let (x, y, wide, high) = match span {
                    Some(span) => ((grid - span) / 2.0, (grid - span) / 2.0, span, span),
                    None => (left, 0.0, width, grid),
                };
                Bytes::from(format!(
                    r#"<svg viewBox="{x} {y} {wide} {high}">{drawn}</svg>"#
                ))
            })
            .clone()
    })
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TemplateRenderingMode {
    #[default]
    Original,
    Template,
}

#[derive(Clone, PartialEq)]
enum Source {
    System(Symbol),
    Data(Bytes),
    Rgba {
        width: u32,
        height: u32,
        pixels: Bytes,
    },
    Deferred(Deferred),
    Icon(Rc<IconDocument>),
}

#[derive(Clone)]
struct Deferred {
    key: u64,
    fallback: Symbol,
    load: std::rc::Rc<dyn Fn() -> Option<Bytes>>,
}

impl PartialEq for Deferred {
    fn eq(&self, other: &Self) -> bool {
        (self.key, self.fallback) == (other.key, other.fallback)
    }
}

// A deferred image loads its bytes in its own render, so only the rows a list mounts load theirs.
#[derive(PartialEq)]
struct DeferredImage(Image);

impl Component for DeferredImage {
    fn render(&self) -> impl IntoElement {
        let mut image = self.0.clone();
        if let Source::Deferred(deferred) = &image.source {
            image.source =
                (deferred.load)().map_or(Source::System(deferred.fallback), Source::Data);
        }
        Element::from(image)
    }
}

#[derive(Clone, PartialEq)]
pub struct Image {
    source: Source,
    rendering_mode: TemplateRenderingMode,
    symbol_rendering_mode: SymbolRenderingMode,
    weight: SymbolWeight,
    scale: ImageScale,
    icon_style: IconStyle,
    plated: bool,
    cap_centered: bool,
    frame: Option<(f32, f32)>,
    content_transition: ContentTransition,
    style: Theme,
}

/// SwiftUI's `GraphicsContext.ResolvedImage`: a symbol ready for a canvas, and its size in points.
#[derive(Clone)]
pub struct ResolvedImage {
    image: SkImage,
    pub width: f32,
    pub height: f32,
}

impl ResolvedImage {
    /// Draws the symbol in `color` with its middle at `center`.
    pub fn draw(&self, canvas: &SkCanvas, center: (f32, f32), color: Rgba) {
        let mut paint = Paint::default();
        paint.set_color_filter(color_filters::blend(
            SkColor::from(crate::theme::color(color)),
            BlendMode::SrcIn,
        ));
        let (left, top) = (center.0 - self.width / 2.0, center.1 - self.height / 2.0);
        canvas.draw_image_rect_with_sampling_options(
            &self.image,
            None,
            SkRect::from_xywh(left, top, self.width, self.height),
            SamplingMode::Bilinear.sampling_options(),
            &paint,
        );
    }
}

impl Image {
    pub fn system(symbol: Symbol) -> Self {
        Self::from_source(Source::System(symbol))
    }

    pub fn data(bytes: impl Into<Bytes>) -> Self {
        Self::from_source(Source::Data(bytes.into()))
    }

    /// A picture file or an Icon Composer `.icon` folder, which `.app_icon()` draws in the icon style; nothing if unreadable.
    pub fn contents_of_file(path: impl AsRef<Path>) -> Self {
        let path = path.as_ref();
        let modified = |path: &Path| {
            std::fs::metadata(path)
                .and_then(|metadata| metadata.modified())
                .ok()
        };
        // Views are built on every render; the times keep a file, or an `.icon`'s icon.json, current when it changes.
        let key = (
            path.to_path_buf(),
            modified(path),
            modified(&path.join("icon.json")),
        );
        let source = FILE_CACHE.with_borrow_mut(|cache| {
            cache.get(&key).unwrap_or_else(|| {
                let source = match IconDocument::open(path) {
                    Some(document) => Source::Icon(Rc::new(document)),
                    None => Source::Data(std::fs::read(path).unwrap_or_default().into()),
                };
                cache.insert(key, source.clone());
                source
            })
        });
        Self::from_source(source)
    }

    /// An image whose bytes `load` gives only once it is drawn, `fallback` when it gives none; two with the same
    /// `key` are the same image, so a list can build one for each of thousands of items and load only those it shows.
    pub fn deferred(
        key: impl Hash,
        fallback: Symbol,
        load: impl Fn() -> Option<Bytes> + 'static,
    ) -> Self {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        key.hash(&mut hasher);
        Self::from_source(Source::Deferred(Deferred {
            key: hasher.finish(),
            fallback,
            load: std::rc::Rc::new(load),
        }))
    }

    /// Unpremultiplied RGBA8888 pixels. Drawn plain they are not cached, so each new buffer, a movie's frame, costs
    /// only itself.
    pub fn rgba(width: u32, height: u32, pixels: impl Into<Bytes>) -> Self {
        Self::from_source(Source::Rgba {
            width,
            height,
            pixels: pixels.into(),
        })
    }

    fn from_source(source: Source) -> Self {
        Self {
            source,
            rendering_mode: TemplateRenderingMode::Original,
            symbol_rendering_mode: SymbolRenderingMode::default(),
            weight: SymbolWeight::default(),
            scale: ImageScale::default(),
            icon_style: IconStyle::Default,
            plated: false,
            cap_centered: false,
            frame: None,
            content_transition: ContentTransition::Opacity,
            style: Theme::tengen(),
        }
    }

    pub fn rendering_mode(mut self, rendering_mode: TemplateRenderingMode) -> Self {
        self.rendering_mode = rendering_mode;
        self
    }

    pub fn symbol_rendering_mode(mut self, mode: SymbolRenderingMode) -> Self {
        self.symbol_rendering_mode = mode;
        self
    }

    pub fn font_weight(mut self, weight: SymbolWeight) -> Self {
        self.weight = weight;
        self
    }

    /// Whether the symbol, at the size of `font`, is as tall as a line of its text.
    pub(crate) fn fills_line(&self, font: Font) -> bool {
        let Source::System(symbol) = self.source else {
            return false;
        };
        (symbol.frame_ratio().1 * font.size as f32).round() >= font.line_height as f32
    }

    // The size where the image sets none.
    pub(crate) fn default_size(mut self, size: f32) -> Self {
        self.style = Theme::tengen()
            .style(move |s| ImageStyle { size, ..s })
            .within(self.style);
        self
    }

    pub fn image_scale(mut self, scale: ImageScale) -> Self {
        self.scale = scale;
        self
    }

    pub fn icon_style(mut self, icon_style: IconStyle) -> Self {
        self.icon_style = icon_style;
        self
    }

    /// Draws the image as an app icon: on a plate, in the user's icon style.
    pub fn app_icon(mut self) -> Self {
        self.plated = true;
        self
    }

    pub fn style(mut self, restyle: impl Fn(ImageStyle) -> ImageStyle + 'static) -> Self {
        self.style = self.style.style(restyle);
        self
    }

    pub fn size(self, size: f32) -> Self {
        self.style(move |s| ImageStyle { size, ..s })
    }

    /// SwiftUI's `.font(_:)` on a symbol: the font's size, in SF's points, and weight.
    pub fn font(self, font: Font) -> Self {
        let weight = match font.weight {
            0..=149 => SymbolWeight::UltraLight,
            150..=249 => SymbolWeight::Thin,
            250..=349 => SymbolWeight::Light,
            350..=449 => SymbolWeight::Regular,
            450..=549 => SymbolWeight::Medium,
            550..=649 => SymbolWeight::Semibold,
            650..=749 => SymbolWeight::Bold,
            750..=849 => SymbolWeight::Heavy,
            _ => SymbolWeight::Black,
        };
        self.size(font.size as f32 * SF_POINT).font_weight(weight)
    }

    /// SwiftUI's `.font(.system(size:))` on a symbol: SF's point size, where `size` is the side of the kit's square.
    pub fn font_size(self, points: f32) -> Self {
        self.size(points * SF_POINT)
    }

    /// Centers the height of the capitals next to the symbol, not its frame, as a control or a list row does.
    pub fn cap_centered(mut self) -> Self {
        self.cap_centered = true;
        self
    }

    /// SwiftUI's `GraphicsContext.resolve(_:)` for a symbol, on a screen of `display_scale` pixels a point; `None` for
    /// an image that is not a symbol. The canvas gives the color.
    pub fn resolve(&self, display_scale: f32) -> Option<ResolvedImage> {
        let Source::System(symbol) = self.source else {
            return None;
        };
        let style = self.style.apply(ImageStyle::tengen());
        let (points, mode) = (style.size / SF_POINT, self.symbol_rendering_mode);
        let (weight, scale) = (self.weight, self.scale);
        // Opaque, for the coverage alone: the canvas gives the color.
        let ink = Rgba {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 1.0,
        };
        let image = symbol
            .system_name()
            .and_then(|name| system_raster(name, points, weight, scale, mode, ink, display_scale))
            .map(|(handle, _)| handle.image)
            .or_else(|| {
                let size = style.size
                    * SYMBOL_SCALE_SIZE[scale as usize]
                    * display_scale
                    * symbol.grids_wide();
                glyph_raster(
                    symbol,
                    size.ceil().max(1.0) as u32,
                    self.stroke(&style),
                    mode,
                )
            })?;
        Some(ResolvedImage {
            width: image.width() as f32 / display_scale,
            height: image.height() as f32 / display_scale,
            image,
        })
    }

    fn stroke(&self, style: &ImageStyle) -> f32 {
        style.stroke * self.scale.weight_strokes()[self.weight as usize]
    }

    /// A system symbol that changes inside `with_animation` crossfades by default; `Identity` swaps it at once.
    pub fn content_transition(mut self, transition: ContentTransition) -> Self {
        self.content_transition = transition;
        self
    }

    pub fn frame(mut self, width: f32, height: f32) -> Self {
        self.frame = Some((width, height));
        self
    }

    pub fn color(self, color: Rgba) -> Self {
        self.style(move |s| ImageStyle {
            foreground: StateValue::new(ShapeStyle::Color(color)),
            ..s
        })
    }
}

impl From<Image> for Element {
    fn from(image: Image) -> Self {
        if matches!(image.source, Source::Deferred(_)) {
            return DeferredImage(image).into_element();
        }
        let style: ImageStyle = resolve(&image.style);
        let color = || {
            let foreground = style.foreground.resolve(ControlState::default());
            crate::styles::on_selection(foreground)
                .unwrap_or_else(|| Paints::current(ControlState::default()).color(foreground))
        };
        let side = Size::px(style.size);
        let (width, height) = image.frame.map_or((side.clone(), side), |(width, height)| {
            (Size::px(width), Size::px(height))
        });
        let icon_style = image.icon_style;
        let plated = image.plated;
        let stroke = image.stroke(&style);
        let plain = matches!(icon_style, IconStyle::Default | IconStyle::Dark) && !plated;
        match (image.source, image.rendering_mode) {
            (Source::System(glyph), _) => {
                let size = style.size * SYMBOL_SCALE_SIZE[image.scale as usize];
                let mode = image.symbol_rendering_mode;
                let color = color();
                // The system's symbol lays out in its own frame, which AppKit rounds per size and weight.
                let glyph = system_image(
                    glyph,
                    style.size / SF_POINT,
                    image.weight,
                    image.scale,
                    mode,
                    color,
                )
                .unwrap_or_else(|| {
                    let (width, height) = glyph.frame_ratio();
                    let points = size / SF_POINT;
                    let view = rect()
                        .width(Size::px(points * width))
                        .height(Size::px(points * height))
                        .center()
                        .child(viewer(glyph, stroke, mode, size, color))
                        .into_element();
                    (view, glyph.cap_ratio() * points)
                });
                let (glyph, cap_offset) = glyph;
                let glyph = ContentTransitioned::new(glyph, image.content_transition);
                if image.cap_centered {
                    rect().offset_y(cap_offset).child(glyph).into_element()
                } else {
                    glyph.into_element()
                }
            }
            // Freya's viewer draws an SVG without a view box in its own pixels; `rasterize_svg` scales it.
            (Source::Data(bytes), TemplateRenderingMode::Original)
                if plain
                    && is_svg(&bytes)
                    && bytes.windows(7).any(|window| window == b"viewBox") =>
            {
                svg_viewer(bytes).width(width).height(height).into_element()
            }
            (Source::Data(bytes), TemplateRenderingMode::Original) if plain && !is_svg(&bytes) => {
                let size = image.frame.unwrap_or((style.size, style.size));
                Picture {
                    bytes: SourceBytes(bytes),
                    size,
                }
                .into_element()
            }
            // A plain RGBA picture draws its own pixels, uncached: a movie's frames would fill the cache with one each.
            (
                Source::Rgba {
                    width: wide,
                    height: high,
                    pixels,
                },
                TemplateRenderingMode::Original,
            ) if plain => match ImageHandle::from_rgba(wide, high, pixels, AlphaType::Unpremul) {
                Some(handle) => freya_core::elements::image::image(handle)
                    .width(width)
                    .height(height)
                    .into_element(),
                None => rect().width(width).height(height).into_element(),
            },
            (source, mode) => {
                let resolved = crate::theme::resolved();
                let treatment = match mode {
                    _ if plated => Treatment::Plate(
                        resolved.icon_style,
                        resolved.icon_dark,
                        resolved.icon_tint,
                        false,
                    ),
                    TemplateRenderingMode::Template => Treatment::Tint(color()),
                    TemplateRenderingMode::Original => {
                        Treatment::Style(icon_style, resolved.icon_tint, false)
                    }
                };
                let side = image
                    .frame
                    .map_or(style.size, |(width, height)| width.max(height));
                match cached_image(&source, side, treatment) {
                    Some(handle) => freya_core::elements::image::image(handle)
                        .width(width)
                        .height(height)
                        .into_element(),
                    None => rect().width(width).height(height).into_element(),
                }
            }
        }
    }
}

pub(crate) fn svg_viewer(svg: impl Into<Bytes>) -> SvgViewer {
    // Freya keeps every size and color of an SVG for an hour after it was last shown; one is drawn again in the frame that needs it.
    let svg = svg.into();
    #[cfg(feature = "mockup")]
    let source = crate::mockup::source(&svg);
    let viewer = SvgViewer::new(svg)
        .asset_age(Duration::from_millis(SYMBOL.cache_ms))
        .show_loader(false);
    #[cfg(feature = "mockup")]
    let viewer = viewer.a11y_builder(|node| {
        if let Some(source) = source {
            node.set_author_id(source);
        }
    });
    viewer
}

pub(crate) fn symbol(symbol: Symbol, size: f32, color: Rgba) -> SvgViewer {
    viewer(
        symbol,
        SYMBOL.stroke,
        SymbolRenderingMode::Monochrome,
        size,
        color,
    )
}

pub(crate) fn stroked_symbol(symbol: Symbol, size: f32, stroke: f32, color: Rgba) -> SvgViewer {
    viewer(
        symbol,
        stroke * SYMBOL.grid / size,
        SymbolRenderingMode::Monochrome,
        size,
        color,
    )
}

// NSCaution is a colour icon, not the symbol: a gold triangle with a light rim inside its edge and a white mark.
pub(crate) fn caution(size: f32) -> SvgViewer {
    let parts = subpaths(Symbol::ExclamationMarkTriangleFill.path());
    let (triangle, mark) = (parts[0], parts[1..].concat());
    let gradient = |id: &str, top: Rgba, bottom: Rgba| {
        format!(
            r#"<linearGradient id="{id}" x2="0" y2="1"><stop stop-color="{}"/><stop offset="1" stop-color="{}"/></linearGradient>"#,
            top.to_hex(),
            bottom.to_hex()
        )
    };
    let svg = format!(
        r#"<svg viewBox="0 0 {grid} {grid}"><defs>{body}{rim}<clipPath id="edge"><path d="{triangle}"/></clipPath></defs><path d="{triangle}" fill="url(#body)" stroke="url(#rim)" stroke-width="{width}" clip-path="url(#edge)"/><path d="{mark}" fill="{ink}"/></svg>"#,
        grid = SYMBOL.grid,
        body = gradient(
            "body",
            DIALOG_ALERT_CAUTION_TOP,
            DIALOG_ALERT_CAUTION_BOTTOM
        ),
        rim = gradient(
            "rim",
            DIALOG_ALERT_CAUTION_RIM_TOP,
            DIALOG_ALERT_CAUTION_RIM_BOTTOM
        ),
        width = 2.0 * DIALOG_ALERT_CAUTION_RIM * SYMBOL.grid / size,
        ink = DIALOG_ALERT_CAUTION_RIM_TOP.to_hex(),
    );
    svg_viewer(svg).width(Size::px(size)).height(Size::px(size))
}

/// The symbol of a tile `tile` points wide, drawn over the whole tile: its grid, `size` points at a scale of 1,
/// grows or shrinks about the tile's centre by the symbol's own scale, at the same stroke.
pub(crate) fn tile_symbol(symbol: Symbol, tile: f32, size: f32, color: Rgba) -> SvgViewer {
    svg_viewer(tile_source(symbol, tile, size))
        .width(Size::px(tile))
        .height(Size::px(tile))
        .color(crate::theme::color(color))
}

fn tile_source(symbol: Symbol, tile: f32, size: f32) -> Bytes {
    let scale = symbol.glyph().tile_scale();
    source(
        symbol,
        SYMBOL.fine_stroke / scale,
        SymbolRenderingMode::Monochrome,
        Some(tile * SYMBOL.grid / (size * scale)),
    )
}

/// How AppKit draws a control's symbol: point size, weight and scale.
#[derive(Clone, Copy)]
pub(crate) struct SystemLook {
    pub(crate) points: f32,
    pub(crate) weight: SymbolWeight,
    pub(crate) scale: ImageScale,
}

/// The symbol of a sidebar row or a toolbar item in its `size` square, as Finder draws it on macOS: medium weight and
/// large scale at the whole point size whose large glyph fills `size` (13 pt for 21 px).
pub(crate) fn item_symbol(symbol: Symbol, size: f32, stroke: f32, color: Rgba) -> Element {
    let scale = ImageScale::Large;
    let points = (size / SF_POINT / SYMBOL_SCALE_SIZE[scale as usize]).round();
    let look = SystemLook {
        points,
        weight: SymbolWeight::Medium,
        scale,
    };
    control_symbol(symbol, size, stroke, color, look)
}

/// `symbol` in its `size` square, centered on its cap-height box as an `NSImageView` centers it: on macOS the system's
/// own in `look`; elsewhere the kit's glyph with a `stroke` in pixels.
pub(crate) fn control_symbol(
    symbol: Symbol,
    size: f32,
    stroke: f32,
    color: Rgba,
    look: SystemLook,
) -> Element {
    let monochrome = SymbolRenderingMode::Monochrome;
    match system_image(
        symbol,
        look.points,
        look.weight,
        look.scale,
        monochrome,
        color,
    ) {
        Some((image, cap_offset)) => rect()
            .width(Size::px(size))
            .height(Size::px(size))
            .center()
            .child(rect().offset_y(cap_offset).child(image))
            .into_element(),
        None => rect()
            .width(Size::px(size))
            .height(Size::px(size))
            .center()
            .child(
                rect()
                    .offset_y(symbol.cap_ratio() * look.points)
                    .child(viewer(
                        symbol,
                        stroke * SYMBOL.grid / size,
                        monochrome,
                        size,
                        color,
                    )),
            )
            .into_element(),
    }
}

/// A system symbol's coverage, one byte per device pixel, row by row, and how far down to move it, in points, so its
/// cap-height box (`NSImage.alignmentRect`) is where its frame's center was.
pub(crate) struct SymbolMask {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) cap_offset: f32,
    pub(crate) alpha: Vec<u8>,
}

type SystemRaster = (ImageHandle, f32);

const SYSTEM_CACHE_CAPACITY: usize = 512;

type SystemKey = (
    &'static str,
    u32,
    SymbolWeight,
    ImageScale,
    SymbolRenderingMode,
    bool,
    u32,
    [u32; 4],
);

thread_local! {
    static SYSTEM_CACHE: RefCell<RecentCache<SystemKey, Option<SystemRaster>>> =
        RefCell::new(RecentCache::new(SYSTEM_CACHE_CAPACITY));
}

type FileKey = (PathBuf, Option<SystemTime>, Option<SystemTime>);

const FILE_CACHE_CAPACITY: usize = 256;

thread_local! {
    static FILE_CACHE: RefCell<RecentCache<FileKey, Source>> =
        RefCell::new(RecentCache::new(FILE_CACHE_CAPACITY));
}

// Images on screen are read on every render, so evicting the least recently used never drops one of them.
pub(crate) struct RecentCache<K, V> {
    entries: HashMap<K, (V, u64)>,
    clock: u64,
    weigh: fn(&K) -> usize,
    weight: usize,
    capacity: usize,
}

impl<K: Hash + Eq + Clone, V: Clone> RecentCache<K, V> {
    pub(crate) fn new(capacity: usize) -> Self {
        Self::weighted(capacity, |_| 1)
    }

    /// Holds entries while what `weigh` gives for their keys adds up to at most `capacity`.
    fn weighted(capacity: usize, weigh: fn(&K) -> usize) -> Self {
        Self {
            entries: HashMap::new(),
            clock: 0,
            weigh,
            weight: 0,
            capacity,
        }
    }

    pub(crate) fn get(&mut self, key: &K) -> Option<V> {
        self.clock += 1;
        let (value, used) = self.entries.get_mut(key)?;
        *used = self.clock;
        Some(value.clone())
    }

    pub(crate) fn insert(&mut self, key: K, value: V) {
        self.clock += 1;
        let added = (self.weigh)(&key);
        if self.entries.insert(key, (value, self.clock)).is_none() {
            self.weight += added;
        }
        while self.weight > self.capacity
            && let Some(oldest) = self
                .entries
                .iter()
                .min_by_key(|(_, (_, used))| *used)
                .map(|(key, _)| key.clone())
        {
            self.entries.remove(&oldest);
            self.weight -= (self.weigh)(&oldest);
        }
    }
}

/// The system's own symbol at `points`, rasterized at the window's scale and tinted, and its `SymbolMask::cap_offset`;
/// `None` where the platform has none.
fn system_image(
    symbol: Symbol,
    points: f32,
    weight: SymbolWeight,
    scale: ImageScale,
    mode: SymbolRenderingMode,
    color: Rgba,
) -> Option<(Element, f32)> {
    system_view(symbol.system_name()?, points, weight, scale, mode, color)
}

/// NSPathControl's separator as AppKit draws it, `NSPathLocationArrow` at its own size; `None` off macOS.
pub(crate) fn path_location_arrow(color: Rgba) -> Option<Element> {
    let monochrome = SymbolRenderingMode::Monochrome;
    system_view(
        "NSPathLocationArrow",
        0.0,
        SymbolWeight::Regular,
        ImageScale::Medium,
        monochrome,
        color,
    )
    .map(|(image, _)| image)
}

fn system_view(
    name: &'static str,
    points: f32,
    weight: SymbolWeight,
    scale: ImageScale,
    mode: SymbolRenderingMode,
    color: Rgba,
) -> Option<(Element, f32)> {
    let backing = *Platform::get().current_window().scale_factor.read() as f32;
    let (handle, cap_offset) = system_raster(name, points, weight, scale, mode, color, backing)?;
    let points = |pixels: i32| Size::px(pixels as f32 / backing);
    let (width, height) = (points(handle.image.width()), points(handle.image.height()));
    Some((
        freya_core::elements::image::image(handle)
            .width(width)
            .height(height)
            .into_element(),
        cap_offset,
    ))
}

type GlyphKey = (Symbol, u32, u32, SymbolRenderingMode);

thread_local! {
    static GLYPH_CACHE: RefCell<RecentCache<GlyphKey, Option<SkImage>>> =
        RefCell::new(RecentCache::new(SYSTEM_CACHE_CAPACITY));
}

fn glyph_raster(
    symbol: Symbol,
    side: u32,
    stroke: f32,
    mode: SymbolRenderingMode,
) -> Option<SkImage> {
    let key = (symbol, side, stroke.to_bits(), mode);
    GLYPH_CACHE.with_borrow_mut(|cache| {
        cache.get(&key).unwrap_or_else(|| {
            let glyph = rasterize_svg(&source(symbol, stroke, mode, None), side);
            cache.insert(key, glyph.clone());
            glyph
        })
    })
}

fn system_raster(
    name: &'static str,
    points: f32,
    weight: SymbolWeight,
    scale: ImageScale,
    mode: SymbolRenderingMode,
    color: Rgba,
    backing: f32,
) -> Option<SystemRaster> {
    // Some symbols, as the faces, turn inside out with the scheme.
    let dark = crate::theme::resolved().scheme.is_dark();
    let key = (
        name,
        points.to_bits(),
        weight,
        scale,
        mode,
        dark,
        backing.to_bits(),
        [color.r, color.g, color.b, color.a].map(f32::to_bits),
    );
    SYSTEM_CACHE.with(|cache| {
        if let Some(cached) = cache.borrow_mut().get(&key) {
            return cached;
        }
        let hierarchical = mode == SymbolRenderingMode::Hierarchical;
        let drawn = crate::platform::system_symbol(
            name,
            points,
            weight,
            scale,
            hierarchical,
            dark,
            backing,
        )
        .and_then(|mask| {
            let info = ImageInfo::new(
                (mask.width as i32, mask.height as i32),
                ColorType::Alpha8,
                AlphaType::Premul,
                None,
            );
            let coverage =
                raster_from_data(&info, SkData::new_copy(&mask.alpha), mask.width as usize)?;
            Some((
                tint(&coverage, (mask.width, mask.height), color)?,
                mask.cap_offset,
            ))
        });
        cache.borrow_mut().insert(key, drawn.clone());
        drawn
    })
}

fn viewer(
    symbol: Symbol,
    stroke: f32,
    mode: SymbolRenderingMode,
    size: f32,
    color: Rgba,
) -> SvgViewer {
    svg_viewer(source(symbol, stroke, mode, None))
        .width(Size::px(size * symbol.grids_wide()))
        .height(Size::px(size))
        .color(crate::theme::color(color))
}

const TEMPLATE_CACHE_CAPACITY: usize = 256;

type TemplateKey = (SourceBytes, u32, u32, (u8, [u32; 4]));

// Hashing a whole 1 MB icon on every render costs more than the cache saves; equality stays exact.
#[derive(Clone)]
struct SourceBytes(Bytes);

impl Hash for SourceBytes {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.len().hash(state);
        let stride = (self.0.len() / 16).max(1);
        self.0
            .iter()
            .step_by(stride)
            .for_each(|byte| byte.hash(state));
    }
}

impl PartialEq for SourceBytes {
    fn eq(&self, other: &Self) -> bool {
        (self.0.as_ptr() == other.0.as_ptr() && self.0.len() == other.0.len()) || self.0 == other.0
    }
}

impl Eq for SourceBytes {}

// The decoded pictures that left the screen, for a list scrolled back; one on screen is held by its view.
const PICTURE_CACHE_BYTES: usize = 64 << 20;

type PictureKey = (SourceBytes, (u32, u32));
type LoadingPicture = Shared<LocalBoxFuture<'static, Option<ImageHandle>>>;

thread_local! {
    static PICTURE_CACHE: RefCell<RecentCache<PictureKey, LoadingPicture>> =
        RefCell::new(RecentCache::weighted(PICTURE_CACHE_BYTES, |(bytes, (width, height))| {
            bytes.0.len() + *width as usize * *height as usize * 4
        }));
}

fn load_picture(key: &PictureKey) -> LoadingPicture {
    PICTURE_CACHE.with_borrow_mut(|cache| {
        cache.get(key).unwrap_or_else(|| {
            let (sender, receiver) = futures_channel::oneshot::channel();
            let (SourceBytes(bytes), size) = key.clone();
            crate::media::decode_in_background(move || {
                if !sender.is_canceled() {
                    let _ = sender.send(decoded_picture(&bytes, size));
                }
            });
            let picture = receiver
                .map(|sent| sent.ok().flatten())
                .boxed_local()
                .shared();
            cache.insert(key.clone(), picture.clone());
            picture
        })
    })
}

/// `bytes` no larger than what shows inside `width` × `height` pixels.
fn decoded_picture(bytes: &[u8], (width, height): (u32, u32)) -> Option<ImageHandle> {
    let image = encoded_image(bytes)?;
    let (wide, high) = (image.width() as f32, image.height() as f32);
    let ratio = (width as f32 / wide).min(height as f32 / high);
    let decoded = image.make_raster_image(None, skia_safe::image::CachingHint::Disallow)?;
    if ratio >= 1.0 {
        return Some(ImageHandle::new(decoded, Bytes::new()));
    }
    let (wide, high) = (
        (wide * ratio).round().max(1.0),
        (high * ratio).round().max(1.0),
    );
    let mut surface = raster_n32_premul((wide as i32, high as i32))?;
    surface.canvas().draw_image_rect_with_sampling_options(
        &decoded,
        None,
        SkRect::from_wh(wide, high),
        SamplingMode::default().sampling_options(),
        &Paint::default(),
    );
    Some(ImageHandle::new(surface.image_snapshot(), Bytes::new()))
}

/// A plain picture at the size it shows, decoded off this thread; the one before it stays until it is ready.
#[derive(PartialEq)]
struct Picture {
    bytes: SourceBytes,
    size: (f32, f32),
}

impl Component for Picture {
    fn render(&self) -> impl IntoElement {
        let scale = *Platform::get().current_window().scale_factor.read() as f32;
        let pixels = |points: f32| (points * scale).round().max(1.0) as u32;
        let key = (
            self.bytes.clone(),
            (pixels(self.size.0), pixels(self.size.1)),
        );
        let mut picture = use_state(|| load_picture(&key).now_or_never().flatten());
        let mut loading = use_state(|| None::<TaskHandle>);
        let key = use_reactive(&key);
        use_hook(move || {
            Effect::create_sync(move || {
                let load = load_picture(&key.read());
                if let Some(previous) = loading.write().take() {
                    previous.cancel();
                }
                match load.clone().now_or_never() {
                    Some(ready) => {
                        picture.set_if_modified(ready);
                    }
                    None => loading.set(Some(spawn(async move {
                        picture.set(load.await);
                    }))),
                }
            })
        });
        let (width, height) = (Size::px(self.size.0), Size::px(self.size.1));
        match picture.read().clone() {
            Some(picture) => freya_core::elements::image::image(picture)
                .width(width)
                .height(height)
                .into_element(),
            None => rect().width(width).height(height).into_element(),
        }
    }
}

#[derive(Clone, Copy)]
enum Treatment {
    Tint(Rgba),
    Style(IconStyle, Rgba, bool),
    Plate(IconStyle, bool, Rgba, bool),
}

impl Treatment {
    fn key(self) -> (u8, [u32; 4]) {
        let bits = |color: Rgba| [color.r, color.g, color.b, color.a].map(f32::to_bits);
        match self {
            Self::Tint(color) => (0, bits(color)),
            Self::Style(style, tint, glass) => (1 + style as u8 + 16 * u8::from(glass), bits(tint)),
            Self::Plate(style, dark, tint, glass) => (
                5 + 2 * style as u8 + u8::from(dark) + 16 * u8::from(glass),
                bits(tint),
            ),
        }
    }
}

thread_local! {
    static TEMPLATE_CACHE: RefCell<RecentCache<TemplateKey, Option<ImageHandle>>> =
        RefCell::new(RecentCache::new(TEMPLATE_CACHE_CAPACITY));
}

pub(crate) fn is_svg(bytes: &[u8]) -> bool {
    let head = &bytes[..bytes.len().min(512)];
    head.windows(4).any(|window| window == b"<svg")
}

fn cached_image(source: &Source, size: f32, treatment: Treatment) -> Option<ImageHandle> {
    let scale = *Platform::get().current_window().scale_factor.read() as f32;
    let exact = (size * scale).round().max(1.0) as u32;
    // A size that animates draws every size between two: steps of 1/32 to 1/16 of the size keep the cache from refilling.
    let side = exact.next_multiple_of(1 << exact.ilog2().saturating_sub(4));
    let (bytes, width) = match source {
        Source::Data(bytes) => (bytes.clone(), 0),
        Source::Rgba { width, pixels, .. } => (pixels.clone(), *width),
        Source::Icon(document) => (document.key.clone(), 0),
        Source::System(_) | Source::Deferred(_) => return None,
    };
    let key = (SourceBytes(bytes), width, side, treatment.key());
    TEMPLATE_CACHE.with(|cache| {
        if let Some(cached) = cache.borrow_mut().get(&key) {
            return cached;
        }
        let image = match (source, treatment) {
            (Source::Icon(document), Treatment::Plate(style, dark, tint, glass)) => {
                crate::app_icon::icon_plated(document, side, style, dark, tint, glass)
            }
            _ => raster(source, side).and_then(|raster| match treatment {
                Treatment::Tint(color) => tint(&raster, fitted(&raster, side), color),
                Treatment::Style(IconStyle::Default | IconStyle::Dark, ..) => {
                    Some(ImageHandle::new(raster, Bytes::new()))
                }
                Treatment::Style(style, tint, glass) => restyle(&raster, side, style, tint, glass),
                Treatment::Plate(style, dark, tint, glass) => {
                    crate::app_icon::plated(&raster, side, style, dark, tint, glass)
                }
            }),
        };
        cache.borrow_mut().insert(key, image.clone());
        image
    })
}

/// `image` (PNG, JPEG, WebP, GIF or BMP) turned a quarter turn, clockwise or not, as PNG; none for anything Skia cannot
/// read or past 67 million pixels.
pub fn rotated_png(image: &[u8], clockwise: bool) -> Option<Vec<u8>> {
    let image = encoded_image(image)?;
    let (width, height) = (image.width(), image.height());
    let mut surface = raster_n32_premul((height, width))?;
    let canvas = surface.canvas();
    match clockwise {
        true => canvas.translate((height as f32, 0.0)).rotate(90.0, None),
        false => canvas.translate((0.0, width as f32)).rotate(-90.0, None),
    };
    canvas.draw_image(&image, (0.0, 0.0), None);
    let png = surface
        .image_snapshot()
        .encode(None, EncodedImageFormat::PNG, None)?;
    Some(png.as_bytes().to_vec())
}

/// The width and height in pixels of PNG, JPEG, WebP, GIF or BMP bytes, or an SVG's own size (its `width` and `height`,
/// else its view box); none for anything Skia cannot read.
pub fn pixel_size(image: &[u8]) -> Option<(u32, u32)> {
    if is_svg(image) {
        let root = svg::Dom::from_bytes(image, FontMgr::empty()).ok()?.root();
        let size = Some(root.intrinsic_size())
            .filter(|size| !size.is_empty())
            .or_else(|| root.view_box().map(|view_box| view_box.size()))?;
        return Some((size.width.round() as u32, size.height.round() as u32));
    }
    let image = SkImage::from_encoded(SkData::new_copy(image))?;
    Some((image.width() as u32, image.height() as u32))
}

// The header gives the size before decoding: a 20 000 × 20 000 scan would take 1.6 GB, as simple's MAX_IMAGE_PIXELS.
const MAX_IMAGE_PIXELS: u64 = 1 << 26;

/// The image in `bytes`, not decoded yet; none past `MAX_IMAGE_PIXELS`.
pub(crate) fn encoded_image(bytes: &[u8]) -> Option<SkImage> {
    SkImage::from_encoded(SkData::new_copy(bytes))
        .filter(|image| image.width() as u64 * image.height() as u64 <= MAX_IMAGE_PIXELS)
}

fn raster(source: &Source, svg_side: u32) -> Option<SkImage> {
    match source {
        Source::Data(bytes) if is_svg(bytes) => rasterize_svg(bytes, svg_side.max(1)),
        Source::Data(bytes) => encoded_image(bytes),
        Source::Rgba {
            width,
            height,
            pixels,
        } => {
            let info = ImageInfo::new(
                (*width as i32, *height as i32),
                ColorType::RGBA8888,
                AlphaType::Unpremul,
                None,
            );
            raster_from_data(&info, SkData::new_copy(pixels), *width as usize * 4)
        }
        Source::Icon(document) => document.layers(svg_side.max(1), Appearance::Light),
        Source::System(_) | Source::Deferred(_) => None,
    }
}

/// `image` (SVG, PNG or JPEG) as a PNG `side` pixels square with `text` over it, centred at `center` (fractions of
/// the side) and `size` × the side tall. The system fonts draw the text, so an emoji keeps its colors.
pub fn overlay_text(
    image: &[u8],
    side: u32,
    text: &str,
    center: (f32, f32),
    size: f32,
) -> Option<Vec<u8>> {
    overlay_styled(image, side, text, center, size * side as f32, |_| {})
}

/// `overlay_text` in a chosen font, whose size is in pixels of the picture; the system's fonts draw what it lacks.
pub fn overlay_text_in(
    image: &[u8],
    side: u32,
    text: &str,
    center: (f32, f32),
    font: &FontChoice,
) -> Option<Vec<u8>> {
    overlay_styled(image, side, text, center, font.size, |style| {
        style
            .set_font_families(&[crate::fonts::system_family(&font.family)])
            .set_font_style(match (font.bold, font.italic) {
                (false, false) => FontStyle::normal(),
                (false, true) => FontStyle::italic(),
                (true, false) => FontStyle::bold(),
                (true, true) => FontStyle::bold_italic(),
            });
    })
}

fn overlay_styled(
    image: &[u8],
    side: u32,
    text: &str,
    center: (f32, f32),
    size: f32,
    restyle: impl FnOnce(&mut TextStyle),
) -> Option<Vec<u8>> {
    let base = raster(&Source::Data(Bytes::copy_from_slice(image)), side)?;
    let edge = side as f32;
    let mut surface = raster_n32_premul((side as i32, side as i32))?;
    let canvas = surface.canvas();
    canvas.draw_image_rect_with_sampling_options(
        &base,
        None,
        SkRect::from_wh(edge, edge),
        SamplingMode::Mitchell.sampling_options(),
        &Paint::default(),
    );
    let mut style = TextStyle::new();
    style.set_font_size(size);
    restyle(&mut style);
    let mut paragraph_style = ParagraphStyle::default();
    paragraph_style.set_text_style(&style);
    let mut builder = ParagraphBuilder::new(&paragraph_style, crate::fonts::collection());
    builder.add_text(text);
    let mut paragraph = builder.build();
    paragraph.layout(f32::MAX);
    let origin = (
        center.0 * edge - paragraph.max_intrinsic_width() / 2.0,
        center.1 * edge - paragraph.height() / 2.0,
    );
    paragraph.paint(canvas, origin);
    let png = surface
        .image_snapshot()
        .encode(None, EncodedImageFormat::PNG, None)?;
    Some(png.as_bytes().to_vec())
}

/// `image` as a PNG `side` pixels square with `overlay` (SVG, PNG or JPEG) over it in `ink`, fitted with its proportions
/// in a box `size` × the side (width, height) centred at `center` (fractions of the side), as a folder's symbol.
pub fn overlay_image(
    image: &[u8],
    side: u32,
    overlay: &[u8],
    center: (f32, f32),
    size: (f32, f32),
    ink: Rgba,
) -> Option<Vec<u8>> {
    let base = raster(&Source::Data(Bytes::copy_from_slice(image)), side)?;
    let edge = side as f32;
    let (width, height) = (size.0 * edge, size.1 * edge);
    let mark = raster(
        &Source::Data(Bytes::copy_from_slice(overlay)),
        width.max(height).ceil() as u32,
    )?;
    let scale = (width / mark.width() as f32).min(height / mark.height() as f32);
    let (width, height) = (mark.width() as f32 * scale, mark.height() as f32 * scale);
    let mut surface = raster_n32_premul((side as i32, side as i32))?;
    let canvas = surface.canvas();
    let sampling = SamplingMode::Mitchell.sampling_options();
    canvas.draw_image_rect_with_sampling_options(
        &base,
        None,
        SkRect::from_wh(edge, edge),
        sampling,
        &Paint::default(),
    );
    let mut paint = Paint::default();
    paint.set_color_filter(color_filters::blend(
        SkColor::from(crate::theme::color(ink)),
        BlendMode::SrcIn,
    ));
    let (left, top) = (
        center.0 * edge - width / 2.0,
        center.1 * edge - height / 2.0,
    );
    canvas.draw_image_rect_with_sampling_options(
        &mark,
        None,
        SkRect::from_xywh(left, top, width, height),
        sampling,
        &paint,
    );
    let png = surface
        .image_snapshot()
        .encode(None, EncodedImageFormat::PNG, None)?;
    Some(png.as_bytes().to_vec())
}

/// `image` (PNG, JPEG, WebP, GIF, BMP or SVG) as a PNG fitted in `side` pixels, proportions kept, never enlarged.
pub fn fit_png(image: &[u8], side: u32) -> Option<Vec<u8>> {
    let base = raster(&Source::Data(Bytes::copy_from_slice(image)), side)?;
    let scale = (side as f32 / base.width().max(base.height()) as f32).min(1.0);
    let (width, height) = (
        (base.width() as f32 * scale).round().max(1.0),
        (base.height() as f32 * scale).round().max(1.0),
    );
    let mut surface = raster_n32_premul((width as i32, height as i32))?;
    surface.canvas().draw_image_rect_with_sampling_options(
        &base,
        None,
        SkRect::from_wh(width, height),
        SamplingMode::Mitchell.sampling_options(),
        &Paint::default(),
    );
    let png = surface
        .image_snapshot()
        .encode(None, EncodedImageFormat::PNG, None)?;
    Some(png.as_bytes().to_vec())
}

/// `image` as QuickLook's icon mode draws a document's thumbnail: a PNG `side` pixels square holding a white page
/// with the image fitted on it, its corners rounded, its top-right corner folded and a soft shadow under it
/// (`THUMBNAIL_PAGE`).
pub fn icon_mode(image: &[u8], side: u32) -> Option<Vec<u8>> {
    let base = raster(&Source::Data(Bytes::copy_from_slice(image)), side)?;
    let edge = side as f32;
    let room = THUMBNAIL_PAGE.page * edge;
    let scale = room / base.width().max(base.height()) as f32;
    let (width, height) = (base.width() as f32 * scale, base.height() as f32 * scale);
    let page = SkRect::from_xywh((edge - width) / 2.0, (edge - height) / 2.0, width, height);
    let longer = width.max(height);
    let radius = THUMBNAIL_PAGE.radius * longer;
    let rounded = RRect::new_rect_xy(page, radius, radius);
    let mut surface = raster_n32_premul((side as i32, side as i32))?;
    let canvas = surface.canvas();
    let mut shadow = Paint::default();
    shadow.set_anti_alias(true);
    shadow.set_color(SkColor::from(crate::theme::color(THUMBNAIL_PAGE.shadow)));
    shadow.set_mask_filter(MaskFilter::blur(
        BlurStyle::Normal,
        THUMBNAIL_PAGE.shadow_blur * longer,
        false,
    ));
    canvas.draw_rrect(
        rounded.with_offset((0.0, THUMBNAIL_PAGE.shadow_y * longer)),
        &shadow,
    );
    canvas.save();
    canvas.clip_rrect(rounded, ClipOp::Intersect, true);
    let mut paper = Paint::default();
    paper.set_color(SkColor::from(crate::theme::color(
        THUMBNAIL_PAGE.flap_front,
    )));
    canvas.draw_rect(page, &paper);
    canvas.draw_image_rect_with_sampling_options(
        &base,
        None,
        page,
        SamplingMode::Mitchell.sampling_options(),
        &Paint::default(),
    );
    let fold = THUMBNAIL_PAGE.fold * longer;
    let (left, top, right) = (page.right - fold, page.top, page.right);
    let triangle = |points: [(f32, f32); 3]| {
        let mut path = PathBuilder::new();
        path.move_to(points[0]);
        path.line_to(points[1]);
        path.line_to(points[2]);
        path.close();
        path.detach()
    };
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    paint.set_color(SkColor::from(crate::theme::color(THUMBNAIL_PAGE.flap_back)));
    canvas.draw_path(
        &triangle([(left, top), (right, top), (right, top + fold)]),
        &paint,
    );
    paint.set_shader(crate::style::linear(
        (left, top + fold),
        (left + fold / 2.0, top + fold / 2.0),
        &[
            (0.0, THUMBNAIL_PAGE.flap_front),
            (1.0, THUMBNAIL_PAGE.crease),
        ],
    ));
    canvas.draw_path(
        &triangle([(left, top), (left, top + fold), (right, top + fold)]),
        &paint,
    );
    let mut line = Paint::default();
    line.set_anti_alias(true);
    line.set_style(PaintStyle::Stroke);
    line.set_stroke_width((longer / 228.0).max(1.0));
    line.set_color(SkColor::from(crate::theme::color(THUMBNAIL_PAGE.flap_edge)));
    let mut outline = PathBuilder::new();
    outline.move_to((left, top));
    outline.line_to((left, top + fold));
    outline.line_to((right, top + fold));
    canvas.draw_path(&outline.detach(), &line);
    canvas.restore();
    let png = surface
        .image_snapshot()
        .encode(None, EncodedImageFormat::PNG, None)?;
    Some(png.as_bytes().to_vec())
}

pub(crate) fn rasterize_svg(bytes: &[u8], side: u32) -> Option<SkImage> {
    let mut dom = svg::Dom::from_bytes(bytes, FontMgr::empty()).ok()?;
    let side = side as i32;
    dom.set_container_size((side, side));
    let mut root = dom.root();
    // An SVG with only a width and height draws in those pixels; a view box of the same size makes it scale to `side`.
    let intrinsic = root.intrinsic_size();
    if root.view_box().is_none() && !intrinsic.is_empty() {
        root.set_view_box(SkRect::from_size(intrinsic));
    }
    root.set_width(svg::Length::new(side as f32, svg::LengthUnit::PX));
    root.set_height(svg::Length::new(side as f32, svg::LengthUnit::PX));
    let mut surface = raster_n32_premul((side, side))?;
    dom.render(surface.canvas());
    Some(surface.image_snapshot())
}

// A raster that is not square keeps its proportions, as `image()`'s own `AspectRatio::Min` does.
fn fitted(raster: &SkImage, side: u32) -> (u32, u32) {
    let scale = side as f32 / raster.width().max(raster.height()).max(1) as f32;
    let pixels = |length: i32| (length as f32 * scale).round().max(1.0) as u32;
    (pixels(raster.width()), pixels(raster.height()))
}

fn tint(raster: &SkImage, size: (u32, u32), color: Rgba) -> Option<ImageHandle> {
    let mut paint = Paint::default();
    paint.set_color_filter(color_filters::blend(
        SkColor::from(crate::theme::color(color)),
        BlendMode::SrcIn,
    ));
    filtered(raster, size, paint, false)
}

fn restyle(
    raster: &SkImage,
    side: u32,
    style: IconStyle,
    tint: Rgba,
    glass: bool,
) -> Option<ImageHandle> {
    let matrix = if glass {
        style.matrix_on_glass(tint)
    } else {
        style.matrix(tint)
    }?;
    let mut paint = Paint::default();
    paint.set_color_filter(color_filters::matrix_row_major(
        &matrix,
        color_filters::Clamp::Yes,
    ));
    filtered(raster, (side, side), paint, style.luminance_to_alpha())
}

fn filtered(
    raster: &SkImage,
    (width, height): (u32, u32),
    mut paint: Paint,
    cut_to_shape: bool,
) -> Option<ImageHandle> {
    let size = (width as i32, height as i32);
    let mut surface = raster_n32_premul(size)?;
    paint.set_anti_alias(true);
    let rect = SkRect::from_wh(width as f32, height as f32);
    // A cubic filter softens a raster drawn at its own size; it only helps one that is scaled.
    let sampling = if (raster.width(), raster.height()) == size {
        SamplingMode::Nearest
    } else {
        SamplingMode::Mitchell
    }
    .sampling_options();
    surface
        .canvas()
        .draw_image_rect_with_sampling_options(raster, None, rect, sampling, &paint);
    if cut_to_shape {
        let mut cut = Paint::default();
        cut.set_blend_mode(BlendMode::DstIn);
        surface
            .canvas()
            .draw_image_rect_with_sampling_options(raster, None, rect, sampling, &cut);
    }
    Some(ImageHandle::new(surface.image_snapshot(), Bytes::new()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn a_name_without_its_own_glyph_draws_the_nearest_one() {
        assert_eq!(nearest("trash"), Symbol::Trash);
        assert_eq!(nearest("trash.fill"), Symbol::Trash);
        assert_eq!(nearest("star.fill"), Symbol::StarFill);
        assert_eq!(nearest("gamecontroller"), Symbol::GameController);
        assert_eq!(nearest("no.such.symbol"), Symbol::Circle);
        let named = Image::system(Symbol::Named("no.such.symbol")).font_size(16.0);
        let glyph = named.resolve(2.0).unwrap();
        assert_eq!((glyph.width, glyph.height), (20.0, 20.0));
    }

    #[test]
    fn every_drawn_symbol_has_a_path_skia_reads() {
        for symbol in Symbol::DRAWN {
            let path = skia_safe::utils::parse_path::from_svg(symbol.path());
            assert!(path.is_some(), "{symbol:?}");
        }
    }

    #[test]
    fn a_full_cache_keeps_what_was_used_last() {
        let mut cache = RecentCache::new(256);
        for frame in 0..1000_u32 {
            for visible in 0..50 {
                if cache.get(&visible).is_none() {
                    assert!(frame == 0, "item {visible} was evicted at frame {frame}");
                    cache.insert(visible, ());
                }
            }
            cache.insert(1000 + frame, ());
        }
    }

    #[test]
    fn a_weighted_cache_drops_the_oldest_until_the_rest_fit() {
        let mut cache = RecentCache::weighted(100, |bytes: &usize| *bytes);
        for bytes in [40, 41, 19] {
            cache.insert(bytes, ());
        }
        cache.insert(40, ());
        cache.insert(30, ());
        let held = |cache: &mut RecentCache<usize, ()>, key| cache.get(&key).is_some();
        assert!([40, 19, 30].iter().all(|key| held(&mut cache, *key)));
        assert!(!held(&mut cache, 41));
        cache.insert(101, ());
        assert!(!held(&mut cache, 101) && cache.weight == 0);
    }

    // Skia reads a PNG's size from its header; the check never reaches the pixels, which this one lacks.
    #[test]
    fn a_picture_whose_header_declares_too_many_pixels_gives_nothing() {
        let header = |side: u32, checksum: u32| {
            let side = side.to_be_bytes();
            [
                b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".as_slice(),
                &side,
                &side,
                &[8, 6, 0, 0, 0],
                &checksum.to_be_bytes(),
                b"\0\0\0\0IDAT\x35\xaf\x06\x1e",
            ]
            .concat()
        };
        let (fits, huge) = (header(8192, 0x72aaca59), header(30_000, 0x6627f8ba));
        assert!(encoded_image(&fits).is_some());
        assert!(SkImage::from_encoded(SkData::new_copy(&huge)).is_some());
        assert!(encoded_image(&huge).is_none());
    }

    #[test]
    fn a_picture_decodes_no_larger_than_its_box_and_never_grows() {
        let mut surface = raster_n32_premul((400, 200)).unwrap();
        let png = surface
            .image_snapshot()
            .encode(None, EncodedImageFormat::PNG, None)
            .unwrap();
        let size = |side: u32| {
            let picture = decoded_picture(png.as_bytes(), (side, side)).unwrap().image;
            (picture.width(), picture.height())
        };
        assert_eq!(size(100), (100, 50));
        assert_eq!(size(1000), (400, 200));
    }

    #[test]
    fn a_picture_scrolled_back_shows_at_once_and_one_on_screen_stays_while_it_grows() {
        thread_local! {
            static SIDE: Cell<Option<State<Option<f32>>>> = const { Cell::new(None) };
        }
        let mut surface = raster_n32_premul((64, 64)).unwrap();
        let png = surface
            .image_snapshot()
            .encode(None, EncodedImageFormat::PNG, None)
            .unwrap();
        let bytes = Bytes::copy_from_slice(png.as_bytes());
        let (mut window, _) = freya_testing::TestingRunner::new(
            move || {
                let side = use_state(|| Some(16.0));
                SIDE.set(Some(side));
                let picture = |side| Image::data(bytes.clone()).frame(side, side).into_element();
                rect().maybe_child((*side.read()).map(picture))
            },
            torin::prelude::Size2D::new(100.0, 100.0),
            |_| {},
            1.0,
        );
        let shown = |window: &mut freya_testing::TestingRunner| {
            window.sync_and_update();
            window.find(|_, element| {
                freya_core::elements::image::Image::try_downcast(element)
                    .map(|element| element.image_handle.image.width())
            })
        };
        let mut side = SIDE.get().expect("the picture's side");
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while shown(&mut window).is_none() {
            assert!(
                std::time::Instant::now() < deadline,
                "the picture never came"
            );
            window.poll_n(Duration::from_millis(1), 1);
        }
        window.run_in(|| side.set(None));
        assert_eq!(shown(&mut window), None);
        window.run_in(|| side.set(Some(16.0)));
        assert_eq!(shown(&mut window), Some(16));
        window.run_in(|| side.set(Some(32.0)));
        assert!(shown(&mut window).is_some());
    }

    #[test]
    fn a_picture_too_large_to_decode_is_not_turned() {
        let mut header = b"BM".to_vec();
        header.extend([54, 0, 54, 40].iter().flat_map(|n: &u32| n.to_le_bytes()));
        header.extend([20_000_u32, 20_000].iter().flat_map(|n| n.to_le_bytes()));
        header.extend([1_u16, 24].iter().flat_map(|n| n.to_le_bytes()));
        header.extend([0; 24]);
        assert_eq!(pixel_size(&header), Some((20_000, 20_000)));
        assert_eq!(rotated_png(&header, true), None);
    }

    #[test]
    fn rotated_png_swaps_the_sides_and_moves_the_corners() {
        // A 4 × 2 picture, red at its top-left pixel.
        let mut surface = raster_n32_premul((4, 2)).unwrap();
        surface.canvas().clear(SkColor::WHITE);
        let mut red = Paint::default();
        red.set_color(SkColor::RED);
        surface
            .canvas()
            .draw_rect(SkRect::from_xywh(0.0, 0.0, 1.0, 1.0), &red);
        let png = surface
            .image_snapshot()
            .encode(None, EncodedImageFormat::PNG, None)
            .unwrap()
            .as_bytes()
            .to_vec();
        let red_at = |bytes: &[u8]| {
            let image = SkImage::from_encoded(SkData::new_copy(bytes)).unwrap();
            let (width, height) = (image.width(), image.height());
            let mut surface = raster_n32_premul((width, height)).unwrap();
            surface.canvas().draw_image(&image, (0, 0), None);
            let info = ImageInfo::new(
                (width, height),
                ColorType::RGBA8888,
                AlphaType::Unpremul,
                None,
            );
            let mut pixels = vec![0u8; (width * height * 4) as usize];
            assert!(surface.read_pixels(&info, &mut pixels, width as usize * 4, (0, 0)));
            let at = pixels
                .chunks(4)
                .position(|pixel| pixel[0] > 200 && pixel[1] < 50)
                .unwrap() as i32;
            ((width, height), (at % width, at / width))
        };
        // Clockwise the top-left goes to the top-right; anticlockwise to the bottom-left.
        assert_eq!(red_at(&rotated_png(&png, true).unwrap()), ((2, 4), (1, 0)));
        assert_eq!(red_at(&rotated_png(&png, false).unwrap()), ((2, 4), (0, 3)));
    }

    #[test]
    fn overlay_image_draws_the_overlay_in_its_ink_inside_its_box() {
        let png = |side: i32, color: SkColor| {
            let mut surface = raster_n32_premul((side, side)).unwrap();
            surface.canvas().clear(color);
            surface
                .image_snapshot()
                .encode(None, EncodedImageFormat::PNG, None)
                .unwrap()
                .as_bytes()
                .to_vec()
        };
        let (base, mark) = (png(8, SkColor::TRANSPARENT), png(4, SkColor::WHITE));
        let red = Rgba::rgb8(255, 0, 0);
        let out = overlay_image(&base, 8, &mark, (0.5, 0.5), (0.5, 0.5), red).unwrap();
        let image = SkImage::from_encoded(SkData::new_copy(&out)).unwrap();
        let mut surface = raster_n32_premul((8, 8)).unwrap();
        surface.canvas().draw_image(&image, (0, 0), None);
        let info = ImageInfo::new((8, 8), ColorType::RGBA8888, AlphaType::Unpremul, None);
        let mut pixels = vec![0u8; 8 * 8 * 4];
        assert!(surface.read_pixels(&info, &mut pixels, 8 * 4, (0, 0)));
        let at = |x: usize, y: usize| &pixels[(y * 8 + x) * 4..(y * 8 + x) * 4 + 4];
        assert_eq!(at(4, 4), [255, 0, 0, 255]);
        assert_eq!(at(0, 0)[3], 0);
    }

    #[test]
    fn pixel_size_reads_an_encoded_picture_and_refuses_other_bytes() {
        let mut surface = raster_n32_premul((3, 2)).unwrap();
        let png = surface
            .image_snapshot()
            .encode(None, EncodedImageFormat::PNG, None)
            .unwrap();
        assert_eq!(pixel_size(png.as_bytes()), Some((3, 2)));
        assert_eq!(pixel_size(b"not a picture"), None);
    }

    #[test]
    fn an_svg_is_as_large_as_its_size_or_its_view_box() {
        let sized = br#"<svg xmlns="http://www.w3.org/2000/svg" width="400" height="300"/>"#;
        assert_eq!(pixel_size(sized), Some((400, 300)));
        let boxed = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 30 20"/>"#;
        assert_eq!(pixel_size(boxed), Some((30, 20)));
    }

    #[test]
    fn an_svg_without_a_view_box_scales_to_its_side() {
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><rect width="16" height="16"/></svg>"#;
        let image = rasterize_svg(svg, 64).unwrap();
        let mut surface = raster_n32_premul((64, 64)).unwrap();
        surface.canvas().draw_image(&image, (0, 0), None);
        let info = ImageInfo::new((64, 64), ColorType::RGBA8888, AlphaType::Unpremul, None);
        let mut pixels = vec![0u8; 64 * 64 * 4];
        assert!(surface.read_pixels(&info, &mut pixels, 64 * 4, (0, 0)));
        assert_eq!(pixels[(60 * 64 + 60) * 4 + 3], 255);
    }

    #[test]
    fn a_glyph_wider_than_the_grid_is_drawn_whole_at_its_own_size() {
        let wide = Symbol::SpeakerWave3Fill;
        let side = (10.0 * SYMBOL.grid * wide.grids_wide()) as i32;
        let mode = SymbolRenderingMode::Monochrome;
        let image = glyph_raster(wide, side as u32, SYMBOL.stroke, mode).unwrap();
        let mut surface = raster_n32_premul((side, side)).unwrap();
        surface.canvas().draw_image(&image, (0, 0), None);
        let info = ImageInfo::new((side, side), ColorType::RGBA8888, AlphaType::Unpremul, None);
        let mut pixels = vec![0u8; (side * side * 4) as usize];
        assert!(surface.read_pixels(&info, &mut pixels, (side * 4) as usize, (0, 0)));
        let inked = |x: i32| (0..side).any(|y| pixels[((y * side + x) * 4 + 3) as usize] > 127);
        // SF's speaker.wave.3.fill is 21 pt wide at 16 pt: 16.8 units of the grid, inside a box of 17.
        let ink: Vec<i32> = (0..side).filter(|&x| inked(x)).collect();
        assert_eq!((ink[0], ink[ink.len() - 1]), (1, 168));
    }

    #[test]
    fn a_screen_is_tinted_at_a_quarter_of_the_ink_and_a_stand_is_solid_at_any_stroke() {
        let side = (10.0 * SYMBOL.grid) as i32;
        let mode = SymbolRenderingMode::Monochrome;
        let image = glyph_raster(Symbol::Display, side as u32, SYMBOL.stroke * 0.3, mode).unwrap();
        let mut surface = raster_n32_premul((side, side)).unwrap();
        surface.canvas().draw_image(&image, (0, 0), None);
        let info = ImageInfo::new((side, side), ColorType::RGBA8888, AlphaType::Unpremul, None);
        let mut pixels = vec![0u8; (side * side * 4) as usize];
        assert!(surface.read_pixels(&info, &mut pixels, (side * 4) as usize, (0, 0)));
        let alpha = |x: i32, y: i32| pixels[((y * side + x) * 4 + 3) as usize];
        assert!((63..=64).contains(&alpha(80, 69)));
        assert_eq!((alpha(80, 127), alpha(80, 150)), (255, 0));
    }

    #[test]
    fn the_bands_of_a_joined_symbol_do_not_cancel_where_they_overlap() {
        let side = (10.0 * SYMBOL.grid) as i32;
        let mode = SymbolRenderingMode::Monochrome;
        let image = glyph_raster(Symbol::Network, side as u32, SYMBOL.stroke, mode).unwrap();
        let mut surface = raster_n32_premul((side, side)).unwrap();
        surface.canvas().draw_image(&image, (0, 0), None);
        let info = ImageInfo::new((side, side), ColorType::RGBA8888, AlphaType::Unpremul, None);
        let mut pixels = vec![0u8; (side * side * 4) as usize];
        assert!(surface.read_pixels(&info, &mut pixels, (side * 4) as usize, (0, 0)));
        // The end of a line of `network` under its ring: two bands deep, a hole by the even-odd rule.
        assert_eq!(pixels[((24 * side + 93) * 4 + 3) as usize], 255);
    }

    #[test]
    fn a_tile_draws_its_symbol_at_the_symbols_own_scale_about_the_tiles_centre() {
        let ink = |bytes: Bytes, side: i32| {
            let image = rasterize_svg(&bytes, side as u32).unwrap();
            let mut surface = raster_n32_premul((side, side)).unwrap();
            surface.canvas().draw_image(&image, (0, 0), None);
            let info = ImageInfo::new((side, side), ColorType::RGBA8888, AlphaType::Unpremul, None);
            let mut pixels = vec![0u8; (side * side * 4) as usize];
            assert!(surface.read_pixels(&info, &mut pixels, (side * 4) as usize, (0, 0)));
            let inked = |x: i32| (0..side).any(|y| pixels[((y * side + x) * 4 + 3) as usize] > 127);
            let columns: Vec<i32> = (0..side).filter(|&x| inked(x)).collect();
            (columns[0], columns[columns.len() - 1] + 1)
        };
        let mode = SymbolRenderingMode::Monochrome;
        let (left, right) = ink(source(Symbol::Gear, SYMBOL.fine_stroke, mode, None), 160);
        let (tile_left, tile_right) = ink(tile_source(Symbol::Gear, 20.0, 16.0), 200);
        let grown = (tile_right - tile_left) as f32 / (right - left) as f32;
        assert!((grown - Symbol::Gear.tile_scale()).abs() < 0.02, "{grown}");
        assert!((tile_left - (200 - tile_right)).abs() <= 1);
        let (left, right) = ink(source(Symbol::Wifi, SYMBOL.fine_stroke, mode, None), 160);
        assert_eq!(
            ink(tile_source(Symbol::Wifi, 20.0, 16.0), 200),
            (left + 20, right + 20)
        );
    }

    #[test]
    fn a_translucent_ink_is_no_darker_where_a_filled_part_lies_under_the_stroke() {
        let side = (10.0 * SYMBOL.grid) as i32;
        let mode = SymbolRenderingMode::Monochrome;
        let bytes = source(Symbol::DesktopComputer, SYMBOL.stroke, mode, None);
        let mut dom = svg::Dom::from_bytes(&bytes, FontMgr::empty()).unwrap();
        dom.set_container_size((side, side));
        let mut root = dom.root();
        root.set_width(svg::Length::new(side as f32, svg::LengthUnit::PX));
        root.set_height(svg::Length::new(side as f32, svg::LengthUnit::PX));
        root.set_color(SkColor::from_argb(128, 0, 0, 0));
        let mut surface = raster_n32_premul((side, side)).unwrap();
        dom.render(surface.canvas());
        let info = ImageInfo::new((side, side), ColorType::RGBA8888, AlphaType::Unpremul, None);
        let mut pixels = vec![0u8; (side * side * 4) as usize];
        assert!(surface.read_pixels(&info, &mut pixels, (side * 4) as usize, (0, 0)));
        let alpha = |x: i32, y: i32| pixels[((y * side + x) * 4 + 3) as usize];
        let (outline, chin_edge, stand_edge) = (alpha(80, 22), alpha(80, 101), alpha(68, 127));
        assert_eq!(
            (outline, chin_edge, stand_edge, alpha(80, 60)),
            (128, 128, 128, 32)
        );
    }

    #[test]
    fn the_pupil_of_an_eye_and_the_bar_of_a_folder_keep_their_size_at_every_weight() {
        for symbol in [Symbol::Eye, Symbol::Folder] {
            let svg = source(symbol, 2.0, SymbolRenderingMode::Monochrome, None);
            let outline = layer(subpaths(symbol.path())[0], symbol, 2.0, 0);
            assert!(String::from_utf8_lossy(&svg).contains(&outline));
        }
    }

    #[test]
    fn a_template_raster_keeps_its_proportions_in_its_square() {
        let wide = raster_n32_premul((22, 15)).unwrap().image_snapshot();
        assert_eq!(fitted(&wide, 44), (44, 30));
        let square = raster_n32_premul((16, 16)).unwrap().image_snapshot();
        assert_eq!(fitted(&square, 34), (34, 34));
    }
}
