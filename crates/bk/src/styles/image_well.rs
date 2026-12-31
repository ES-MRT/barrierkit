use ctdesign::{HAIRLINE, IMAGE_WELL};

use crate::styles::button::rounded;
use crate::styles::{ControlStyle, Role, ShadowStyle, Shape, ShapeStyle, StateValue};

/// States: hovered, pressed, focused. The image is content.
#[derive(Clone, Debug)]
pub struct ImageWellStyle {
    /// Tengen: `IMAGE_WELL.size`, a square.
    pub size: f32,
    /// Tengen: `IMAGE_WELL.inset` around the image, whose corners are the well's minus `inset`.
    pub inset: f32,
    pub shape: Shape,
    pub background: StateValue<ShapeStyle>,
    pub border: Option<(ShapeStyle, f32)>,
    /// Tengen: `(Accent, IMAGE_WELL.drop_border)`, in place of `border` while an image is
    /// dragged over it.
    pub drop_border: (ShapeStyle, f32),
    pub shadows: Vec<ShadowStyle>,
    pub opacity: f32,
}

impl ControlStyle for ImageWellStyle {
    fn tengen() -> Self {
        Self {
            size: IMAGE_WELL.size,
            inset: IMAGE_WELL.inset,
            shape: rounded(IMAGE_WELL.radius),
            background: StateValue::new(ShapeStyle::Role(Role::ContentBackground)),
            border: Some((ShapeStyle::Role(Role::Outline), HAIRLINE)),
            drop_border: (ShapeStyle::Accent, IMAGE_WELL.drop_border),
            shadows: Vec::new(),
            opacity: 1.0,
        }
    }
}
