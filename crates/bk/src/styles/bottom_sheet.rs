use ctdesign::{BOTTOM_SHEET, HAIRLINE};

use crate::styles::{Animation, ControlStyle, Role, ShapeStyle, StateValue};

#[derive(Clone, Debug)]
pub struct BottomSheetStyle {
    /// Tengen: `BOTTOM_SHEET.bar_height`, of the bar that stays while the sheet is closed.
    pub bar_height: f32,
    /// Tengen: `BOTTOM_SHEET.margin`, what a `PresentationDetent::Large` leaves of the view above the sheet.
    pub margin: f32,
    /// Tengen: `BOTTOM_SHEET.radius`, of the two corners above.
    pub radius: f32,
    /// Tengen: `Role(ContentBackground)`.
    pub background: StateValue<ShapeStyle>,
    /// Tengen: `Some((Role(Separator), HAIRLINE))`.
    pub border: Option<(ShapeStyle, f32)>,
    /// Tengen: `Color(BOTTOM_SHEET.scrim)`, over the view behind the open sheet.
    pub scrim: StateValue<ShapeStyle>,
    /// Tengen: `Some(Role(TertiaryLabel))`, the grabber; `None` hides it, as `.presentationDragIndicator(.hidden)`.
    pub drag_indicator: Option<ShapeStyle>,
    /// Tengen: `Spring` of `BOTTOM_SHEET.transition_ms` and `BOTTOM_SHEET.transition_bounce`.
    pub animation: Animation,
}

impl ControlStyle for BottomSheetStyle {
    fn tengen() -> Self {
        Self {
            bar_height: BOTTOM_SHEET.bar_height,
            margin: BOTTOM_SHEET.margin,
            radius: BOTTOM_SHEET.radius,
            background: StateValue::new(ShapeStyle::Role(Role::ContentBackground)),
            border: Some((ShapeStyle::Role(Role::Separator), HAIRLINE)),
            scrim: StateValue::new(ShapeStyle::Color(BOTTOM_SHEET.scrim)),
            drag_indicator: Some(ShapeStyle::Role(Role::TertiaryLabel)),
            animation: Animation::Spring {
                duration_ms: BOTTOM_SHEET.transition_ms,
                bounce: BOTTOM_SHEET.transition_bounce,
            },
        }
    }
}
