use ctdesign::{BANNER, BODY, Font};

use crate::styles::{Animation, ControlStyle, Role, ShapeStyle, StateValue};

#[derive(Clone, Debug)]
pub struct BannerStyle {
    /// Tengen: `BANNER.height`, with its line.
    pub height: f32,
    /// Tengen: `BANNER.padding_x`.
    pub padding_x: f32,
    /// Tengen: `BANNER.spacing`, between the message and the button.
    pub spacing: f32,
    /// Tengen: `BANNER.icon_spacing`.
    pub icon_spacing: f32,
    /// Tengen: `background` `Role(ContentBackground)`.
    pub background: StateValue<ShapeStyle>,
    /// Tengen: `label` `Role(Label)`.
    pub label: StateValue<ShapeStyle>,
    /// Tengen: `BODY`.
    pub font: Font,
    /// Tengen: `Spring` of `BANNER.transition_ms` without bounce.
    pub animation: Animation,
}

impl ControlStyle for BannerStyle {
    fn tengen() -> Self {
        Self {
            height: BANNER.height,
            padding_x: BANNER.padding_x,
            spacing: BANNER.spacing,
            icon_spacing: BANNER.icon_spacing,
            background: StateValue::new(ShapeStyle::Role(Role::ContentBackground)),
            label: StateValue::new(ShapeStyle::Role(Role::Label)),
            font: BODY,
            animation: Animation::Spring {
                duration_ms: BANNER.transition_ms,
                bounce: 0.0,
            },
        }
    }
}
