use ctdesign::{Font, SETTINGS};

use crate::styles::{ControlStyle, Role, ShapeStyle, StateValue};

#[derive(Clone, Debug)]
pub struct SidebarAccountStyle {
    pub height: f32,
    pub margin_bottom: f32,
    pub padding_x: f32,
    pub spacing: f32,
    pub name: StateValue<ShapeStyle>,
    pub detail: StateValue<ShapeStyle>,
    pub name_font: Font,
    pub detail_font: Font,
}

impl ControlStyle for SidebarAccountStyle {
    fn tengen() -> Self {
        let palette = crate::sidebar::item_palette(true);
        let disabled = ShapeStyle::Role(Role::TertiaryLabel);
        Self {
            height: SETTINGS.account_height as f32,
            margin_bottom: SETTINGS.account_margin_bottom as f32,
            padding_x: SETTINGS.account_padding_x as f32,
            spacing: SETTINGS.account_gap as f32,
            name: StateValue::new(ShapeStyle::Color(palette.item_ink)).disabled(disabled.clone()),
            detail: StateValue::new(ShapeStyle::Color(palette.count_ink)).disabled(disabled),
            name_font: SETTINGS.account_name_font,
            detail_font: SETTINGS.account_detail_font,
        }
    }
}
