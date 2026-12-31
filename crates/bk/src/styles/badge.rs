use ctdesign::{BADGE, CAPTION_2, Font};

use crate::styles::{ControlStyle, Role, ShadowStyle, Shape, ShapeStyle, StateValue};

#[derive(Clone, Debug)]
pub struct BadgeStyle {
    pub height: f32,
    pub min_width: f32,
    pub padding_x: f32,
    pub shape: Shape,
    pub background: StateValue<ShapeStyle>,
    pub label: StateValue<ShapeStyle>,
    pub border: Option<(ShapeStyle, f32)>,
    pub shadows: Vec<ShadowStyle>,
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
