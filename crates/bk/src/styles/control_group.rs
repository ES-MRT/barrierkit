use ctdesign::{BUTTON, HAIRLINE, SEGMENTED};

use crate::styles::button::continuous_rounded;
use crate::styles::{ControlStyle, Role, ShadowStyle, Shape, ShapeStyle, StateValue};

/// States: only `normal`. The children keep their own styles: a `Button` inside
/// draws from its `ButtonStyle`.
#[derive(Clone, Debug)]
pub struct ControlGroupStyle {
    /// Tengen: `BUTTON.height`.
    pub height: f32,
    /// Tengen: `(HAIRLINE, SEGMENTED.divider_height)`, between children.
    pub separator_size: (f32, f32),
    /// Tengen: `RoundedRectangle { radius: BUTTON.radius, style: Continuous }`.
    pub shape: Shape,
    /// Tengen: `Role(ControlBackground)`.
    pub background: StateValue<ShapeStyle>,
    /// Tengen: `Role(SegmentDivider)`, with Increase Contrast `Role(Label)`.
    pub separator: StateValue<ShapeStyle>,
    /// Tengen: `None`.
    pub border: Option<(ShapeStyle, f32)>,
    /// Tengen: empty.
    pub shadows: Vec<ShadowStyle>,
    /// Tengen: `1.0`.
    pub opacity: f32,
}

pub(super) fn divider() -> StateValue<ShapeStyle> {
    StateValue::new(ShapeStyle::Role(if crate::theme::resolved().contrast {
        Role::Label
    } else {
        Role::SegmentDivider
    }))
}

impl ControlStyle for ControlGroupStyle {
    fn tengen() -> Self {
        Self {
            height: BUTTON.height,
            separator_size: (HAIRLINE, SEGMENTED.divider_height),
            shape: continuous_rounded(BUTTON.radius),
            background: StateValue::new(ShapeStyle::Role(Role::ControlBackground)),
            separator: divider(),
            border: None,
            shadows: Vec::new(),
            opacity: 1.0,
        }
    }
}
