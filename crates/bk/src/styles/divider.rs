use ctdesign::{
    DIVIDER_CONTRAST_DARK, DIVIDER_CONTRAST_DARK_TINT, DIVIDER_CONTRAST_LIGHT, DIVIDER_DARK,
    DIVIDER_DARK_TINT, DIVIDER_LIGHT, HAIRLINE,
};

use crate::styles::{ControlStyle, Role, ShapeStyle, StateValue, per_look};

#[derive(Clone, Debug)]
pub struct DividerStyle {
    /// Tengen: `thickness`: `HAIRLINE`; the line fills the width.
    pub thickness: f32,
    /// Tengen: `Color(DIVIDER)` (`DIVIDER_CONTRAST` under Increase Contrast), `Role(Separator)` over a `Backdrop`.
    pub line: StateValue<ShapeStyle>,
}

impl ControlStyle for DividerStyle {
    fn tengen() -> Self {
        Self {
            thickness: HAIRLINE,
            line: StateValue::new(if crate::backdrop::tinted().is_some() {
                ShapeStyle::Role(Role::Separator)
            } else {
                ShapeStyle::Color(per_look(
                    [DIVIDER_LIGHT, DIVIDER_DARK, DIVIDER_DARK_TINT],
                    [
                        DIVIDER_CONTRAST_LIGHT,
                        DIVIDER_CONTRAST_DARK,
                        DIVIDER_CONTRAST_DARK_TINT,
                    ],
                ))
            }),
        }
    }
}

#[cfg(test)]
mod tests;
