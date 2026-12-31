use freya_testing::TestingRunner;
use torin::prelude::Size2D;

use crate::platform::{Popups, Timers};
use crate::prelude::*;

#[test]
fn a_button_shows_its_help_once_the_pointer_rests_on_it() {
    let button = || Button::new("Save").help("Save the file");
    let ((popups, shown), (timers, queue)) = (Popups::for_tests(), Timers::for_tests());
    let (mut window, ()) = TestingRunner::new(
        button,
        Size2D::new(200.0, 100.0),
        move |runner| {
            runner.provide_root_context(move || popups);
            runner.provide_root_context(move || timers);
        },
        1.0,
    );
    window.sync_and_update();
    for x in [10.0, 14.0, 18.0] {
        window.move_cursor((x, 10.0));
        window.sync_and_update();
    }
    let waiting: Vec<_> = queue.borrow_mut().drain(..).collect();
    waiting.iter().for_each(|(_, tick)| tick());
    assert_eq!((waiting.len(), shown.borrow().len()), (1, 1));
}
