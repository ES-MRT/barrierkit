use freya_testing::TestingRunner;
use torin::prelude::Size2D;

use super::*;
use crate::platform::Popups;

#[test]
fn the_button_opens_the_menu_and_the_field_does_not() {
    let field = || ComboBox::new(use_state(String::new), "City").item("Oslo");
    let (popups, queue) = Popups::for_tests();
    let (mut window, _) = TestingRunner::new(
        field,
        Size2D::new(180.0, 24.0),
        move |runner| runner.provide_root_context(move || popups),
        1.0,
    );
    window.sync_and_update();
    window.sync_and_update();
    for (x, menus) in [(40.0, 0), (166.0, 1)] {
        window.click_cursor((x, 12.0));
        window.sync_and_update();
        assert_eq!(queue.borrow().len(), menus, "a click at {x}");
    }
}
