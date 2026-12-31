use std::cell::RefCell;
use std::time::Duration;

pub use about_view::AboutViewStyle;
pub use alert::AlertStyle;
pub use collection_view::CollectionViewStyle;
pub use content_unavailable_view::ContentUnavailableViewStyle;
use ctappearance::backdrop::Backdrop as Tinted;
pub use ctdesign::{
    ACCENT_SWATCHES, FolderColors, FolderPalette, Rgba, SYSTEM_COLORS, SYSTEM_COLORS_DARK,
    TAG_COLORS, TAG_COLORS_DARK, THUMBNAIL_PAGE, ThumbnailPageMetrics,
};
use ctdesign::{
    BEZEL_CONTRAST_DARK, BEZEL_CONTRAST_DARK_TINT, BEZEL_CONTRAST_LIGHT, BEZEL_DARK,
    BEZEL_DARK_TINT, BEZEL_LIGHT, BezelPalette, DESTRUCTIVE_CONTRAST_DARK,
    DESTRUCTIVE_CONTRAST_DARK_TINT, DESTRUCTIVE_CONTRAST_LIGHT, DESTRUCTIVE_DARK,
    DESTRUCTIVE_DARK_TINT, DESTRUCTIVE_LIGHT, DISABLED_CONTRAST_DARK, DISABLED_CONTRAST_DARK_TINT,
    DISABLED_CONTRAST_LIGHT, DISABLED_DARK, DISABLED_DARK_TINT, DISABLED_LIGHT, DestructivePalette,
    DisabledPalette, GLASS_CONTROL, INACTIVE_CONTRAST_DARK, INACTIVE_CONTRAST_DARK_TINT,
    INACTIVE_CONTRAST_LIGHT, INACTIVE_DARK, INACTIVE_DARK_TINT, INACTIVE_LIGHT, InactivePalette,
    LIST_GROUP, MATERIAL, MaterialThickness, PRESSED_CONTRAST_DARK, PRESSED_CONTRAST_DARK_TINT,
    PRESSED_CONTRAST_LIGHT, PRESSED_DARK, PRESSED_DARK_TINT, PRESSED_LIGHT, PressedPalette,
    SPRING_DEFAULT_MS, SWITCH,
};
use freya_core::prelude::*;

use crate::animation::SpringAnimation;
use crate::backdrop::Tint;
use crate::style::Palette;
use crate::theme::color;

mod about_view;
mod alert;
mod avatar;
mod backdrop;
mod badge;
mod banner;
mod bottom_sheet;
mod button;
mod capacity_indicator;
#[cfg(feature = "charts")]
mod chart;
mod checkbox;
mod choice_cards;
mod circular_slider;
mod collection_view;
#[cfg(feature = "color-picker")]
mod color_picker;
mod color_well;
mod combo_box;
mod combo_button;
mod content_unavailable_view;
mod control_group;
mod date_picker;
mod disclosure_group;
mod divider;
mod form;
mod fullscreen_bar;
mod gauge;
mod glass_container;
mod gradient;
mod group_box;
mod help_link;
mod icon_button;
mod icon_picker;
mod image;
mod image_well;
mod level_slider;
mod link;
mod material;
mod media_button;
mod menu;
mod menu_button;
mod outline_view;
mod page_view;
mod path_control;
mod popup_button;
mod progress_ring;
mod progress_view;
mod radio_group;
mod rating_indicator;
mod relevancy_indicator;
mod round_button;
mod rule_editor;
mod scroll_view;
mod search_field;
mod secure_field;
mod segmented_control;
mod settings_window;
mod sheet;
mod sidebar;
mod sidebar_account;
mod sidebar_item;
mod sidebar_section;
mod slider;
mod spinner;
mod split_panes;
mod split_view;
mod stepper;
mod switch;
mod symbol_tile;
mod tab_view;
mod table;
mod text;
mod text_editor;
mod text_field;
mod text_view;
mod theme;
mod titlebar;
mod toast;
mod toggle_group;
mod token_field;
mod tool_group;
mod toolbar_search;
mod top_glass;
mod traffic_lights;

