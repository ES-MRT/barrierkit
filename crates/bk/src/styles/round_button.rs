use ctdesign::{BUTTON, DURATION_FAST_MS, HAIRLINE, MEDIA, PRESSED_DARK, PRESSED_LIGHT, Rgba};

use crate::styles::{Animation, ControlStyle, ShadowStyle, Shape, ShapeStyle, StateValue};

#[derive(Clone, Debug)]
pub struct RoundButtonStyle {
    /// Tengen: `size` `MEDIA.round`, a square.
    pub size: f32,
    /// Tengen: `MEDIA.round_icon`.
    pub icon_size: f32,
    /// Tengen: `Circle`.
    pub shape: Shape,
    /// Tengen: `Color(MEDIA.round_glass)`, pressed under `PRESSED_DARK.bezel`.
    pub background: StateValue<ShapeStyle>,
    /// Tengen: `Color(MEDIA.button_fill)`, pressed under `PRESSED_LIGHT.bezel`, while `.selected(true)`.
    pub selected: StateValue<ShapeStyle>,
    /// Tengen: `Color(MEDIA.button_fill)`.
    pub icon: StateValue<ShapeStyle>,
    /// Tengen: `Color(MEDIA.button_ink)`.
    pub selected_icon: StateValue<ShapeStyle>,
    /// Tengen: `Some((Color(MEDIA.round_rim), HAIRLINE))`.
    pub border: Option<(ShapeStyle, f32)>,
    /// Tengen: empty.
    pub shadows: Vec<ShadowStyle>,
    /// Tengen: `1.0`.
    pub opacity: f32,
    /// Tengen: `BUTTON.pressed_scale`.
    pub pressed_scale: f32,
    /// Tengen: `Ease { duration_ms: DURATION_FAST_MS }`: the pressed scale eases; `None` makes it
    /// jump.
    pub animation: Animation,
}

pub(super) fn pressable(fill: Rgba, veil: Rgba) -> StateValue<ShapeStyle> {
    StateValue::new(ShapeStyle::Color(fill)).pressed(ShapeStyle::Color(
        fill.blend(Rgba { a: 1.0, ..veil }, veil.a),
    ))
}

impl ControlStyle for RoundButtonStyle {
    fn tengen() -> Self {
        Self {
            size: MEDIA.round,
            icon_size: MEDIA.round_icon,
            shape: Shape::Circle,
            background: pressable(MEDIA.round_glass, PRESSED_DARK.bezel),
            selected: pressable(MEDIA.button_fill, PRESSED_LIGHT.bezel),
            icon: StateValue::new(ShapeStyle::Color(MEDIA.button_fill)),
            selected_icon: StateValue::new(ShapeStyle::Color(MEDIA.button_ink)),
            border: Some((ShapeStyle::Color(MEDIA.round_rim), HAIRLINE)),
            shadows: Vec::new(),
            opacity: 1.0,
            pressed_scale: BUTTON.pressed_scale,
            animation: Animation::Ease {
                duration_ms: DURATION_FAST_MS,
            },
        }
    }
}
