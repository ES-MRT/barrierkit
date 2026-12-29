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
mod tests {
    use freya_core::prelude::*;
    use freya_testing::TestingRunner;

    use super::*;

    #[test]
    fn a_divider_has_its_own_line_and_the_selected_control_the_text_highlight() {
        let (mut window, ()) = TestingRunner::new(rect, (10.0, 10.0).into(), |_| {}, 1.0);
        window.sync_and_update();
        window.run_in(|| {
            let line = ShapeStyle::Color(per_look(
                [DIVIDER_LIGHT, DIVIDER_DARK, DIVIDER_DARK_TINT],
                [DIVIDER_LIGHT, DIVIDER_DARK, DIVIDER_DARK_TINT],
            ));
            assert_eq!(DividerStyle::tengen().line, StateValue::new(line));
            assert_eq!(
                crate::style::Palette::current().selected_control,
                crate::theme::resolved().text_highlight
            );
        });
    }
}
