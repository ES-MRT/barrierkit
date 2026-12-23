use ctdesign::{BODY, Font, TOAST};

use crate::styles::{Animation, ControlStyle, Role, Shape, ShapeStyle, StateValue};

#[derive(Clone, Debug)]
pub struct ToastStyle {
    /// Tengen: `TOAST.max_width`.
    pub max_width: f32,
    /// Tengen: `TOAST.margin`, from the bottom and the sides of the view.
    pub margin: f32,
    /// Tengen: `TOAST.padding`: above and below, before the message, after the close button.
    pub padding: [f32; 3],
    /// Tengen: `TOAST.spacing`.
    pub spacing: f32,
    /// Tengen: `TOAST.close_width`, the button that dismisses it.
    pub close_width: f32,
    /// Tengen: `Capsule`, of the glass and of the action.
    pub shape: Shape,
    /// Tengen: `label` `Role(Label)`.
    pub label: StateValue<ShapeStyle>,
    /// Tengen: `BODY`.
    pub font: Font,
    /// Tengen: `TOAST.duration_ms`, which stops while the pointer is over the toast.
    pub duration_ms: u64,
    /// Tengen: `Spring` of `TOAST.transition_ms` and `TOAST.transition_bounce`.
    pub animation: Animation,
}

impl ControlStyle for ToastStyle {
    fn tengen() -> Self {
        Self {
            max_width: TOAST.max_width,
            margin: TOAST.margin,
            padding: TOAST.padding,
            spacing: TOAST.spacing,
            close_width: TOAST.close_width,
            shape: Shape::Capsule,
            label: StateValue::new(ShapeStyle::Role(Role::Label)),
            font: BODY,
            duration_ms: TOAST.duration_ms,
            animation: Animation::Spring {
                duration_ms: TOAST.transition_ms,
                bounce: TOAST.transition_bounce,
            },
        }
    }
}