pub use avatar::AvatarStyle;
pub use backdrop::BackdropStyle;
pub use badge::BadgeStyle;
pub use banner::BannerStyle;
pub use bottom_sheet::BottomSheetStyle;
pub use button::ButtonStyle;
pub use capacity_indicator::CapacityIndicatorStyle;
#[cfg(feature = "charts")]
pub use chart::ChartStyle;
pub use checkbox::CheckboxStyle;
pub use choice_cards::ChoiceCardsStyle;
pub use circular_slider::CircularSliderStyle;
#[cfg(feature = "color-picker")]
pub use color_picker::ColorPickerStyle;
pub use color_well::ColorWellStyle;
pub use combo_box::ComboBoxStyle;
pub use combo_button::ComboButtonStyle;
pub use control_group::ControlGroupStyle;
pub use date_picker::DatePickerStyle;
pub use disclosure_group::DisclosureGroupStyle;
pub use divider::DividerStyle;
pub use form::FormStyle;
pub use fullscreen_bar::FullscreenBarStyle;
pub use gauge::GaugeStyle;
pub use glass_container::GlassContainerStyle;
pub use gradient::{Gradient, GradientColorSpace};
pub use group_box::GroupBoxStyle;
pub use help_link::HelpLinkStyle;
pub use icon_button::IconButtonStyle;
pub use icon_picker::IconPickerStyle;
pub use image::ImageStyle;
pub use image_well::ImageWellStyle;
pub use level_slider::LevelSliderStyle;
pub use link::LinkStyle;
pub use material::MaterialStyle;
pub use media_button::MediaButtonStyle;
pub use menu::MenuStyle;
pub(crate) use menu::popover_style;
pub use menu_button::MenuButtonStyle;
pub use outline_view::OutlineViewStyle;
pub use page_view::PageViewStyle;
pub use path_control::PathControlStyle;
pub use popup_button::PopUpButtonStyle;
pub use progress_ring::ProgressRingStyle;
pub use progress_view::ProgressViewStyle;
pub(crate) use progress_view::window_fill;
pub use radio_group::RadioGroupStyle;
pub use rating_indicator::RatingIndicatorStyle;
pub use relevancy_indicator::RelevancyIndicatorStyle;
pub use round_button::RoundButtonStyle;
pub use rule_editor::RuleEditorStyle;
pub use scroll_view::ScrollViewStyle;
pub use search_field::SearchFieldStyle;
pub use secure_field::SecureFieldStyle;
pub use segmented_control::SegmentedControlStyle;
pub use settings_window::SettingsWindowStyle;
pub use sheet::SheetStyle;
pub use sidebar::SidebarStyle;
pub use sidebar_account::SidebarAccountStyle;
pub use sidebar_item::SidebarItemStyle;
pub use sidebar_section::SidebarSectionStyle;
pub use slider::SliderStyle;
pub use spinner::SpinnerStyle;
pub use split_panes::SplitPanesStyle;
pub use split_view::SplitViewStyle;
pub use stepper::StepperStyle;
pub use switch::SwitchStyle;
pub use symbol_tile::SymbolTileStyle;
pub use tab_view::{TabType, TabViewStyle};
pub use table::TableStyle;
pub use text::TextStyle;
pub use text_editor::TextEditorStyle;
pub use text_field::TextFieldStyle;
pub use text_view::TextViewStyle;
pub use theme::{ControlStyle, StyleScope, Theme};
pub(crate) use theme::{
    InTextStyleScope, OnSelection, PopupRoot, TextStyleScope, current_theme, on_selection,
    reduce_motion, resolve, resolve_from, show_borders, use_provide_theme,
};
pub use titlebar::TitlebarStyle;
pub use toast::ToastStyle;
pub use toggle_group::ToggleGroupStyle;
pub use token_field::TokenFieldStyle;
pub use tool_group::ToolGroupStyle;
pub use toolbar_search::ToolbarSearchStyle;
pub use top_glass::TopGlassStyle;
pub use traffic_lights::TrafficLightsStyle;

