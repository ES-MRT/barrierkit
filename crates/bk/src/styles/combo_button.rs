use ctdesign::{BODY, BUTTON, ControlSize, Font, HAIRLINE, SETTINGS};

use crate::styles::button::continuous_rounded;
use crate::styles::{
    ButtonStyle, ControlStyle, Role, ShadowStyle, Shape, ShapeStyle, StateValue, pressed_palette,
};

#[derive(Clone, Debug)]
pub struct ComboButtonStyle {
    /// Tengen: `BUTTON.height`.
    pub height: f32,
    /// Tengen: `BUTTON.padding_x`, the label half.
    pub padding_x: f32,
    /// Tengen: `BUTTON.menu_padding_x`, the chevron half.
    pub menu_padding_x: f32,
    /// Tengen: `SETTINGS.dropdown_chevron_glyph`.
    pub chevron_size: f32,
    /// Tengen: `(HAIRLINE, BUTTON.height / 2)`.
    pub separator_size: (f32, f32),
    /// Tengen: `RoundedRectangle { radius: BUTTON.radius, style: Continuous }`.
    pub shape: Shape,
    /// Tengen: `Role(ControlBackground)`, behind both halves.
    pub background: StateValue<ShapeStyle>,
    /// Tengen: `Clear`, pressed `Color(PressedPalette.bezel)`, for each half.
    pub segment: StateValue<ShapeStyle>,
    /// Tengen: `Role(Label)`, disabled `Role(TertiaryLabel)`.
    pub label: StateValue<ShapeStyle>,
    /// Tengen: `Role(SecondaryLabel)`, disabled `Role(TertiaryLabel)`.
    pub chevron: StateValue<ShapeStyle>,
    /// Tengen: `Role(Separator)`.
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

impl ComboButtonStyle {
    pub(crate) fn sized(self, size: ControlSize) -> Self {
        let button = ButtonStyle::tengen().sized(size);
        Self {
            height: button.height,
            padding_x: button.padding_x,
            separator_size: (HAIRLINE, button.height / 2.0),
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
        Self {
            height: BUTTON.height,
            padding_x: BUTTON.padding_x,
            menu_padding_x: BUTTON.menu_padding_x,
            chevron_size: SETTINGS.dropdown_chevron_glyph as f32,
            separator_size: (HAIRLINE, BUTTON.height / 2.0),
            shape: continuous_rounded(BUTTON.radius),
            background: StateValue::new(ShapeStyle::Role(Role::ControlBackground)),
            segment: StateValue::new(ShapeStyle::Clear)
                .pressed(ShapeStyle::Color(pressed_palette().bezel)),
            label: StateValue::new(ShapeStyle::Role(Role::Label))
                .disabled(ShapeStyle::Role(Role::TertiaryLabel)),
            chevron: StateValue::new(ShapeStyle::Role(Role::SecondaryLabel))
                .disabled(ShapeStyle::Role(Role::TertiaryLabel)),
            separator: StateValue::new(ShapeStyle::Role(Role::Separator)),
            border: None,
            shadows: Vec::new(),
            opacity: 1.0,
            font: BODY,
        }
    }
}
