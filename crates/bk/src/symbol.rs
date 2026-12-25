use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::SystemTime;

mod named;

pub use ctappearance::icon_style::IconStyle;
use ctdesign::{
    DIALOG_ALERT_CAUTION_BOTTOM, DIALOG_ALERT_CAUTION_RIM, DIALOG_ALERT_CAUTION_RIM_BOTTOM,
    DIALOG_ALERT_CAUTION_RIM_TOP, DIALOG_ALERT_CAUTION_TOP, Font, Rgba, SYMBOL, SYMBOL_HIERARCHY,
    SYMBOL_SCALE_SIZE, SYMBOL_WEIGHT_STROKE_LARGE, SYMBOL_WEIGHT_STROKE_MEDIUM,
    SYMBOL_WEIGHT_STROKE_SMALL, THUMBNAIL_PAGE,
};
use freya_components::image_viewer::ImageViewer;
use freya_components::svg_viewer::SvgViewer;
use freya_core::elements::image::{ImageHandle, SamplingMode};
use freya_core::prelude::*;
use freya_engine::prelude::{
    AlphaType, BlendMode, BlurStyle, Canvas as SkCanvas, ClipOp, ColorType, EncodedImageFormat,
    FontMgr, ImageInfo, MaskFilter, Paint, PaintStyle, ParagraphBuilder, ParagraphStyle,
    PathBuilder, RRect, SkColor, SkData, SkImage, SkRect, TextStyle, color_filters,
    raster_from_data, raster_n32_premul, svg,
};
use torin::prelude::Size;

use crate::color_picker::hex;
use crate::icon_document::{Appearance, IconDocument};
use crate::styles::{
    ControlState, ControlStyle, ImageStyle, Paints, ShapeStyle, StateValue, Theme, resolve,
};
use crate::transition::{ContentTransition, ContentTransitioned};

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
    BookClosedFill,
    Safari,
    StarCircleFill,
    ListBulletCircleFill,
    ArrowTriangleUpFill,
    ArrowTriangleDownFill,
    Globe,
    Appearance,
}

/// The kit's glyph for an SF Symbol's name: the one drawn from it, else one that says something close.
fn nearest(name: &str) -> Symbol {
    let drawn = |name: &str| {
        let mut all = Symbol::DRAWN.iter().copied();
        all.find(|symbol| symbol.system_name() == Some(name))
    };
    let close = || {
        Some(match name {
            "checkmark" => Symbol::Checkmark,
            "star" => Symbol::Star,
            "star.fill" => Symbol::StarFill,
            "questionmark" => Symbol::QuestionMark,
            "airplane.departure" => Symbol::PaperPlane,
            "arrow.right.and.line.vertical.and.arrow.left" => Symbol::Contract,
            "backward.end.fill" => Symbol::Backward,
            "book" | "book.pages" => Symbol::Bookmark,
            "button.horizontal" => Symbol::CapsuleOnRectangle,
            "chevron.backward" => Symbol::ChevronLeft,
            "chevron.forward" => Symbol::ChevronRight,
            "clock.arrow.circlepath" | "progress.indicator" => Symbol::Timer,
            "exclamationmark.bubble" | "ladybug" => Symbol::ExclamationMarkCircle,
            "forward.end" | "forward.end.fill" => Symbol::Forward,
            "globe" => Symbol::Network,
            "hand.wave" => Symbol::FaceSmiling,
            "list.bullet.rectangle" => Symbol::ListBullet,
            "macwindow.badge.plus" => Symbol::MacWindowOnRectangle,
            "paintpalette" => Symbol::CircleHalf,
            "rectangle.3.group" => Symbol::SquareGrid,
            "rectangle.bottomhalf.inset.filled" => Symbol::MenubarDockRectangle,
            "rectangle.topthird.inset.filled" => Symbol::MacWindow,
            "sidebar.leading" => Symbol::SidebarLeft,
            "text.justify.left" => Symbol::TextAlignLeft,
            "text.word.spacing" => Symbol::TextJustify,
            "textformat" => Symbol::TextFormatSize,
            _ => return None,
        })
    };
    drawn(name)
        .or_else(close)
        .or_else(|| drawn(name.strip_suffix(".fill")?))
        .unwrap_or(Symbol::Circle)
}

impl Symbol {
    fn glyph(self) -> Self {
        match self {
            Self::Named(name) if named::glyph(name).is_none() => nearest(name),
            drawn => drawn,
        }
    }