#[derive(Clone, Debug, PartialEq)]
pub enum ShapeStyle {
    Role(Role),
    Accent,
    Color(Rgba),
    Gradient(Gradient),
    Backdrop,
    Material(Thickness),
    WindowBackground,
    System(SystemColor),
    Clear,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SystemColor {
    Red,
    Orange,
    Yellow,
    Green,
    Mint,
    Teal,
    Cyan,
    Blue,
    Indigo,
    Purple,
    Pink,
    Brown,
    Gray,
}

impl From<Tint> for ShapeStyle {
    fn from(tint: Tint) -> Self {
        match tint {
            Tint::Accent => Self::Accent,
            Tint::Color(rgba) => Self::Color(rgba),
            Tint::Backdrop => Self::Backdrop,
        }
    }
}

// The column of a token that holds light, dark, then both with Increase Contrast.
pub(crate) fn appearance_index() -> usize {
    let resolved = crate::theme::resolved();
    2 * usize::from(resolved.contrast) + usize::from(resolved.scheme.is_dark())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Visibility {
    Automatic,
    Visible,
    Hidden,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Label,
    SecondaryLabel,
    TertiaryLabel,
    Separator,
    Outline,
    ControlBorder,
    WindowBackground,
    ContentBackground,
    ControlBackground,
    SystemFill,
    ControlBackgroundDisabled,
    TextBackground,
    ControlHover,
    AccentInactive,
    OnAccent,
    ToggleAccent,
    RowAccent,
    ToggleAccentDisabled,
    SelectedContent,
    SelectedContentInactive,
    OnSelectedContent,
    SeparatorStrong,
    ComboButton,
    SegmentDivider,
    RingAccent,
    Destructive,
    DestructiveFill,
    RaisedBackground,
    SunkenBackground,
    Scrim,
    SelectedControl,
    CardBorder,
}

// A control on a `Form` row draws the accent vibrantly: in the dark, over the row's fill, it is lifted by
// `LIST_GROUP.dark_accent_lift` (measured on SwiftUI's blue, (6,126,255) to (24,125,255)).
fn row_accent(accent: Rgba) -> Rgba {
    if appearance_index() != 1 || crate::backdrop::tinted().is_some() {
        return accent;
    }
    let [r, g, b] = LIST_GROUP.dark_accent_lift;
    let lift = |channel: f32, by: f32| (channel + by / 255.0).clamp(0.0, 1.0);
    Rgba {
        r: lift(accent.r, r),
        g: lift(accent.g, g),
        b: lift(accent.b, b),
        ..accent
    }
}

impl Role {
    fn color(self, palette: &Palette) -> Rgba {
        match self {
            Self::Label => palette.label,
            Self::SecondaryLabel => palette.secondary_label,
            Self::TertiaryLabel => palette.tertiary_label,
            Self::Separator => palette.separator,
            Self::Outline => palette.outline,
            Self::ControlBorder => palette.control_border,
            Self::WindowBackground => palette.window_background,
            Self::ContentBackground => palette.content_background,
            Self::ControlBackground => palette.control_background,
            Self::SystemFill => palette.system_fill,
            Self::ControlBackgroundDisabled => palette.control_background_disabled,
            Self::TextBackground => palette.text_background,
            Self::ControlHover => palette.control_hover,
            Self::AccentInactive => palette.accent_inactive,
            Self::OnAccent => palette.on_accent,
            Self::ToggleAccent => palette.toggle_accent,
            Self::RowAccent => row_accent(palette.toggle_accent),
            Self::SelectedContent => palette.selected_content,
            Self::SelectedContentInactive => palette.selected_content_inactive,
            Self::OnSelectedContent => palette.on_selected_content,
            Self::SeparatorStrong => palette.separator_strong,
            Self::ComboButton => palette.combo_button,
            Self::SegmentDivider => palette.segment_divider,
            Self::RingAccent => palette.ring_accent,
            Self::ToggleAccentDisabled => palette.toggle_accent_disabled,
            Self::Destructive => palette.destructive,
            Self::DestructiveFill => Rgba {
                a: ctdesign::BUTTON_DESTRUCTIVE_FILL,
                ..palette.destructive
            },
            Self::RaisedBackground => palette.raised_background,
            Self::SunkenBackground => palette.sunken_background,
            Self::Scrim => palette.scrim,
            Self::SelectedControl => palette.selected_control,
            Self::CardBorder => palette.card_border,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Thickness {
    UltraThin,
    Thin,
    Regular,
    Thick,
    UltraThick,
}

impl Thickness {
    fn metrics(self) -> MaterialThickness {
        match self {
            Self::UltraThin => MATERIAL.ultra_thin,
            Self::Thin => MATERIAL.thin,
            Self::Regular => MATERIAL.regular,
            Self::Thick => MATERIAL.thick,
            Self::UltraThick => MATERIAL.ultra_thick,
        }
    }

    fn material(self, glass: Rgba, shade: Rgba, opaque: bool) -> Rgba {
        let tint = Rgba {
            a: self.metrics().opacity,
            ..glass.mix(shade, MATERIAL.shade[appearance_index() % 2])
        };
        crate::glass::material(tint, glass, opaque)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct StateValue<T> {
    normal: T,
    hovered: Option<T>,
    pressed: Option<T>,
    focused: Option<T>,
    disabled: Option<T>,
}

impl StateValue<ShapeStyle> {
    pub(crate) fn vibrant(mut self) -> Self {
        if self.normal == ShapeStyle::Role(Role::ToggleAccent) {
            self.normal = ShapeStyle::Role(Role::RowAccent);
        }
        self
    }

    // The focused border of a field: the accent, or none set on a drawn border, is the system's ring.
    pub(crate) fn focus_ring(&self, paints: &Paints) -> Option<Rgba> {
        match (&self.focused, &self.normal) {
            (Some(ShapeStyle::Clear), _) | (None, ShapeStyle::Clear) => None,
            (Some(ShapeStyle::Accent) | None, _) => Some(crate::theme::resolved().focus_ring),
            (Some(paint), _) => Some(paints.color(paint)),
        }
    }
}

impl<T> StateValue<T> {
    pub fn new(normal: T) -> Self {
        Self {
            normal,
            hovered: None,
            pressed: None,
            focused: None,
            disabled: None,
        }
    }

    pub fn hovered(mut self, value: T) -> Self {
        self.hovered = Some(value);
        self
    }

    pub fn pressed(mut self, value: T) -> Self {
        self.pressed = Some(value);
        self
    }

    pub fn focused(mut self, value: T) -> Self {
        self.focused = Some(value);
        self
    }

    pub fn disabled(mut self, value: T) -> Self {
        self.disabled = Some(value);
        self
    }

    pub(crate) fn resolve(&self, state: ControlState) -> &T {
        [
            (state.disabled, &self.disabled),
            (state.pressed, &self.pressed),
            (state.hovered, &self.hovered),
            (state.focused, &self.focused),
        ]
        .into_iter()
        .find_map(|(active, value)| value.as_ref().filter(|_| active))
        .unwrap_or(&self.normal)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ControlState {
    pub hovered: bool,
    pub pressed: bool,
    pub focused: bool,
    pub disabled: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    Rectangle,
    RoundedRectangle {
        radius: f32,
        style: CornerStyle,
    },
    UnevenRoundedRectangle {
        top_leading: f32,
        bottom_leading: f32,
        bottom_trailing: f32,
        top_trailing: f32,
        style: CornerStyle,
    },
    Capsule,
    Circle,
}

impl Shape {
    pub(crate) fn corner_radius(
        self,
        width: f32,
        height: f32,
        direction: LayoutDirection,
    ) -> CornerRadius {
        let round = |radius: CornerRadius, style: CornerStyle| match style {
            CornerStyle::Continuous => crate::style::continuous(radius),
            CornerStyle::Circular => radius,
        };
        match self {
            Self::Rectangle => CornerRadius::new_all(0.0),
            Self::RoundedRectangle { radius, style } => round(CornerRadius::new_all(radius), style),
            Self::UnevenRoundedRectangle {
                top_leading,
                bottom_leading,
                bottom_trailing,
                top_trailing,
                style,
            } => {
                let (top_left, top_right, bottom_right, bottom_left) = match direction {
                    LayoutDirection::LeftToRight => {
                        (top_leading, top_trailing, bottom_trailing, bottom_leading)
                    }
                    LayoutDirection::RightToLeft => {
                        (top_trailing, top_leading, bottom_leading, bottom_trailing)
                    }
                };
                let radius = CornerRadius::new(top_left, top_right, bottom_right, bottom_left);
                round(radius, style)
            }
            Self::Capsule | Self::Circle => CornerRadius::new_all(width.min(height) / 2.0),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CornerStyle {
    Continuous,
    Circular,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShadowStyle {
    pub color: Rgba,
    pub x: f32,
    pub y: f32,
    pub blur: f32,
    pub spread: f32,
    pub inner: bool,
}

impl From<ctdesign::ShadowLayer> for ShadowStyle {
    fn from(layer: ctdesign::ShadowLayer) -> Self {
        Self {
            color: layer.color,
            x: 0.0,
            y: layer.y_offset as f32,
            blur: layer.blur as f32,
            spread: 0.0,
            inner: false,
        }
    }
}

impl From<ShadowStyle> for Shadow {
    fn from(style: ShadowStyle) -> Self {
        let shadow = Shadow::from((
            style.x,
            style.y,
            style.blur,
            style.spread,
            color(style.color),
        ));
        if style.inner { shadow.inset() } else { shadow }
    }
}

impl From<ShadowStyle> for TextShadow {
    fn from(style: ShadowStyle) -> Self {
        // Skia blurs text by a Gaussian sigma, half the blur radius a view's shadow takes.
        TextShadow::new(
            color(style.color),
            (style.x, style.y),
            f64::from(style.blur) / 2.0,
        )
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Animation {
    None,
    Ease {
        duration_ms: u64,
    },
    Spring {
        duration_ms: u64,
        bounce: f32,
    },
    Custom {
        duration_ms: u64,
        curve: fn(f32) -> f32,
    },
}

/// SwiftUI's `Animation.default`, which `withAnimation` runs when it gets none: a spring of `SPRING_DEFAULT_MS` without
/// bounce.
impl Default for Animation {
    fn default() -> Self {
        Self::Spring {
            duration_ms: SPRING_DEFAULT_MS,
            bounce: 0.0,
        }
    }
}

// Freya draws a view again when its values differ, and two addresses of one curve only cost that.
impl PartialEq for Animation {
    fn eq(&self, other: &Self) -> bool {
        match (*self, *other) {
            (
                Self::Custom { curve, .. },
                Self::Custom {
                    curve: other_curve, ..
                },
            ) => {
                self.duration_ms() == other.duration_ms()
                    && std::ptr::fn_addr_eq(curve, other_curve)
            }
            (
                Self::Spring {
                    duration_ms,
                    bounce,
                },
                Self::Spring {
                    duration_ms: other_ms,
                    bounce: other_bounce,
                },
            ) => duration_ms == other_ms && bounce == other_bounce,
            (
                Self::Ease { duration_ms },
                Self::Ease {
                    duration_ms: other_ms,
                },
            ) => duration_ms == other_ms,
            (Self::None, Self::None) => true,
            _ => false,
        }
    }
}

impl Animation {
    pub(crate) fn duration_ms(self) -> u64 {
        match self {
            Self::None => 0,
            Self::Ease { duration_ms } | Self::Custom { duration_ms, .. } => duration_ms,
            Self::Spring {
                duration_ms,
                bounce,
            } => unit_spring(duration_ms, bounce)
                .settling_duration()
                .as_millis() as u64,
        }
    }

    pub fn speed(self, speed: f32) -> Self {
        let scaled = |duration_ms: u64| (duration_ms as f32 / speed.max(0.01)).round() as u64;
        match self {
            Self::None => Self::None,
            Self::Ease { duration_ms } => Self::Ease {
                duration_ms: scaled(duration_ms),
            },
            Self::Spring {
                duration_ms,
                bounce,
            } => Self::Spring {
                duration_ms: scaled(duration_ms),
                bounce,
            },
            Self::Custom { duration_ms, curve } => Self::Custom {
                duration_ms: scaled(duration_ms),
                curve,
            },
        }
    }

    pub(crate) fn progress(self, elapsed: f32) -> f32 {
        match self {
            Self::None => 1.0,
            Self::Ease { .. } => crate::animation::ease_out(elapsed.clamp(0.0, 1.0)),
            Self::Spring {
                duration_ms,
                bounce,
            } => {
                let spring = unit_spring(duration_ms, bounce);
                spring.value(spring.settling_duration().mul_f32(elapsed.clamp(0.0, 1.0)))
            }
            Self::Custom { curve, .. } => curve(elapsed),
        }
    }
}

fn unit_spring(duration_ms: u64, bounce: f32) -> SpringAnimation {
    thread_local!(static SPRINGS: RefCell<Vec<((u64, u32), SpringAnimation)>> = const { RefCell::new(Vec::new()) });
    let key = (duration_ms, bounce.to_bits());
    SPRINGS.with_borrow_mut(|springs| {
        if let Some((_, spring)) = springs.iter().find(|(known, _)| *known == key) {
            return *spring;
        }
        let spring = SpringAnimation::new(0.0, 1.0, Duration::from_millis(duration_ms), bounce);
        if springs.len() == 16 {
            springs.remove(0);
        }
        springs.push((key, spring));
        spring
    })
}

// SwiftUI draws a label over a control's own glass at full strength.
pub(crate) fn glass_ink() -> Rgba {
    per_scheme([
        GLASS_CONTROL.ink_light,
        GLASS_CONTROL.ink_dark,
        GLASS_CONTROL.ink_dark,
    ])
}

// SwiftUI veils a control on its own glass under the pointer: a segment, a `.glass` button.
pub(crate) fn glass_hover() -> Rgba {
    per_scheme([
        GLASS_CONTROL.hover_light,
        GLASS_CONTROL.hover_dark,
        GLASS_CONTROL.hover_dark,
    ])
}

// AppKit's lists, tables, grids and text views fill their frame with `controlBackgroundColor`; where that is the
// window's own color (dark) or over a `Backdrop` they stay clear, so the window's tint shows through.
pub(crate) fn content_background() -> StateValue<ShapeStyle> {
    let palette = Palette::current();
    StateValue::new(
        match crate::backdrop::tinted().is_none()
            && palette.content_background != palette.window_background
        {
            true => ShapeStyle::Role(Role::ContentBackground),
            false => ShapeStyle::Clear,
        },
    )
}

pub(crate) fn per_scheme<T>([light, dark, dark_tint]: [T; 3]) -> T {
    match crate::theme::resolved().scheme {
        ctappearance::ColorScheme::Light => light,
        ctappearance::ColorScheme::Dark => dark,
        ctappearance::ColorScheme::DarkTint => dark_tint,
    }
}

pub(crate) fn per_look<T>(normal: [T; 3], contrast: [T; 3]) -> T {
    per_scheme(if crate::theme::resolved().contrast {
        contrast
    } else {
        normal
    })
}

pub(crate) fn disabled_palette() -> DisabledPalette {
    DisabledPalette {
        segment: crate::theme::resolved().accent_colors.segment_disabled,
        ..per_look(
            [DISABLED_LIGHT, DISABLED_DARK, DISABLED_DARK_TINT],
            [
                DISABLED_CONTRAST_LIGHT,
                DISABLED_CONTRAST_DARK,
                DISABLED_CONTRAST_DARK_TINT,
            ],
        )
    }
}

pub(crate) fn inactive_palette() -> InactivePalette {
    per_look(
        [INACTIVE_LIGHT, INACTIVE_DARK, INACTIVE_DARK_TINT],
        [
            INACTIVE_CONTRAST_LIGHT,
            INACTIVE_CONTRAST_DARK,
            INACTIVE_CONTRAST_DARK_TINT,
        ],
    )
}

pub(crate) fn active_look() -> bool {
    crate::platform::window_activated() || crate::backdrop::tinted().is_some()
}

// The ink of a control's text and symbols, which dims with it.
pub(crate) fn label_ink(role: Role) -> StateValue<ShapeStyle> {
    StateValue::new(ShapeStyle::Role(role)).disabled(ShapeStyle::Role(Role::TertiaryLabel))
}

// The fill of a push button.
pub(crate) fn bezel() -> StateValue<ShapeStyle> {
    StateValue::new(ShapeStyle::Role(Role::ControlBackground))
        .pressed(ShapeStyle::Color(pressed_palette().bezel))
        .disabled(ShapeStyle::Role(Role::ControlBackgroundDisabled))
}

// The fills of a checkbox and a radio button, off and on.
pub(crate) fn toggle_off() -> StateValue<ShapeStyle> {
    StateValue::new(ShapeStyle::Role(Role::SystemFill))
        .pressed(ShapeStyle::Color(pressed_palette().off))
        .disabled(ShapeStyle::Color(disabled_palette().off))
}

pub(crate) fn toggle_on() -> StateValue<ShapeStyle> {
    StateValue::new(ShapeStyle::Role(Role::ToggleAccent))
        .pressed(ShapeStyle::Color(pressed_palette().toggle_accent))
        .disabled(ShapeStyle::Color(disabled_palette().on))
}

// The band of a selected row and what is written on it; `focused` is its view with the focus in the active window.
pub(crate) fn selected_row() -> StateValue<ShapeStyle> {
    StateValue::new(ShapeStyle::Role(Role::SelectedContentInactive))
        .focused(ShapeStyle::Role(Role::SelectedContent))
}

pub(crate) fn row_ink(paint: ShapeStyle) -> StateValue<ShapeStyle> {
    StateValue::new(paint).focused(ShapeStyle::Role(Role::OnSelectedContent))
}

pub(crate) fn chosen_segment() -> StateValue<ShapeStyle> {
    StateValue::new(segment_accent()).disabled(ShapeStyle::Color(disabled_palette().segment))
}

pub(crate) fn chosen_segment_ink() -> StateValue<ShapeStyle> {
    StateValue::new(ShapeStyle::Role(Role::OnAccent))
        .disabled(ShapeStyle::Color(disabled_palette().segment_label))
}

pub(crate) fn segment_accent() -> ShapeStyle {
    if active_look() {
        ShapeStyle::Role(Role::ToggleAccent)
    } else {
        ShapeStyle::Color(inactive_palette().segment)
    }
}

// The fill of a toggle with a `.tint`: a color takes the accent's mixes, and the accent's gray in an inactive window.
pub(crate) fn toggle_tint(tint: Tint) -> StateValue<ShapeStyle> {
    let tint = match tint {
        Tint::Color(tint) => tint,
        Tint::Backdrop => return StateValue::new(ShapeStyle::Backdrop),
        Tint::Accent => {
            return StateValue::new(ShapeStyle::Role(Role::ToggleAccent))
                .pressed(ShapeStyle::Color(pressed_palette().toggle_accent))
                .disabled(ShapeStyle::Role(Role::ToggleAccentDisabled));
        }
    };
    let look = appearance_index();
    let colors = ctappearance::accent::derived(tint, look % 2 == 1, look >= 2);
    StateValue::new(if crate::platform::window_activated() {
        ShapeStyle::Color(colors.toggle)
    } else {
        ShapeStyle::Role(Role::ToggleAccent)
    })
    .pressed(ShapeStyle::Color(colors.pressed_toggle))
    .disabled(ShapeStyle::Color(colors.toggle_disabled))
}

pub(crate) fn disabled_slider_fill() -> ShapeStyle {
    let palette = disabled_palette();
    ShapeStyle::Color(if active_look() {
        palette.slider_fill
    } else {
        palette.on
    })
}

pub(crate) fn toggle_disabled_opacity() -> f32 {
    if crate::theme::resolved().contrast {
        SWITCH.disabled_opacity_contrast
    } else {
        SWITCH.disabled_opacity
    }
}

pub(crate) fn bezel_palette() -> BezelPalette {
    per_look(
        [BEZEL_LIGHT, BEZEL_DARK, BEZEL_DARK_TINT],
        [
            BEZEL_CONTRAST_LIGHT,
            BEZEL_CONTRAST_DARK,
            BEZEL_CONTRAST_DARK_TINT,
        ],
    )
}

pub(crate) fn destructive_palette() -> DestructivePalette {
    per_look(
        [DESTRUCTIVE_LIGHT, DESTRUCTIVE_DARK, DESTRUCTIVE_DARK_TINT],
        [
            DESTRUCTIVE_CONTRAST_LIGHT,
            DESTRUCTIVE_CONTRAST_DARK,
            DESTRUCTIVE_CONTRAST_DARK_TINT,
        ],
    )
}

pub(crate) fn pressed_palette() -> PressedPalette {
    let accent = crate::theme::resolved().accent_colors;
    PressedPalette {
        accent: accent.pressed,
        toggle_accent: accent.pressed_toggle,
        ..per_look(
            [PRESSED_LIGHT, PRESSED_DARK, PRESSED_DARK_TINT],
            [
                PRESSED_CONTRAST_LIGHT,
                PRESSED_CONTRAST_DARK,
                PRESSED_CONTRAST_DARK_TINT,
            ],
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    Horizontal,
    Vertical,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Top,
    Bottom,
    Leading,
    Trailing,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LayoutDirection {
    #[default]
    LeftToRight,
    RightToLeft,
}

pub(crate) trait Painted: BackgroundExt + DecorationExt + Sized {
    fn painted(self, paints: &Paints, paint: &StateValue<ShapeStyle>) -> Self {
        self.background(paints.fill(paint))
    }

    fn bordered(self, paints: &Paints, border: Option<&(ShapeStyle, f32)>) -> Self {
        match border {
            Some(border) => self.border(crate::controls::inner_border(paints, border)),
            None => self,
        }
    }
}

impl<T: BackgroundExt + DecorationExt> Painted for T {}

pub(crate) struct Paints {
    palette: Palette,
    backdrop: Option<Tinted>,
    glass: Rgba,
    window: Rgba,
    opaque: bool,
    state: ControlState,
}

impl Paints {
    pub(crate) fn current(state: ControlState) -> Self {
        Self {
            palette: Palette::current(),
            backdrop: crate::backdrop::tinted().filter(|_| crate::platform::window_activated()),
            glass: crate::glass::glass_tint(),
            window: if crate::theme::system_window_background_here() {
                Rgba::TRANSPARENT
            } else {
                crate::theme::surface_background(&crate::theme::resolved())
            },
            opaque: crate::glass::transparency_reduced(),
            state,
        }
    }

    pub(crate) fn fill(&self, paint: &StateValue<ShapeStyle>) -> Fill {
        self.fill_of(paint.resolve(self.state))
    }

    fn fill_of(&self, paint: &ShapeStyle) -> Fill {
        self.fill_with(paint, |ink| ink)
    }

    fn fill_with(&self, paint: &ShapeStyle, ink: impl Fn(Rgba) -> Rgba) -> Fill {
        match (paint, self.backdrop) {
            (ShapeStyle::Gradient(gradient), _) => gradient.fill(|stop| ink(self.color(stop))),
            (ShapeStyle::Backdrop, Some(backdrop)) => {
                crate::backdrop::highlights(backdrop, |stop| color(ink(stop))).into()
            }
            _ => color(ink(self.color(paint))).into(),
        }
    }

    pub(crate) fn blend(
        &self,
        from: &StateValue<ShapeStyle>,
        to: &StateValue<ShapeStyle>,
        amount: f32,
    ) -> Fill {
        if amount <= 0.0 {
            return self.fill(from);
        }
        let start = self.color(from.resolve(self.state));
        self.fill_with(to.resolve(self.state), |end| start.blend(end, amount))
    }

    pub(crate) fn color(&self, paint: &ShapeStyle) -> Rgba {
        match paint {
            ShapeStyle::Role(role) => role.color(&self.palette),
            ShapeStyle::Accent => self.palette.accent,
            ShapeStyle::Color(rgba) => *rgba,
            ShapeStyle::Gradient(gradient) => gradient
                .stops
                .first()
                .map_or(Rgba::TRANSPARENT, |(stop, _)| self.color(stop)),
            ShapeStyle::Backdrop => self
                .backdrop
                .map_or(self.palette.accent, |backdrop| backdrop.highlights()[0]),
            ShapeStyle::Material(thickness) => {
                thickness.material(self.glass, self.palette.label, self.opaque)
            }
            ShapeStyle::WindowBackground => self.window,
            ShapeStyle::System(system) => {
                [SYSTEM_COLORS, SYSTEM_COLORS_DARK][appearance_index() % 2][*system as usize]
            }
            ShapeStyle::Clear => Rgba::TRANSPARENT,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_material_over_white_and_black_is_as_bright_as_the_swiftui_one() {
        use Thickness::{Regular, Thick, Thin, UltraThick, UltraThin};
        let (window, label) = freya_testing::launch_test(rect)
            .run_in(|| (crate::glass::glass_tint(), Palette::current().label));
        // macOS 27.3: the level over white and over black, in light.
        for (thickness, over_white, over_black) in [
            (UltraThin, 238.7, 86.3),
            (Thin, 234.7, 114.3),
            (Regular, 231.3, 142.7),
            (Thick, 227.3, 170.3),
            (UltraThick, 224.3, 198.3),
        ] {
            let tint = thickness.material(window, label, false);
            let over = |backdrop: f32| 255.0 * (backdrop + (tint.r - backdrop) * tint.a);
            assert!((over(1.0) - over_white).abs() < 10.0, "{thickness:?}");
            assert!((over(0.0) - over_black).abs() < 10.0, "{thickness:?}");
        }
    }
}
