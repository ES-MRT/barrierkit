use ctdesign::{BODY, ControlSize, Font, GLASS_CONTROL, HAIRLINE, SEGMENTED, TOOLGROUP};

use crate::styles::button::continuous_rounded;
use crate::styles::button::sized_shape;
use crate::styles::{
    Axis, ControlStyle, Role, ShadowStyle, Shape, ShapeStyle, StateValue, Theme, ToolGroupStyle,
    disabled_palette, glass_hover, glass_ink, per_scheme, pressed_palette, resolve, segment_accent,
};
use crate::titlebar::WindowToolbarStyle;

/// States: each segment is hovered, pressed and focused on its own; the group
/// has only `normal`. The arrow keys move the choice on both axes.
#[derive(Clone, Debug)]
pub struct SegmentedControlStyle {
    /// Tengen: `SEGMENTED.padding`.
    pub padding: f32,
    /// Tengen: `SEGMENTED.gap`.
    pub gap: f32,
    /// Tengen: `SEGMENTED.segment_height`; in a toolbar without glass the thickness of its `ToolGroup`.
    pub segment_height: f32,
    /// Tengen: `0.0`, between a segment and its fill; in a toolbar without glass `GLASS_CONTROL.inset`
    /// (`slim_inset` in the compact and the expanded bars) inside the rim of the capsule.
    pub segment_inset: f32,
    /// Tengen: `SEGMENTED.segment_padding_x`.
    pub segment_padding_x: f32,
    /// Tengen: `SEGMENTED.image_padding_x`, beside a `segment_image` symbol; on toolbar glass
    /// `GLASS_CONTROL.image_padding_x`, so Finder's four view segments make its 162 pt capsule with
    /// the rim AppKit draws outside it; in a toolbar without glass that and half `GLASS_CONTROL.gap`, so the
    /// symbols stand as far apart.
    pub image_padding_x: f32,
    /// Tengen: `false`, each segment fits its title; a `Form` row sizes them all to the widest.
    pub equal_segments: bool,
    /// Tengen: `SEGMENTED.divider_height`, a 1 wide line centered between two segments that are not chosen; on
    /// toolbar glass the `ExtraLarge` one, in a compact bar `TOOLGROUP.compact_separator_h`.
    pub divider_height: f32,
    /// Tengen: `Role(SegmentDivider)`.
    pub divider: StateValue<ShapeStyle>,
    pub shape: Shape,
    pub segment_shape: Shape,
    /// Tengen: `Role(ControlBackground)`, behind the segments; in a toolbar without glass the background and
    /// the border of a `ToolGroup`.
    pub background: StateValue<ShapeStyle>,
    pub segment: StateValue<ShapeStyle>,
    pub selected: StateValue<ShapeStyle>,
    /// Tengen: `Role(Label)`.
    pub label: StateValue<ShapeStyle>,
    /// Tengen: `Role(OnAccent)`.
    pub selected_label: StateValue<ShapeStyle>,
    /// Tengen: `None`, around the group.
    pub border: Option<(ShapeStyle, f32)>,
    /// Tengen: none.
    pub selected_shadows: Vec<ShadowStyle>,
    /// Tengen: `1.0`.
    pub opacity: f32,
    /// Tengen: `Horizontal`: the segments share the width; `Vertical` stacks them at full
    /// width.
    pub axis: Axis,
    /// Tengen: `BODY` with `SEGMENTED.font_size` and `SEGMENTED.font_weight`; `line_height` has
    /// no effect.
    pub font: Font,
}

impl SegmentedControlStyle {
    pub(crate) fn sized(self, size: ControlSize) -> Self {
        let row = SEGMENTED.size(size);
        let shape = sized_shape(row.radius, row.segment_height);
        Self {
            segment_height: row.segment_height,
            segment_padding_x: row.segment_padding_x,
            image_padding_x: row.image_padding_x,
            divider_height: row.divider_height,
            shape,
            segment_shape: shape,
            font: Font {
                size: row.font_size as u32,
                ..self.font
            },
            ..self
        }
    }
}

