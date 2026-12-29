use ctdesign::{
    BODY, BUTTON, DISCLOSURE, DISCLOSURE_TRIANGLE_CONTRAST_DARK,
    DISCLOSURE_TRIANGLE_CONTRAST_DARK_TINT, DISCLOSURE_TRIANGLE_CONTRAST_LIGHT,
    DISCLOSURE_TRIANGLE_DARK, DISCLOSURE_TRIANGLE_DARK_TINT, DISCLOSURE_TRIANGLE_LIGHT,
    DURATION_DISCLOSURE_MS, Font, Rgba, ease_default,
};
use freya_core::prelude::try_consume_context;

use crate::style::Palette;
use crate::styles::{Animation, ControlStyle, Role, ShapeStyle, StateValue, per_look};
use crate::views::list::ListRow;

pub(super) fn disclosure_triangle() -> StateValue<ShapeStyle> {
    StateValue::new(ShapeStyle::Color(per_look(
        [
            DISCLOSURE_TRIANGLE_LIGHT,
            DISCLOSURE_TRIANGLE_DARK,
            DISCLOSURE_TRIANGLE_DARK_TINT,
        ],
        [
            DISCLOSURE_TRIANGLE_CONTRAST_LIGHT,
            DISCLOSURE_TRIANGLE_CONTRAST_DARK,
            DISCLOSURE_TRIANGLE_CONTRAST_DARK_TINT,
        ],
    )))
}

#[derive(Clone, Debug)]
pub struct DisclosureGroupStyle {
    /// Tengen: `DISCLOSURE.row_height`.
    pub row_height: f32,
    /// Tengen: `0`, the indent of the children.
    pub indent: f32,
    /// Tengen: `DISCLOSURE.group_lead`, the column of the chevron.
    pub lead_width: f32,
    /// Tengen: `(DISCLOSURE.group_chevron, DISCLOSURE.group_chevron_stroke)`.
    pub chevron_size: (f32, f32),
    /// Tengen: `(DISCLOSURE.group_chevron_x, 0)`, where the closed chevron sits from the center of its column.
    pub chevron_offset: (f32, f32),
    /// Tengen: `(DISCLOSURE.group_chevron_open_x, DISCLOSURE.group_chevron_open_y)`, the same for the open chevron.
    pub open_chevron_offset: (f32, f32),
    /// Tengen: `Color(DISCLOSURE_TRIANGLE)` (`DISCLOSURE_TRIANGLE_CONTRAST` under Increase
    /// Contrast).
    pub chevron: StateValue<ShapeStyle>,
    /// Tengen: `Role(Label)`, disabled the label color at `BUTTON.bezel.disabled_opacity`.
    pub label: StateValue<ShapeStyle>,
    /// Tengen: `Animation::default()`, which unrolls the content and turns the chevron; in a `List`, `Custom { duration_ms: DURATION_DISCLOSURE_MS, curve: ease_default }`, where the chevron jumps. `None` makes both jump.
    pub animation: Animation,
    /// Tengen: `BODY`.
    pub font: Font,
}

impl ControlStyle for DisclosureGroupStyle {
    fn tengen() -> Self {
        let label = Palette::current().label;
        Self {
            row_height: DISCLOSURE.row_height,
            indent: 0.0,
            lead_width: DISCLOSURE.group_lead,
            chevron_size: (DISCLOSURE.group_chevron, DISCLOSURE.group_chevron_stroke),
            chevron_offset: (DISCLOSURE.group_chevron_x, 0.0),
            open_chevron_offset: (
                DISCLOSURE.group_chevron_open_x,
                DISCLOSURE.group_chevron_open_y,
            ),
            chevron: disclosure_triangle(),
            label: StateValue::new(ShapeStyle::Role(Role::Label)).disabled(ShapeStyle::Color(
                Rgba {
                    a: label.a * BUTTON.bezel.disabled_opacity,
                    ..label
                },
            )),
            animation: if try_consume_context::<ListRow>().is_some() {
                Animation::Custom {
                    duration_ms: DURATION_DISCLOSURE_MS,
                    curve: ease_default,
                }
            } else {
                Animation::default()
            },
            font: BODY,
        }
    }
}
