use std::cell::RefCell;

use freya_testing::{TestingRunner, prelude::*};
use torin::prelude::Size2D;

use crate::prelude::*;

thread_local!(static OPENED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) });

fn window(selectable: bool) -> TestingRunner {
    let app = move || {
        let text = Text::markdown("[Homepage](https://example.org) of the app");
        rect()
            .child(text.text_selection(selectable))
            .environment(OpenUrlAction::new(|url| {
                OPENED.with(|opened| opened.borrow_mut().push(url))
            }))
    };
    let (mut window, _) = TestingRunner::new(app, Size2D::new(400.0, 100.0), |_| {}, 1.0);
    window.sync_and_update();
    window
}

#[test]
fn a_pressed_link_goes_to_the_open_url_action_of_its_environment() {
    for selectable in [false, true] {
        let mut window = window(selectable);
        window.click_cursor((10.0, 8.0));
        window.click_cursor((130.0, 8.0));
        window.sync_and_update();
        assert_eq!(OPENED.take(), ["https://example.org"], "{selectable}");
    }
}

#[test]
fn a_drag_over_a_link_selects_it_and_does_not_open_it() {
    let mut window = window(true);
    window.press_cursor((10.0, 8.0));
    window.sync_and_update();
    window.move_cursor((40.0, 8.0));
    window.sync_and_update();
    window.release_cursor((40.0, 8.0));
    window.sync_and_update();
    assert_eq!(OPENED.take(), Vec::<String>::new());
}
