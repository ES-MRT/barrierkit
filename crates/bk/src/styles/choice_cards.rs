use ctdesign::{Font, HAIRLINE, SETTINGS, SWITCH};

use crate::styles::button::rounded;
use crate::styles::{Axis, ControlStyle, Role, ShadowStyle, Shape, ShapeStyle, StateValue};

#[derive(Clone, Debug)]
pub struct ChoiceCardsStyle {
    pub card_size: (f32, f32),
    pub caption_gap: f32,
    /// Tengen: `SETTINGS.card_gap`; also between wrapped lines.
    pub spacing: f32,
    pub card_shape: Shape,
    /// Tengen: `Accent`, the ring of the chosen card.
    pub selection: StateValue<ShapeStyle>,
    /// Tengen: `0.0`, between the card and its ring.
    pub selection_gap: f32,
    pub caption: StateValue<ShapeStyle>,
    pub selected_caption: StateValue<ShapeStyle>,
    pub card_border: Option<(ShapeStyle, f32)>,
    pub card_shadows: Vec<ShadowStyle>,
    pub opacity: f32,
    pub disabled_opacity: f32,
    /// Tengen: `Horizontal`; `Vertical` stacks them.
    pub axis: Axis,
    /// Tengen: `false`; `true` starts a new line when the next one does not fit.
    pub wraps: bool,
    pub caption_font: Font,
    pub selected_caption_font: Font,
}

impl ControlStyle for ChoiceCardsStyle {
    fn tengen() -> Self {
        Self {
            card_size: (SETTINGS.card_width as f32, SETTINGS.card_height as f32),
            caption_gap: SETTINGS.card_caption_gap as f32,
            spacing: SETTINGS.card_gap as f32,
            card_shape: rounded(SETTINGS.card_radius as f32),
            selection: StateValue::new(ShapeStyle::Accent),
            selection_gap: 0.0,
            caption: StateValue::new(ShapeStyle::Role(Role::SecondaryLabel)),
            selected_caption: StateValue::new(ShapeStyle::Role(Role::Label)),
            card_border: Some((ShapeStyle::Color(SETTINGS.card_outline), HAIRLINE)),
            card_shadows: Vec::new(),
            opacity: 1.0,
            disabled_opacity: SWITCH.disabled_opacity,
            axis: Axis::Horizontal,
            wraps: false,
            caption_font: SETTINGS.card_caption_font,
            selected_caption_font: Font {
                weight: SETTINGS.card_caption_selected_weight as u16,
                ..SETTINGS.card_caption_font
            },
        }
    }
}