impl ControlStyle for SegmentedControlStyle {
    fn tengen() -> Self {
        let style = Self {
            padding: SEGMENTED.padding,
            gap: SEGMENTED.gap,
            segment_height: SEGMENTED.segment_height,
            segment_inset: 0.0,
            segment_padding_x: SEGMENTED.segment_padding_x,
            image_padding_x: SEGMENTED.image_padding_x,
            equal_segments: false,
            divider_height: SEGMENTED.divider_height,
            divider: StateValue::new(ShapeStyle::Role(Role::SegmentDivider)),
            shape: continuous_rounded(SEGMENTED.radius),
            segment_shape: continuous_rounded(SEGMENTED.segment_radius),
            background: StateValue::new(ShapeStyle::Role(Role::ControlBackground)),
            segment: StateValue::new(ShapeStyle::Clear),
            selected: StateValue::new(segment_accent())
                .disabled(ShapeStyle::Color(disabled_palette().segment)),
            label: StateValue::new(ShapeStyle::Role(Role::Label))
                .disabled(ShapeStyle::Role(Role::TertiaryLabel)),
            selected_label: StateValue::new(ShapeStyle::Role(Role::OnAccent))
                .disabled(ShapeStyle::Color(disabled_palette().segment_label)),
            border: None,
            selected_shadows: vec![],
            opacity: 1.0,
            axis: Axis::Horizontal,
            font: Font {
                size: SEGMENTED.font_size as u32,
                weight: SEGMENTED.font_weight as u16,
                ..BODY
            },
        };
        match crate::titlebar::palette_cell() {
            _ if crate::compact::toolbar_glass() => style.on_glass(),
            Some(cell) => Self {
                background: StateValue::new(ShapeStyle::Color(cell)),
                selected: StateValue::new(ShapeStyle::Clear),
                ..style.on_glass()
            },
            None if crate::compact::toolbar_style().is_none() => style,
            None if crate::compact::shared_background_hidden() => Self {
                image_padding_x: bar_image_padding() + GLASS_CONTROL.gap / 2.0,
                ..style
            },
            None => style.on_glass().on_tool_group(),
        }
    }
}

fn bar_image_padding() -> f32 {
    match crate::compact::slim_toolbar_items() {
        Some(_) => GLASS_CONTROL.image_padding_x - GLASS_CONTROL.image_slim_trim,
        None => GLASS_CONTROL.image_padding_x,
    }
}

impl SegmentedControlStyle {
    // SwiftUI's toolbar segmented control on its own glass capsule: veil thumbs, full-strength labels, dividers as Finder's.
    fn on_glass(self) -> Self {
        // The opaque pair is only for the solid that the native glass turns into.
        let solid = crate::compact::toolbar_glass() && crate::glass::transparency_reduced();
        let selected = if solid {
            per_scheme([
                GLASS_CONTROL.selected_reduced_light,
                GLASS_CONTROL.selected_reduced_dark,
                GLASS_CONTROL.selected_reduced_dark,
            ])
        } else {
            per_scheme([
                GLASS_CONTROL.selected_light,
                GLASS_CONTROL.selected_dark,
                GLASS_CONTROL.selected_dark,
            ])
        };
        let divider_height = SEGMENTED.size(ControlSize::ExtraLarge).divider_height;
        let (inset, title_trim, divider_height) = match crate::compact::toolbar_style() {
            Some(WindowToolbarStyle::UnifiedCompact) => (
                GLASS_CONTROL.slim_inset,
                GLASS_CONTROL.segment_compact_trim,
                TOOLGROUP.compact_separator_h as f32,
            ),
            Some(WindowToolbarStyle::Expanded) => (
                GLASS_CONTROL.slim_inset,
                GLASS_CONTROL.segment_expanded_trim,
                divider_height,
            ),
            _ => (GLASS_CONTROL.inset, 0.0, divider_height),
        };
        let ink = if crate::backdrop::tinted().is_some() {
            ShapeStyle::Role(Role::Label)
        } else {
            ShapeStyle::Color(glass_ink())
        };
        // An inactive window's toolbar dims its items' ink, as Finder's (as `IconButtonStyle`).
        let rest = if crate::platform::window_activated() {
            ink.clone()
        } else {
            ShapeStyle::Role(Role::TertiaryLabel)
        };
        let ink = StateValue::new(rest)
            .hovered(ink)
            .disabled(ShapeStyle::Role(Role::TertiaryLabel));
        Self {
            padding: inset,
            gap: GLASS_CONTROL.gap,
            segment_height: crate::compact::toolbar_glass_height() - 2.0 * inset,
            segment_padding_x: GLASS_CONTROL.segment_padding_x - title_trim,
            image_padding_x: bar_image_padding(),
            divider_height,
            shape: Shape::Capsule,
            segment_shape: Shape::Capsule,
            background: StateValue::new(ShapeStyle::Clear),
            segment: StateValue::new(ShapeStyle::Clear).hovered(ShapeStyle::Color(glass_hover())),
            selected: StateValue::new(ShapeStyle::Color(selected)),
            label: ink.clone(),
            selected_label: ink,
            ..self
        }
    }

    // The capsule of the items beside it, whole segments apart as on glass and their fills inside its rim.
    fn on_tool_group(self) -> Self {
        let group: ToolGroupStyle = resolve(&Theme::tengen());
        let pressed = ShapeStyle::Color(pressed_palette().bezel);
        Self {
            padding: 0.0,
            gap: 0.0,
            segment_height: group.item_size.1,
            segment_inset: self.padding + HAIRLINE,
            segment_padding_x: self.segment_padding_x + self.gap / 2.0,
            image_padding_x: self.image_padding_x + self.gap / 2.0,
            shape: group.shape,
            background: group.background,
            border: group.border,
            segment: self.segment.pressed(pressed.clone()),
            selected: self.selected.pressed(pressed),
            ..self
        }
    }
}
