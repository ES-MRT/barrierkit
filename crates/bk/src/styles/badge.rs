use ctdesign::{BADGE, CAPTION_2, Font};

use crate::styles::{ControlStyle, Role, ShadowStyle, Shape, ShapeStyle, StateValue};

#[derive(Clone, Debug)]
pub struct BadgeStyle {
    /// Tengen: `BADGE.height`.
    pub height: f32,
    /// Tengen: `BADGE.min_width`.
    pub min_width: f32,
    /// Tengen: `BADGE.padding_x`.
    pub padding_x: f32,
    /// Tengen: `Capsule`.
    pub shape: Shape,
    pub background: StateValue<ShapeStyle>,
    pub label: StateValue<ShapeStyle>,
    /// Tengen: `None`.
    pub border: Option<(ShapeStyle, f32)>,
    /// Tengen: empty.
    pub shadows: Vec<ShadowStyle>,
    /// Tengen: `font` `CAPTION_2`.
    pub font: Font,
}

impl ControlStyle for BadgeStyle {
    fn tengen() -> Self {
        Self {
            height: BADGE.height,
            min_width: BADGE.min_width,
            padding_x: BADGE.padding_x,
            shape: Shape::Capsule,
            background: StateValue::new(ShapeStyle::Role(Role::Destructive)),
            label: StateValue::new(ShapeStyle::Role(Role::OnAccent)),
            border: None,
            shadows: Vec::new(),
            font: CAPTION_2,
        }
    }
}