    fn path(self) -> &'static str {
        match self {
            Self::Named(name) => {
                named::glyph(name).map_or_else(|| nearest(name).path(), |glyph| glyph.path)
            }
            Self::MagnifyingGlass => {
                "M11.31 6.79A4.48 4.48 0 0 1 6.84 11.26A4.48 4.48 0 0 1 2.36 6.79A4.48 4.48 0 0 1 6.84 2.31A4.48 4.48 0 0 1 11.31 6.79ZM11.25 6.79A4.41 4.41 0 0 1 6.84 11.2A4.41 4.41 0 0 1 2.43 6.79A4.41 4.41 0 0 1 6.84 2.38A4.41 4.41 0 0 1 11.25 6.79ZM9.83 10.22L13.24 13.64M10.17 9.88L13.57 13.3M10.14 10.19L13.43 13.5"
            }
            Self::XMark => "M4 4l8 8M12 4l-8 8",
            Self::Folder => {
                "M4.57 2.75A1.22 1.22 0 0 1 5.48 3.15A2.22 2.22 0 0 0 7.12 3.88L13.41 3.89A1.18 1.18 0 0 1 14.59 5.07L14.59 12A1.18 1.18 0 0 1 13.41 13.18L2.58 13.18A1.18 1.18 0 0 1 1.4 12L1.4 3.93A1.18 1.18 0 0 1 2.58 2.75ZM3.19 5.84L12.8 5.84"
            }
            Self::ChevronDoubleRight => {
                "M3.33 3.33L7.34 8.18L3.33 13.04M9.88 3.33L13.9 8.18L9.88 13.04"
            }
            Self::Document => {
                "M3.2 3A1.2 1.2 0 0 1 4.4 1.8L8.13 1.8A0.54 0.54 0 0 1 8.52 1.96L12.55 5.99A0.54 0.54 0 0 1 12.71 6.38L12.71 12.99A1.2 1.2 0 0 1 11.51 14.19L4.4 14.19A1.2 1.2 0 0 1 3.2 12.99ZM7.93 1.8L7.93 5.98A0.64 0.64 0 0 0 8.57 6.62L12.71 6.62"
            }
            // The page filled, its folded corner a triangle of its own.
            Self::DocumentFill => {
                "M4.97 1.97L8.43 1.97L8.43 5.56A0.6 0.6 0 0 0 9.03 6.16L12.62 6.16L12.62 12.37A1.8 1.8 0 0 1 10.82 14.17L4.97 14.17A1.8 1.8 0 0 1 3.17 12.37L3.17 3.77A1.8 1.8 0 0 1 4.97 1.97ZM9.63 2.38L12.21 4.96L9.63 4.96Z"
            }
            Self::Accessibility => {
                "M14.34 7.97A6.37 6.37 0 0 1 7.97 14.34A6.37 6.37 0 0 1 1.61 7.97A6.37 6.37 0 0 1 7.97 1.61A6.37 6.37 0 0 1 14.34 7.97ZM13.27 7.97A5.29 5.29 0 0 0 7.97 2.68A5.29 5.29 0 0 0 2.68 7.97A5.29 5.29 0 0 0 7.97 13.27A5.29 5.29 0 0 0 13.27 7.97ZM8.77 4.65A0.79 0.79 0 0 1 7.97 5.44A0.79 0.79 0 0 1 7.18 4.65A0.79 0.79 0 0 1 7.97 3.86A0.79 0.79 0 0 1 8.77 4.65ZM7.08 5.72L8.87 5.72L8.87 8.85L7.08 8.85ZM5.05 6.31L5.16 5.61L8.03 6.08L7.92 6.78ZM5.46 5.96A0.35 0.35 0 0 1 5.1 6.31A0.35 0.35 0 0 1 4.75 5.96A0.35 0.35 0 0 1 5.1 5.61A0.35 0.35 0 0 1 5.46 5.96ZM7.18 8.28L7.87 8.45L7.06 11.74L6.36 11.57ZM7.07 11.66A0.36 0.36 0 0 1 6.71 12.02A0.36 0.36 0 0 1 6.35 11.66A0.36 0.36 0 0 1 6.71 11.3A0.36 0.36 0 0 1 7.07 11.66ZM10.79 5.61L10.9 6.31L8.03 6.78L7.92 6.08ZM11.2 5.96A0.35 0.35 0 0 1 10.84 6.31A0.35 0.35 0 0 1 10.49 5.96A0.35 0.35 0 0 1 10.84 5.61A0.35 0.35 0 0 1 11.2 5.96ZM8.08 8.45L8.77 8.28L9.59 11.57L8.89 11.74ZM9.6 11.66A0.36 0.36 0 0 1 9.24 12.02A0.36 0.36 0 0 1 8.88 11.66A0.36 0.36 0 0 1 9.24 11.3A0.36 0.36 0 0 1 9.6 11.66Z"
            }
            Self::Display => {
                "M1.05 2.97A0.77 0.77 0 0 1 1.82 2.2L14.17 2.2A0.77 0.77 0 0 1 14.94 2.97L14.94 10.8A0.77 0.77 0 0 1 14.17 11.57L1.82 11.57A0.77 0.77 0 0 1 1.05 10.8ZM6.55 11.57L9.45 11.57L9.45 13.79L10.01 13.79L5.99 13.79L6.55 13.79Z"
            }
            Self::MenubarDockRectangle => {
                "M1.1 4.61A1.9 1.9 0 0 1 3.01 2.71L12.92 2.71A1.9 1.9 0 0 1 14.83 4.61L14.83 11.3A1.9 1.9 0 0 1 12.92 13.2L3.01 13.2A1.9 1.9 0 0 1 1.1 11.3ZM3.76 10.2L12.17 10.2L12.17 11.23L3.76 11.23ZM1.1 4.74L14.83 4.74"
            }
            Self::Photo => {
                "M0.6 3.99A1.79 1.79 0 0 1 2.39 2.2L13.54 2.2A1.79 1.79 0 0 1 15.33 3.99L15.33 11.92A1.79 1.79 0 0 1 13.54 13.71L2.39 13.71A1.79 1.79 0 0 1 0.6 11.92ZM1.6 4.12A0.91 0.91 0 0 1 2.52 3.21L13.42 3.21A0.91 0.91 0 0 1 14.33 4.12L14.33 11.04L11.08 7.99A1.54 1.54 0 0 0 9.01 7.97L6.54 10.17A0.42 0.42 0 0 1 6.01 10.19L4.8 9.23A0.87 0.87 0 0 0 3.71 9.24L1.6 10.98ZM6.69 6.54A1.45 1.45 0 0 1 5.24 7.99A1.45 1.45 0 0 1 3.79 6.54A1.45 1.45 0 0 1 5.24 5.09A1.45 1.45 0 0 1 6.69 6.54Z"
            }
            Self::Flower => {
                "M8 0.63A2.35 3.24 0 0 1 10.36 3.87A2.35 3.24 0 0 1 8 7.11A2.35 3.24 0 0 1 5.64 3.87A2.35 3.24 0 0 1 8 0.63ZM8 1.41A1.58 2.46 0 0 0 6.42 3.87A1.58 2.46 0 0 0 8 6.33A1.58 2.46 0 0 0 9.59 3.87A1.58 2.46 0 0 0 8 1.41ZM13.21 2.79A2.35 3.24 45 0 1 12.59 6.74A2.35 3.24 45 0 1 8.63 7.37A2.35 3.24 45 0 1 9.26 3.41A2.35 3.24 45 0 1 13.21 2.79ZM12.66 3.34A1.58 2.46 45 0 0 9.8 3.96A1.58 2.46 45 0 0 9.18 6.82A1.58 2.46 45 0 0 12.04 6.2A1.58 2.46 45 0 0 12.66 3.34ZM15.36 8A2.35 3.24 90 0 1 12.13 10.36A2.35 3.24 90 0 1 8.89 8A2.35 3.24 90 0 1 12.13 5.64A2.35 3.24 90 0 1 15.36 8ZM14.59 8A1.58 2.46 90 0 0 12.13 6.42A1.58 2.46 90 0 0 9.66 8A1.58 2.46 90 0 0 12.13 9.59A1.58 2.46 90 0 0 14.59 8ZM13.21 13.21A2.35 3.24 135 0 1 9.26 12.59A2.35 3.24 135 0 1 8.63 8.63A2.35 3.24 135 0 1 12.59 9.26A2.35 3.24 135 0 1 13.21 13.21ZM12.66 12.66A1.58 2.46 135 0 0 12.04 9.8A1.58 2.46 135 0 0 9.18 9.18A1.58 2.46 135 0 0 9.8 12.04A1.58 2.46 135 0 0 12.66 12.66ZM8 15.36A2.35 3.24 0 0 1 5.64 12.13A2.35 3.24 0 0 1 8 8.89A2.35 3.24 0 0 1 10.36 12.13A2.35 3.24 0 0 1 8 15.36ZM8 14.59A1.58 2.46 0 0 0 9.59 12.13A1.58 2.46 0 0 0 8 9.66A1.58 2.46 0 0 0 6.42 12.13A1.58 2.46 0 0 0 8 14.59ZM2.79 13.21A2.35 3.24 45 0 1 3.41 9.26A2.35 3.24 45 0 1 7.37 8.63A2.35 3.24 45 0 1 6.74 12.59A2.35 3.24 45 0 1 2.79 13.21ZM3.34 12.66A1.58 2.46 45 0 0 6.2 12.04A1.58 2.46 45 0 0 6.82 9.18A1.58 2.46 45 0 0 3.96 9.8A1.58 2.46 45 0 0 3.34 12.66ZM0.63 8A2.35 3.24 90 0 1 3.87 5.64A2.35 3.24 90 0 1 7.11 8A2.35 3.24 90 0 1 3.87 10.36A2.35 3.24 90 0 1 0.63 8ZM1.41 8A1.58 2.46 90 0 0 3.87 9.59A1.58 2.46 90 0 0 6.33 8A1.58 2.46 90 0 0 3.87 6.42A1.58 2.46 90 0 0 1.41 8ZM2.79 2.79A2.35 3.24 135 0 1 6.74 3.41A2.35 3.24 135 0 1 7.37 7.37A2.35 3.24 135 0 1 3.41 6.74A2.35 3.24 135 0 1 2.79 2.79ZM3.34 3.34A1.58 2.46 135 0 0 3.96 6.2A1.58 2.46 135 0 0 6.82 6.82A1.58 2.46 135 0 0 6.2 3.96A1.58 2.46 135 0 0 3.34 3.34ZM8 6.08A1.93 1.93 0 0 1 9.93 8A1.93 1.93 0 0 1 8 9.93A1.93 1.93 0 0 1 6.08 8A1.93 1.93 0 0 1 8 6.08ZM8 6.84A1.16 1.16 0 0 0 6.84 8A1.16 1.16 0 0 0 8 9.15A1.16 1.16 0 0 0 9.15 8A1.16 1.16 0 0 0 8 6.84Z"
            }
            Self::Bed => {
                "M0.05 8.33A1.7 1.7 0 0 1 1.75 6.63L14.18 6.63A1.7 1.7 0 0 1 15.88 8.33L15.88 12.7A0.58 0.58 0 0 1 15.31 13.28L15.04 13.28A0.58 0.58 0 0 1 14.47 12.7L14.47 11.8L1.47 11.8L1.47 12.7A0.58 0.58 0 0 1 0.89 13.28L0.63 13.28A0.58 0.58 0 0 1 0.05 12.7ZM1.09 8.13L1.09 10.29A0.62 0.62 0 0 0 1.71 10.91L14.23 10.91A0.62 0.62 0 0 0 14.84 10.29L14.84 8.13A0.62 0.62 0 0 0 14.23 7.51L1.71 7.51A0.62 0.62 0 0 0 1.09 8.13ZM1.69 4.32A1.62 1.62 0 0 1 3.31 2.7L12.62 2.7A1.62 1.62 0 0 1 14.25 4.32L14.25 7.12L1.69 7.12ZM3.32 5.45L3.32 6.63L7.34 6.63L7.34 5.45A0.91 0.91 0 0 0 6.43 4.54L4.23 4.54A0.91 0.91 0 0 0 3.32 5.45ZM8.59 5.45L8.59 6.63L12.61 6.63L12.61 5.45A0.91 0.91 0 0 0 11.7 4.54L9.5 4.54A0.91 0.91 0 0 0 8.59 5.45Z"
            }
            Self::Person => {
                "M5.87 5.95A2.84 2.84 0 0 1 5.87 4.27A2.19 2.19 0 0 1 10.05 4.27A2.84 2.84 0 0 1 10.05 5.95A2.19 2.19 0 0 1 5.87 5.95ZM7.96 9.24A6.06 6.06 0 0 0 4.5 10.33A3.63 3.63 0 0 0 3.01 12.61A0.58 0.58 0 0 0 3.57 13.3L12.35 13.3A0.58 0.58 0 0 0 12.91 12.61A3.63 3.63 0 0 0 11.42 10.33A6.06 6.06 0 0 0 7.96 9.24Z"
            }
            Self::Briefcase => {
                "M7.45 7.85L8.52 7.85L8.52 9.77L7.45 9.77ZM1.25 5.81A1.19 1.19 0 0 1 2.44 4.62L13.53 4.62A1.19 1.19 0 0 1 14.72 5.81L14.72 12.32A1.19 1.19 0 0 1 13.53 13.51L2.44 13.51A1.19 1.19 0 0 1 1.25 12.32ZM1.25 6.53L1.25 6.93A1.49 1.49 0 0 0 2.74 8.42L13.23 8.42A1.49 1.49 0 0 0 14.72 6.93L14.72 6.53M1.25 8.42L14.72 8.42M5.34 4.62L5.34 3.42A1.02 1.02 0 0 1 6.37 2.4L9.6 2.4A1.02 1.02 0 0 1 10.62 3.42L10.62 4.62"
            }
            Self::Keyboard => {
                "M0.6 4.65A1.1 1.1 0 0 1 1.7 3.55L14.21 3.55A1.1 1.1 0 0 1 15.31 4.65L15.31 11.33A1.1 1.1 0 0 1 14.21 12.43L1.7 12.43A1.1 1.1 0 0 1 0.6 11.33ZM2.87 5.91L3 5.91L3 6.04L2.87 6.04ZM4.87 5.91L5 5.91L5 6.04L4.87 6.04ZM6.88 5.91L7.01 5.91L7.01 6.04L6.88 6.04ZM8.89 5.91L9.02 5.91L9.02 6.04L8.89 6.04ZM10.9 5.91L11.02 5.91L11.02 6.04L10.9 6.04ZM12.9 5.91L13.03 5.91L13.03 6.04L12.9 6.04ZM2.87 7.92L3 7.92L3 8.05L2.87 8.05ZM4.87 7.92L5 7.92L5 8.05L4.87 8.05ZM6.88 7.92L7.01 7.92L7.01 8.05L6.88 8.05ZM8.89 7.92L9.02 7.92L9.02 8.05L8.89 8.05ZM10.9 7.92L11.02 7.92L11.02 8.05L10.9 8.05ZM12.9 7.92L13.03 7.92L13.03 8.05L12.9 8.05ZM2.87 9.93L3 9.93L3 10.05L2.87 10.05ZM4.88 9.93L11.02 9.93L11.02 10.05L4.88 10.05ZM12.9 9.93L13.03 9.93L13.03 10.05L12.9 10.05Z"
            }
            Self::QuestionMark => {
                "M5.3 6.65a2.45 2.45 0 1 1 3.9 1.7c-.6.4-1.2.8-1.2 1.6V10.65M8 13.45h0"
            }
            Self::Printer => {
                "M3.91 8.27A0.54 0.54 0 0 1 4.45 7.73L11.46 7.73A0.54 0.54 0 0 1 12 8.27L12 13.67A0.54 0.54 0 0 1 11.46 14.21L4.45 14.21A0.54 0.54 0 0 1 3.91 13.67ZM12.04 5.77L11.96 5.96L11.77 6.04L11.57 5.96L11.49 5.77L11.57 5.57L11.77 5.49L11.96 5.57ZM3.91 12.35L2.58 12.35A1.18 1.18 0 0 1 1.4 11.17L1.4 5.02A1.18 1.18 0 0 1 2.58 3.84L13.33 3.84A1.18 1.18 0 0 1 14.51 5.02L14.51 11.17A1.18 1.18 0 0 1 13.33 12.35L12 12.35M3.87 3.84L3.87 2.81A1.06 1.06 0 0 1 4.93 1.75L10.98 1.75A1.06 1.06 0 0 1 12.04 2.81L12.04 3.84M5.93 9.87L9.99 9.87M5.93 12.05L9.99 12.05"
            }
            Self::Phone => {
                "M6.29 11.48A6.88 6.88 0 0 1 4.45 9.64L3.19 7.77A4.64 4.64 0 0 1 2.4 4.83L2.43 4.35A2.08 2.08 0 0 1 4.58 2.42L4.66 2.42A0.22 0.22 0 0 1 4.84 2.52L6.43 4.96A0.14 0.14 0 0 1 6.44 5.11L5.6 6.71A0.61 0.61 0 0 0 5.68 7.39L6.76 8.65A4.73 4.73 0 0 0 7.28 9.17L8.54 10.25A0.61 0.61 0 0 0 9.22 10.33L10.82 9.49A0.14 0.14 0 0 1 10.96 9.5L13.4 11.09A0.22 0.22 0 0 1 13.5 11.27L13.51 11.35A2.08 2.08 0 0 1 11.57 13.49L11.09 13.53A4.64 4.64 0 0 1 8.16 12.74Z"
            }
            Self::Iphone => {
                "M3.95 2.83A1.48 1.48 0 0 1 5.43 1.35L10.5 1.35A1.48 1.48 0 0 1 11.98 2.83L11.98 13.12A1.48 1.48 0 0 1 10.5 14.6L5.43 14.6A1.48 1.48 0 0 1 3.95 13.12ZM4.95 2.83A0.48 0.48 0 0 1 5.43 2.35L10.5 2.35A0.48 0.48 0 0 1 10.98 2.83L10.98 13.1A0.48 0.48 0 0 1 10.5 13.58L5.43 13.58A0.48 0.48 0 0 1 4.95 13.1ZM7.21 3.68A0.44 0.44 0 0 1 6.77 3.24A0.44 0.44 0 0 1 7.21 2.8L8.73 2.8A0.44 0.44 0 0 1 9.17 3.24A0.44 0.44 0 0 1 8.73 3.68ZM6.66 13.11A0.29 0.29 0 0 1 6.37 12.82A0.29 0.29 0 0 1 6.66 12.53L9.27 12.53A0.29 0.29 0 0 1 9.57 12.82A0.29 0.29 0 0 1 9.27 13.11Z"
            }
            Self::SquareOnSquare => {
                "M4.94 7.35A2.2 2.2 0 0 1 7.14 5.15L11.7 5.15A2.2 2.2 0 0 1 13.9 7.35L13.9 11.79A2.2 2.2 0 0 1 11.7 13.99L7.14 13.99A2.2 2.2 0 0 1 4.94 11.79ZM10.75 5.15L10.75 4.25A2.2 2.2 0 0 0 8.55 2.05L3.99 2.05A2.2 2.2 0 0 0 1.79 4.25L1.79 8.69A2.2 2.2 0 0 0 3.99 10.89L4.94 10.89"
            }
            Self::Wifi => {
                "M6.44 11.34A2.12 2.12 0 0 1 9.48 11.34L8.39 12.34A0.63 0.63 0 0 1 7.54 12.34ZM4.22 8.37A6.02 6.02 0 0 1 11.71 8.37A0.48 0.48 0 0 1 11.78 9.04A0.48 0.48 0 0 1 11.1 9.11A4.85 4.85 0 0 0 4.82 9.11A0.48 0.48 0 0 1 4.15 9.04A0.48 0.48 0 0 1 4.22 8.37ZM1.62 5.87A9.41 9.41 0 0 1 14.31 5.87A0.42 0.42 0 0 1 14.34 6.47A0.42 0.42 0 0 1 13.74 6.5A8.63 8.63 0 0 0 2.19 6.5A0.42 0.42 0 0 1 1.59 6.47A0.42 0.42 0 0 1 1.62 5.87Z"
            }
            // Every stroke twice, a tenth of a point apart: the mark's line is heavier than a symbol's.
            Self::Bluetooth => {
                "M7.71 1.94L7.71 14.16M7.79 1.94L7.79 14.16M7.82 1.94L11.42 4.94L11.42 5.19L4.5 10.73M7.9 1.94L11.5 4.94L11.5 5.19L4.58 10.73M7.82 14.16L11.42 11.16L11.42 10.91L4.5 5.37M7.9 14.16L11.5 11.16L11.5 10.91L4.58 5.37"
            }
            Self::Network | Self::Bonjour => {
                "M14.34 7.97A6.37 6.37 0 0 1 7.97 14.34A6.37 6.37 0 0 1 1.61 7.97A6.37 6.37 0 0 1 7.97 1.61A6.37 6.37 0 0 1 14.34 7.97ZM13.49 7.97A5.52 5.52 0 0 0 7.97 2.46A5.52 5.52 0 0 0 2.46 7.97A5.52 5.52 0 0 0 7.97 13.49A5.52 5.52 0 0 0 13.49 7.97ZM5.2 13.52A10.54 10.54 0 0 1 8.21 1.77L8.69 2.33A9.81 9.81 0 0 0 5.88 13.26ZM9.26 13.91A10.52 10.52 0 0 1 9.11 2.01L9.72 2.41A9.79 9.79 0 0 0 9.86 13.49ZM13.73 6.07A8.1 8.1 0 0 1 2.57 5.22L3.12 4.73A7.37 7.37 0 0 0 13.27 5.5ZM13.96 9.68A9.18 9.18 0 0 1 1.77 8.44L2.31 7.95A8.45 8.45 0 0 0 13.53 9.09ZM9.74 7.57A5.17 5.17 0 0 1 9.95 2.29L10.57 2.69A4.44 4.44 0 0 0 10.38 7.22ZM9.71 7.51L10.41 7.28A7.44 7.44 0 0 0 13.14 10.96L12.72 11.55A8.17 8.17 0 0 1 9.71 7.51ZM6.29 6.81A0.96 0.96 0 0 1 5.33 7.77A0.96 0.96 0 0 1 4.37 6.81A0.96 0.96 0 0 1 5.33 5.85A0.96 0.96 0 0 1 6.29 6.81ZM11.02 7.39A0.96 0.96 0 0 1 10.06 8.35A0.96 0.96 0 0 1 9.1 7.39A0.96 0.96 0 0 1 10.06 6.43A0.96 0.96 0 0 1 11.02 7.39ZM9.19 11.07A0.96 0.96 0 0 1 8.23 12.03A0.96 0.96 0 0 1 7.27 11.07A0.96 0.96 0 0 1 8.23 10.11A0.96 0.96 0 0 1 9.19 11.07Z"
            }
            // No public symbol: drawn from the numbers of System Settings' tile, a unit of the grid a pixel of it.
            Self::Vpn => {
                "M13.43 5.91A5.43 5.43 0 0 1 8 11.34A5.43 5.43 0 0 1 2.57 5.91A5.43 5.43 0 0 1 8 0.48A5.43 5.43 0 0 1 13.43 5.91ZM12.59 5.91A4.59 4.59 0 0 0 8 1.32A4.59 4.59 0 0 0 3.41 5.91A4.59 4.59 0 0 0 8 10.5A4.59 4.59 0 0 0 12.59 5.91ZM5.65 10.55A8.94 8.94 0 0 1 8.17 0.71L8.52 1.11A8.41 8.41 0 0 0 6.14 10.36ZM9.1 10.9A8.93 8.93 0 0 1 8.97 0.9L9.41 1.19A8.39 8.39 0 0 0 9.53 10.59ZM12.83 4.29A6.86 6.86 0 0 1 3.47 3.57L3.86 3.22A6.33 6.33 0 0 0 12.5 3.87ZM13 7.38A7.78 7.78 0 0 1 2.8 6.35L3.19 5.99A7.25 7.25 0 0 0 12.7 6.95ZM9.55 5.54A4.36 4.36 0 0 1 9.69 1.14L10.14 1.43A3.83 3.83 0 0 0 10.01 5.29ZM9.53 5.5L10.03 5.33A6.39 6.39 0 0 0 12.33 8.46L12.02 8.89A6.92 6.92 0 0 1 9.53 5.5ZM6.57 4.92A0.83 0.83 0 0 1 5.74 5.74A0.83 0.83 0 0 1 4.91 4.92A0.83 0.83 0 0 1 5.74 4.09A0.83 0.83 0 0 1 6.57 4.92ZM10.61 5.42A0.83 0.83 0 0 1 9.78 6.24A0.83 0.83 0 0 1 8.95 5.42A0.83 0.83 0 0 1 9.78 4.59A0.83 0.83 0 0 1 10.61 5.42ZM9.04 8.55A0.83 0.83 0 0 1 8.22 9.38A0.83 0.83 0 0 1 7.39 8.55A0.83 0.83 0 0 1 8.22 7.72A0.83 0.83 0 0 1 9.04 8.55ZM7.43 10.92L8.57 10.92L8.57 14.15L7.43 14.15ZM2.47 14.65A0.5 0.5 0 0 1 1.98 14.15A0.5 0.5 0 0 1 2.47 13.66L13.53 13.66A0.5 0.5 0 0 1 14.02 14.15A0.5 0.5 0 0 1 13.53 14.65ZM9.49 14.15A1.49 1.49 0 0 1 8 15.64A1.49 1.49 0 0 1 6.51 14.15A1.49 1.49 0 0 1 8 12.67A1.49 1.49 0 0 1 9.49 14.15Z"
            }
            Self::Lock => {
                "M4.22 8.12A0.82 0.82 0 0 1 5.04 7.3L10.9 7.3A0.82 0.82 0 0 1 11.72 8.12L11.72 12.81A0.82 0.82 0 0 1 10.9 13.63L5.04 13.63A0.82 0.82 0 0 1 4.22 12.81ZM5.32 7.3L5.32 4.98A2.65 2.65 0 0 1 7.97 2.33A2.65 2.65 0 0 1 10.61 4.98L10.61 7.3"
            }
            Self::Bolt => {
                "M9.42 1.2A0.47 0.47 0 0 1 10.01 1.09A0.47 0.47 0 0 1 10.22 1.66L8.37 6.68A0.1 0.1 0 0 0 8.47 6.82L11.88 6.82A0.44 0.44 0 0 1 12.22 7.53L6.39 14.82A0.47 0.47 0 0 1 5.8 14.93A0.47 0.47 0 0 1 5.59 14.37L7.44 9.34A0.1 0.1 0 0 0 7.35 9.2L3.94 9.21A0.44 0.44 0 0 1 3.59 8.49Z"
            }
            Self::Battery => {
                "M-1.25 6.71A2.96 2.96 0 0 1 1.71 3.75L12.28 3.75A2.96 2.96 0 0 1 15.24 6.71L15.24 9.26A2.96 2.96 0 0 1 12.28 12.22L1.71 12.22A2.96 2.96 0 0 1 -1.25 9.26ZM16.09 6.3A1.8 1.8 0 0 1 16.09 9.67Z"
            }
            Self::EllipsisCircle => {
                "M14.34 7.97A6.37 6.37 0 0 1 7.97 14.34A6.37 6.37 0 0 1 1.61 7.97A6.37 6.37 0 0 1 7.97 1.61A6.37 6.37 0 0 1 14.34 7.97ZM13.27 7.97A5.3 5.3 0 0 0 7.97 2.68A5.3 5.3 0 0 0 2.68 7.97A5.3 5.3 0 0 0 7.97 13.27A5.3 5.3 0 0 0 13.27 7.97ZM5.94 7.97A0.89 0.89 0 0 1 5.06 8.86A0.89 0.89 0 0 1 4.17 7.97A0.89 0.89 0 0 1 5.06 7.09A0.89 0.89 0 0 1 5.94 7.97ZM8.86 7.97A0.89 0.89 0 0 1 7.97 8.86A0.89 0.89 0 0 1 7.09 7.97A0.89 0.89 0 0 1 7.97 7.09A0.89 0.89 0 0 1 8.86 7.97ZM11.78 7.97A0.89 0.89 0 0 1 10.89 8.86A0.89 0.89 0 0 1 10.01 7.97A0.89 0.89 0 0 1 10.89 7.09A0.89 0.89 0 0 1 11.78 7.97Z"
            }
            Self::Bell => {
                "M8 1.96A1.37 1.37 0 0 0 6.64 3.1A0.3 0.3 0 0 1 6.46 3.33A3.04 3.04 0 0 0 4.82 4.94A4.89 4.89 0 0 0 4.43 6.56L4.34 7.95A4.15 4.15 0 0 1 2.72 10.97A0.39 0.39 0 0 0 2.96 11.67L13.04 11.67A0.39 0.39 0 0 0 13.27 10.97A4.15 4.15 0 0 1 11.66 7.95L11.57 6.56A4.89 4.89 0 0 0 11.17 4.94A3.04 3.04 0 0 0 9.53 3.33A0.3 0.3 0 0 1 9.35 3.1A1.37 1.37 0 0 0 8 1.96ZM6.18 11.67L6.18 12.14A1.81 1.81 0 0 0 8 13.96A1.81 1.81 0 0 0 9.81 12.14L9.81 11.67"
            }
            Self::Moon | Self::MoonFill => {
                "M5.94 2.22A6.05 6.05 0 1 0 13.75 10.32A6 6 0 0 1 5.94 2.22Z"
            }
            Self::Plus => "M8 3.5v9M3.5 8h9",
            Self::Minus => "M3.5 8h9",
            Self::Square => {
                "M2.78 5.29A2.4 2.4 0 0 1 5.18 2.89L10.59 2.89A2.4 2.4 0 0 1 12.99 5.29L12.99 10.95A2.4 2.4 0 0 1 10.59 13.35L5.18 13.35A2.4 2.4 0 0 1 2.78 10.95Z"
            }
            Self::Circle => {
                "M14.33 7.97A6.35 6.35 0 0 1 7.97 14.33A6.35 6.35 0 0 1 1.62 7.97A6.35 6.35 0 0 1 7.97 1.62A6.35 6.35 0 0 1 14.33 7.97ZM13.27 7.97A5.29 5.29 0 0 0 7.97 2.68A5.29 5.29 0 0 0 2.68 7.97A5.29 5.29 0 0 0 7.97 13.27A5.29 5.29 0 0 0 13.27 7.97Z"
            }
            Self::CircleFill => "M14.14 8.13A6.27 6.27 0 0 1 1.6 8.13A6.27 6.27 0 0 1 14.14 8.13",
            Self::CapsuleOnRectangle => {
                "M12 5.2L12 3.39A1.23 1.23 0 0 0 10.77 2.16L1.79 2.16A1.23 1.23 0 0 0 0.55 3.39L0.55 9.68A1.23 1.23 0 0 0 1.79 10.91L3.26 10.91M3.33 9.3A4.29 4.29 0 0 1 7.61 5.02L11.09 5.02A4.29 4.29 0 0 1 15.38 9.3L15.38 9.54A4.29 4.29 0 0 1 11.09 13.82L7.61 13.82A4.29 4.29 0 0 1 3.33 9.54Z"
            }
            // The rectangle stops short of the capsule: the gap keeps them apart once filled.
            Self::CapsuleOnRectangleFill => {
                "M0.67 3.8A1.97 1.97 0 0 1 2.64 1.83L9.08 1.83A1.85 1.85 0 0 1 10.93 3.69L10.93 5.54L3.59 5.54L3.59 9.12L2.12 9.12A1.46 1.46 0 0 1 0.67 7.67ZM5.07 10.3A3.29 3.29 0 0 1 8.36 7.01L12.03 7.01A3.29 3.29 0 0 1 15.33 10.3L15.33 10.3A3.29 3.29 0 0 1 12.03 13.59L8.36 13.59A3.29 3.29 0 0 1 5.07 10.3Z"
            }
            Self::Ellipsis => {
                "M4.51 8A1.17 1.17 0 0 1 3.35 9.16A1.17 1.17 0 0 1 2.18 8A1.17 1.17 0 0 1 3.35 6.83A1.17 1.17 0 0 1 4.51 8ZM9.16 8A1.17 1.17 0 0 1 7.99 9.16A1.17 1.17 0 0 1 6.82 8A1.17 1.17 0 0 1 7.99 6.83A1.17 1.17 0 0 1 9.16 8ZM13.8 8A1.17 1.17 0 0 1 12.63 9.16A1.17 1.17 0 0 1 11.47 8A1.17 1.17 0 0 1 12.63 6.83A1.17 1.17 0 0 1 13.8 8Z"
            }
            Self::ChevronUpDown => "M5.05 7.47l3.2-3.6 3.2 3.6M5.05 10.03l3.2 3.6 3.2-3.6",
            Self::ChevronRight => "M5.5 3l5 5-5 5",
            Self::ChevronLeft => "M10.5 3L5.5 8l5 5",
            Self::ChevronUp => "M3 10.5l5-5 5 5",
            Self::ChevronDown => "M3 5.5l5 5 5-5",
            Self::CircleHalf => {
                "M14.34 7.97A6.37 6.37 0 0 1 7.97 14.34A6.37 6.37 0 0 1 1.61 7.97A6.37 6.37 0 0 1 7.97 1.61A6.37 6.37 0 0 1 14.34 7.97ZM8 2.67A5.3 5.3 0 0 1 13.27 7.97A5.3 5.3 0 0 1 8 13.27Z"
            }
            Self::Appearance => {
                "M14.34 7.97A6.37 6.37 0 0 1 7.97 14.34A6.37 6.37 0 0 1 1.61 7.97A6.37 6.37 0 0 1 7.97 1.61A6.37 6.37 0 0 1 14.34 7.97ZM8 2.67A5.3 5.3 0 0 1 13.27 7.97A5.3 5.3 0 0 1 8 13.27ZM10.48 7.97A2.48 2.48 0 0 1 8 10.45A2.48 2.48 0 0 1 5.52 7.97A2.48 2.48 0 0 1 8 5.49A2.48 2.48 0 0 1 10.48 7.97Z"
            }
            Self::Play => {
                "M3.96 4.21A1.1 1.1 0 0 1 5.63 3.26L12.38 7.27A1.1 1.1 0 0 1 12.38 9.16L5.63 13.16A1.1 1.1 0 0 1 3.96 12.22Z"
            }
            Self::TriangleLeft => "M11 4.5v7L5 8z",
            Self::TriangleRight => "M5 4.5v7l6-3.5z",
            Self::TriangleUp => "M4.5 11h7L8 5z",
            Self::TriangleDown => "M4.5 5h7L8 11z",
            Self::DiamondFill => "M8 3.5l4.5 4.5L8 12.5L3.5 8z",
            Self::Dot => "M8 4.5a3.5 3.5 0 1 0 0 7 3.5 3.5 0 1 0 0-7z",
            Self::Pause => {
                "M4.15 3.6A0.8 0.8 0 0 1 4.95 2.8L6.42 2.8A0.8 0.8 0 0 1 7.22 3.6L7.22 12.33A0.8 0.8 0 0 1 6.42 13.13L4.95 13.13A0.8 0.8 0 0 1 4.15 12.33ZM8.7 3.6A0.8 0.8 0 0 1 9.5 2.8L10.97 2.8A0.8 0.8 0 0 1 11.77 3.6L11.77 12.33A0.8 0.8 0 0 1 10.97 13.13L9.5 13.13A0.8 0.8 0 0 1 8.7 12.33Z"
            }
            Self::ChevronLeftForwardSlashChevronRight => {
                "M3.63 4.44L0.71 8.21L3.63 11.97M12.37 4.44L15.29 8.21L12.37 11.97M9.46 3.51L6.54 12.91"
            }
            Self::Shuffle => {
                "M1.29 5.27A0.51 0.51 0 0 1 0.77 4.76A0.51 0.51 0 0 1 1.29 4.24L2.81 4.24A2.85 2.85 0 0 1 4.97 5.24L9.09 10.02A1.94 1.94 0 0 0 10.56 10.69L12.53 10.69L12.53 11.72L10.56 11.72A2.96 2.96 0 0 1 8.31 10.69L4.2 5.9A1.83 1.83 0 0 0 2.81 5.27ZM11.89 2.7A0.41 0.41 0 0 1 12.57 2.39L15.14 4.55A0.16 0.16 0 0 1 15.14 4.79L12.57 6.95A0.41 0.41 0 0 1 11.89 6.63ZM1.29 10.66L2.81 10.66A1.83 1.83 0 0 0 4.2 10.02L8.31 5.24A2.96 2.96 0 0 1 10.56 4.21L12.53 4.21L12.53 5.23L10.56 5.23A1.94 1.94 0 0 0 9.09 5.91L4.97 10.69A2.85 2.85 0 0 1 2.81 11.68L1.29 11.68A0.51 0.51 0 0 1 0.77 11.17A0.51 0.51 0 0 1 1.29 10.66ZM11.89 13.22L11.89 9.29A0.41 0.41 0 0 1 12.57 8.98L15.14 11.14A0.16 0.16 0 0 1 15.14 11.38L12.57 13.54A0.41 0.41 0 0 1 11.89 13.22Z"
            }
            Self::Backward => {
                "M7.57 4.56A0.99 0.99 0 0 0 6.05 3.72L0.66 7.17A0.99 0.99 0 0 0 0.66 8.83L6.05 12.28A0.99 0.99 0 0 0 7.57 11.44ZM15.79 4.56A0.99 0.99 0 0 0 14.27 3.72L8.88 7.17A0.99 0.99 0 0 0 8.88 8.83L14.27 12.28A0.99 0.99 0 0 0 15.79 11.44Z"
            }
            Self::Forward => {
                "M0.21 4.56A0.99 0.99 0 0 1 1.73 3.72L7.12 7.17A0.99 0.99 0 0 1 7.12 8.83L1.73 12.28A0.99 0.99 0 0 1 0.21 11.44ZM8.43 4.56A0.99 0.99 0 0 1 9.95 3.72L15.34 7.17A0.99 0.99 0 0 1 15.34 8.83L9.95 12.28A0.99 0.99 0 0 1 8.43 11.44Z"
            }
            Self::ListBullet => {
                "M5.27 4.19L13.78 4.19M5.27 7.96L13.78 7.96M5.27 11.74L13.78 11.74M2.79 4.19L2.7 4.4L2.49 4.49L2.28 4.4L2.19 4.19L2.28 3.98L2.49 3.89L2.7 3.98ZM2.79 7.97L2.7 8.18L2.49 8.26L2.28 8.18L2.19 7.97L2.28 7.75L2.49 7.67L2.7 7.75ZM2.79 11.74L2.7 11.95L2.49 12.04L2.28 11.95L2.19 11.74L2.28 11.53L2.49 11.44L2.7 11.53Z"
            }
            Self::SquareGrid => {
                "M2.2 3.3A1.1 1.1 0 0 1 3.3 2.2L6.33 2.2A1.1 1.1 0 0 1 7.43 3.3L7.43 6.33A1.1 1.1 0 0 1 6.33 7.43L3.3 7.43A1.1 1.1 0 0 1 2.2 6.33ZM3.11 3.36A0.25 0.25 0 0 1 3.36 3.11L6.27 3.11A0.25 0.25 0 0 1 6.52 3.36L6.52 6.27A0.25 0.25 0 0 1 6.27 6.52L3.36 6.52A0.25 0.25 0 0 1 3.11 6.27ZM2.2 9.57A1.1 1.1 0 0 1 3.3 8.47L6.33 8.47A1.1 1.1 0 0 1 7.43 9.57L7.43 12.6A1.1 1.1 0 0 1 6.33 13.71L3.3 13.71A1.1 1.1 0 0 1 2.2 12.6ZM3.11 9.63A0.25 0.25 0 0 1 3.36 9.38L6.27 9.38A0.25 0.25 0 0 1 6.52 9.63L6.52 12.54A0.25 0.25 0 0 1 6.27 12.8L3.36 12.8A0.25 0.25 0 0 1 3.11 12.54ZM8.47 3.3A1.1 1.1 0 0 1 9.57 2.2L12.6 2.2A1.1 1.1 0 0 1 13.7 3.3L13.7 6.33A1.1 1.1 0 0 1 12.6 7.43L9.57 7.43A1.1 1.1 0 0 1 8.47 6.33ZM9.38 3.36A0.25 0.25 0 0 1 9.63 3.11L12.54 3.11A0.25 0.25 0 0 1 12.79 3.36L12.79 6.27A0.25 0.25 0 0 1 12.54 6.52L9.63 6.52A0.25 0.25 0 0 1 9.38 6.27ZM8.47 9.57A1.1 1.1 0 0 1 9.57 8.47L12.6 8.47A1.1 1.1 0 0 1 13.7 9.57L13.7 12.6A1.1 1.1 0 0 1 12.6 13.71L9.57 13.71A1.1 1.1 0 0 1 8.47 12.6ZM9.38 9.63A0.25 0.25 0 0 1 9.63 9.38L12.54 9.38A0.25 0.25 0 0 1 12.79 9.63L12.79 12.54A0.25 0.25 0 0 1 12.54 12.8L9.63 12.8A0.25 0.25 0 0 1 9.38 12.54Z"
            }
            Self::SquareGrid3x3 => {
                "M2.35 1.75L4.05 1.75A0.6 0.6 0 0 1 4.65 2.35L4.65 4.05A0.6 0.6 0 0 1 4.05 4.65L2.35 4.65A0.6 0.6 0 0 1 1.75 4.05L1.75 2.35A0.6 0.6 0 0 1 2.35 1.75ZM7.15 1.75L8.85 1.75A0.6 0.6 0 0 1 9.45 2.35L9.45 4.05A0.6 0.6 0 0 1 8.85 4.65L7.15 4.65A0.6 0.6 0 0 1 6.55 4.05L6.55 2.35A0.6 0.6 0 0 1 7.15 1.75ZM11.95 1.75L13.65 1.75A0.6 0.6 0 0 1 14.25 2.35L14.25 4.05A0.6 0.6 0 0 1 13.65 4.65L11.95 4.65A0.6 0.6 0 0 1 11.35 4.05L11.35 2.35A0.6 0.6 0 0 1 11.95 1.75ZM2.35 6.55L4.05 6.55A0.6 0.6 0 0 1 4.65 7.15L4.65 8.85A0.6 0.6 0 0 1 4.05 9.45L2.35 9.45A0.6 0.6 0 0 1 1.75 8.85L1.75 7.15A0.6 0.6 0 0 1 2.35 6.55ZM7.15 6.55L8.85 6.55A0.6 0.6 0 0 1 9.45 7.15L9.45 8.85A0.6 0.6 0 0 1 8.85 9.45L7.15 9.45A0.6 0.6 0 0 1 6.55 8.85L6.55 7.15A0.6 0.6 0 0 1 7.15 6.55ZM11.95 6.55L13.65 6.55A0.6 0.6 0 0 1 14.25 7.15L14.25 8.85A0.6 0.6 0 0 1 13.65 9.45L11.95 9.45A0.6 0.6 0 0 1 11.35 8.85L11.35 7.15A0.6 0.6 0 0 1 11.95 6.55ZM2.35 11.35L4.05 11.35A0.6 0.6 0 0 1 4.65 11.95L4.65 13.65A0.6 0.6 0 0 1 4.05 14.25L2.35 14.25A0.6 0.6 0 0 1 1.75 13.65L1.75 11.95A0.6 0.6 0 0 1 2.35 11.35ZM7.15 11.35L8.85 11.35A0.6 0.6 0 0 1 9.45 11.95L9.45 13.65A0.6 0.6 0 0 1 8.85 14.25L7.15 14.25A0.6 0.6 0 0 1 6.55 13.65L6.55 11.95A0.6 0.6 0 0 1 7.15 11.35ZM11.95 11.35L13.65 11.35A0.6 0.6 0 0 1 14.25 11.95L14.25 13.65A0.6 0.6 0 0 1 13.65 14.25L11.95 14.25A0.6 0.6 0 0 1 11.35 13.65L11.35 11.95A0.6 0.6 0 0 1 11.95 11.35Z"
            }
            Self::SquareGrid3x1BelowLineGrid1x2 => {
                "M1.75 1.89L14.23 1.89M1.75 4.7A0.6 0.6 0 0 1 2.35 4.1L3.96 4.1A0.6 0.6 0 0 1 4.56 4.7L4.56 6.3A0.6 0.6 0 0 1 3.96 6.9L2.35 6.9A0.6 0.6 0 0 1 1.75 6.3ZM6.6 4.7A0.6 0.6 0 0 1 7.2 4.1L8.79 4.1A0.6 0.6 0 0 1 9.39 4.7L9.39 6.3A0.6 0.6 0 0 1 8.79 6.9L7.2 6.9A0.6 0.6 0 0 1 6.6 6.3ZM11.43 4.7A0.6 0.6 0 0 1 12.03 4.1L13.62 4.1A0.6 0.6 0 0 1 14.22 4.7L14.22 6.3A0.6 0.6 0 0 1 13.62 6.9L12.03 6.9A0.6 0.6 0 0 1 11.43 6.3ZM1.75 9.06L14.23 9.06M1.75 11.88A0.6 0.6 0 0 1 2.35 11.28L3.96 11.28A0.6 0.6 0 0 1 4.56 11.88L4.56 13.48A0.6 0.6 0 0 1 3.96 14.08L2.35 14.08A0.6 0.6 0 0 1 1.75 13.48ZM6.6 11.88A0.6 0.6 0 0 1 7.2 11.28L8.79 11.28A0.6 0.6 0 0 1 9.39 11.88L9.39 13.48A0.6 0.6 0 0 1 8.79 14.08L7.2 14.08A0.6 0.6 0 0 1 6.6 13.48ZM11.43 11.88A0.6 0.6 0 0 1 12.03 11.28L13.62 11.28A0.6 0.6 0 0 1 14.22 11.88L14.22 13.48A0.6 0.6 0 0 1 13.62 14.08L12.03 14.08A0.6 0.6 0 0 1 11.43 13.48Z"
            }
            Self::SlidersVertical => {
                "M4.04 3.14L4.04 7.19M4.04 10.59L4.04 13.14M2.84 8.39A1.2 1.2 0 0 1 4.04 7.19L4.04 7.19A1.2 1.2 0 0 1 5.24 8.39L5.24 9.39A1.2 1.2 0 0 1 4.04 10.59L4.04 10.59A1.2 1.2 0 0 1 2.84 9.39ZM7.86 3.14L7.86 5.44M7.86 8.84L7.86 13.14M6.66 6.64A1.2 1.2 0 0 1 7.86 5.44L7.86 5.44A1.2 1.2 0 0 1 9.06 6.64L9.06 7.64A1.2 1.2 0 0 1 7.86 8.84L7.86 8.84A1.2 1.2 0 0 1 6.66 7.64ZM11.69 3.14L11.69 6.94M11.69 10.34L11.69 13.14M10.49 8.14A1.2 1.2 0 0 1 11.69 6.94L11.69 6.94A1.2 1.2 0 0 1 12.89 8.14L12.89 9.14A1.2 1.2 0 0 1 11.69 10.34L11.69 10.34A1.2 1.2 0 0 1 10.49 9.14Z"
            }
            Self::SidebarLeft => {
                "M0.6 5.44A2.4 2.4 0 0 1 3 3.04L12.5 3.04A2.4 2.4 0 0 1 14.9 5.44L14.9 10.96A2.4 2.4 0 0 1 12.5 13.36L3 13.36A2.4 2.4 0 0 1 0.6 10.96ZM6.05 3.04L6.05 13.36M2.45 6.1L4.05 6.1M2.45 8.2L4.05 8.2M2.45 10.3L4.05 10.3"
            }
            Self::RectangleSplit3x1 => {
                "M0.6 5.44A2.4 2.4 0 0 1 3 3.04L12.5 3.04A2.4 2.4 0 0 1 14.9 5.44L14.9 10.96A2.4 2.4 0 0 1 12.5 13.36L3 13.36A2.4 2.4 0 0 1 0.6 10.96ZM5.37 3.04L5.37 13.36M10.13 3.04L10.13 13.36"
            }
            Self::House => {
                "M6.65 9.88L9.27 9.88L9.27 14.04L6.65 14.04ZM12.53 3.31L13.1 3.31L13.1 5.5L12.53 5.5ZM1.08 7.58L7.44 2.22A0.87 0.87 0 0 1 8.56 2.22L14.92 7.58M2.83 6.1L2.83 13.3A0.73 0.73 0 0 0 3.56 14.04L12.36 14.04A0.73 0.73 0 0 0 13.1 13.3L13.1 6.1"
            }
            Self::Tv => {
                "M0.65 3.16A0.91 0.91 0 0 1 1.56 2.25L14.39 2.25A0.91 0.91 0 0 1 15.3 3.16L15.3 10.72A0.91 0.91 0 0 1 14.39 11.63L1.56 11.63A0.91 0.91 0 0 1 0.65 10.72ZM4.85 13.74L11.1 13.74"
            }
            Self::Film => {
                "M1.13 5.04A2 2 0 0 1 3.13 3.04L12.79 3.04A2 2 0 0 1 14.79 5.04L14.79 11.36A2 2 0 0 1 12.79 13.36L3.13 13.36A2 2 0 0 1 1.13 11.36ZM3.86 3.04L3.86 13.36M12.06 3.04L12.06 13.36M1.13 5.62L3.86 5.62M12.06 5.62L14.79 5.62M1.13 8.2L3.86 8.2M12.06 8.2L14.79 8.2M1.13 10.78L3.86 10.78M12.06 10.78L14.79 10.78"
            }
            Self::Star | Self::StarFill => {
                "M8 1.904L9.501 6.523H14.358L10.429 9.378 11.93 13.997 8 11.143 4.07 13.997 5.571 9.378 1.642 6.523H6.499z"
            }
            Self::Clock => {
                "M8 4.1V8.18H4.85M8 13.84a5.84 5.84 0 1 0 0-11.68a5.84 5.84 0 0 0 0 11.68"
            }
            Self::Bookmark => {
                "M4.24 3.37A1.4 1.4 0 0 1 5.64 1.97L10.19 1.97A1.4 1.4 0 0 1 11.59 3.37L11.59 13.83A0.4 0.4 0 0 1 10.92 14.12L8.2 11.51A0.4 0.4 0 0 0 7.64 11.51L4.92 14.12A0.4 0.4 0 0 1 4.24 13.83Z"
            }
            Self::ArrowDownToLine => {
                "M7.84 2.1L7.84 11.73M3.63 7.53L7.84 11.73L12.04 7.53M3.63 13.99L12.04 13.99"
            }
            Self::Checkmark => "M4.1 8.6l2.7 3.4 4.9-7.2",
            Self::Captions => {
                "M1.55 4.7A2.6 2.6 0 0 1 4.15 2.1L11.64 2.1A2.6 2.6 0 0 1 14.24 4.7L14.24 9.84A2.6 2.6 0 0 1 11.64 12.44L6.63 12.44L5.33 13.8A0.43 0.43 0 0 1 4.59 13.5L4.59 12.44L3.07 12.44A1.52 1.52 0 0 1 1.55 10.92ZM4.4 7.08L7.13 7.08M8.4 7.08L11.39 7.08M4.4 9.45L8.53 9.45"
            }
            Self::Expand => "M3 7V3h4M3 3l4 4M13 9v4H9M13 13L9 9",
            Self::Contract => "M7 3v4H3M3 3l4 4M9 13V9h4M13 13L9 9",
            Self::GoBackward => {
                "M6.85 3.31L6.29 3.43L5.76 3.61L5.24 3.85L4.74 4.13L4.28 4.46L3.85 4.83L3.47 5.25L3.12 5.7L2.82 6.18L2.57 6.69L2.37 7.22L2.23 7.77L2.14 8.33L2.1 8.9L2.12 9.47L2.2 10.03L2.33 10.58L2.52 11.12L2.76 11.63L3.05 12.12L3.38 12.58L3.76 13.01L4.18 13.39L4.63 13.73L5.12 14.02L5.63 14.27L6.17 14.46L6.72 14.6L7.28 14.68L7.85 14.71L8.41 14.68L8.98 14.6L9.53 14.46L10.06 14.27L10.57 14.02L11.06 13.73L11.51 13.39L11.93 13.01L12.31 12.58L12.65 12.12L12.94 11.63L13.17 11.12L13.36 10.58L13.49 10.03L13.57 9.47L13.59 8.9L13.56 8.33L13.47 7.77L13.32 7.22L13.12 6.69L12.87 6.18L12.57 5.7L12.23 5.25L11.84 4.83L11.41 4.46L10.95 4.13L10.46 3.85L9.94 3.61L9.4 3.43L8.84 3.31M11.43 1.68L8.84 3.31L10.47 5.9"
            }
            Self::GoForward => {
                "M8.84 3.31L9.4 3.43L9.94 3.61L10.46 3.85L10.95 4.13L11.41 4.46L11.84 4.83L12.23 5.25L12.57 5.7L12.87 6.18L13.12 6.69L13.32 7.22L13.47 7.77L13.56 8.33L13.59 8.9L13.57 9.47L13.49 10.03L13.36 10.58L13.17 11.12L12.94 11.63L12.65 12.12L12.31 12.58L11.93 13.01L11.51 13.39L11.06 13.73L10.57 14.02L10.06 14.27L9.53 14.46L8.98 14.6L8.41 14.68L7.85 14.71L7.28 14.68L6.72 14.6L6.17 14.46L5.63 14.27L5.12 14.02L4.63 13.73L4.18 13.39L3.76 13.01L3.38 12.58L3.05 12.12L2.76 11.63L2.52 11.12L2.33 10.58L2.2 10.03L2.12 9.47L2.1 8.9L2.14 8.33L2.23 7.77L2.37 7.22L2.57 6.69L2.82 6.18L3.12 5.7L3.47 5.25L3.85 4.83L4.28 4.46L4.74 4.13L5.24 3.85L5.76 3.61L6.29 3.43L6.85 3.31M5.22 5.9L6.85 3.31L4.26 1.68"
            }
            Self::ICloud => {
                "M3.87 12.97A3.27 3.27 0 0 1 2.07 6.97A5.39 5.39 0 0 1 11.39 5.41A3.85 3.85 0 0 1 12.38 12.97L3.87 12.97"
            }
            Self::ArrowDownCircle => {
                "M13.64 8.13A5.77 5.77 0 0 1 2.1 8.13A5.77 5.77 0 0 1 13.64 8.13M7.87 5.71L7.87 10.67M5.91 8.71L7.87 10.67L9.83 8.71"
            }
            Self::MusicNote => {
                "M4.19 12.91A2.41 2.41 0 0 1 7.07 10.94A1.16 1.16 0 0 1 7.97 12.25A2.41 2.41 0 0 1 5.09 14.23A1.16 1.16 0 0 1 4.19 12.91ZM7.21 3.52A0.52 0.52 0 0 1 7.56 3.03L11.08 1.82A0.52 0.52 0 0 1 11.77 2.3L11.77 4.56A0.52 0.52 0 0 1 11.42 5.05L8.15 6.18A0.16 0.16 0 0 0 8.04 6.33L8.04 12.1L7.21 12.1Z"
            }
            Self::InternalDrive => {
                "M3.26 3.65A1.63 1.63 0 0 1 4.77 2.65L11.18 2.65A1.63 1.63 0 0 1 12.69 3.65L15.18 9.56A2.18 2.18 0 0 1 15.35 10.41L15.35 10.48A2.84 2.84 0 0 1 12.51 13.32L3.44 13.32A2.84 2.84 0 0 1 0.6 10.48L0.6 10.41A2.18 2.18 0 0 1 0.77 9.56ZM4.25 3.94A0.68 0.68 0 0 1 4.88 3.53L11.07 3.53A0.68 0.68 0 0 1 11.7 3.94L13.19 7.4A0.2 0.2 0 0 1 13 7.68L2.95 7.68A0.2 0.2 0 0 1 2.76 7.4ZM1.67 10.5A1.81 1.81 0 0 1 3.49 8.69L12.47 8.69A1.81 1.81 0 0 1 14.28 10.5A1.81 1.81 0 0 1 12.47 12.31L3.49 12.31A1.81 1.81 0 0 1 1.67 10.5ZM6.19 9.89A0.35 0.35 0 0 1 6.54 9.54A0.35 0.35 0 0 1 6.89 9.89L6.89 11.12A0.35 0.35 0 0 1 6.54 11.47A0.35 0.35 0 0 1 6.19 11.12ZM7.62 9.89A0.35 0.35 0 0 1 7.96 9.54A0.35 0.35 0 0 1 8.31 9.89L8.31 11.12A0.35 0.35 0 0 1 7.96 11.47A0.35 0.35 0 0 1 7.62 11.12ZM9.06 9.89A0.35 0.35 0 0 1 9.41 9.54A0.35 0.35 0 0 1 9.76 9.89L9.76 11.12A0.35 0.35 0 0 1 9.41 11.47A0.35 0.35 0 0 1 9.06 11.12ZM10.5 9.89A0.35 0.35 0 0 1 10.85 9.54A0.35 0.35 0 0 1 11.19 9.89L11.19 11.12A0.35 0.35 0 0 1 10.85 11.47A0.35 0.35 0 0 1 10.5 11.12ZM11.93 9.89A0.35 0.35 0 0 1 12.28 9.54A0.35 0.35 0 0 1 12.63 9.89L12.63 11.12A0.35 0.35 0 0 1 12.28 11.47A0.35 0.35 0 0 1 11.93 11.12Z"
            }
            Self::ExternalDrive => {
                "M3.26 3.65A1.63 1.63 0 0 1 4.77 2.65L11.18 2.65A1.63 1.63 0 0 1 12.69 3.65L15.18 9.56A2.18 2.18 0 0 1 15.35 10.41L15.35 10.48A2.84 2.84 0 0 1 12.51 13.32L3.44 13.32A2.84 2.84 0 0 1 0.6 10.48L0.6 10.41A2.18 2.18 0 0 1 0.77 9.56ZM4.25 3.94A0.68 0.68 0 0 1 4.88 3.53L11.07 3.53A0.68 0.68 0 0 1 11.7 3.94L13.19 7.4A0.2 0.2 0 0 1 13 7.68L2.95 7.68A0.2 0.2 0 0 1 2.76 7.4ZM1.67 10.5A1.81 1.81 0 0 1 3.49 8.69L12.47 8.69A1.81 1.81 0 0 1 14.28 10.5A1.81 1.81 0 0 1 12.47 12.31L3.49 12.31A1.81 1.81 0 0 1 1.67 10.5ZM13.13 10.51A0.76 0.76 0 0 1 12.37 11.26A0.76 0.76 0 0 1 11.61 10.51A0.76 0.76 0 0 1 12.37 9.75A0.76 0.76 0 0 1 13.13 10.51Z"
            }
            Self::Trash => {
                "M2.45 3.92L13.55 3.92M5.77 3.92L5.77 2.35A0.8 0.8 0 0 1 6.57 1.55L9.43 1.55A0.8 0.8 0 0 1 10.23 2.35L10.23 3.92M3.64 3.92L4.09 13.59A0.9 0.9 0 0 0 4.99 14.45L11.01 14.45A0.9 0.9 0 0 0 11.91 13.59L12.36 3.92M5.96 6.03L6.14 12.45M8 6.03L8 12.45M10.04 6.03L9.86 12.45"
            }
            Self::Tag => {
                "M8.2 1.69A1 1 0 0 1 8.9 1.4L11.82 1.4A0.6 0.6 0 0 1 12.25 1.58L14.29 3.62A0.6 0.6 0 0 1 14.47 4.05L14.47 7.12A0.6 0.6 0 0 1 14.29 7.55L7.86 13.98A1.2 1.2 0 0 1 6.17 13.98L1.89 9.7A1.2 1.2 0 0 1 1.89 8ZM11.19 5.05A0.35 0.35 0 1 1 10.49 5.05A0.35 0.35 0 1 1 11.19 5.05"
            }
            Self::FaceSmiling => {
                "M14.34 7.97A6.37 6.37 0 0 1 7.97 14.34A6.37 6.37 0 0 1 1.61 7.97A6.37 6.37 0 0 1 7.97 1.61A6.37 6.37 0 0 1 14.34 7.97ZM13.27 7.97A5.29 5.29 0 0 0 7.97 2.68A5.29 5.29 0 0 0 2.68 7.97A5.29 5.29 0 0 0 7.97 13.27A5.29 5.29 0 0 0 13.27 7.97ZM5.54 7.08A0.97 0.97 0 0 1 5.54 6.06A0.68 0.68 0 0 1 6.7 6.06A0.97 0.97 0 0 1 6.7 7.08A0.68 0.68 0 0 1 5.54 7.08ZM9.24 7.08A0.97 0.97 0 0 1 9.24 6.06A0.68 0.68 0 0 1 10.41 6.06A0.97 0.97 0 0 1 10.41 7.08A0.68 0.68 0 0 1 9.24 7.08ZM6.14 9.72A3.7 3.7 0 0 0 9.81 9.72A0.23 0.23 0 0 1 10.1 9.78A0.23 0.23 0 0 1 10.1 10.07A2.71 2.71 0 0 1 5.84 10.07A0.23 0.23 0 0 1 5.85 9.78A0.23 0.23 0 0 1 6.14 9.72Z"
            }
            Self::TagSlash => {
                "M8.2 1.69A1 1 0 0 1 8.9 1.4L11.82 1.4A0.6 0.6 0 0 1 12.25 1.58L14.29 3.62A0.6 0.6 0 0 1 14.47 4.05L14.47 7.12A0.6 0.6 0 0 1 14.29 7.55L7.86 13.98A1.2 1.2 0 0 1 6.17 13.98L1.89 9.7A1.2 1.2 0 0 1 1.89 8ZM11.19 5.05A0.35 0.35 0 1 1 10.49 5.05A0.35 0.35 0 1 1 11.19 5.05M2.6 2.6L13.4 13.4"
            }
            Self::SquareAndArrowUp => {
                "M5.83 5.93L4.87 5.93A1.92 1.92 0 0 0 2.95 7.85L2.95 13.04A1.92 1.92 0 0 0 4.87 14.96L11.12 14.96A1.92 1.92 0 0 0 13.04 13.04L13.04 7.85A1.92 1.92 0 0 0 11.12 5.93L10.16 5.93M7.99 1.88L7.99 10.11M5.96 3.91L7.99 1.88L10.03 3.91"
            }
            Self::SquareAndArrowDown => {
                "M6.19 6.3L4.76 6.3A1.8 1.8 0 0 0 2.96 8.1L2.96 13.02A1.8 1.8 0 0 0 4.76 14.82L10.95 14.82A1.8 1.8 0 0 0 12.75 13.02L12.75 8.1A1.8 1.8 0 0 0 10.95 6.3L9.52 6.3M7.86 2.65L7.86 10.2M4.92 7.26L7.86 10.2L10.8 7.26"
            }
            Self::ArrowUpArrowDown => {
                "M4.6 13.66L4.6 2.62M8.04 6.06L4.6 2.62L1.17 6.06M11.21 2.62L11.21 13.66M7.77 10.23L11.21 13.66L14.64 10.23"
            }
            Self::Line3HorizontalDecrease => {
                "M2.1 4.98L13.69 4.98M3.72 8.16L12.07 8.16M5.35 11.33L10.45 11.33"
            }
            Self::InfoCircle => {
                "M14.34 7.97A6.37 6.37 0 0 1 7.97 14.34A6.37 6.37 0 0 1 1.61 7.97A6.37 6.37 0 0 1 7.97 1.61A6.37 6.37 0 0 1 14.34 7.97ZM13.27 7.97A5.29 5.29 0 0 0 7.97 2.68A5.29 5.29 0 0 0 2.68 7.97A5.29 5.29 0 0 0 7.97 13.27A5.29 5.29 0 0 0 13.27 7.97ZM8.75 5.04A0.84 0.84 0 0 1 7.91 5.87A0.84 0.84 0 0 1 7.08 5.04A0.84 0.84 0 0 1 7.91 4.2A0.84 0.84 0 0 1 8.75 5.04ZM6.25 7.29A0.44 0.44 0 0 1 6.68 6.85L8.21 6.85A0.44 0.44 0 0 1 8.65 7.29A0.44 0.44 0 0 1 8.21 7.73L6.68 7.73A0.44 0.44 0 0 1 6.25 7.29ZM7.66 7.06L8.65 7.06L8.65 11.14L7.66 11.14ZM6.1 10.95A0.44 0.44 0 0 1 6.55 10.51L9.69 10.51A0.44 0.44 0 0 1 10.13 10.95A0.44 0.44 0 0 1 9.69 11.39L6.55 11.39A0.44 0.44 0 0 1 6.1 10.95Z"
            }
            Self::PlusCircle => {
                "M13.64 8.13A5.77 5.77 0 0 1 2.1 8.13A5.77 5.77 0 0 1 13.64 8.13M4.98 8.13L10.75 8.13M7.87 5.25L7.87 11.02"
            }
            Self::MinusCircle => {
                "M13.64 8.13A5.77 5.77 0 0 1 2.1 8.13A5.77 5.77 0 0 1 13.64 8.13M4.98 8.13L10.75 8.13"
            }
            Self::XMarkCircle => {
                "M13.64 8.13A5.77 5.77 0 0 1 2.1 8.13A5.77 5.77 0 0 1 13.64 8.13M5.68 5.94L10.06 10.32M5.68 10.32L10.06 5.94"
            }
            Self::CheckmarkCircle => {
                "M13.64 8.13A5.77 5.77 0 0 1 2.1 8.13A5.77 5.77 0 0 1 13.64 8.13M5.56 8.13L7.29 9.86L10.29 6.4"
            }
            Self::ExclamationMarkCircle => {
                "M13.64 8.13A5.77 5.77 0 0 1 2.1 8.13A5.77 5.77 0 0 1 13.64 8.13M7.87 5.13L7.87 8.82M8.32 10.84A0.45 0.45 0 0 1 7.42 10.84A0.45 0.45 0 0 1 8.32 10.84"
            }
            Self::QuestionMarkCircle => {
                "M13.64 8.13A5.77 5.77 0 0 1 2.1 8.13A5.77 5.77 0 0 1 13.64 8.13M6.25 7C6.25 4.58 9.73 4.58 9.65 7C9.57 8.62 7.87 8.78 7.87 10.07M7.87 11.52h0"
            }
            Self::ExclamationMarkTriangle => {
                "M6.48 3.45A1.5 1.5 0 0 1 9.08 3.45L13.59 11.22A1.5 1.5 0 0 1 12.29 13.47L3.27 13.47A1.5 1.5 0 0 1 1.97 11.22ZM7.78 6.24L7.78 9.31M8.18 11.14A0.4 0.4 0 0 1 7.38 11.14A0.4 0.4 0 0 1 8.18 11.14"
            }
            Self::NoSign => {
                "M13.64 8.13A5.77 5.77 0 0 1 2.1 8.13A5.77 5.77 0 0 1 13.64 8.13M3.79 4.05L11.95 12.21"
            }
            Self::ArrowLeft => "M12.97 8.11L2.7 8.11M6.96 3.85L2.7 8.11L6.96 12.37",
            Self::ArrowRight => "M2.7 8.11L12.97 8.11M8.71 12.37L12.97 8.11L8.71 3.85",
            Self::ArrowUp => "M7.84 13.47L7.84 2.86M12.02 7.04L7.84 2.86L3.65 7.04",
            Self::ArrowUpForward => "M3.7 12.3L12.07 3.96M10.23 3.96L12.07 3.96L12.07 10.46",
            Self::Heart | Self::HeartFill => {
                "M7.94 13.22C5.19 11.24 2.43 8.69 2.43 5.57C2.43 2.74 5.46 1.89 7.94 5C10.42 1.89 13.46 2.74 13.46 5.57C13.46 8.69 10.7 11.24 7.94 13.22Z"
            }
            Self::Key => {
                "M11.52 4.31A3.63 3.63 0 0 1 4.25 4.31A3.63 3.63 0 0 1 11.52 4.31M8.78 4.31A0.89 0.89 0 0 1 7 4.31A0.89 0.89 0 0 1 8.78 4.31M7.89 7.95L7.89 15.32M7.89 14.14L11.16 14.14M7.89 11.58L11.16 11.58"
            }
            Self::Mic => {
                "M6.17 3.57A1.8 1.8 0 0 1 7.97 1.77A1.8 1.8 0 0 1 9.77 3.57L9.77 7.84A1.8 1.8 0 0 1 7.97 9.65A1.8 1.8 0 0 1 6.17 7.84ZM3.97 6.65L3.97 7.88A4 4 0 0 0 7.97 11.88A4 4 0 0 0 11.97 7.88L11.97 6.65M7.97 11.88L7.97 14.2M5.2 14.2L10.74 14.2"
            }
            Self::Bold => {
                "M4.95 3.52H9.3C10.55 3.52 11.3 4.35 11.3 5.55C11.3 6.55 10.65 7.35 9.75 7.6C10.9 7.8 11.7 8.65 11.7 9.9C11.7 11.45 10.6 12.47 8.95 12.47H4.95A0.65 0.65 0 0 1 4.3 11.82V4.17A0.65 0.65 0 0 1 4.95 3.52ZM6.35 4.97H8.18A1.125 1.125 0 0 1 8.18 7.22H6.35ZM6.35 8.52H8.4A1.25 1.25 0 0 1 8.4 11.02H6.35Z"
            }
            Self::Italic => "M6.82 4.02H10.73M5.28 11.98H9.22M8.87 4.02L7.14 11.98",
            Self::TextFormatSize => {
                "M1.35 12.12L3.36 6.52H3.98L5.94 12.12M2 10.32H5.31M8.06 12.12L11.06 3.88H11.54L14.56 12.12M9.02 9.48H13.6"
            }
            Self::GearShape2 => {
                "M3.72 3.14A0.4 0.4 0 0 0 3.96 2.87L4.04 2.51A0.4 0.4 0 0 1 4.42 2.2L4.88 2.2A0.4 0.4 0 0 1 5.27 2.51L5.34 2.87A0.4 0.4 0 0 0 5.58 3.14L6.2 3.4A0.4 0.4 0 0 0 6.56 3.37L6.87 3.17A0.4 0.4 0 0 1 7.37 3.23L7.68 3.55A0.4 0.4 0 0 1 7.74 4.04L7.54 4.35A0.4 0.4 0 0 0 7.51 4.71L7.77 5.33A0.4 0.4 0 0 0 8.05 5.57L8.4 5.64A0.4 0.4 0 0 1 8.71 6.04L8.71 6.49A0.4 0.4 0 0 1 8.4 6.88L8.05 6.95A0.4 0.4 0 0 0 7.77 7.19L7.51 7.81A0.4 0.4 0 0 0 7.54 8.18L7.74 8.48A0.4 0.4 0 0 1 7.68 8.98L7.37 9.3A0.4 0.4 0 0 1 6.87 9.35L6.56 9.16A0.4 0.4 0 0 0 6.2 9.12L5.58 9.38A0.4 0.4 0 0 0 5.34 9.66L5.27 10.02A0.4 0.4 0 0 1 4.88 10.33L4.42 10.33A0.4 0.4 0 0 1 4.04 10.02L3.96 9.66A0.4 0.4 0 0 0 3.72 9.38L3.11 9.12A0.4 0.4 0 0 0 2.74 9.16L2.43 9.35A0.4 0.4 0 0 1 1.93 9.3L1.62 8.98A0.4 0.4 0 0 1 1.56 8.48L1.76 8.18A0.4 0.4 0 0 0 1.79 7.81L1.53 7.19A0.4 0.4 0 0 0 1.25 6.95L0.9 6.88A0.4 0.4 0 0 1 0.59 6.49L0.59 6.04A0.4 0.4 0 0 1 0.9 5.64L1.25 5.57A0.4 0.4 0 0 0 1.53 5.33L1.79 4.71A0.4 0.4 0 0 0 1.76 4.35L1.56 4.04A0.4 0.4 0 0 1 1.62 3.55L1.93 3.23A0.4 0.4 0 0 1 2.43 3.17L2.74 3.37A0.4 0.4 0 0 0 3.11 3.4ZM5.96 6.26A1.31 1.31 0 0 1 3.34 6.26A1.31 1.31 0 0 1 5.96 6.26M11.33 7.89A0.33 0.33 0 0 0 11.52 7.66L11.59 7.37A0.33 0.33 0 0 1 11.9 7.11L12.28 7.11A0.33 0.33 0 0 1 12.6 7.37L12.66 7.66A0.33 0.33 0 0 0 12.85 7.89L13.36 8.1A0.33 0.33 0 0 0 13.66 8.07L13.91 7.91A0.33 0.33 0 0 1 14.31 7.96L14.57 8.22A0.33 0.33 0 0 1 14.62 8.62L14.46 8.87A0.33 0.33 0 0 0 14.43 9.17L14.64 9.68A0.33 0.33 0 0 0 14.87 9.88L15.16 9.94A0.33 0.33 0 0 1 15.42 10.26L15.42 10.63A0.33 0.33 0 0 1 15.16 10.94L14.87 11.01A0.33 0.33 0 0 0 14.64 11.2L14.43 11.71A0.33 0.33 0 0 0 14.46 12.01L14.62 12.26A0.33 0.33 0 0 1 14.57 12.67L14.31 12.93A0.33 0.33 0 0 1 13.91 12.97L13.66 12.81A0.33 0.33 0 0 0 13.36 12.79L12.85 13A0.33 0.33 0 0 0 12.66 13.22L12.6 13.52A0.33 0.33 0 0 1 12.28 13.77L11.9 13.77A0.33 0.33 0 0 1 11.59 13.52L11.52 13.22A0.33 0.33 0 0 0 11.33 13L10.82 12.79A0.33 0.33 0 0 0 10.52 12.81L10.27 12.97A0.33 0.33 0 0 1 9.87 12.93L9.61 12.67A0.33 0.33 0 0 1 9.56 12.26L9.72 12.01A0.33 0.33 0 0 0 9.75 11.71L9.54 11.2A0.33 0.33 0 0 0 9.31 11.01L9.02 10.94A0.33 0.33 0 0 1 8.76 10.63L8.76 10.26A0.33 0.33 0 0 1 9.02 9.94L9.31 9.88A0.33 0.33 0 0 0 9.54 9.68L9.75 9.17A0.33 0.33 0 0 0 9.72 8.87L9.56 8.62A0.33 0.33 0 0 1 9.61 8.22L9.87 7.96A0.33 0.33 0 0 1 10.27 7.91L10.52 8.07A0.33 0.33 0 0 0 10.82 8.1ZM13.17 10.44A1.07 1.07 0 0 1 11.01 10.44A1.07 1.07 0 0 1 13.17 10.44"
            }
            Self::Camera => {
                "M0.8 5.25A1.24 1.24 0 0 1 2.04 4.01L4.52 4.01A0.65 0.65 0 0 0 4.99 3.8L5.95 2.78A0.87 0.87 0 0 1 6.58 2.5L9.36 2.5A0.87 0.87 0 0 1 10 2.78L10.95 3.8A0.65 0.65 0 0 0 11.42 4.01L13.9 4.01A1.24 1.24 0 0 1 15.14 5.25L15.14 12.17A1.24 1.24 0 0 1 13.9 13.41L2.04 13.41A1.24 1.24 0 0 1 0.8 12.17ZM10.9 8.59A2.93 2.93 0 0 1 7.97 11.52A2.93 2.93 0 0 1 5.04 8.59A2.93 2.93 0 0 1 7.97 5.67A2.93 2.93 0 0 1 10.9 8.59ZM12.98 6.02L12.9 6.22L12.7 6.3L12.5 6.22L12.42 6.02L12.5 5.82L12.7 5.74L12.9 5.82Z"
            }
            Self::CameraFill => {
                "M0.74 6.81A1.76 1.76 0 0 1 2.5 5.05L3.77 5.05A0.8 0.8 0 0 0 4.48 4.62L5.3 3.05A0.8 0.8 0 0 1 6.01 2.62L9.55 2.62A0.8 0.8 0 0 1 10.26 3.05L11.08 4.62A0.8 0.8 0 0 0 11.79 5.05L13.06 5.05A1.76 1.76 0 0 1 14.82 6.81L14.82 11.64A2 2 0 0 1 12.82 13.64L2.74 13.64A2 2 0 0 1 0.74 11.64ZM10.64 9.23A2.86 2.86 0 0 1 4.92 9.23A2.86 2.86 0 0 1 10.64 9.23"
            }
            Self::Eye => {
                "M0.9 8.3C2.6 5.1 5.1 3.5 7.9 3.5C10.7 3.5 13.2 5.1 14.9 8.3C13.2 11.5 10.7 13.1 7.9 13.1C5.1 13.1 2.6 11.5 0.9 8.3ZM10.3 8.3A2.4 2.4 0 0 1 5.5 8.3A2.4 2.4 0 0 1 10.3 8.3"
            }
            Self::Envelope => {
                "M0.93 4.3A1.22 1.22 0 0 1 2.15 3.08L13.82 3.08A1.22 1.22 0 0 1 15.05 4.3L15.05 11.66A1.22 1.22 0 0 1 13.82 12.89L2.15 12.89A1.22 1.22 0 0 1 0.93 11.66ZM1.35 3.58L7.44 8.99A0.83 0.83 0 0 0 8.54 8.99L14.63 3.58M1.19 12.38L5.89 7.67M14.79 12.38L10.08 7.67"
            }
            Self::Calendar => {
                "M2.25 5.87L2.25 3.79A1.09 1.09 0 0 1 3.34 2.7L12.62 2.7A1.09 1.09 0 0 1 13.71 3.79L13.71 5.87A1.3 1.3 0 0 0 12.41 4.57L3.55 4.57A1.3 1.3 0 0 0 2.25 5.87ZM13.71 5.87L13.71 12.11A1.09 1.09 0 0 1 12.62 13.2L3.34 13.2A1.09 1.09 0 0 1 2.25 12.11L2.25 5.87M6.94 6.84h0M9.02 6.84h0M11.09 6.84h0M4.86 8.88h0M6.94 8.88h0M9.02 8.88h0M11.09 8.88h0M4.86 10.92h0M6.94 10.92h0M9.02 10.92h0"
            }
            Self::Flag => {
                "M3.12 2.76L3.12 13.66M3.12 2.76C7.16 1.13 9.18 7.12 13.22 5.49L13.22 8.76C9.18 10.39 7.16 4.94 3.12 7.67"
            }
            Self::PaperPlane => {
                "M1.93 7.07A0.38 0.38 0 0 1 1.91 6.35L13.24 2A0.37 0.37 0 0 1 13.71 2.48L9.37 13.81A0.38 0.38 0 0 1 8.65 13.78L7.15 8.71A0.21 0.21 0 0 0 7.01 8.57ZM7.11 8.6L13.37 2.35"
            }
            Self::Scissors => {
                "M4.06 4.22A1.7 1.7 0 0 1 0.66 4.22A1.7 1.7 0 0 1 4.06 4.22M3.81 4.22A1.46 1.46 0 0 1 0.9 4.22A1.46 1.46 0 0 1 3.81 4.22M4.06 11.55A1.7 1.7 0 0 1 0.66 11.55A1.7 1.7 0 0 1 4.06 11.55M3.81 11.55A1.46 1.46 0 0 1 0.9 11.55A1.46 1.46 0 0 1 3.81 11.55M3.9 4.95L15.42 11.18L6.57 7.59ZM3.9 10.82L15.42 4.59L6.57 8.19Z"
            }
            Self::XMarkCircleFill => {
                "M14.14 8.13A6.27 6.27 0 0 1 1.6 8.13A6.27 6.27 0 0 1 14.14 8.13M10.71 6.21L8.79 8.13L10.71 10.05L9.79 10.97L7.87 9.05L5.95 10.97L5.03 10.05L6.95 8.13L5.03 6.21L5.95 5.29L7.87 7.21L9.79 5.29Z"
            }
            Self::PlusCircleFill => {
                "M14.14 8.13A6.27 6.27 0 0 1 1.6 8.13A6.27 6.27 0 0 1 14.14 8.13M8.52 5L8.52 7.48L11 7.48L11 8.78L8.52 8.78L8.52 11.27L7.22 11.27L7.22 8.78L4.73 8.78L4.73 7.48L7.22 7.48L7.22 5Z"
            }
            Self::MinusCircleFill => {
                "M14.14 8.13A6.27 6.27 0 0 1 1.6 8.13A6.27 6.27 0 0 1 14.14 8.13M4.73 7.48L11 7.48L11 8.78L4.73 8.78Z"
            }
            Self::CheckmarkCircleFill => {
                "M14.14 8.13A6.27 6.27 0 0 1 1.6 8.13A6.27 6.27 0 0 1 14.14 8.13M4.9 8.59L7.28 10.96L10.99 6.68L11.14 6.37L11.12 6.04L10.93 5.76L10.63 5.61L10.29 5.64L10.01 5.82L7.21 9.06L5.82 7.67L5.53 7.5L5.19 7.5L4.9 7.67L4.73 7.96L4.73 8.3Z"
            }
            Self::ExclamationMarkCircleFill => {
                "M14.14 8.13A6.27 6.27 0 0 1 1.6 8.13A6.27 6.27 0 0 1 14.14 8.13M7.22 5L7.22 8.88L7.31 9.21L7.54 9.45L7.87 9.53L8.19 9.45L8.43 9.21L8.52 8.88L8.52 5L8.43 4.67L8.19 4.43L7.87 4.35L7.54 4.43L7.31 4.67ZM8.52 11.08A0.65 0.65 0 0 1 7.22 11.08A0.65 0.65 0 0 1 8.52 11.08"
            }
            Self::InfoCircleFill => {
                "M14.14 8.13A6.27 6.27 0 0 1 1.6 8.13A6.27 6.27 0 0 1 14.14 8.13M7.22 7.5L7.22 11.39L7.31 11.72L7.54 11.95L7.87 12.04L8.19 11.95L8.43 11.72L8.52 11.39L8.52 7.5L8.43 7.18L8.19 6.94L7.87 6.85L7.54 6.94L7.31 7.18ZM8.52 5.62A0.65 0.65 0 0 1 7.22 5.62A0.65 0.65 0 0 1 8.52 5.62"
            }
            Self::QuestionMarkCircleFill => {
                "M14.14 8.13A6.27 6.27 0 0 1 1.6 8.13A6.27 6.27 0 0 1 14.14 8.13M6.76 6.97L6.81 6.52L6.91 6.22L7.06 5.99L7.25 5.82L7.47 5.69L7.72 5.61L7.99 5.58L8.25 5.61L8.5 5.68L8.71 5.81L8.89 5.98L9.03 6.21L9.12 6.5L9.15 6.88L9.12 7.12L9.06 7.34L8.97 7.52L8.85 7.7L8.71 7.87L8.54 8.05L8.36 8.23L8.15 8.42L7.94 8.63L7.73 8.86L7.53 9.14L7.37 9.46L7.26 9.83L7.22 10.18L7.28 10.51L7.49 10.77L7.81 10.88L8.14 10.83L8.4 10.61L8.52 10.3L8.54 10.08L8.58 9.95L8.64 9.82L8.74 9.68L8.88 9.52L9.05 9.36L9.25 9.17L9.46 8.97L9.69 8.74L9.91 8.47L10.11 8.16L10.28 7.79L10.39 7.39L10.45 6.92L10.41 6.26L10.22 5.66L9.91 5.16L9.5 4.77L9.03 4.49L8.52 4.33L7.99 4.27L7.46 4.33L6.95 4.49L6.47 4.76L6.06 5.15L5.73 5.65L5.53 6.24L5.47 6.83L5.52 7.17L5.73 7.43L6.05 7.55L6.38 7.5L6.64 7.28ZM8.52 11.82A0.65 0.65 0 0 1 7.22 11.82A0.65 0.65 0 0 1 8.52 11.82"
            }
            Self::ExclamationMarkTriangleFill => {
                "M6.06 3.26A2 2 0 0 1 9.51 3.26L14.03 10.96A2 2 0 0 1 12.31 13.97L3.26 13.97A2 2 0 0 1 1.53 10.96ZM7.13 5.92L7.13 9.33L7.22 9.65L7.46 9.89L7.78 9.98L8.11 9.89L8.34 9.65L8.43 9.33L8.43 5.92L8.34 5.59L8.11 5.35L7.78 5.27L7.46 5.35L7.22 5.59ZM8.43 11.38A0.65 0.65 0 0 1 7.13 11.38A0.65 0.65 0 0 1 8.43 11.38"
            }
            Self::GearShape => {
                "M6.46 3.42A0.6 0.6 0 0 0 6.82 3L6.94 2.46A0.6 0.6 0 0 1 7.52 1.99L8.21 1.99A0.6 0.6 0 0 1 8.8 2.46L8.91 3A0.6 0.6 0 0 0 9.27 3.42L10.21 3.81A0.6 0.6 0 0 0 10.76 3.76L11.22 3.46A0.6 0.6 0 0 1 11.97 3.55L12.45 4.03A0.6 0.6 0 0 1 12.54 4.78L12.24 5.24A0.6 0.6 0 0 0 12.19 5.79L12.58 6.73A0.6 0.6 0 0 0 13 7.09L13.54 7.2A0.6 0.6 0 0 1 14.01 7.79L14.01 8.48A0.6 0.6 0 0 1 13.54 9.06L13 9.18A0.6 0.6 0 0 0 12.58 9.54L12.19 10.47A0.6 0.6 0 0 0 12.24 11.03L12.54 11.49A0.6 0.6 0 0 1 12.45 12.24L11.97 12.72A0.6 0.6 0 0 1 11.22 12.8L10.76 12.51A0.6 0.6 0 0 0 10.21 12.46L9.27 12.85A0.6 0.6 0 0 0 8.91 13.27L8.8 13.81A0.6 0.6 0 0 1 8.21 14.28L7.52 14.28A0.6 0.6 0 0 1 6.94 13.81L6.82 13.27A0.6 0.6 0 0 0 6.46 12.85L5.53 12.46A0.6 0.6 0 0 0 4.97 12.51L4.51 12.8A0.6 0.6 0 0 1 3.76 12.72L3.28 12.24A0.6 0.6 0 0 1 3.2 11.49L3.49 11.03A0.6 0.6 0 0 0 3.54 10.47L3.15 9.54A0.6 0.6 0 0 0 2.73 9.18L2.19 9.06A0.6 0.6 0 0 1 1.72 8.48L1.72 7.79A0.6 0.6 0 0 1 2.19 7.2L2.73 7.09A0.6 0.6 0 0 0 3.15 6.73L3.54 5.79A0.6 0.6 0 0 0 3.49 5.24L3.2 4.78A0.6 0.6 0 0 1 3.28 4.03L3.76 3.55A0.6 0.6 0 0 1 4.51 3.46L4.97 3.76A0.6 0.6 0 0 0 5.53 3.81ZM9.85 8.13A1.98 1.98 0 0 1 5.88 8.13A1.98 1.98 0 0 1 9.85 8.13"
            }
            Self::ArrowClockwise => {
                "M13.01 10.84L12.76 11.46L12.44 12.05L12.05 12.58L11.58 13.07L11.07 13.48L10.5 13.83L9.89 14.11L9.25 14.3L8.59 14.41L7.93 14.44L7.26 14.38L6.61 14.23L5.99 14L5.39 13.7L4.85 13.32L4.35 12.88L3.91 12.37L3.55 11.81L3.26 11.21L3.04 10.58L2.91 9.93L2.86 9.26L2.9 8.6L3.03 7.94L3.23 7.31L3.52 6.71L3.88 6.15L4.31 5.64L4.8 5.19L5.35 4.8L5.94 4.49L6.56 4.26L7.21 4.11L7.87 4.04L8.54 4.06L9.2 4.16L9.84 4.35L10.45 4.62L11.02 4.96L11.54 5.37M7.89 5.8L11.54 5.37L11.12 1.72"
            }
            Self::ArrowCounterclockwise => {
                "M2.91 10.81L3.16 11.42L3.47 11.99L3.86 12.52L4.31 12.99L4.82 13.4L5.38 13.74L5.97 14.01L6.6 14.2L7.24 14.31L7.9 14.34L8.55 14.28L9.19 14.14L9.8 13.91L10.38 13.61L10.92 13.24L11.41 12.81L11.84 12.31L12.19 11.76L12.48 11.18L12.69 10.56L12.82 9.92L12.86 9.26L12.83 8.61L12.7 7.97L12.5 7.35L12.22 6.76L11.87 6.21L11.45 5.71L10.96 5.27L10.43 4.89L9.85 4.58L9.24 4.36L8.6 4.21L7.95 4.14L7.3 4.16L6.65 4.26L6.02 4.44L5.43 4.71L4.87 5.04L4.35 5.45M4.77 1.87L4.35 5.45L7.93 5.87"
            }
            Self::RotateLeft => {
                "M3.7 7.7A1.2 1.2 0 0 1 4.9 6.5L10.9 6.5A1.2 1.2 0 0 1 12.1 7.7L12.1 13.1A1.2 1.2 0 0 1 10.9 14.3L4.9 14.3A1.2 1.2 0 0 1 3.7 13.1ZM15.32 6.56L15.32 5.96A2.52 2.52 0 0 0 12.8 3.44L10.56 3.44M11.92 2.36L10.56 3.44L11.92 4.48Z"
            }
            Self::RotateRight => {
                "M12.3 7.7A1.2 1.2 0 0 0 11.1 6.5L5.1 6.5A1.2 1.2 0 0 0 3.9 7.7L3.9 13.1A1.2 1.2 0 0 0 5.1 14.3L11.1 14.3A1.2 1.2 0 0 0 12.3 13.1ZM0.68 6.56L0.68 5.96A2.52 2.52 0 0 1 3.2 3.44L5.44 3.44M4.08 2.36L5.44 3.44L4.08 4.48Z"
            }
            Self::TextAlignLeft => {
                "M2.1 3.3L13.48 3.3M2.1 6.55L9.16 6.55M2.1 9.79L13.48 9.79M2.1 13.04L9.16 13.04"
            }
            Self::TextAlignCenter => {
                "M2.1 3.3L13.48 3.3M4.26 6.55L11.32 6.55M2.1 9.79L13.48 9.79M4.26 13.04L11.32 13.04"
            }
            Self::TextAlignRight => {
                "M2.1 3.3L13.48 3.3M6.42 6.55L13.48 6.55M2.1 9.79L13.48 9.79M6.42 13.04L13.48 13.04"
            }
            Self::TextJustify => {
                "M2.1 3.3L13.48 3.3M2.1 6.55L13.48 6.55M2.1 9.79L13.48 9.79M2.1 13.04L13.48 13.04"
            }
            Self::MacWindow => {
                "M1.15 5.07A2.2 2.2 0 0 1 3.35 2.87L12.54 2.87A2.2 2.2 0 0 1 14.74 5.07L14.74 11.21A2.2 2.2 0 0 1 12.54 13.41L3.35 13.41A2.2 2.2 0 0 1 1.15 11.21ZM1.15 6.27L14.74 6.27"
            }
            Self::SidebarRight => {
                "M1.15 5.27A2.4 2.4 0 0 1 3.55 2.87L12.34 2.87A2.4 2.4 0 0 1 14.74 5.27L14.74 11.01A2.4 2.4 0 0 1 12.34 13.41L3.55 13.41A2.4 2.4 0 0 1 1.15 11.01ZM9.98 2.87L9.98 13.41M11.34 5.77L13.38 5.77M11.34 8.14L13.38 8.14M11.34 10.51L13.38 10.51"
            }
            Self::DocOnDoc => {
                "M5.14 3.76L5.14 1.82A1.22 1.22 0 0 1 6.35 0.6L9.57 0.6A0.6 0.6 0 0 1 9.99 0.78L13.7 4.48A0.6 0.6 0 0 1 13.87 4.91L13.87 10.98A1.22 1.22 0 0 1 12.66 12.2L10.84 12.2M9.84 0.6L9.84 4.3A0.63 0.63 0 0 0 10.47 4.94L13.87 4.94M6.11 3.76L6.11 7.91A0.63 0.63 0 0 0 6.74 8.54L10.84 8.54M2.1 4.98A1.22 1.22 0 0 1 3.32 3.76L6.28 3.76A0.6 0.6 0 0 1 6.71 3.94L10.67 7.9A0.6 0.6 0 0 1 10.84 8.32L10.84 14.1A1.22 1.22 0 0 1 9.63 15.31L3.32 15.31A1.22 1.22 0 0 1 2.1 14.1Z"
            }
            Self::ArrowUturnBackward => {
                "M7.63 13.47L10.33 13.47A2.85 2.85 0 0 0 13.18 10.62L13.18 9.12A2.85 2.85 0 0 0 10.33 6.27L2.81 6.27M6.13 2.75L2.61 6.27L6.13 9.79"
            }
            Self::ArrowUturnForward => {
                "M8.2 13.48L5.52 13.48A2.87 2.87 0 0 1 2.64 10.61L2.64 9.09A2.87 2.87 0 0 1 5.52 6.21L13.02 6.21M9.67 9.76L13.22 6.21L9.67 2.67"
            }
            Self::ArrowshapeTurnUpRightFill => {
                "M8.18 3.12A0.84 0.84 0 0 1 9.59 2.51L14.66 7.28A0.99 0.99 0 0 1 14.66 8.72L9.59 13.48A0.84 0.84 0 0 1 8.18 12.87ZM8.18 5.41L8.91 10.53L6.92 10.65A4.71 4.71 0 0 0 2.97 13.27A0.74 0.74 0 0 1 2.12 13.66A0.74 0.74 0 0 1 1.56 12.91A15.77 15.77 0 0 1 2.03 9.58A5.58 5.58 0 0 1 8.18 5.41Z"
            }
            Self::DesktopComputer => {
                "M1.05 2.97A0.77 0.77 0 0 1 1.82 2.2L14.17 2.2A0.77 0.77 0 0 1 14.94 2.97L14.94 10.8A0.77 0.77 0 0 1 14.17 11.57L1.82 11.57A0.77 0.77 0 0 1 1.05 10.8ZM1.05 9.82L14.94 9.82L14.94 11.57L1.05 11.57ZM6.55 11.57L9.45 11.57L9.45 13.79L10.01 13.79L5.99 13.79L6.55 13.79Z"
            }
            Self::LaptopComputer => {
                "M1.52 12.14L1.52 4A0.6 0.6 0 0 1 2.12 3.4L13.8 3.4A0.6 0.6 0 0 1 14.4 4L14.4 12.14M-0.57 12.14L16.51 12.14L16.51 12.57L-0.57 12.57Z"
            }
            Self::MacMiniFill => {
                "M-0.15 6.23A1.58 1.58 0 0 1 1.43 4.65L14.51 4.65A1.58 1.58 0 0 1 16.09 6.23L16.09 9.71A1.58 1.58 0 0 1 14.51 11.29L1.43 11.29A1.58 1.58 0 0 1 -0.15 9.71ZM2.14 8.18A0.36 0.36 0 0 1 2.86 8.18L2.86 9.09A0.36 0.36 0 0 1 2.14 9.09ZM3.9 8.18A0.36 0.36 0 0 1 4.62 8.18L4.62 9.09A0.36 0.36 0 0 1 3.9 9.09ZM11.66 8.62A0.42 0.42 0 0 1 10.82 8.62A0.42 0.42 0 0 1 11.66 8.62ZM13.77 8.62A0.61 0.61 0 0 1 12.56 8.62A0.61 0.61 0 0 1 13.77 8.62Z"
            }
            Self::HifiSpeakerFill => {
                "M3.2 2.97A1.47 1.47 0 0 1 4.67 1.5L11.31 1.5A1.47 1.47 0 0 1 12.78 2.97L12.78 12.96A1.47 1.47 0 0 1 11.31 14.44L4.67 14.44A1.47 1.47 0 0 1 3.2 12.96ZM9.45 4.77A1.46 1.46 0 0 1 6.53 4.77A1.46 1.46 0 0 1 9.45 4.77ZM8.72 4.77A0.73 0.73 0 0 1 7.26 4.77A0.73 0.73 0 0 1 8.72 4.77ZM10.62 10A2.63 2.63 0 0 1 5.36 10A2.63 2.63 0 0 1 10.62 10ZM9.1 10A1.11 1.11 0 0 1 6.88 10A1.11 1.11 0 0 1 9.1 10Z"
            }
            Self::Headphones => {
                "M3.33 14A10.24 10.24 0 0 1 2.03 5.42A5.63 5.63 0 0 1 6.06 1.55A7.84 7.84 0 0 1 9.87 1.54A5.63 5.63 0 0 1 13.9 5.42A10.24 10.24 0 0 1 12.6 14L11.99 14A1.18 1.18 0 0 1 9.93 12.95L10.87 9.74A1.18 1.18 0 0 1 13.12 9.71A9.15 9.15 0 0 0 12.85 5.73A4.54 4.54 0 0 0 9.6 2.61A6.75 6.75 0 0 0 6.32 2.6A4.54 4.54 0 0 0 3.07 5.73A9.15 9.15 0 0 0 2.8 9.71A1.18 1.18 0 0 1 5.05 9.74L5.99 12.95A1.18 1.18 0 0 1 3.93 14Z"
            }
            Self::PersonCropCircle => {
                "M14.34 7.97A6.37 6.37 0 0 1 7.97 14.34A6.37 6.37 0 0 1 1.61 7.97A6.37 6.37 0 0 1 7.97 1.61A6.37 6.37 0 0 1 14.34 7.97ZM13.26 7.97A5.29 5.29 0 0 0 7.97 2.68A5.29 5.29 0 0 0 2.68 7.97A5.29 5.29 0 0 0 7.97 13.26A5.29 5.29 0 0 0 13.26 7.97ZM6.89 8.7A2.41 2.41 0 0 1 6.89 4.73A1.92 1.92 0 0 1 9.06 4.73A2.41 2.41 0 0 1 9.06 8.7A1.92 1.92 0 0 1 6.89 8.7ZM3.8 11.6A6.62 6.62 0 0 1 12.15 11.6A5.53 5.53 0 0 1 3.8 11.6Z"
            }
            Self::Eject => {
                "M7.51 2.96A0.66 0.66 0 0 1 8.49 2.96L13.26 8.16A0.37 0.37 0 0 1 12.99 8.78L3.01 8.78A0.37 0.37 0 0 1 2.74 8.16ZM2.45 11.68A0.69 0.69 0 0 1 3.14 10.98L12.79 10.98A0.69 0.69 0 0 1 13.48 11.68L13.48 12.58A0.69 0.69 0 0 1 12.79 13.28L3.14 13.28A0.69 0.69 0 0 1 2.45 12.58Z"
            }
            Self::EjectFill => {
                "M7.26 2.56A1 1 0 0 1 8.74 2.56L13.64 7.98A0.73 0.73 0 0 1 13.09 9.2L2.91 9.2A0.73 0.73 0 0 1 2.36 7.98ZM2.05 11.52A0.95 0.95 0 0 1 3 10.57L13 10.57A0.95 0.95 0 0 1 13.95 11.52L13.95 12.82A0.95 0.95 0 0 1 13 13.77L3 13.77A0.95 0.95 0 0 1 2.05 12.82Z"
            }
            Self::AppStore => {
                "M8.27 2.59A0.82 0.82 0 0 1 9.71 3.41L6.24 9.52L4.34 9.52ZM6.27 3.41A0.82 0.82 0 0 1 7.71 2.59L7.99 3.09L7.04 4.76ZM2.22 9.52L8.31 9.52A1.19 1.19 0 0 1 9.5 10.71L9.5 11.17L2.22 11.17A0.82 0.82 0 0 1 2.22 9.52ZM9.34 5.47L13.38 12.59A0.82 0.82 0 0 1 11.94 13.41L9.05 8.31A2.48 2.48 0 0 1 9.34 5.47ZM11.64 9.52L13.78 9.52A0.82 0.82 0 0 1 13.78 11.17L12.57 11.17ZM3.06 11.79A1.45 1.45 0 0 1 4.7 12.24L4.04 13.41A0.82 0.82 0 0 1 2.6 12.59Z"
            }
            Self::SpeakerWave => {
                "M1.5 6.68A0.74 0.74 0 0 1 2.24 5.94L4.31 5.94L7.51 3.06A0.34 0.34 0 0 1 8.07 3.31L8.07 12.69A0.34 0.34 0 0 1 7.51 12.94L4.31 10.06L2.24 10.06A0.74 0.74 0 0 1 1.5 9.32ZM10.92 5.71A4.1 4.1 0 0 1 10.92 10.29M13.25 4.06A7.05 7.05 0 0 1 13.25 11.94"
            }
            Self::ArrowDown => "M7.84 2.86L7.84 13.47M3.65 9.29L7.84 13.47L12.02 9.29",
            Self::Link => {
                "M6.62 8.77A3.04 3.04 0 0 0 11.2 9.1L13.03 7.28A3.04 3.04 0 0 0 8.73 2.98L7.69 4.02M9.05 7.56A3.04 3.04 0 0 0 4.47 7.23L2.65 9.05A3.04 3.04 0 0 0 6.95 13.34L7.98 12.3"
            }
            Self::Pencil => {
                "M2.87 12.54A0.38 0.38 0 0 0 3.36 13.06L4.44 12.51A0.3 0.3 0 0 0 4.51 12.46L12.62 4.69A0.72 0.72 0 0 0 12.64 3.67L12.64 3.67A0.72 0.72 0 0 0 11.63 3.65L3.52 11.42A0.3 0.3 0 0 0 3.46 11.49Z"
            }
            // SF Symbols' `eyedropper`: the bulb up right, the glass tube down to the tip at the bottom left.
            Self::Eyedropper => {
                "M2.6 13.4L3.1 11.6L8.6 6.1L9.9 7.4L4.4 12.9ZM7.9 5.4L10.6 8.1M9.25 6.75L11.6 4.4A1.45 1.45 0 0 0 9.6 2.4L7.25 4.75"
            }
            Self::SquareAndPencil => {
                "M11.46 3.58L10.45 4.58L5.55 4.58A2.12 2.12 0 0 0 3.42 6.71L3.42 11.52A2.12 2.12 0 0 0 5.55 13.64L10.37 13.64A2.12 2.12 0 0 0 12.49 11.52L12.49 6.62L13.5 5.61L13.5 11.52A3.13 3.13 0 0 1 10.37 14.65L5.55 14.65A3.13 3.13 0 0 1 2.42 11.52L2.42 6.71A3.13 3.13 0 0 1 5.55 3.58ZM6.59 10.58A0.06 0.06 0 0 1 6.51 10.5L7.04 9.22A0.16 0.16 0 0 1 7.08 9.17L12.78 3.47A0.1 0.1 0 0 1 12.92 3.47L13.62 4.17A0.1 0.1 0 0 1 13.62 4.31L7.92 10.01A0.16 0.16 0 0 1 7.87 10.04ZM13.57 3.17A0.35 0.35 0 0 1 13.57 2.68L13.83 2.42A0.35 0.35 0 0 1 14.32 2.42L14.67 2.77A0.35 0.35 0 0 1 14.67 3.26L14.4 3.52A0.35 0.35 0 0 1 13.91 3.52Z"
            }
            Self::LockOpen => {
                "M1.92 8.92A1.8 1.8 0 0 1 3.72 7.12L8.03 7.12A1.8 1.8 0 0 1 9.83 8.92L9.83 11.85A1.8 1.8 0 0 1 8.03 13.65L3.72 13.65A1.8 1.8 0 0 1 1.92 11.85ZM6 7.12L6 6.34A3.95 3.95 0 0 1 13.9 6.34L13.9 8.59"
            }
            Self::LockFill => {
                "M3.7 8.18A1.35 1.35 0 0 1 5.05 6.83L10.88 6.83A1.35 1.35 0 0 1 12.23 8.18L12.23 12.79A1.31 1.31 0 0 1 10.92 14.1L5.01 14.1A1.31 1.31 0 0 1 3.7 12.79ZM4.84 7.47L4.84 4.98A3.13 3.13 0 0 1 7.97 1.85L7.97 1.85A3.13 3.13 0 0 1 11.1 4.98L11.1 7.47L10.14 7.47L10.14 4.97A2.17 2.17 0 0 0 7.97 2.8L7.97 2.8A2.17 2.17 0 0 0 5.79 4.97L5.79 7.47Z"
            }
            Self::StopFill => {
                "M2.93 5A1.9 1.9 0 0 1 4.83 3.1L11.01 3.1A1.9 1.9 0 0 1 12.91 5L12.91 11.28A1.9 1.9 0 0 1 11.01 13.18L4.83 13.18A1.9 1.9 0 0 1 2.93 11.28Z"
            }
            Self::SpeakerSlash => {
                "M10.41 12.52A0.34 0.34 0 0 1 10.04 12.47L6.84 9.59L4.77 9.59A0.74 0.74 0 0 1 4.03 8.85L4.03 6.2A0.74 0.74 0 0 1 4.03 6.15M7.35 5L10.04 2.58A0.34 0.34 0 0 1 10.6 2.83L10.6 8.24M2.73 2.61L13.43 13.31"
            }
            Self::SpeakerWave1 => {
                "M2.92 6.68A0.74 0.74 0 0 1 3.66 5.94L5.72 5.94L8.92 3.06A0.34 0.34 0 0 1 9.48 3.31L9.48 12.69A0.34 0.34 0 0 1 8.92 12.94L5.72 10.06L3.66 10.06A0.74 0.74 0 0 1 2.92 9.32ZM12.33 5.71A4.1 4.1 0 0 1 12.33 10.29"
            }
            Self::SpeakerFill => {
                "M3.53 6.71A1.24 1.24 0 0 1 4.77 5.47L6.72 5.47L9.64 2.71A0.79 0.79 0 0 1 10.97 3.28L10.97 12.72A0.79 0.79 0 0 1 9.64 13.29L6.72 10.53L4.77 10.53A1.24 1.24 0 0 1 3.53 9.29Z"
            }
            Self::SpeakerWave1Fill => {
                "M2.42 6.71A1.24 1.24 0 0 1 3.66 5.47L5.61 5.47L8.53 2.71A0.79 0.79 0 0 1 9.86 3.28L9.86 12.72A0.79 0.79 0 0 1 8.53 13.29L5.61 10.53L3.66 10.53A1.24 1.24 0 0 1 2.42 9.29ZM12.74 5.43A4.59 4.59 0 0 1 12.74 10.57A0.49 0.49 0 0 1 11.93 10.02A3.61 3.61 0 0 0 11.93 5.98A0.49 0.49 0 0 1 12.74 5.43Z"
            }
            Self::SpeakerWave2Fill => {
                "M1 6.71A1.24 1.24 0 0 1 2.24 5.47L4.2 5.47L7.12 2.71A0.79 0.79 0 0 1 8.45 3.28L8.45 12.72A0.79 0.79 0 0 1 7.12 13.29L4.2 10.53L2.24 10.53A1.24 1.24 0 0 1 1 9.29ZM11.32 5.43A4.59 4.59 0 0 1 11.32 10.57A0.49 0.49 0 0 1 10.52 10.02A3.61 3.61 0 0 0 10.52 5.98A0.49 0.49 0 0 1 11.32 5.43ZM13.66 3.78A7.54 7.54 0 0 1 13.66 12.22A0.49 0.49 0 0 1 12.85 11.67A6.56 6.56 0 0 0 12.85 4.33A0.49 0.49 0 0 1 13.66 3.78Z"
            }
            Self::SpeakerWave3Fill => {
                "M-0.41 6.71A1.24 1.24 0 0 1 0.83 5.47L2.78 5.47L5.7 2.71A0.79 0.79 0 0 1 7.03 3.28L7.03 12.72A0.79 0.79 0 0 1 5.7 13.29L2.78 10.53L0.83 10.53A1.24 1.24 0 0 1 -0.41 9.29ZM9.91 5.43A4.59 4.59 0 0 1 9.91 10.57A0.49 0.49 0 0 1 9.1 10.02A3.61 3.61 0 0 0 9.1 5.98A0.49 0.49 0 0 1 9.91 5.43ZM12.24 3.78A7.54 7.54 0 0 1 12.24 12.22A0.49 0.49 0 0 1 11.43 11.67A6.56 6.56 0 0 0 11.43 4.33A0.49 0.49 0 0 1 12.24 3.78ZM14.57 2.12A10.51 10.51 0 0 1 14.57 13.88A0.49 0.49 0 0 1 13.76 13.33A9.53 9.53 0 0 0 13.76 2.67A0.49 0.49 0 0 1 14.57 2.12Z"
            }
            Self::SpeakerSlashFill => {
                "M10.92 12.53A0.79 0.79 0 0 1 9.65 12.82L6.72 10.05L4.77 10.05A1.24 1.24 0 0 1 3.53 8.81L3.53 6.24A1.24 1.24 0 0 1 3.83 5.43ZM6.78 4.94L9.65 2.23A0.79 0.79 0 0 1 10.97 2.81L10.97 9.13ZM2.38 2.97A0.5 0.5 0 0 1 3.09 2.26L13.79 12.96A0.5 0.5 0 0 1 13.08 13.67Z"
            }
            Self::Repeat => {
                "M1.79 9.01L1.79 8.23A2.4 2.4 0 0 1 4.19 5.83L12.57 5.83M10.59 8.53L13.29 5.83L10.59 3.13M13.9 7.36L13.9 8.14A2.4 2.4 0 0 1 11.5 10.54L3.12 10.54M5.09 7.84L2.39 10.54L5.09 13.24"
            }
            Self::CheckmarkSquare => {
                "M2.78 5.29A2.4 2.4 0 0 1 5.18 2.89L10.59 2.89A2.4 2.4 0 0 1 12.99 5.29L12.99 10.95A2.4 2.4 0 0 1 10.59 13.35L5.18 13.35A2.4 2.4 0 0 1 2.78 10.95ZM5.64 8.12L7.47 10.21L10.33 6.03"
            }
            Self::Tray => {
                "M1.15 7.99L2.65 4A1.2 1.2 0 0 1 3.78 3.22L12.11 3.22A1.2 1.2 0 0 1 13.23 4L14.74 7.99L14.74 10.97A1.8 1.8 0 0 1 12.94 12.77L2.95 12.77A1.8 1.8 0 0 1 1.15 10.97ZM1.15 7.99L4.96 7.99L5.92 9.53A0.8 0.8 0 0 0 6.59 9.9L9.29 9.9A0.8 0.8 0 0 0 9.97 9.53L10.93 7.99L14.74 7.99"
            }
            Self::DocText => {
                "M3.17 3.57A1.6 1.6 0 0 1 4.77 1.97L9.03 1.97L12.62 5.56L12.62 12.57A1.6 1.6 0 0 1 11.02 14.17L4.77 14.17A1.6 1.6 0 0 1 3.17 12.57ZM9.03 1.97L9.03 5.56L12.62 5.56M5.53 9.29L10.26 9.29M5.53 11.73L10.26 11.73"
            }
            Self::XMarkRectangle => {
                "M1.15 4.67A1.8 1.8 0 0 1 2.95 2.87L12.94 2.87A1.8 1.8 0 0 1 14.74 4.67L14.74 11.61A1.8 1.8 0 0 1 12.94 13.41L2.95 13.41A1.8 1.8 0 0 1 1.15 11.61ZM5.84 6.03L10.05 10.25M5.84 10.25L10.05 6.03"
            }
            Self::PlusRectangle => {
                "M1.15 4.67A1.8 1.8 0 0 1 2.95 2.87L12.94 2.87A1.8 1.8 0 0 1 14.74 4.67L14.74 11.61A1.8 1.8 0 0 1 12.94 13.41L2.95 13.41A1.8 1.8 0 0 1 1.15 11.61ZM5.42 8.14L10.47 8.14M7.94 5.61L7.94 10.67"
            }
            Self::RectangleOnRectangle => {
                "M4.72 7.63A2 2 0 0 1 6.72 5.63L13.11 5.63A2 2 0 0 1 15.11 7.63L15.11 11.9A2 2 0 0 1 13.11 13.9L6.72 13.9A2 2 0 0 1 4.72 11.9ZM11.07 5.63L11.07 4.41A2 2 0 0 0 9.07 2.41L2.68 2.41A2 2 0 0 0 0.68 4.41L0.68 8.68A2 2 0 0 0 2.68 10.68L4.72 10.68"
            }
            Self::RectangleDashed => {
                "M1.15 5.67A2.8 2.8 0 0 1 3.95 2.87M14.74 5.67A2.8 2.8 0 0 0 11.94 2.87M14.74 10.61A2.8 2.8 0 0 1 11.94 13.41M1.15 10.61A2.8 2.8 0 0 0 3.95 13.41M5.5 2.87L10.39 2.87M5.5 13.41L10.39 13.41M1.15 7.51L1.15 8.77M14.74 7.51L14.74 8.77"
            }
            Self::MacWindowOnRectangle => {
                "M4.14 7.4A2 2 0 0 1 6.14 5.4L13.11 5.4A2 2 0 0 1 15.11 7.4L15.11 11.9A2 2 0 0 1 13.11 13.9L6.14 13.9A2 2 0 0 1 4.14 11.9ZM4.14 7.69L15.11 7.69M5.94 6.54h0M7.44 6.54h0M8.94 6.54h0M4.14 2.41L2.68 2.41A2 2 0 0 0 0.68 4.41L0.68 5.4"
            }
            Self::ArrowRightCircle => {
                "M13.64 8.13A5.77 5.77 0 0 1 2.1 8.13A5.77 5.77 0 0 1 13.64 8.13M5.22 8.13L10.52 8.13M8.56 10.09L10.52 8.13L8.56 6.17"
            }
            Self::ArrowLeftCircle => {
                "M13.64 8.13A5.77 5.77 0 0 1 2.1 8.13A5.77 5.77 0 0 1 13.64 8.13M10.52 8.13L5.22 8.13M7.18 6.17L5.22 8.13L7.18 10.09"
            }
            Self::ArrowUpCircle => {
                "M13.64 8.13A5.77 5.77 0 0 1 2.1 8.13A5.77 5.77 0 0 1 13.64 8.13M7.87 10.78L7.87 5.48M9.83 7.44L7.87 5.48L5.91 7.44"
            }
            Self::ChevronRightCircle => {
                "M13.64 8.13A5.77 5.77 0 0 1 2.1 8.13A5.77 5.77 0 0 1 13.64 8.13M6.85 5.91L9.07 8.13L6.85 10.35"
            }
            Self::ChevronLeftCircle => {
                "M13.64 8.13A5.77 5.77 0 0 1 2.1 8.13A5.77 5.77 0 0 1 13.64 8.13M8.89 5.91L6.67 8.13L8.89 10.35"
            }
            Self::PlayCircle => {
                "M13.64 8.13A5.77 5.77 0 0 1 2.1 8.13A5.77 5.77 0 0 1 13.64 8.13M6.95 6.22A0.6 0.6 0 0 0 6.05 6.74L6.05 9.52A0.6 0.6 0 0 0 6.95 10.04L9.38 8.65A0.6 0.6 0 0 0 9.38 7.61Z"
            }
            Self::PauseCircle => {
                "M13.64 8.13A5.77 5.77 0 0 1 2.1 8.13A5.77 5.77 0 0 1 13.64 8.13M6.66 5.59L6.66 10.67M9.08 5.59L9.08 10.67"
            }
            // Solid: its teeth are thinner than the stroke.
            Self::Gear => {
                "M13.91 7.5L14.8 7.65A0.33 0.33 0 0 1 15.16 7.98A0.33 0.33 0 0 1 14.8 8.31L13.91 8.46A5.94 5.94 0 0 1 13.83 9.05L14.65 9.43A0.33 0.33 0 0 1 14.92 9.84A0.33 0.33 0 0 1 14.48 10.07L13.58 9.98A5.94 5.94 0 0 1 13.35 10.53L14.05 11.1A0.33 0.33 0 0 1 14.2 11.57A0.33 0.33 0 0 1 13.72 11.68L12.87 11.36A5.94 5.94 0 0 1 12.51 11.83L13.04 12.57A0.33 0.33 0 0 1 13.06 13.06A0.33 0.33 0 0 1 12.57 13.04L11.83 12.51A5.94 5.94 0 0 1 11.36 12.87L11.68 13.72A0.33 0.33 0 0 1 11.57 14.2A0.33 0.33 0 0 1 11.1 14.05L10.53 13.35A5.94 5.94 0 0 1 9.98 13.58L10.07 14.48A0.33 0.33 0 0 1 9.84 14.92A0.33 0.33 0 0 1 9.43 14.65L9.05 13.83A5.94 5.94 0 0 1 8.46 13.91L8.31 14.8A0.33 0.33 0 0 1 7.98 15.16A0.33 0.33 0 0 1 7.65 14.8L7.5 13.91A5.94 5.94 0 0 1 6.91 13.83L6.54 14.65A0.33 0.33 0 0 1 6.12 14.92A0.33 0.33 0 0 1 5.9 14.48L5.98 13.58A5.94 5.94 0 0 1 5.43 13.35L4.86 14.05A0.33 0.33 0 0 1 4.39 14.2A0.33 0.33 0 0 1 4.29 13.72L4.6 12.87A5.94 5.94 0 0 1 4.13 12.51L3.4 13.04A0.33 0.33 0 0 1 2.9 13.06A0.33 0.33 0 0 1 2.93 12.57L3.45 11.83A5.94 5.94 0 0 1 3.09 11.36L2.24 11.68A0.33 0.33 0 0 1 1.76 11.57A0.33 0.33 0 0 1 1.91 11.1L2.61 10.53A5.94 5.94 0 0 1 2.38 9.98L1.48 10.07A0.33 0.33 0 0 1 1.05 9.84A0.33 0.33 0 0 1 1.31 9.43L2.13 9.05A5.94 5.94 0 0 1 2.06 8.46L1.17 8.31A0.33 0.33 0 0 1 0.8 7.98A0.33 0.33 0 0 1 1.17 7.65L2.06 7.5A5.94 5.94 0 0 1 2.13 6.91L1.31 6.54A0.33 0.33 0 0 1 1.05 6.12A0.33 0.33 0 0 1 1.48 5.9L2.38 5.98A5.94 5.94 0 0 1 2.61 5.43L1.91 4.86A0.33 0.33 0 0 1 1.76 4.39A0.33 0.33 0 0 1 2.24 4.29L3.09 4.6A5.94 5.94 0 0 1 3.45 4.13L2.93 3.4A0.33 0.33 0 0 1 2.9 2.9A0.33 0.33 0 0 1 3.4 2.93L4.13 3.45A5.94 5.94 0 0 1 4.6 3.09L4.29 2.24A0.33 0.33 0 0 1 4.39 1.76A0.33 0.33 0 0 1 4.86 1.91L5.43 2.61A5.94 5.94 0 0 1 5.98 2.38L5.9 1.48A0.33 0.33 0 0 1 6.12 1.05A0.33 0.33 0 0 1 6.54 1.31L6.91 2.13A5.94 5.94 0 0 1 7.5 2.06L7.65 1.17A0.33 0.33 0 0 1 7.98 0.8A0.33 0.33 0 0 1 8.31 1.17L8.46 2.06A5.94 5.94 0 0 1 9.05 2.13L9.43 1.31A0.33 0.33 0 0 1 9.84 1.05A0.33 0.33 0 0 1 10.07 1.48L9.98 2.38A5.94 5.94 0 0 1 10.53 2.61L11.1 1.91A0.33 0.33 0 0 1 11.57 1.76A0.33 0.33 0 0 1 11.68 2.24L11.36 3.09A5.94 5.94 0 0 1 11.83 3.45L12.57 2.93A0.33 0.33 0 0 1 13.06 2.9A0.33 0.33 0 0 1 13.04 3.4L12.51 4.13A5.94 5.94 0 0 1 12.87 4.6L13.72 4.29A0.33 0.33 0 0 1 14.2 4.39A0.33 0.33 0 0 1 14.05 4.86L13.35 5.43A5.94 5.94 0 0 1 13.58 5.98L14.48 5.9A0.33 0.33 0 0 1 14.92 6.12A0.33 0.33 0 0 1 14.65 6.54L13.83 6.91A5.94 5.94 0 0 1 13.91 7.5ZM8.81 8.42L12.25 8.42A0.68 0.68 0 0 1 12.91 9.27A5.13 5.13 0 0 1 6.59 12.92A0.68 0.68 0 0 1 6.18 11.93L7.91 8.94A1.04 1.04 0 0 1 8.81 8.42ZM7.14 8.5L5.41 11.48A0.68 0.68 0 0 1 4.35 11.63A5.13 5.13 0 0 1 4.35 4.33A0.68 0.68 0 0 1 5.41 4.47L7.14 7.46A1.04 1.04 0 0 1 7.14 8.5ZM7.91 7.01L6.18 4.03A0.68 0.68 0 0 1 6.59 3.03A5.13 5.13 0 0 1 12.91 6.68A0.68 0.68 0 0 1 12.25 7.53L8.81 7.53A1.04 1.04 0 0 1 7.91 7.01ZM8.28 7.99A0.35 0.35 0 0 1 7.93 8.34A0.35 0.35 0 0 1 7.59 7.99A0.35 0.35 0 0 1 7.93 7.64A0.35 0.35 0 0 1 8.28 7.99Z"
            }
            Self::SquaresBelowRectangle => {
                "M0.75 4.09A1.71 1.71 0 0 1 2.46 2.38L13.54 2.38A1.71 1.71 0 0 1 15.25 4.09L15.25 8.67A1.71 1.71 0 0 1 13.54 10.38L2.46 10.38A1.71 1.71 0 0 1 0.75 8.67ZM1.75 4.27L1.75 8.49A0.89 0.89 0 0 0 2.64 9.38L13.36 9.38A0.89 0.89 0 0 0 14.25 8.49L14.25 4.27A0.89 0.89 0 0 0 13.36 3.38L2.64 3.38A0.89 0.89 0 0 0 1.75 4.27ZM1.06 11.94A0.31 0.31 0 0 1 1.37 11.63L2.71 11.63A0.31 0.31 0 0 1 3.02 11.94L3.02 13.24A0.31 0.31 0 0 1 2.71 13.55L1.37 13.55A0.31 0.31 0 0 1 1.06 13.24ZM4.04 11.94A0.31 0.31 0 0 1 4.35 11.63L5.68 11.63A0.31 0.31 0 0 1 5.99 11.94L5.99 13.24A0.31 0.31 0 0 1 5.68 13.55L4.35 13.55A0.31 0.31 0 0 1 4.04 13.24ZM7.01 11.94A0.31 0.31 0 0 1 7.32 11.63L8.66 11.63A0.31 0.31 0 0 1 8.97 11.94L8.97 13.24A0.31 0.31 0 0 1 8.66 13.55L7.32 13.55A0.31 0.31 0 0 1 7.01 13.24ZM9.99 11.94A0.31 0.31 0 0 1 10.3 11.63L11.63 11.63A0.31 0.31 0 0 1 11.94 11.94L11.94 13.24A0.31 0.31 0 0 1 11.63 13.55L10.3 13.55A0.31 0.31 0 0 1 9.99 13.24ZM12.96 11.94A0.31 0.31 0 0 1 13.27 11.63L14.61 11.63A0.31 0.31 0 0 1 14.92 11.94L14.92 13.24A0.31 0.31 0 0 1 14.61 13.55L13.27 13.55A0.31 0.31 0 0 1 12.96 13.24Z"
            }
            Self::WrenchAndScrewdriver => {
                "M14.51 6.75A3.66 3.66 0 0 1 9.34 6.75A3.66 3.66 0 0 1 9.34 1.57L9.92 2.15A2.84 2.84 0 0 0 9.92 6.17A2.84 2.84 0 0 0 13.94 6.17ZM12.84 1.91A2.27 2.27 0 0 0 9.92 2.15L9.34 1.57A3.08 3.08 0 0 1 13.42 1.33L12.84 1.91ZM14.17 3.25L14.17 3.25L14.76 2.66A3.08 3.08 0 0 1 14.51 6.75L13.94 6.17A2.27 2.27 0 0 0 14.17 3.25ZM14.93 2.49L15.23 3.32L13.55 5A0.9 0.9 0 0 1 12.28 5L11.08 3.8A0.9 0.9 0 0 1 11.08 2.53L12.76 0.86L13.6 1.15L11.65 3.1A0.1 0.1 0 0 0 11.65 3.24L12.85 4.44A0.1 0.1 0 0 0 12.98 4.44ZM8.82 5.32L9.4 5.89L8.07 7.23L7.49 6.65ZM8.07 7.23A18.9 18.9 0 0 1 2.67 11L2.33 10.26A18.08 18.08 0 0 0 7.49 6.65ZM2.33 10.26L2.67 11A1.82 1.82 0 0 0 2.15 13.93L1.58 14.51A2.63 2.63 0 0 1 2.33 10.26ZM10.77 7.26L9.44 8.6L8.86 8.02L10.19 6.68ZM8.86 8.02L9.44 8.6A18.08 18.08 0 0 0 5.83 13.76L5.08 13.41A18.9 18.9 0 0 1 8.86 8.02ZM5.83 13.76A2.63 2.63 0 0 1 1.58 14.51L2.15 13.93A1.82 1.82 0 0 0 5.08 13.41ZM3.87 13.29A0.76 0.76 0 0 1 2.79 13.29A0.76 0.76 0 0 1 2.79 12.22A0.76 0.76 0 0 1 3.87 12.22A0.76 0.76 0 0 1 3.87 13.29ZM8.93 5.88L8.32 6.49L3.95 2.12A0.83 0.83 0 0 0 2.78 2.12L1.7 3.2A0.83 0.83 0 0 0 1.7 4.38L5.84 8.52L5.23 9.13L1.1 5A1.7 1.7 0 0 1 1.1 2.59L2.16 1.52A1.7 1.7 0 0 1 4.57 1.52ZM3.38 3.36A0.23 0.23 0 0 1 3.38 3.03A0.23 0.23 0 0 1 3.71 3.03L6.02 5.34A0.23 0.23 0 0 1 6.02 5.67A0.23 0.23 0 0 1 5.69 5.67ZM2.61 4.13A0.23 0.23 0 0 1 2.61 3.81A0.23 0.23 0 0 1 2.93 3.81L5.24 6.11A0.23 0.23 0 0 1 5.24 6.44A0.23 0.23 0 0 1 4.91 6.44ZM9.33 8.14L12.28 11.1A0.24 0.24 0 0 0 12.39 11.16L13.19 11.37A0.44 0.44 0 0 1 13.44 11.55L14.85 13.66A0.44 0.44 0 0 1 14.8 14.22L13.79 15.22A0.44 0.44 0 0 1 13.24 15.27L11.13 13.87A0.44 0.44 0 0 1 10.95 13.61L10.73 12.81A0.24 0.24 0 0 0 10.67 12.7L7.72 9.75L8.33 9.14L11.54 12.36A0.08 0.08 0 0 1 11.56 12.39L11.8 13.14A0.08 0.08 0 0 0 11.82 13.18L13.31 14.36A0.08 0.08 0 0 0 13.42 14.35L13.93 13.84A0.08 0.08 0 0 0 13.93 13.74L12.76 12.25A0.08 0.08 0 0 0 12.72 12.22L11.96 11.98A0.08 0.08 0 0 1 11.93 11.96L8.72 8.75Z"
            }
            Self::Person2 | Self::Person2Fill => {
                "M6.50 5.30A1.90 1.90 0 0 1 2.70 5.30A1.90 1.90 0 0 1 6.50 5.30ZM1.20 13.00A3.40 3.60 0 0 1 8.00 13.00ZM13.50 4.90A2.30 2.30 0 0 1 8.90 4.90A2.30 2.30 0 0 1 13.50 4.90ZM7.30 13.00A3.90 4.10 0 0 1 15.10 13.00Z"
            }
            Self::OpticalDisc => {
                "M13.60 8.00A5.60 5.60 0 0 1 2.40 8.00A5.60 5.60 0 0 1 13.60 8.00ZM9.50 8.00A1.50 1.50 0 0 1 6.50 8.00A1.50 1.50 0 0 1 9.50 8.00Z"
            }
            Self::Pc => {
                "M3.60 2.60L12.40 2.60A1.2 1.2 0 0 1 13.60 3.80L13.60 9.60A1.2 1.2 0 0 1 12.40 10.80L3.60 10.80A1.2 1.2 0 0 1 2.40 9.60L2.40 3.80A1.2 1.2 0 0 1 3.60 2.60ZM8.00 10.80L8.00 13.40M5.40 13.40L10.60 13.40"
            }
            Self::CircleBadge2 => {
                "M11.06 8A4.76 4.76 0 0 1 6.3 12.76A4.76 4.76 0 0 1 1.53 8A4.76 4.76 0 0 1 6.3 3.24A4.76 4.76 0 0 1 11.06 8ZM10 8A3.71 3.71 0 0 0 6.3 4.29A3.71 3.71 0 0 0 2.59 8A3.71 3.71 0 0 0 6.3 11.7A3.71 3.71 0 0 0 10 8ZM7.28 3.88A4.76 4.76 0 1 1 7.28 12.12A4.23 4.23 0 0 0 8.61 11.55A3.71 3.71 0 1 0 8.61 4.45A4.23 4.23 0 0 0 7.28 3.88Z"
            }
            Self::Info => {
                "M5.3 6.7A0.49 0.49 0 0 1 5.79 6.2L8.7 6.2A0.22 0.22 0 0 1 8.92 6.43L8.92 13.02L10.73 13.02A0.49 0.49 0 0 1 11.23 13.51L11.23 13.52A0.49 0.49 0 0 1 10.73 14.01L5.63 14.01A0.49 0.49 0 0 1 5.13 13.52L5.13 13.51A0.49 0.49 0 0 1 5.63 13.02L7.8 13.02L7.8 7.2L5.79 7.2A0.49 0.49 0 0 1 5.3 6.7ZM9.06 2.96A0.98 0.98 0 0 1 8.08 3.93A0.98 0.98 0 0 1 7.11 2.96A0.98 0.98 0 0 1 8.08 1.98A0.98 0.98 0 0 1 9.06 2.96Z"
            }
            Self::ListBulletIndent => {
                "M3.9 4.4h10M7 8.1h6.9M7 11.8h6.9M1.93 4.4A0.33 0.33 0 0 1 1.27 4.4A0.33 0.33 0 0 1 1.93 4.4M5.03 8.1A0.33 0.33 0 0 1 4.37 8.1A0.33 0.33 0 0 1 5.03 8.1M5.03 11.8A0.33 0.33 0 0 1 4.37 11.8A0.33 0.33 0 0 1 5.03 11.8"
            }
            Self::SunMaxFill => {
                "M10.63 7.97A2.67 2.67 0 0 1 7.95 10.64A2.67 2.67 0 0 1 5.28 7.97A2.67 2.67 0 0 1 7.95 5.3A2.67 2.67 0 0 1 10.63 7.97ZM12.8 8.01L14.21 8.01M12.8 7.93L14.21 7.93M11.35 11.43L12.35 12.43M11.41 11.37L12.41 12.37M7.91 12.82L7.91 14.23M8 12.82L8 14.23M4.5 11.37L3.5 12.37M4.56 11.43L3.56 12.43M3.11 7.93L1.7 7.93M3.11 8.01L1.7 8.01M4.56 4.51L3.56 3.52M4.5 4.57L3.5 3.58M8 3.12L8 1.72M7.91 3.12L7.91 1.72M11.41 4.57L12.41 3.58M11.35 4.51L12.35 3.52"
            }
            // A dot is the stroke round a small eight-sided line: an arc tighter than the stroke comes out hollow.
            Self::SunMinFill => {
                "M10.66 7.98A2.67 2.67 0 0 1 7.98 10.66A2.67 2.67 0 0 1 5.31 7.98A2.67 2.67 0 0 1 7.98 5.31A2.67 2.67 0 0 1 10.66 7.98ZM13.67 7.98L13.63 8.09L13.52 8.13L13.42 8.09L13.37 7.98L13.42 7.88L13.52 7.84L13.63 7.88ZM12.05 11.9L12 12L11.9 12.05L11.79 12L11.75 11.9L11.79 11.79L11.9 11.75L12 11.79ZM8.13 13.52L8.09 13.63L7.98 13.67L7.88 13.63L7.84 13.52L7.88 13.42L7.98 13.37L8.09 13.42ZM4.22 11.9L4.17 12L4.07 12.05L3.97 12L3.92 11.9L3.97 11.79L4.07 11.75L4.17 11.79ZM2.6 7.98L2.55 8.09L2.45 8.13L2.34 8.09L2.3 7.98L2.34 7.88L2.45 7.84L2.55 7.88ZM4.22 4.07L4.17 4.17L4.07 4.22L3.97 4.17L3.92 4.07L3.97 3.97L4.07 3.92L4.17 3.97ZM8.13 2.45L8.09 2.55L7.98 2.6L7.88 2.55L7.84 2.45L7.88 2.34L7.98 2.3L8.09 2.34ZM12.05 4.07L12 4.17L11.9 4.22L11.79 4.17L11.75 4.07L11.79 3.97L11.9 3.92L12 3.97Z"
            }
            Self::GameController => {
                "M8 2.8A24.32 24.32 0 0 0 2.8 3.37A1.2 1.2 0 0 0 2.01 3.95A24.74 24.74 0 0 0 0 8.55A11.28 11.28 0 0 0 -0.51 11.18A1.85 1.85 0 0 0 2.74 12.51L4.08 10.95A1.28 1.28 0 0 1 5.05 10.5L10.95 10.5A1.28 1.28 0 0 1 11.92 10.95L13.26 12.51A1.85 1.85 0 0 0 16.51 11.18A11.28 11.28 0 0 0 16 8.55A24.74 24.74 0 0 0 13.99 3.95A1.2 1.2 0 0 0 13.2 3.37A24.32 24.32 0 0 0 8 2.8ZM12.27 5.73L12.15 6.03L11.85 6.15L11.56 6.03L11.43 5.73L11.56 5.44L11.85 5.32L12.15 5.44ZM10.43 7.59L10.31 7.88L10.02 8L9.72 7.88L9.6 7.59L9.72 7.29L10.02 7.17L10.31 7.29ZM3.44 6.71L6.63 6.71M5.04 5.12L5.04 8.31"
            }
            Self::LightMax => {
                "M5.52 11.65L10.39 11.65M5.52 11.56L10.39 11.56M7.91 4.25L7.91 6.35M8 4.25L8 6.35M0.61 11.65L2.7 11.65M0.61 11.56L2.7 11.56M13.21 11.65L15.29 11.65M13.21 11.56L15.29 11.56M2.68 6.4L4.14 7.87M2.75 6.34L4.21 7.81M13.16 6.34L11.7 7.81M13.22 6.4L11.76 7.87"
            }
            Self::Timer => {
                "M7.46 1.63A6.37 6.37 0 1 1 3.14 3.82L3.94 4.51A5.32 5.32 0 1 0 7.55 2.67ZM4.07 4.16A0.52 0.52 0 0 1 3.54 4.69A0.52 0.52 0 0 1 3.02 4.16A0.52 0.52 0 0 1 3.54 3.64A0.52 0.52 0 0 1 4.07 4.16ZM7.5 1.61L8.39 1.61L8.39 4.14L7.5 4.14ZM8.39 4.14A0.44 0.44 0 0 1 7.95 4.59A0.44 0.44 0 0 1 7.5 4.14A0.44 0.44 0 0 1 7.95 3.7A0.44 0.44 0 0 1 8.39 4.14ZM8.98 7.99A0.99 0.99 0 0 1 7.99 8.98A0.99 0.99 0 0 1 7 7.99A0.99 0.99 0 0 1 7.99 7A0.99 0.99 0 0 1 8.98 7.99ZM5.59 5.26A0.33 0.33 0 0 1 5.26 5.59A0.33 0.33 0 0 1 4.94 5.26A0.33 0.33 0 0 1 5.26 4.94A0.33 0.33 0 0 1 5.59 5.26ZM8.56 7.18L7.18 8.56L5 5.45L5.45 5Z"
            }
            Self::Waveform => {
                "M2.7 7.05L2.7 8.93M4.81 4.49L4.81 11.49M6.91 1.98L6.91 14.01M9 5.25L9 10.73M11.11 3.36L11.11 12.62M13.21 6.51L13.21 9.47"
            }
            Self::Robot => {
                "M4.5 5H11.5A2 2 0 0 1 13.5 7V11A2 2 0 0 1 11.5 13H4.5A2 2 0 0 1 2.5 11V7A2 2 0 0 1 4.5 5ZM8 5V2.8M8.8 2A0.8 0.8 0 1 1 7.2 2A0.8 0.8 0 1 1 8.8 2ZM6.7 8.6A0.7 0.7 0 1 1 5.3 8.6A0.7 0.7 0 1 1 6.7 8.6ZM10.7 8.6A0.7 0.7 0 1 1 9.3 8.6A0.7 0.7 0 1 1 10.7 8.6ZM6.3 11H9.7M1 8V10M15 8V10"
            }
            Self::Switch2 => {
                "M2.01 4.95A2.85 2.85 0 0 1 4.86 2.1L11.05 2.1A2.85 2.85 0 0 1 13.9 4.95A2.85 2.85 0 0 1 11.05 7.8L4.86 7.8A2.85 2.85 0 0 1 2.01 4.95ZM2.97 4.95A1.91 1.91 0 0 1 4.88 3.04L11.03 3.04A1.91 1.91 0 0 1 12.94 4.95A1.91 1.91 0 0 1 11.03 6.86L4.88 6.86A1.91 1.91 0 0 1 2.97 4.95ZM3.42 4.95A1.48 1.48 0 0 1 4.9 3.47L6.82 3.47A1.48 1.48 0 0 1 8.29 4.95A1.48 1.48 0 0 1 6.82 6.42L4.9 6.42A1.48 1.48 0 0 1 3.42 4.95ZM2.02 11.34A2.56 2.56 0 0 1 4.59 8.77L11.33 8.77A2.56 2.56 0 0 1 13.89 11.34A2.56 2.56 0 0 1 11.33 13.9L4.59 13.9A2.56 2.56 0 0 1 2.02 11.34ZM7.8 11.32A1.59 1.59 0 0 1 9.39 9.72L11.39 9.72A1.59 1.59 0 0 1 12.98 11.32A1.59 1.59 0 0 1 11.39 12.91L9.39 12.91A1.59 1.59 0 0 1 7.8 11.32Z"
            }
            Self::FolderBadgePlus => {
                "M1.29 4.74A1.8 1.8 0 0 1 3.09 2.94L5.94 2.94A1 1 0 0 1 6.8 3.43L8.11 5.63L12.52 5.63A1.8 1.8 0 0 1 14.32 7.43L14.32 11.46A1.8 1.8 0 0 1 12.52 13.26L3.09 13.26A1.8 1.8 0 0 1 1.29 11.46ZM1.29 6.93L14.32 6.93M12.9 1.3L12.9 4.9M11.1 3.1L14.7 3.1"
            }
            Self::BellBadgeFill => {
                "M8.67 2.09A1.24 1.24 0 0 0 7.95 1.86A1.24 1.24 0 0 0 6.76 2.74A0.74 0.74 0 0 1 6.38 3.19A4.49 4.49 0 0 0 3.9 6.87L3.77 8.56A2.98 2.98 0 0 1 2.41 10.83A0.9 0.9 0 0 0 2.9 12.49L13 12.49A0.9 0.9 0 0 0 13.48 10.83A2.98 2.98 0 0 1 12.13 8.56L12 6.87A4.49 4.49 0 0 0 11.99 6.83A3.01 3.01 0 0 1 8.67 2.09ZM13.17 3.98A2.15 2.15 0 0 1 11.02 6.13A2.15 2.15 0 0 1 8.86 3.98A2.15 2.15 0 0 1 11.02 1.82A2.15 2.15 0 0 1 13.17 3.98ZM6.01 13.35L9.88 13.35A1.96 1.96 0 0 1 7.95 15A1.96 1.96 0 0 1 6.01 13.35Z"
            }
            Self::Hourglass => {
                "M7.96 2.25L5.22 2.25A0.96 0.96 0 0 0 4.29 3.45A7.31 7.31 0 0 0 6.79 7.35A0.82 0.82 0 0 1 7.09 7.99A0.82 0.82 0 0 1 6.79 8.63A7.31 7.31 0 0 0 4.29 12.52A0.96 0.96 0 0 0 5.22 13.72L7.96 13.72L10.7 13.72A0.96 0.96 0 0 0 11.64 12.52A7.31 7.31 0 0 0 9.14 8.63A0.82 0.82 0 0 1 8.83 7.99A0.82 0.82 0 0 1 9.14 7.35A7.31 7.31 0 0 0 11.64 3.45A0.96 0.96 0 0 0 10.7 2.25ZM6.19 5.81A0.31 0.31 0 0 1 6.39 5.27L9.55 5.27A0.31 0.31 0 0 1 9.75 5.81L8.22 7.18A0.08 0.08 0 0 0 8.2 7.24L8.2 10.4A0.08 0.08 0 0 0 8.22 10.46L10.23 12.32A0.34 0.34 0 0 1 9.99 12.91L5.95 12.91A0.34 0.34 0 0 1 5.72 12.32L7.72 10.46A0.08 0.08 0 0 0 7.75 10.4L7.75 7.24A0.08 0.08 0 0 0 7.72 7.18Z"
            }
            Self::HandRaisedFill => {
                "M3.5 4.47A0.67 0.67 0 0 1 4.17 3.8L4.17 3.8A0.67 0.67 0 0 1 4.84 4.47L4.84 7.77A0.3 0.3 0 0 0 5.14 8.07L5.1 8.07A0.3 0.3 0 0 0 5.4 7.77L5.4 2.51A0.67 0.67 0 0 1 6.07 1.84A0.67 0.67 0 0 1 6.74 2.51L6.74 7.28A0.12 0.12 0 0 0 6.86 7.4L7.21 7.4A0.12 0.12 0 0 0 7.33 7.28L7.33 1.98A0.67 0.67 0 0 1 8 1.31L8 1.31A0.67 0.67 0 0 1 8.67 1.98L8.67 7.24A0.3 0.3 0 0 0 8.98 7.54L8.92 7.54A0.3 0.3 0 0 0 9.22 7.24L9.22 2.89A0.67 0.67 0 0 1 9.89 2.22L9.89 2.22A0.67 0.67 0 0 1 10.56 2.89L10.56 9.5A0.24 0.24 0 0 0 10.75 9.73A0.24 0.24 0 0 0 11.01 9.61L12.21 7.14A0.66 0.66 0 0 1 12.92 6.78L12.9 6.78A0.66 0.66 0 0 1 13.42 7.6L12.98 9.22A12.24 12.24 0 0 1 12.2 11.32L11.67 12.42A3.9 3.9 0 0 1 8.16 14.62L7.56 14.62A4.06 4.06 0 0 1 3.5 10.56Z"
            }
            // No public symbol: drawn from the numbers of System Settings' tile, a unit of the grid a pixel of it.
            Self::LockScreen => {
                "M5.62 5.09L5.62 3.85A2.38 2.38 0 0 1 8 1.46A2.38 2.38 0 0 1 10.38 3.85L10.38 5.09L10.39 5.09A0.81 0.81 0 0 1 11.21 5.9L11.21 9.53A1.08 1.08 0 0 1 10.12 10.62L5.88 10.62A1.08 1.08 0 0 1 4.79 9.53L4.79 5.9A0.81 0.81 0 0 1 5.61 5.09ZM6.58 5.09L6.58 3.85A1.42 1.42 0 0 1 8 2.42A1.42 1.42 0 0 1 9.43 3.85L9.43 5.09ZM4.07 13.47A0.99 0.99 0 0 1 3.08 14.46A0.99 0.99 0 0 1 2.09 13.47A0.99 0.99 0 0 1 3.08 12.48A0.99 0.99 0 0 1 4.07 13.47ZM7.35 13.47A0.99 0.99 0 0 1 6.36 14.46A0.99 0.99 0 0 1 5.37 13.47A0.99 0.99 0 0 1 6.36 12.48A0.99 0.99 0 0 1 7.35 13.47ZM10.63 13.47A0.99 0.99 0 0 1 9.64 14.46A0.99 0.99 0 0 1 8.65 13.47A0.99 0.99 0 0 1 9.64 12.48A0.99 0.99 0 0 1 10.63 13.47ZM13.91 13.47A0.99 0.99 0 0 1 12.92 14.46A0.99 0.99 0 0 1 11.93 13.47A0.99 0.99 0 0 1 12.92 12.48A0.99 0.99 0 0 1 13.91 13.47Z"
            }
            Self::ComputerMouseFill => {
                "M3.74 5.87A29.3 29.3 0 0 0 3.74 11.35A3.8 3.8 0 0 0 5.39 14.13A3.86 3.86 0 0 0 7.56 14.8L8.39 14.8A3.86 3.86 0 0 0 10.56 14.13A3.8 3.8 0 0 0 12.21 11.35A29.3 29.3 0 0 0 12.21 5.87ZM7.55 1.16A6.23 6.23 0 0 0 5.99 1.47A2.98 2.98 0 0 0 4 3.81A29.3 29.3 0 0 0 3.83 5.02L7.55 5.02ZM12.12 5.02A29.3 29.3 0 0 0 11.95 3.81A2.98 2.98 0 0 0 9.96 1.47A6.23 6.23 0 0 0 8.4 1.16L8.4 5.02Z"
            }
            Self::KeyboardFill => {
                "M0.1 4.63A1.58 1.58 0 0 1 1.68 3.05L14.24 3.05A1.58 1.58 0 0 1 15.83 4.63L15.83 11.35A1.58 1.58 0 0 1 14.24 12.93L1.68 12.93A1.58 1.58 0 0 1 0.1 11.35ZM2.18 5.62A0.3 0.3 0 0 1 2.48 5.32L3.06 5.32A0.3 0.3 0 0 1 3.35 5.62L3.35 6.2A0.3 0.3 0 0 1 3.06 6.49L2.48 6.49A0.3 0.3 0 0 1 2.18 6.2ZM4.26 5.62A0.3 0.3 0 0 1 4.55 5.32L5.13 5.32A0.3 0.3 0 0 1 5.43 5.62L5.43 6.2A0.3 0.3 0 0 1 5.13 6.49L4.55 6.49A0.3 0.3 0 0 1 4.26 6.2ZM6.33 5.62A0.3 0.3 0 0 1 6.63 5.32L7.2 5.32A0.3 0.3 0 0 1 7.5 5.62L7.5 6.2A0.3 0.3 0 0 1 7.2 6.49L6.63 6.49A0.3 0.3 0 0 1 6.33 6.2ZM8.4 5.62A0.3 0.3 0 0 1 8.7 5.32L9.28 5.32A0.3 0.3 0 0 1 9.57 5.62L9.57 6.2A0.3 0.3 0 0 1 9.28 6.49L8.7 6.49A0.3 0.3 0 0 1 8.4 6.2ZM10.47 5.62A0.3 0.3 0 0 1 10.77 5.32L11.35 5.32A0.3 0.3 0 0 1 11.64 5.62L11.64 6.2A0.3 0.3 0 0 1 11.35 6.49L10.77 6.49A0.3 0.3 0 0 1 10.47 6.2ZM12.55 5.62A0.3 0.3 0 0 1 12.84 5.32L13.42 5.32A0.3 0.3 0 0 1 13.72 5.62L13.72 6.2A0.3 0.3 0 0 1 13.42 6.49L12.84 6.49A0.3 0.3 0 0 1 12.55 6.2ZM2.18 7.69A0.3 0.3 0 0 1 2.48 7.4L3.06 7.4A0.3 0.3 0 0 1 3.35 7.69L3.35 8.27A0.3 0.3 0 0 1 3.06 8.57L2.48 8.57A0.3 0.3 0 0 1 2.18 8.27ZM4.26 7.69A0.3 0.3 0 0 1 4.55 7.4L5.13 7.4A0.3 0.3 0 0 1 5.43 7.69L5.43 8.27A0.3 0.3 0 0 1 5.13 8.57L4.55 8.57A0.3 0.3 0 0 1 4.26 8.27ZM6.33 7.69A0.3 0.3 0 0 1 6.63 7.4L7.2 7.4A0.3 0.3 0 0 1 7.5 7.69L7.5 8.27A0.3 0.3 0 0 1 7.2 8.57L6.63 8.57A0.3 0.3 0 0 1 6.33 8.27ZM8.4 7.69A0.3 0.3 0 0 1 8.7 7.4L9.28 7.4A0.3 0.3 0 0 1 9.57 7.69L9.57 8.27A0.3 0.3 0 0 1 9.28 8.57L8.7 8.57A0.3 0.3 0 0 1 8.4 8.27ZM10.47 7.69A0.3 0.3 0 0 1 10.77 7.4L11.35 7.4A0.3 0.3 0 0 1 11.64 7.69L11.64 8.27A0.3 0.3 0 0 1 11.35 8.57L10.77 8.57A0.3 0.3 0 0 1 10.47 8.27ZM12.55 7.69A0.3 0.3 0 0 1 12.84 7.4L13.42 7.4A0.3 0.3 0 0 1 13.72 7.69L13.72 8.27A0.3 0.3 0 0 1 13.42 8.57L12.84 8.57A0.3 0.3 0 0 1 12.55 8.27ZM2.18 9.76A0.3 0.3 0 0 1 2.48 9.47L3.06 9.47A0.3 0.3 0 0 1 3.35 9.76L3.35 10.34A0.3 0.3 0 0 1 3.06 10.64L2.48 10.64A0.3 0.3 0 0 1 2.18 10.34ZM4.26 9.76A0.3 0.3 0 0 1 4.55 9.47L11.34 9.47A0.3 0.3 0 0 1 11.64 9.76L11.64 10.34A0.3 0.3 0 0 1 11.34 10.64L4.55 10.64A0.3 0.3 0 0 1 4.26 10.34ZM12.55 9.76A0.3 0.3 0 0 1 12.84 9.47L13.42 9.47A0.3 0.3 0 0 1 13.72 9.76L13.72 10.34A0.3 0.3 0 0 1 13.42 10.64L12.84 10.64A0.3 0.3 0 0 1 12.55 10.34Z"
            }
            Self::SquareStack3dUpFill => {
                "M7.55 1.81A0.85 0.85 0 0 1 8.4 1.81L13.89 4.95A0.85 0.85 0 0 1 13.89 6.42L8.4 9.57A0.85 0.85 0 0 1 7.55 9.57L2.06 6.42A0.85 0.85 0 0 1 2.06 4.95ZM1.64 8.57A0.51 0.51 0 0 1 2.34 8.38L7.92 11.63A0.12 0.12 0 0 0 8.04 11.63L13.61 8.38A0.51 0.51 0 0 1 14.32 8.57A0.51 0.51 0 0 1 14.13 9.27L8.32 12.65A0.67 0.67 0 0 1 7.64 12.65L1.82 9.27A0.51 0.51 0 0 1 1.64 8.57ZM1.64 11.45A0.51 0.51 0 0 1 2.34 11.26L7.92 14.5A0.12 0.12 0 0 0 8.04 14.5L13.61 11.26A0.51 0.51 0 0 1 14.32 11.45A0.51 0.51 0 0 1 14.13 12.15L8.32 15.53A0.67 0.67 0 0 1 7.64 15.53L1.82 12.15A0.51 0.51 0 0 1 1.64 11.45Z"
            }
            Self::BookClosedFill => {
                "M13.21 10.5A1.35 1.35 0 0 1 12.8 11.47A1.6 1.6 0 0 0 12.99 13.93A0.42 0.42 0 0 1 12.75 14.69L4.28 14.69A1.58 1.58 0 0 1 2.7 13.1L2.7 2.89A1.59 1.59 0 0 1 4.29 1.3L11.61 1.3A1.6 1.6 0 0 1 13.21 2.9ZM4.64 11.85L11.33 11.85A1.93 1.93 0 0 0 11.33 13.69L4.64 13.69A0.92 0.92 0 0 1 3.72 12.77A0.92 0.92 0 0 1 4.64 11.85ZM4.14 2.66A0.36 0.36 0 0 1 4.49 2.3A0.36 0.36 0 0 1 4.85 2.66L4.85 10.54A0.36 0.36 0 0 1 4.49 10.9A0.36 0.36 0 0 1 4.14 10.54Z"
            }
            Self::Safari => {
                "M14.34 7.97A6.37 6.37 0 0 1 7.97 14.34A6.37 6.37 0 0 1 1.6 7.97A6.37 6.37 0 0 1 7.97 1.6A6.37 6.37 0 0 1 14.34 7.97ZM13.27 7.97A5.3 5.3 0 0 1 7.97 13.27A5.3 5.3 0 0 1 2.67 7.97A5.3 5.3 0 0 1 7.97 2.67A5.3 5.3 0 0 1 13.27 7.97ZM10.67 4.8A0.35 0.35 0 0 1 11.14 5.27L9.27 9.11A0.33 0.33 0 0 1 9.11 9.27L5.27 11.14A0.35 0.35 0 0 1 4.8 10.67L6.68 6.83A0.33 0.33 0 0 1 6.83 6.68ZM8.73 7.97A0.76 0.76 0 0 1 7.97 8.73A0.76 0.76 0 0 1 7.22 7.97A0.76 0.76 0 0 1 7.97 7.22A0.76 0.76 0 0 1 8.73 7.97Z"
            }
            Self::StarCircleFill => {
                "M14.34 7.97A6.37 6.37 0 0 1 7.97 14.34A6.37 6.37 0 0 1 1.61 7.97A6.37 6.37 0 0 1 7.97 1.61A6.37 6.37 0 0 1 14.34 7.97ZM7.7 4.3A0.29 0.29 0 0 1 8.25 4.3L9.04 6.54A0.11 0.11 0 0 0 9.15 6.61L11.52 6.68A0.29 0.29 0 0 1 11.69 7.2L9.81 8.65A0.11 0.11 0 0 0 9.77 8.77L10.44 11.05A0.29 0.29 0 0 1 9.99 11.37L8.03 10.03A0.11 0.11 0 0 0 7.91 10.03L5.95 11.37A0.29 0.29 0 0 1 5.51 11.05L6.17 8.77A0.11 0.11 0 0 0 6.13 8.65L4.26 7.2A0.29 0.29 0 0 1 4.43 6.68L6.8 6.61A0.11 0.11 0 0 0 6.9 6.54Z"
            }
            Self::ListBulletCircleFill => {
                "M14.34 7.97A6.37 6.37 0 0 1 7.97 14.34A6.37 6.37 0 0 1 1.61 7.97A6.37 6.37 0 0 1 7.97 1.61A6.37 6.37 0 0 1 14.34 7.97ZM5.4 5.85A0.55 0.55 0 0 1 4.85 6.4A0.55 0.55 0 0 1 4.3 5.85A0.55 0.55 0 0 1 4.85 5.3A0.55 0.55 0 0 1 5.4 5.85ZM5.4 7.98A0.55 0.55 0 0 1 4.85 8.53A0.55 0.55 0 0 1 4.3 7.98A0.55 0.55 0 0 1 4.85 7.43A0.55 0.55 0 0 1 5.4 7.98ZM5.4 10.11A0.55 0.55 0 0 1 4.85 10.66A0.55 0.55 0 0 1 4.3 10.11A0.55 0.55 0 0 1 4.85 9.56A0.55 0.55 0 0 1 5.4 10.11ZM6.39 6.24A0.39 0.39 0 0 1 6 5.85A0.39 0.39 0 0 1 6.39 5.46L11.21 5.46A0.39 0.39 0 0 1 11.6 5.85A0.39 0.39 0 0 1 11.21 6.24ZM6.39 8.37A0.39 0.39 0 0 1 6 7.98A0.39 0.39 0 0 1 6.39 7.59L11.21 7.59A0.39 0.39 0 0 1 11.6 7.98A0.39 0.39 0 0 1 11.21 8.37ZM6.39 10.5A0.39 0.39 0 0 1 6 10.11A0.39 0.39 0 0 1 6.39 9.72L11.21 9.72A0.39 0.39 0 0 1 11.6 10.11A0.39 0.39 0 0 1 11.21 10.5Z"
            }
            Self::ArrowTriangleUpFill => {
                "M7.22 3.46A0.85 0.85 0 0 1 8.74 3.46L12.81 11.79A0.88 0.88 0 0 1 12.02 13.06L3.95 13.06A0.88 0.88 0 0 1 3.15 11.79Z"
            }
            Self::ArrowTriangleDownFill => {
                "M3.12 4.02A0.8 0.8 0 0 1 3.83 2.87L12.13 2.87A0.8 0.8 0 0 1 12.85 4.02L8.71 12.59A0.8 0.8 0 0 1 7.26 12.59Z"
            }
            Self::Globe => {
                "M14.34 7.97A6.37 6.37 0 0 1 7.97 14.34A6.37 6.37 0 0 1 1.61 7.97A6.37 6.37 0 0 1 7.97 1.61A6.37 6.37 0 0 1 14.34 7.97ZM13.47 7.97A5.5 5.5 0 0 0 7.97 2.48A5.5 5.5 0 0 0 2.48 7.97A5.5 5.5 0 0 0 7.97 13.47A5.5 5.5 0 0 0 13.47 7.97ZM7.56 2.04L8.38 2.04L8.38 13.91L7.56 13.91ZM2.04 8.38L2.04 7.56L13.91 7.56L13.91 8.38ZM6.03 12.78A10.2 10.2 0 0 1 6.03 3.16A2.2 2.2 0 0 1 9.92 3.16A10.2 10.2 0 0 1 9.92 12.78A2.2 2.2 0 0 1 6.03 12.78ZM6.76 12.4A1.38 1.38 0 0 0 9.19 12.4A9.38 9.38 0 0 0 9.19 3.55A1.38 1.38 0 0 0 6.76 3.55A9.38 9.38 0 0 0 6.76 12.4ZM3.29 11.48A10.2 10.2 0 0 1 12.66 11.48L12.29 12.2A9.38 9.38 0 0 0 3.66 12.2ZM12.66 4.47A10.2 10.2 0 0 1 3.29 4.47L3.66 3.74A9.38 9.38 0 0 0 12.29 3.74Z"
            }
        }
    }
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

