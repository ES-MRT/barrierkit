use std::any::Any;

use freya_core::elements::paragraph::ParagraphElement;
use freya_testing::TestingRunner;
use torin::prelude::Size2D;

use super::*;

#[test]
fn a_click_in_the_padding_puts_the_accent_caret_in_the_text() {
    let view = || {
        TextView::new(
            use_state(|| "hello".into()),
            "Inter",
            13.0,
            16.0,
            Color::RED,
        )
    };
    let (mut window, ()) = TestingRunner::new(view, Size2D::new(200.0, 40.0), |_| {}, 1.0);
    window.sync_and_update();
    let text = window.find(|node, element| {
        (element as &dyn Any)
            .downcast_ref::<ParagraphElement>()
            .map(|_| node.layout().visible_area().min_x())
    });
    let padding = ctdesign::TEXT_EDITOR.line_fragment_padding;
    assert_eq!(text, Some(padding));
    window.click_cursor((2.0, 8.0));
    window.poll_n(std::time::Duration::ZERO, 5);
    let accent = window.run_in(|| color(crate::theme::resolved().control_accent));
    let caret = window.find(|_, element| {
        (element as &dyn Any)
            .downcast_ref::<Caret>()
            .map(|caret| (caret.index, caret.offset.0, caret.color))
    });
    assert_eq!(caret, Some((0, padding, accent)));
}

#[test]
fn a_press_outside_takes_the_keyboard_but_for_a_button_that_refuses_first_responder() {
    use crate::prelude::*;
    for refuses in [false, true] {
        let presses = Rc::new(std::cell::Cell::new(0));
        let counted = presses.clone();
        let window = move || {
            let counted = counted.clone();
            let text = TextView::new(use_state(String::new), "Inter", 13.0, 16.0, Color::RED);
            let button = IconButton::new(Symbol::ChevronDown, "More");
            rect().child(text.height(Size::px(20.0))).child(
                button
                    .refuses_first_responder(refuses)
                    .on_press(move |_| counted.set(counted.get() + 1)),
            )
        };
        let (mut window, ()) = TestingRunner::new(window, Size2D::new(200.0, 60.0), |_| {}, 1.0);
        window.sync_and_update();
        window.click_cursor((10.0, 10.0));
        let typing = window.sync_and_update().focus;
        window.click_cursor((10.0, 30.0));
        assert_eq!(window.sync_and_update().focus == typing, refuses);
        assert_eq!(presses.get(), 1, "refuses: {refuses}");
    }
}
