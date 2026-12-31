use ctdesign::{BODY, Font, HEADLINE, SEGMENTED};

use crate::styles::button::continuous_rounded;
use crate::styles::{
    Axis, ControlStyle, Role, ShadowStyle, Shape, ShapeStyle, StateValue, chosen_segment,
    chosen_segment_ink, label_ink,
};

/// States: each toggle is hovered, pressed, focused and disabled on its own; the group has
/// only `normal`.
#[derive(Clone, Debug)]
pub struct ToggleGroupStyle {
    pub padding: f32,
    pub gap: f32,
    pub item_size: (f32, f32),
    /// Tengen: `Role(SegmentDivider)`, `SEGMENTED.divider_height` high, between two items that are
    /// off.
    pub divider: StateValue<ShapeStyle>,
    pub shape: Shape,
    pub item_shape: Shape,
    /// Tengen: `Role(ControlBackground)`, behind the items.
    pub background: StateValue<ShapeStyle>,
    pub item: StateValue<ShapeStyle>,
    pub selected: StateValue<ShapeStyle>,
    pub label: StateValue<ShapeStyle>,
    pub selected_label: StateValue<ShapeStyle>,
    /// Tengen: `None`, around the group.
    pub border: Option<(ShapeStyle, f32)>,
    pub selected_shadows: Vec<ShadowStyle>,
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
            selected: chosen_segment(),
            label: label_ink(Role::Label),
            selected_label: chosen_segment_ink(),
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
