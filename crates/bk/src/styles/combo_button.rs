use ctdesign::{BODY, BUTTON, ControlSize, Font, HAIRLINE};

use crate::styles::button::continuous_rounded;
use crate::styles::control_group::divider;
use crate::styles::{
    ButtonStyle, ControlStyle, Role, ShadowStyle, Shape, ShapeStyle, StateValue, pressed_palette,
};

#[derive(Clone, Debug)]
pub struct ComboButtonStyle {
    /// Tengen: `BUTTON.height`.
    pub height: f32,
    /// Tengen: `BUTTON.padding_x`, the label half.
    pub padding_x: f32,
    /// Tengen: what makes the separator and the chevron half a square of `height`.
    pub menu_padding_x: f32,
    /// Tengen: `BUTTON.combo_chevron` of the size.
    pub chevron_size: f32,
    /// Tengen: `(HAIRLINE, BUTTON.combo_separator)` of the size.
    pub separator_size: (f32, f32),
    /// Tengen: `RoundedRectangle { radius: BUTTON.radius, style: Continuous }`.
    pub shape: Shape,
    /// Tengen: `Role(ControlBackground)`, behind both halves.
    pub background: StateValue<ShapeStyle>,
    /// Tengen: `Clear`, pressed `Color(PressedPalette.bezel)`, for each half.
    pub segment: StateValue<ShapeStyle>,
    /// Tengen: `Role(Label)`, disabled `Role(TertiaryLabel)`.
    pub label: StateValue<ShapeStyle>,
    /// Tengen: `Role(Label)`, disabled `Role(TertiaryLabel)`.
    pub chevron: StateValue<ShapeStyle>,
    /// Tengen: `Role(SegmentDivider)`, with Increase Contrast `Role(Label)`.
    pub separator: StateValue<ShapeStyle>,
    /// Tengen: `None`.
    pub border: Option<(ShapeStyle, f32)>,
    /// Tengen: empty.
    pub shadows: Vec<ShadowStyle>,
    /// Tengen: `1.0`.
    pub opacity: f32,
    /// Tengen: `BODY`.
    pub font: Font,
}

fn menu_half(size: ControlSize, height: f32) -> (f32, f32, (f32, f32)) {
    let chevron = BUTTON.combo_chevron[size as usize];
    (
        (height - HAIRLINE - chevron) / 2.0,
        chevron,
        (HAIRLINE, BUTTON.combo_separator[size as usize]),
    )
}

impl ComboButtonStyle {
    pub(crate) fn sized(self, size: ControlSize) -> Self {
        let button = ButtonStyle::tengen().sized(size);
        let (menu_padding_x, chevron_size, separator_size) = menu_half(size, button.height);
        Self {
            height: button.height,
            padding_x: button.padding_x,
            menu_padding_x,
            chevron_size,
            separator_size,
            shape: button.shape,
            font: button.font,
            ..self
        }
    }

    pub fn borderless(self) -> Self {
        Self {
            separator_size: (0.0, 0.0),
            background: StateValue::new(ShapeStyle::Clear),
            segment: StateValue::new(ShapeStyle::Clear),
            label: StateValue::new(ShapeStyle::Role(Role::SecondaryLabel))
                .disabled(ShapeStyle::Role(Role::TertiaryLabel)),
            border: None,
            ..self
        }
    }
}

impl ControlStyle for ComboButtonStyle {
    fn tengen() -> Self {
        let (menu_padding_x, chevron_size, separator_size) =
            menu_half(ControlSize::Regular, BUTTON.height);
        Self {
            height: BUTTON.height,
            padding_x: BUTTON.padding_x,
            menu_padding_x,
            chevron_size,
            separator_size,
            shape: continuous_rounded(BUTTON.radius),
            background: StateValue::new(ShapeStyle::Role(Role::ControlBackground)),
            segment: StateValue::new(ShapeStyle::Clear)
                .pressed(ShapeStyle::Color(pressed_palette().bezel)),
            label: StateValue::new(ShapeStyle::Role(Role::Label))
                .disabled(ShapeStyle::Role(Role::TertiaryLabel)),
            chevron: StateValue::new(ShapeStyle::Role(Role::Label))
                .disabled(ShapeStyle::Role(Role::TertiaryLabel)),
            separator: divider(),
            border: None,
            shadows: Vec::new(),
            opacity: 1.0,
            font: BODY,
        }
    }
}
