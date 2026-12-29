use ctdesign::{BODY, BUTTON, DURATION_FAST_MS, Font, MEDIA, PRESSED_LIGHT};

use crate::styles::button::rounded;
use crate::styles::round_button::pressable;
use crate::styles::{Animation, ControlStyle, ShadowStyle, Shape, ShapeStyle, StateValue};

/// The media buttons sit on artwork, so their Tengen paints are fixed colors.
///
/// States: hovered, pressed, focused.
#[derive(Clone, Debug)]
pub struct MediaButtonStyle {
    /// Tengen: `MEDIA.button_height`.
    pub height: f32,
    /// Tengen: `MEDIA.button_padding_x`.
    pub padding_x: f32,
    /// Tengen: `MEDIA.button_font_size`.
    pub icon_size: f32,
    /// Tengen: `MEDIA.button_font_size` / 2.
    pub icon_gap: f32,
    /// Tengen: `RoundedRectangle { radius: MEDIA.button_radius, style: Circular }`.
    pub shape: Shape,
    /// Tengen: `Color(MEDIA.button_fill)`, pressed under `PRESSED_LIGHT.bezel`.
    pub background: StateValue<ShapeStyle>,
    /// Tengen: `Color(MEDIA.button_ink)`, the text and the symbol.
    pub label: StateValue<ShapeStyle>,
    /// Tengen: `None`.
    pub border: Option<(ShapeStyle, f32)>,
    /// Tengen: empty.
    pub shadows: Vec<ShadowStyle>,
    /// Tengen: `1.0`.
    pub opacity: f32,
    /// Tengen: `BUTTON.pressed_scale`.
    pub pressed_scale: f32,
    /// Tengen: `BODY` with `MEDIA.button_font_size` and `MEDIA.button_font_weight`;
    /// `line_height` has no effect.
    pub font: Font,
    /// Tengen: `Ease { duration_ms: DURATION_FAST_MS }`: the pressed scale eases; `None` makes it
    /// jump.
    pub animation: Animation,
}

impl ControlStyle for MediaButtonStyle {
    fn tengen() -> Self {
        Self {
            height: MEDIA.button_height,
            padding_x: MEDIA.button_padding_x,
            icon_size: MEDIA.button_font_size,
            icon_gap: MEDIA.button_font_size / 2.0,
            shape: rounded(MEDIA.button_radius),
            background: pressable(MEDIA.button_fill, PRESSED_LIGHT.bezel),
            label: StateValue::new(ShapeStyle::Color(MEDIA.button_ink)),
            border: None,
            shadows: Vec::new(),
            opacity: 1.0,
            pressed_scale: BUTTON.pressed_scale,
            font: Font {
                size: MEDIA.button_font_size as u32,
                weight: MEDIA.button_font_weight as u16,
                ..BODY
            },
            animation: Animation::Ease {
                duration_ms: DURATION_FAST_MS,
            },
        }
    }
}
