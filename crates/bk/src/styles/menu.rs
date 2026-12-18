use crate::styles::{ControlStyle, Theme, resolve_from};
use crate::theme::{menu_palette, popover_palette, resolved};

pub type MenuStyle = ctdesign::MenuPalette;

impl ControlStyle for MenuStyle {
    fn tengen() -> Self {
        menu_palette(&resolved())
    }
}

pub(crate) fn popover_style() -> MenuStyle {
    resolve_from(popover_palette(&resolved()), &Theme::tengen())
}
