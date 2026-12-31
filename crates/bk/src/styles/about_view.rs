use ctdesign::{ABOUT_NAME, BODY, CAPTION, DIALOG_PADDING, Font, SPACE_1, SPACE_3};

use crate::styles::{ControlStyle, Role, ShapeStyle, StateValue};

#[derive(Clone, Debug)]
pub struct AboutViewStyle {
    pub padding: f32,
    /// Tengen: `SPACE_3` between the icon, the name block and the copyright.
    pub spacing: f32,
    /// Tengen: `SPACE_1` between the name and the version.
    pub name_spacing: f32,
    pub name: StateValue<ShapeStyle>,
    pub version: StateValue<ShapeStyle>,
    pub copyright: StateValue<ShapeStyle>,
    pub name_font: Font,
    pub version_font: Font,
    pub copyright_font: Font,
}

impl ControlStyle for AboutViewStyle {
    fn tengen() -> Self {
        Self {
            padding: DIALOG_PADDING,
            spacing: SPACE_3,
            name_spacing: SPACE_1,
            name: StateValue::new(ShapeStyle::Role(Role::Label)),
            version: StateValue::new(ShapeStyle::Role(Role::SecondaryLabel)),
            copyright: StateValue::new(ShapeStyle::Role(Role::TertiaryLabel)),
            name_font: ABOUT_NAME,
            version_font: BODY,
            copyright_font: CAPTION,
        }
    }
}
