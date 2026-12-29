use ctdesign::{BODY, BUTTON, Font, Rgba};

use crate::styles::{ControlStyle, ShapeStyle, StateValue};

/// States: hovered, pressed, focused, disabled.
#[derive(Clone, Debug)]
pub struct LinkStyle {
    /// Tengen: `Color` of the resolved link color, half as opaque while disabled.
    pub label: StateValue<ShapeStyle>,
    /// Tengen: `1.0`.
    pub opacity: f32,
    /// Tengen: `BODY`.
    pub font: Font,
}

pub(super) fn label() -> StateValue<ShapeStyle> {
    let link = crate::theme::resolved().link;
    StateValue::new(ShapeStyle::Color(link)).disabled(ShapeStyle::Color(Rgba {
        a: BUTTON.bezel.disabled_opacity,
        ..link
    }))
}

impl ControlStyle for LinkStyle {
    fn tengen() -> Self {
        Self {
            label: label(),
            opacity: 1.0,
            font: BODY,
        }
    }
}