impl Symbol {
    fn is_solid(self) -> bool {
        if let Self::Named(name) = self {
            return named::glyph(name).is_some_and(|glyph| glyph.is_solid);
        }
        matches!(
            self,
            Self::Bolt
                | Self::ArrowshapeTurnUpRightFill
                | Self::MacMiniFill
                | Self::HifiSpeakerFill
                | Self::Headphones
                | Self::DocumentFill
                | Self::CircleFill
                | Self::CircleHalf
                | Self::StarFill
                | Self::TriangleLeft
                | Self::TriangleRight
                | Self::TriangleUp
                | Self::TriangleDown
                | Self::DiamondFill
                | Self::Dot
                | Self::Forward
                | Self::Backward
                | Self::Battery
                | Self::Switch2
                | Self::Gear
                | Self::Pause
                | Self::Play
                | Self::XMarkCircleFill
                | Self::PlusCircleFill
                | Self::MinusCircleFill
                | Self::CheckmarkCircleFill
                | Self::ExclamationMarkCircleFill
                | Self::InfoCircleFill
                | Self::QuestionMarkCircleFill
                | Self::ExclamationMarkTriangleFill
                | Self::PersonCropCircle
                | Self::StopFill
                | Self::LockFill
                | Self::Pencil
                | Self::Bold
                | Self::EjectFill
                | Self::AppStore
                | Self::Person2Fill
                | Self::SpeakerFill
                | Self::SpeakerWave1Fill
                | Self::SpeakerWave2Fill
                | Self::SpeakerWave3Fill
                | Self::SpeakerSlashFill
                | Self::Iphone
                | Self::Network
                | Self::Bonjour
                | Self::Vpn
                | Self::WrenchAndScrewdriver
                | Self::BellBadgeFill
                | Self::Hourglass
                | Self::HandRaisedFill
                | Self::LockScreen
                | Self::ComputerMouseFill
                | Self::KeyboardFill
                | Self::SquareStack3dUpFill
                | Self::BookClosedFill
                | Self::Safari
                | Self::StarCircleFill
                | Self::ListBulletCircleFill
                | Self::ArrowTriangleUpFill
                | Self::ArrowTriangleDownFill
                | Self::Globe
                | Self::SquareGrid
                | Self::InternalDrive
                | Self::Photo
                | Self::ExternalDrive
                | Self::Timer
                | Self::InfoCircle
                | Self::MusicNote
                | Self::Accessibility
                | Self::Appearance
                | Self::FaceSmiling
                | Self::Bed
                | Self::Info
                | Self::Shuffle
                | Self::Flower
                | Self::Circle
                | Self::Ellipsis
                | Self::EllipsisCircle
                | Self::SquaresBelowRectangle
                | Self::SquareAndPencil
                | Self::CircleBadge2
        )
    }

