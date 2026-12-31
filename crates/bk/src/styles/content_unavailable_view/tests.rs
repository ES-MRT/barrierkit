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
            .find(|node, element| Label::try_downcast(element).map(|_| node.layout().area.min_y()))
            .unwrap()
    };
    let (tray, glass) = (title(Symbol::Tray), title(Symbol::MagnifyingGlass));
    assert!(
        (glass - tray - 2.0).abs() < 1.0 && (tray - 170.75).abs() < 1.0,
        "{tray} {glass}"
    );
}
