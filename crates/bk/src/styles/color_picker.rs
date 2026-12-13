use ctdesign::{BUTTON, COLOR_PICKER};

use crate::styles::button::rounded;
use crate::styles::{ControlStyle, Role, ShadowStyle, Shape, ShapeStyle, StateValue};

/// The color in the well is content: no paint or `effect` changes it.
///
/// States: the well is hovered, pressed and focused; it stays pressed while the color panel sends it changes.
///
/// `FontPicker` is a `Button`: its `.style` takes a `ButtonStyle`. The font
/// panel it opens has no style.
#[derive(Clone, Debug)]
pub struct ColorPickerStyle {
    /// Tengen: `(BUTTON.height × 2, BUTTON.height)`.
    pub size: (f32, f32),
    /// Tengen: `Capsule`, the well.
    pub well_shape: Shape,
    /// Tengen: `Role(SystemFill)`, the bezel around the swatch; the accent while the well is active, as AppKit.
    pub bezel: StateValue<ShapeStyle>,
    /// Tengen: `COLOR_PICKER.inset`, between the bezel and the swatch with its ring.
    pub inset: f32,
    /// Tengen: `COLOR_PICKER.ring_shift`: how much each channel of the color moves for the ring
    /// around the swatch, darker in light and lighter in dark.
    pub ring_shift: f32,
    /// Tengen: empty.
    pub shadows: Vec<ShadowStyle>,
    /// Tengen: `false`; the color wheel button beside the swatch of the expanded style.
    pub wheel: bool,
    /// Tengen: `Role(SystemFill)`, behind the color wheel; the accent while the well is active.
    pub wheel_background: StateValue<ShapeStyle>,
    /// Tengen: `1.0`.
    pub opacity: f32,
}

impl ControlStyle for ColorPickerStyle {
    fn tengen() -> Self {
        // AppKit keeps the active well's accent while its window is inactive, which it is while the panel is key.
        let active = ShapeStyle::Color(crate::style::Palette::system().toggle_accent);
        Self {
            size: (BUTTON.height * 2.0, BUTTON.height),
            well_shape: Shape::Capsule,
            bezel: StateValue::new(ShapeStyle::Role(Role::SystemFill)).pressed(active.clone()),
            inset: COLOR_PICKER.inset,
            ring_shift: COLOR_PICKER.ring_shift,
            shadows: Vec::new(),
            wheel: false,
            wheel_background: StateValue::new(ShapeStyle::Role(Role::SystemFill)).pressed(active),
            opacity: 1.0,
        }
    }
}

impl ColorPickerStyle {
    pub fn minimal(self) -> Self {
        Self {
            bezel: StateValue::new(ShapeStyle::Clear),
            inset: 0.0,
            ..self
        }
    }

    pub fn expanded(self) -> Self {
        Self {
            size: (COLOR_PICKER.expanded_width, self.size.1),
            well_shape: rounded(COLOR_PICKER.expanded_radius),
            wheel: true,
            ..self.minimal()
        }
    }
}