    // The SF Symbols name macOS draws; `None` keeps the kit drawing: no public name, or a control is sized to the kit shape.
    pub(crate) fn system_name(self) -> Option<&'static str> {
        Some(match self {
            Self::Named(name) => name,
            Self::MagnifyingGlass => "magnifyingglass",
            Self::XMark => "xmark",
            Self::SpeakerWave => "speaker.wave.2",
            Self::Plus => "plus",
            Self::Minus => "minus",
            Self::Ellipsis => "ellipsis",
            Self::ChevronUpDown => "chevron.up.chevron.down",
            Self::ChevronRight => "chevron.right",
            Self::ChevronLeft => "chevron.left",
            Self::ChevronUp => "chevron.up",
            Self::ChevronDown => "chevron.down",
            Self::DiamondFill => "diamond.fill",
            Self::CircleHalf => "circle.lefthalf.filled",
            Self::Play => "play.fill",
            Self::Pause => "pause.fill",
            Self::Shuffle => "shuffle",
            Self::ChevronLeftForwardSlashChevronRight => "chevron.left.forwardslash.chevron.right",
            Self::Backward => "backward.fill",
            Self::Forward => "forward.fill",
            Self::ListBullet => "list.bullet",
            Self::SquareGrid => "square.grid.2x2",
            Self::SquareGrid3x3 => "square.grid.3x3",
            Self::SquareGrid3x1BelowLineGrid1x2 => "square.grid.3x1.below.line.grid.1x2",
            Self::SlidersVertical => "slider.vertical.3",
            Self::SidebarLeft => "sidebar.left",
            Self::RectangleSplit3x1 => "rectangle.split.3x1",
            Self::House => "house",
            Self::Tv => "tv",
            Self::Film => "film",
            Self::Clock => "clock",
            Self::Bookmark => "bookmark",
            Self::ArrowDownToLine => "arrow.down.to.line",
            Self::Captions => "captions.bubble",
            Self::Expand => "arrow.up.left.and.arrow.down.right",
            Self::Contract => "arrow.down.right.and.arrow.up.left",
            Self::GoBackward => "gobackward",
            Self::GoForward => "goforward",
            Self::Folder => "folder",
            Self::Document => "doc",
            Self::DocumentFill => "doc.fill",
            Self::ChevronDoubleRight => "chevron.forward.2",
            Self::Accessibility => "accessibility",
            Self::Display => "display",
            Self::MenubarDockRectangle => "menubar.dock.rectangle",
            Self::Photo => "photo",
            Self::Moon => "moon",
            Self::MoonFill => "moon.fill",
            Self::Bell => "bell",
            Self::Bed => "bed.double",
            Self::Person => "person",
            Self::Briefcase => "briefcase",
            Self::Printer => "printer",
            Self::Phone => "phone",
            Self::Iphone => "iphone",
            Self::SquareOnSquare => "square.on.square",
            Self::Wifi => "wifi",
            Self::Network => "network",
            Self::Lock => "lock",
            Self::Bolt => "bolt.fill",
            Self::Battery => "battery.100",
            Self::Keyboard => "keyboard",
            Self::EllipsisCircle => "ellipsis.circle",
            Self::Square => "square",
            Self::Circle => "circle",
            Self::CircleFill => "circle.fill",
            Self::CapsuleOnRectangle => "capsule.on.rectangle",
            Self::CapsuleOnRectangleFill => "capsule.on.rectangle.fill",
            Self::ICloud => "icloud",
            Self::ArrowDownCircle => "arrow.down.circle",
            Self::MusicNote => "music.note",
            Self::InternalDrive => "internaldrive",
            Self::ExternalDrive => "externaldrive",
            Self::Trash => "trash",
            Self::Tag => "tag",
            Self::TagSlash => "tag.slash",
            Self::FaceSmiling => "face.smiling",
            Self::SquareAndArrowUp => "square.and.arrow.up",
            Self::SquareAndArrowDown => "square.and.arrow.down",
            Self::ArrowUpArrowDown => "arrow.up.arrow.down",
            Self::Line3HorizontalDecrease => "line.3.horizontal.decrease",
            Self::InfoCircle => "info.circle",
            Self::PlusCircle => "plus.circle",
            Self::MinusCircle => "minus.circle",
            Self::XMarkCircle => "xmark.circle",
            Self::CheckmarkCircle => "checkmark.circle",
            Self::ExclamationMarkCircle => "exclamationmark.circle",
            Self::QuestionMarkCircle => "questionmark.circle",
            Self::ExclamationMarkTriangle => "exclamationmark.triangle",
            Self::NoSign => "nosign",
            Self::ArrowLeft => "arrow.left",
            Self::ArrowRight => "arrow.right",
            Self::ArrowUp => "arrow.up",
            Self::ArrowUpForward => "arrow.up.forward",
            Self::Heart => "heart",
            Self::Key => "key",
            Self::Mic => "mic",
            Self::Camera => "camera",
            Self::Envelope => "envelope",
            Self::Eye => "eye",
            Self::Calendar => "calendar",
            Self::Flag => "flag",
            Self::PaperPlane => "paperplane",
            Self::Scissors => "scissors",
            Self::XMarkCircleFill => "xmark.circle.fill",
            Self::PlusCircleFill => "plus.circle.fill",
            Self::MinusCircleFill => "minus.circle.fill",
            Self::CheckmarkCircleFill => "checkmark.circle.fill",
            Self::ExclamationMarkCircleFill => "exclamationmark.circle.fill",
            Self::InfoCircleFill => "info.circle.fill",
            Self::QuestionMarkCircleFill => "questionmark.circle.fill",
            Self::ExclamationMarkTriangleFill => "exclamationmark.triangle.fill",
            Self::GearShape => "gearshape",
            Self::ArrowClockwise => "arrow.clockwise",
            Self::ArrowCounterclockwise => "arrow.counterclockwise",
            Self::RotateLeft => "rotate.left",
            Self::RotateRight => "rotate.right",
            Self::TextAlignLeft => "text.alignleft",
            Self::TextAlignCenter => "text.aligncenter",
            Self::TextAlignRight => "text.alignright",
            Self::TextJustify => "text.justify",
            Self::MacWindow => "macwindow",
            Self::SidebarRight => "sidebar.right",
            Self::DocOnDoc => "doc.on.doc",
            Self::ArrowUturnBackward => "arrow.uturn.backward",
            Self::ArrowUturnForward => "arrow.uturn.forward",
            Self::ArrowshapeTurnUpRightFill => "arrowshape.turn.up.right.fill",
            Self::DesktopComputer => "desktopcomputer",
            Self::LaptopComputer => "laptopcomputer",
            Self::MacMiniFill => "macmini.fill",
            Self::HifiSpeakerFill => "hifispeaker.fill",
            Self::Headphones => "headphones",
            Self::PersonCropCircle => "person.crop.circle",
            Self::Eject => "eject",
            Self::EjectFill => "eject.fill",
            Self::ArrowDown => "arrow.down",
            Self::Link => "link",
            Self::Pencil => "pencil",
            Self::Eyedropper => "eyedropper",
            Self::SquareAndPencil => "square.and.pencil",
            Self::LockOpen => "lock.open",
            Self::LockFill => "lock.fill",
            Self::StopFill => "stop.fill",
            Self::SpeakerSlash => "speaker.slash",
            Self::SpeakerWave1 => "speaker.wave.1",
            Self::SpeakerFill => "speaker.fill",
            Self::SpeakerWave1Fill => "speaker.wave.1.fill",
            Self::SpeakerWave2Fill => "speaker.wave.2.fill",
            Self::SpeakerWave3Fill => "speaker.wave.3.fill",
            Self::SpeakerSlashFill => "speaker.slash.fill",
            Self::Repeat => "repeat",
            Self::CheckmarkSquare => "checkmark.square",
            Self::Tray => "tray",
            Self::DocText => "doc.text",
            Self::XMarkRectangle => "xmark.rectangle",
            Self::PlusRectangle => "plus.rectangle",
            Self::RectangleOnRectangle => "rectangle.on.rectangle",
            Self::RectangleDashed => "rectangle.dashed",
            Self::MacWindowOnRectangle => "macwindow.on.rectangle",
            Self::ArrowRightCircle => "arrow.right.circle",
            Self::ArrowLeftCircle => "arrow.left.circle",
            Self::ArrowUpCircle => "arrow.up.circle",
            Self::ChevronRightCircle => "chevron.right.circle",
            Self::ChevronLeftCircle => "chevron.left.circle",
            Self::PlayCircle => "play.circle",
            Self::PauseCircle => "pause.circle",
            Self::HeartFill => "heart.fill",
            Self::CameraFill => "camera.fill",
            Self::Bold => "bold",
            Self::Italic => "italic",
            Self::TextFormatSize => "textformat.size",
            Self::GearShape2 => "gearshape.2",
            Self::Gear => "gear",
            Self::SquaresBelowRectangle => "squares.below.rectangle",
            Self::WrenchAndScrewdriver => "wrench.and.screwdriver",
            Self::Person2 => "person.2",
            Self::Person2Fill => "person.2.fill",
            Self::OpticalDisc => "opticaldisc",
            Self::Bonjour => "bonjour",
            Self::Pc => "pc",
            Self::CircleBadge2 => "circlebadge.2",
            Self::Info => "info",
            Self::ListBulletIndent => "list.bullet.indent",
            Self::FolderBadgePlus => "folder.badge.plus",
            Self::SunMaxFill => "sun.max.fill",
            Self::SunMinFill => "sun.min.fill",
            Self::GameController => "gamecontroller",
            Self::LightMax => "light.max",
            Self::Timer => "timer",
            Self::Waveform => "waveform",
            Self::Switch2 => "switch.2",
            Self::BellBadgeFill => "bell.badge.fill",
            Self::Hourglass => "hourglass",
            Self::HandRaisedFill => "hand.raised.fill",
            Self::ComputerMouseFill => "computermouse.fill",
            Self::KeyboardFill => "keyboard.fill",
            Self::SquareStack3dUpFill => "square.stack.3d.up.fill",
            Self::BookClosedFill => "book.closed.fill",
            Self::Safari => "safari",
            Self::StarCircleFill => "star.circle.fill",
            Self::ListBulletCircleFill => "list.bullet.circle.fill",
            Self::ArrowTriangleUpFill => "arrowtriangle.up.fill",
            Self::ArrowTriangleDownFill => "arrowtriangle.down.fill",
            Self::Globe => "globe",
            _ => return None,
        })
    }

    // How far SF's cap-height box sits above its frame's center, per point, at large scale, where it is a quarter point
    // or more at 13 pt: AppKit centers that box (`NSImage.alignmentRect`) in a sidebar row or toolbar item (macOS 27.2).
    fn cap_ratio(self) -> f32 {
        match self {
            Self::Named(name) if named::glyph(name).is_none() => nearest(name).cap_ratio(),
            Self::ChevronUp => -0.0219,
            Self::ChevronDown => 0.0219,
            Self::Camera => -0.0237,
            Self::Lock => -0.0201,
            Self::SlidersVertical => -0.0250,
            Self::Captions => 0.0344,
            Self::GoBackward => -0.0625,
            Self::GoForward => -0.0625,
            Self::CapsuleOnRectangleFill => 0.0406,
            Self::ICloud => -0.0531,
            Self::Trash => -0.0531,
            Self::Tag => 0.0500,
            Self::TagSlash => 0.0500,
            Self::SquareAndArrowUp => -0.1031,
            Self::SquareAndArrowDown => -0.0688,
            Self::Mic => -0.0469,
            Self::Info => -0.0432,
            Self::PaperPlane => 0.0344,
            Self::Scissors => 0.0406,
            Self::ArrowClockwise => -0.0781,
            Self::ArrowCounterclockwise => -0.0781,
            Self::RotateLeft => -0.1084,
            Self::RotateRight => -0.1084,
            Self::SquareAndPencil => -0.0938,
            Self::LockFill => -0.0219,
            Self::SpeakerSlash | Self::SpeakerSlashFill => 0.0406,
            Self::Headphones => -0.0348,
            Self::BellBadgeFill => -0.0417,
            Self::HandRaisedFill => -0.0238,
            Self::SquareStack3dUpFill => -0.0729,
            _ => 0.0,
        }
    }

    // SF's layout frame of the symbol per point of its size, as SwiftUI lays `Image(systemName:)` out (macOS 27.2, 10-32 pt).
    fn frame_ratio(self) -> (f32, f32) {
        match self {
            Self::Named(name) => match named::glyph(name) {
                Some(_) => Self::Circle.frame_ratio(),
                None => nearest(name).frame_ratio(),
            },
            Self::Accessibility => (1.1707, 1.1707),
            Self::ArrowClockwise => (1.0545, 1.2417),
            Self::ArrowCounterclockwise => (1.0545, 1.2417),
            Self::RotateLeft => (1.0026, 1.2775),
            Self::RotateRight => (1.0045, 1.2775),
            Self::ArrowDown => (1.005, 1.1148),
            Self::ArrowDownCircle => (1.1707, 1.1707),
            Self::ArrowDownToLine => (1.005, 1.2197),
            Self::ArrowLeft => (1.1713, 0.9361),
            Self::ArrowLeftCircle => (1.1707, 1.1707),
            Self::ArrowRight => (1.1713, 0.9361),
            Self::ArrowRightCircle => (1.1707, 1.1707),
            Self::ArrowUp => (1.005, 1.1148),
            Self::ArrowUpArrowDown => (1.4102, 1.1487),
            Self::ArrowUpCircle => (1.1707, 1.1707),
            Self::ArrowUpForward => (0.9846, 0.9157),
            Self::ArrowUturnBackward => (1.1836, 1.1115),
            Self::ArrowUturnForward => (1.1836, 1.1115),
            Self::ArrowshapeTurnUpRightFill => (1.2422, 1.0729),
            Self::Backward => (1.4871, 0.9361),
            Self::Battery => (1.6979, 0.8375),
            Self::Bed => (1.4900, 1.0000),
            Self::Bell => (1.1319, 1.1855),
            Self::Bold => (0.8398, 0.894),
            Self::Bolt => (0.9663, 1.3098),
            Self::Bookmark => (1.0636, 1.2417),
            Self::Briefcase => (1.3833, 1.1250),
            Self::Calendar => (1.2260, 1.0766),
            Self::Camera => (1.4514, 1.1089),
            Self::CameraFill => (1.4628, 1.1256),
            Self::CapsuleOnRectangle => (1.4911, 1.1683),
            Self::CapsuleOnRectangleFill => (1.5105, 1.2472),
            Self::Captions => (1.3337, 1.2197),
            Self::Checkmark => (1.0983, 1.0295),
            Self::CheckmarkCircle => (1.1707, 1.1707),
            Self::CheckmarkCircleFill => (1.1707, 1.1707),
            Self::CheckmarkSquare => (1.1542, 1.0854),
            Self::ChevronDoubleRight => (1.1925, 1.049),
            Self::ChevronDown => (1.1178, 0.6784),
            Self::ChevronLeft => (0.7594, 1.049),
            Self::ChevronLeftCircle => (1.1707, 1.1707),
            Self::ChevronLeftForwardSlashChevronRight => (1.6335, 1.1256),
            Self::ChevronRight => (0.7594, 1.049),
            Self::ChevronRightCircle => (1.1707, 1.1707),
            Self::ChevronUp => (1.1178, 0.6784),
            Self::ChevronUpDown => (0.9083, 1.1385),
            Self::Circle => (1.1707, 1.1707),
            Self::CircleFill => (1.1707, 1.1707),
            Self::CircleHalf | Self::Appearance => (1.1707, 1.1707),
            Self::Clock => (1.1707, 1.1707),
            Self::DesktopComputer | Self::Display => (1.4167, 1.1613),
            Self::DiamondFill => (1.3359, 1.3359),
            Self::DocOnDoc => (1.2500, 1.4062),
            Self::DocText => (1.0903, 1.2417),
            Self::Document | Self::DocumentFill => (1.0741, 1.2250),
            Self::Dot => (1.1707, 1.1707),
            Self::Eject => (1.1932, 1.0875),
            Self::EjectFill => (1.196, 1.1003),
            Self::AppStore => (1.25, 1.1372),
            Self::Ellipsis => (1.0875, 0.3625),
            Self::EllipsisCircle => (1.1707, 1.1707),
            Self::Envelope => (1.4310, 1.0172),
            Self::Eye => (1.4378, 0.9726),
            Self::ExclamationMarkCircle => (1.1707, 1.1707),
            Self::ExclamationMarkCircleFill => (1.1707, 1.1707),
            Self::ExclamationMarkTriangle => (1.2434, 1.1256),
            Self::ExclamationMarkTriangleFill => (1.2434, 1.1256),
            Self::Expand => (1.1944, 1.1256),
            Self::Contract => (1.1944, 1.1256),
            Self::Film => (1.4102, 1.0854),
            Self::Flag => (1.1503, 1.1547),
            Self::Folder => (1.3611, 1.0708),
            Self::Forward => (1.4871, 0.9361),
            Self::GearShape => (1.2357, 1.2357),
            Self::GearShape2 => (1.5295, 1.2607),
            Self::Gear => (1.3, 1.3),
            Self::SquaresBelowRectangle => (1.3843, 1.0547),
            Self::WrenchAndScrewdriver => (1.4118, 1.3704),
            Self::Person2 => (1.6125, 1.15),
            Self::Person2Fill => (1.5813, 1.125),
            Self::OpticalDisc => (1.175, 1.175),
            Self::Bonjour => (1.275, 1.2812),
            Self::Pc => (1.2, 1.15),
            Self::CircleBadge2 => (1.1875, 0.925),
            Self::Info => (0.7321, 1.1196),
            Self::ListBulletIndent => (1.4845, 0.9069),
            Self::FolderBadgePlus => (1.5205, 1.1685),
            Self::SunMaxFill => (1.2337, 1.2353),
            Self::SunMinFill => (1.1438, 1.1438),
            Self::GameController => (1.6625, 1.0625),
            Self::LightMax => (1.4062, 0.8359),
            Self::Timer => (1.1707, 1.1707),
            Self::Waveform => (1.1522, 1.1974),
            Self::Switch2 => (1.1836, 1.0990),
            Self::Robot => (1.2395, 1.0854),
            Self::GoBackward => (1.1707, 1.2968),
            Self::GoForward => (1.1707, 1.2968),
            Self::Heart => (1.2395, 1.0854),
            Self::HeartFill => (1.2395, 1.0854),
            Self::House => (1.4185, 1.2039),
            Self::ICloud => (1.4213, 1.049),
            Self::InfoCircle => (1.1707, 1.1707),
            Self::InfoCircleFill => (1.1707, 1.1707),
            Self::InternalDrive | Self::ExternalDrive => (1.4062, 1.0121),
            Self::Italic => (0.7808, 0.894),
            Self::Key => (0.9138, 1.4152),
            Self::Keyboard => (1.4808, 0.9500),
            Self::Line3HorizontalDecrease => (1.2395, 0.7709),
            Self::Link => (1.2968, 1.2968),
            Self::ListBullet => (1.2368, 0.8913),
            Self::Lock | Self::LockFill => (0.9435, 1.1346),
            Self::LockOpen => (1.2885, 1.1547),
            Self::MacWindow => (1.4102, 1.0854),
            Self::MacWindowOnRectangle => (1.4752, 1.1707),
            Self::MagnifyingGlass => (1.1812, 1.1413),
            Self::MenubarDockRectangle => (1.4038, 1.0766),
            Self::Mic => (1.0, 1.2228),
            Self::Minus => (1.0653, 0.2789),
            Self::MinusCircle => (1.1707, 1.1707),
            Self::MinusCircleFill => (1.1707, 1.1707),
            Self::Moon | Self::MoonFill => (1.1562, 1.1750),
            Self::MusicNote => (0.8487, 1.1653),
            Self::Network => (1.1750, 1.1734),
            Self::NoSign => (1.1707, 1.1707),
            Self::PaperPlane => (1.2250, 1.2000),
            Self::Pause => (0.8487, 0.9844),
            Self::PauseCircle => (1.1707, 1.1707),
            Self::Pencil => (1.016, 0.984),
            Self::Eyedropper => (1.0, 1.0),
            Self::Person => (1.1058, 1.0815),
            Self::PersonCropCircle => (1.1707, 1.1707),
            Self::Phone => (1.1812, 1.1304),
            // shortcut: estimated from the path's own box, not measured against AppKit; fit it when a capture exists.
            Self::Iphone => (1.0042, 1.2125),
            Self::Photo => (1.4038, 1.0766),
            Self::Play => (0.8899, 1.0215),
            Self::PlayCircle => (1.1707, 1.1707),
            Self::Plus => (1.0653, 0.9964),
            Self::PlusCircle => (1.1707, 1.1707),
            Self::PlusCircleFill => (1.1707, 1.1707),
            Self::PlusRectangle => (1.4102, 1.0854),
            Self::Printer => (1.3555, 1.2292),
            Self::QuestionMark => (0.7855, 1.1256),
            Self::QuestionMarkCircle => (1.1707, 1.1707),
            Self::QuestionMarkCircleFill => (1.1707, 1.1707),
            Self::RectangleDashed => (1.4102, 1.0854),
            Self::RectangleOnRectangle => (1.4752, 1.1707),
            Self::Repeat => (1.3045, 1.0647),
            Self::Scissors => (1.5295, 1.1707),
            Self::Shuffle => (1.3750, 1.0625),
            Self::SidebarLeft => (1.4102, 1.0854),
            Self::RectangleSplit3x1 => (1.4102, 1.0854),
            Self::SidebarRight => (1.4102, 1.0854),
            Self::SlidersVertical => (1.1542, 1.0545),
            Self::SpeakerFill => (0.9954, 1.0385),
            Self::SpeakerSlash | Self::SpeakerSlashFill => (0.995, 1.225),
            Self::SpeakerWave | Self::SpeakerWave2Fill => (1.39, 1.0385),
            Self::SpeakerWave1 | Self::SpeakerWave1Fill => (1.1691, 1.0385),
            Self::SpeakerWave3Fill => (1.6111, 1.1324),
            Self::Square => (1.1542, 1.0854),
            Self::SquareAndArrowDown => (1.1294, 1.3298),
            Self::SquareAndArrowUp => (1.1193, 1.3500),
            Self::SquareAndPencil => (1.2176, 1.2208),
            Self::SquareGrid => (1.1513, 1.0766),
            // From square.grid.2x2's by the ratio of NSImage's sizes at 100 pt (1.20 × 1.12 against 1.14 × 1.08).
            Self::SquareGrid3x3 => (1.2119, 1.1165),
            Self::SquareGrid3x1BelowLineGrid1x2 => (1.3194, 1.2256),
            Self::SquareOnSquare => (1.2974, 1.2197),
            Self::Star => (1.3062, 1.2357),
            Self::StarFill => (1.3062, 1.2357),
            Self::StopFill => (1.0529, 0.984),
            Self::Tag => (1.3345, 1.3051),
            Self::TagSlash => (1.3345, 1.3051),
            Self::FaceSmiling => (1.1707, 1.1707),
            Self::TextAlignCenter => (1.2395, 1.0383),
            Self::TextAlignLeft => (1.2395, 1.0383),
            Self::TextAlignRight => (1.2395, 1.0383),
            Self::TextFormatSize => (1.3739, 0.9157),
            Self::TextJustify => (1.2395, 1.0383),
            Self::Trash => (1.1145, 1.2789),
            Self::Tray => (1.4102, 1.0295),
            Self::TriangleDown => (0.9989, 0.984),
            Self::TriangleLeft => (1.0303, 0.9752),
            Self::TriangleRight => (1.0303, 0.9752),
            Self::TriangleUp => (0.9989, 0.984),
            Self::Tv => (1.4732, 1.1538),
            Self::LaptopComputer => (1.6607, 0.9718),
            Self::MacMiniFill => (1.5216, 0.6957),
            Self::HifiSpeakerFill => (1.0, 1.1875),
            Self::Headphones => (1.2458, 1.2177),
            Self::Wifi => (1.3164, 0.9676),
            Self::XMark => (1.0529, 0.984),
            Self::XMarkCircle => (1.1707, 1.1707),
            Self::XMarkCircleFill => (1.1707, 1.1707),
            Self::XMarkRectangle => (1.4102, 1.0854),
            // AppKit's frame of its public Bluetooth image as a 16 pt symbol: it is in no symbol set.
            Self::Bluetooth => (1.0, 1.1875),
            Self::Vpn | Self::LockScreen | Self::Flower => (SF_POINT, SF_POINT),
            Self::BellBadgeFill => (1.1310, 1.2750),
            Self::Hourglass => (0.8250, 1.0750),
            Self::HandRaisedFill => (1.1875, 1.2212),
            Self::ComputerMouseFill => (0.9375, 1.2454),
            Self::KeyboardFill => (1.4808, 0.9500),
            Self::SquareStack3dUpFill => (1.2431, 1.3589),
            Self::BookClosedFill => (1.0741, 1.2237),
            Self::ArrowTriangleUpFill | Self::ArrowTriangleDownFill => (0.9800, 0.9750),
            Self::Safari | Self::StarCircleFill | Self::ListBulletCircleFill | Self::Globe => {
                (1.1750, 1.1734)
            }
        }
    }

    fn is_filled(self) -> bool {
        self.is_solid()
            || matches!(
                self,
                Self::CapsuleOnRectangleFill
                    | Self::Wifi
                    | Self::Scissors
                    | Self::HeartFill
                    | Self::CameraFill
                    | Self::SunMaxFill
                    | Self::SunMinFill
                    | Self::MoonFill
            )
    }

    /// The sub-paths SF draws dimmed in the hierarchical mode, and the level of `SYMBOL_HIERARCHY` they take.
    fn dimmed(self) -> Option<(&'static [usize], usize)> {
        match self {
            Self::ArrowDownCircle
            | Self::PlusCircle
            | Self::MinusCircle
            | Self::XMarkCircle
            | Self::CheckmarkCircle
            | Self::ExclamationMarkCircle
            | Self::QuestionMarkCircle
            | Self::ExclamationMarkTriangle
            | Self::SquareAndPencil
            | Self::SquareAndArrowUp
            | Self::SquareAndArrowDown
            | Self::CapsuleOnRectangle
            | Self::CapsuleOnRectangleFill
            | Self::Captions => Some((&[0], 1)),
            Self::XMarkCircleFill
            | Self::PlusCircleFill
            | Self::MinusCircleFill
            | Self::CheckmarkCircleFill
            | Self::ExclamationMarkCircleFill
            | Self::InfoCircleFill
            | Self::QuestionMarkCircleFill
            | Self::ExclamationMarkTriangleFill
            | Self::StarCircleFill
            | Self::ListBulletCircleFill => Some((&[0], 2)),
            Self::InfoCircle
            | Self::Accessibility
            | Self::DocOnDoc
            | Self::FaceSmiling
            | Self::EllipsisCircle
            | Self::SquaresBelowRectangle => Some((&[0, 1], 1)),
            Self::Timer => Some((&[0, 1, 2, 3], 1)),
            Self::MenubarDockRectangle => Some((&[0, 2], 1)),
            Self::Clock => Some((&[1], 1)),
            Self::ArrowUpArrowDown => Some((&[2, 3], 1)),
            Self::ListBullet => Some((&[0, 1, 2], 1)),
            Self::SpeakerWave1 | Self::SpeakerWave1Fill => Some((&[1], 1)),
            Self::SpeakerWave | Self::SpeakerWave2Fill => Some((&[1, 2], 1)),
            Self::SpeakerWave3Fill => Some((&[1, 2, 3], 1)),
            Self::SpeakerSlash | Self::SpeakerSlashFill => Some((&[0, 1], 1)),
            Self::SquareOnSquare => Some((&[1], 1)),
            Self::Switch2 => Some((&[0, 1], 1)),
            Self::LightMax => Some((&[2, 3, 4, 5, 6, 7, 8, 9, 10, 11], 1)),
            Self::BellBadgeFill => Some((&[0, 2], 1)),
            Self::Safari => Some((&[0, 1], 1)),
            Self::SquareStack3dUpFill => Some((&[1, 2], 1)),
            Self::WrenchAndScrewdriver => Some((&[11, 12, 13, 14], 1)),
            _ => None,
        }
    }

    /// How far, in grid units, a glyph wider than the grid draws past each side of it.
    fn overhang(self) -> f32 {
        match self {
            Self::SpeakerWave3Fill => 0.5,
            Self::Battery | Self::LaptopComputer | Self::GameController => 1.25,
            Self::MacMiniFill => 0.25,
            _ => 0.0,
        }
    }

    /// The sub-paths SF also fills, whatever the stroke, and the level of `SYMBOL_HIERARCHY` each fill takes: a
    /// stand at full ink, a screen at a quarter of it.
    fn fills(self) -> &'static [(usize, usize)] {
        match self {
            Self::Display | Self::LaptopComputer => &[(0, 2), (1, 0)],
            Self::DesktopComputer => &[(0, 2), (1, 0), (2, 0)],
            Self::Tv => &[(0, 2)],
            Self::Calendar | Self::House | Self::Briefcase => &[(0, 0)],
            Self::HifiSpeakerFill => &[(1, 2), (3, 2)],
            Self::Iphone => &[(1, 2)],
            _ => &[],
        }
    }

    /// Whether the symbol's lines are bands of their own width that overlap: they join where they cross, so the
    /// symbol fills by the non-zero rule and its openings run the other way.
    fn parts_join(self) -> bool {
        matches!(
            self,
            Self::Network
                | Self::Bonjour
                | Self::Vpn
                | Self::WrenchAndScrewdriver
                | Self::Globe
                | Self::Timer
                | Self::InfoCircle
                | Self::MusicNote
                | Self::Accessibility
                | Self::PersonCropCircle
                | Self::FaceSmiling
                | Self::Bed
                | Self::Shuffle
                | Self::Flower
                | Self::LockFill
                | Self::ArrowshapeTurnUpRightFill
                | Self::CircleBadge2
        )
    }

    fn grids_wide(self) -> f32 {
        1.0 + 2.0 * self.glyph().overhang() / SYMBOL.grid
    }

    /// The size System Settings gives the symbol on a tile, over its size on the grid: each tile's glyph is its
    /// own rendition there. 1 where no tile with the symbol was measured.
    fn tile_scale(self) -> f32 {
        match self {
            Self::Hourglass => 1.1,
            Self::Accessibility
            | Self::Appearance
            | Self::CircleHalf
            | Self::Gear
            | Self::Network => 1.09,
            Self::Bolt => 0.98,
            Self::SunMaxFill => 0.95,
            Self::MoonFill => 0.945,
            Self::Bluetooth => 0.935,
            Self::MenubarDockRectangle => 0.92,
            Self::SpeakerWave3Fill => 0.87,
            _ => 1.0,
        }
    }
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
            Paints::current(ControlState::default())
                .color(style.foreground.resolve(ControlState::default()))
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
                SvgViewer::new(bytes)
                    .width(width)
                    .height(height)
                    .show_loader(false)
                    .into_element()
            }
            (Source::Data(bytes), TemplateRenderingMode::Original) if plain && !is_svg(&bytes) => {
                ImageViewer::new(bytes)
                    .width(width)
                    .height(height)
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
            hex(top),
            hex(bottom)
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
        ink = hex(DIALOG_ALERT_CAUTION_RIM_TOP),
    );
    SvgViewer::new(Bytes::from(svg))
        .width(Size::px(size))
        .height(Size::px(size))
        .show_loader(false)
}

