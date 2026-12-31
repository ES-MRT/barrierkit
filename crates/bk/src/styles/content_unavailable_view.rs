use ctdesign::{
    CONTENT_UNAVAILABLE_ACTIONS_GAP, CONTENT_UNAVAILABLE_DESCRIPTION,
    CONTENT_UNAVAILABLE_DESCRIPTION_GAP, CONTENT_UNAVAILABLE_ICON, CONTENT_UNAVAILABLE_ICON_GAP,
    CONTENT_UNAVAILABLE_ICON_LINE, CONTENT_UNAVAILABLE_TITLE, Font,
};

use crate::styles::{ControlStyle, Role, ShapeStyle, StateValue};

#[derive(Clone, Debug)]
pub struct ContentUnavailableViewStyle {
    pub symbol_size: f32,
    /// Tengen: `CONTENT_UNAVAILABLE_ICON_LINE`; a taller symbol keeps its own height.
    pub symbol_line: f32,
    pub symbol_gap: f32,
    pub symbol: StateValue<ShapeStyle>,
    pub title: StateValue<ShapeStyle>,
    pub description: StateValue<ShapeStyle>,
    pub description_gap: f32,
    pub actions_gap: f32,
    pub title_font: Font,
    pub description_font: Font,
}

impl ControlStyle for ContentUnavailableViewStyle {
    fn tengen() -> Self {
        Self {
            symbol_size: CONTENT_UNAVAILABLE_ICON,
            symbol_line: CONTENT_UNAVAILABLE_ICON_LINE,
            symbol_gap: CONTENT_UNAVAILABLE_ICON_GAP,
            symbol: StateValue::new(ShapeStyle::Role(Role::TertiaryLabel)),
            title: StateValue::new(ShapeStyle::Role(Role::SecondaryLabel)),
            description: StateValue::new(ShapeStyle::Role(Role::SecondaryLabel)),
            description_gap: CONTENT_UNAVAILABLE_DESCRIPTION_GAP,
            actions_gap: CONTENT_UNAVAILABLE_ACTIONS_GAP,
            title_font: CONTENT_UNAVAILABLE_TITLE,
            description_font: CONTENT_UNAVAILABLE_DESCRIPTION,
        }
    }
}

#[cfg(test)]
mod tests {
    use freya_core::prelude::*;
    use freya_testing::TestingRunner;

    use crate::symbol::Symbol;
    use crate::views::feedback::ContentUnavailableView;

    #[test]
    fn a_taller_symbol_moves_the_title_down() {
        let title = |symbol: Symbol| {
            let view = move || ContentUnavailableView::new("Title", symbol);
            let (mut window, ()) = TestingRunner::new(view, (300.0, 300.0).into(), |_| {}, 1.0);
            window.sync_and_update();
            window
                .find(|node, element| {
                    Label::try_downcast(element).map(|_| node.layout().area.min_y())
                })
                .unwrap()
        };
        let (tray, glass) = (title(Symbol::Tray), title(Symbol::MagnifyingGlass));
        assert!(
            (glass - tray - 2.0).abs() < 1.0 && (tray - 170.75).abs() < 1.0,
            "{tray} {glass}"
        );
    }
}
