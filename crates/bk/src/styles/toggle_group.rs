use ctdesign::{BODY, Font, HEADLINE, SEGMENTED};

use crate::styles::button::continuous_rounded;
use crate::styles::{
    Axis, ControlStyle, Role, ShadowStyle, Shape, ShapeStyle, StateValue, disabled_palette,
    segment_accent,
};

/// States: each toggle is hovered, pressed, focused and disabled on its own; the group has
/// only `normal`.
#[derive(Clone, Debug)]
pub struct ToggleGroupStyle {
    /// Tengen: `SEGMENTED.padding`.
    pub padding: f32,
    /// Tengen: `SEGMENTED.gap`.
    pub gap: f32,
    /// Tengen: `(SEGMENTED.segment_height, SEGMENTED.segment_height)`.
    pub item_size: (f32, f32),
    /// Tengen: `Role(SegmentDivider)`, `SEGMENTED.divider_height` high, between two items that are
    /// off.
    pub divider: StateValue<ShapeStyle>,
    pub shape: Shape,
    pub item_shape: Shape,
    /// Tengen: `Role(ControlBackground)`, behind the items.
    pub background: StateValue<ShapeStyle>,
    pub item: StateValue<ShapeStyle>,
    /// Tengen: `Role(ToggleAccent)`, disabled `Color(DisabledPalette.segment)`.
    pub selected: StateValue<ShapeStyle>,
    /// Tengen: `Role(Label)`, disabled `Role(TertiaryLabel)`.
    pub label: StateValue<ShapeStyle>,
    /// Tengen: `Role(OnAccent)`, disabled `Color(DisabledPalette.segment_label)`.
    pub selected_label: StateValue<ShapeStyle>,
    /// Tengen: `None`, around the group.
    pub border: Option<(ShapeStyle, f32)>,
    /// Tengen: empty.
    pub selected_shadows: Vec<ShadowStyle>,
    /// Tengen: `1.0`.
    pub opacity: f32,
    /// Tengen: `Horizontal`; `Vertical` stacks the toggles.
    pub axis: Axis,
    pub font: Font,
    pub bold_font: Font,
}

impl ControlStyle for ToggleGroupStyle {
    fn tengen() -> Self {
        Self {
            padding: SEGMENTED.padding,
            gap: SEGMENTED.gap,
            item_size: (SEGMENTED.segment_height, SEGMENTED.segment_height),
            divider: StateValue::new(ShapeStyle::Role(Role::SegmentDivider)),
            shape: continuous_rounded(SEGMENTED.radius),
            item_shape: continuous_rounded(SEGMENTED.segment_radius),
            background: StateValue::new(ShapeStyle::Role(Role::ControlBackground)),
            item: StateValue::new(ShapeStyle::Clear),
            selected: StateValue::new(segment_accent())
                .disabled(ShapeStyle::Color(disabled_palette().segment)),
            label: StateValue::new(ShapeStyle::Role(Role::Label))
                .disabled(ShapeStyle::Role(Role::TertiaryLabel)),
            selected_label: StateValue::new(ShapeStyle::Role(Role::OnAccent))
                .disabled(ShapeStyle::Color(disabled_palette().segment_label)),
            border: None,
            selected_shadows: Vec::new(),
            opacity: 1.0,
            axis: Axis::Horizontal,
            font: Font {
                weight: SEGMENTED.font_weight as u16,
                ..BODY
            },
            bold_font: Font {
                weight: HEADLINE.weight,
                ..BODY
            },
        }
    }
}