/// The symbol of a tile `tile` points wide, drawn over the whole tile: its grid, `size` points at a scale of 1,
/// grows or shrinks about the tile's centre by the symbol's own scale, at the same stroke.
pub(crate) fn tile_symbol(symbol: Symbol, tile: f32, size: f32, color: Rgba) -> SvgViewer {
    SvgViewer::new(tile_source(symbol, tile, size))
        .width(Size::px(tile))
        .height(Size::px(tile))
        .color(crate::theme::color(color))
        .show_loader(false)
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
    capacity: usize,
}

impl<K: Hash + Eq + Clone, V: Clone> RecentCache<K, V> {
    pub(crate) fn new(capacity: usize) -> Self {
        Self {
            entries: HashMap::new(),
            clock: 0,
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
        if self.entries.len() >= self.capacity
            && let Some(oldest) = self
                .entries
                .iter()
                .min_by_key(|(_, (_, used))| *used)
                .map(|(key, _)| key.clone())
        {
            self.entries.remove(&oldest);
        }
        self.clock += 1;
        self.entries.insert(key, (value, self.clock));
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
    SvgViewer::new(source(symbol, stroke, mode, None))
        .width(Size::px(size * symbol.grids_wide()))
        .height(Size::px(size))
        .color(crate::theme::color(color))
        .show_loader(false)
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
/// read.
pub fn rotated_png(image: &[u8], clockwise: bool) -> Option<Vec<u8>> {
    let image = SkImage::from_encoded(SkData::new_copy(image))?;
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

fn raster(source: &Source, svg_side: u32) -> Option<SkImage> {
    match source {
        Source::Data(bytes) if is_svg(bytes) => rasterize_svg(bytes, svg_side.max(1)),
        Source::Data(bytes) => SkImage::from_encoded(SkData::new_copy(bytes)),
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
    style.set_font_size(size * edge);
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
    fn a_template_raster_keeps_its_proportions_in_its_square() {
        let wide = raster_n32_premul((22, 15)).unwrap().image_snapshot();
        assert_eq!(fitted(&wide, 44), (44, 30));
        let square = raster_n32_premul((16, 16)).unwrap().image_snapshot();
        assert_eq!(fitted(&square, 34), (34, 34));
    }
}
