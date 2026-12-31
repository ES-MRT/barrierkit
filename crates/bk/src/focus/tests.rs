use std::cell::Cell;

use freya_testing::TestingRunner;
use torin::prelude::Size2D;

use super::*;
use crate::prelude::{Button, EnvironmentModifiers, TextField, VStack};

#[test]
fn a_field_that_appears_takes_the_focus_it_was_given_before_unless_the_focus_moved_on() {
    type Parts = (FocusState<u8>, State<u8>, State<String>);
    thread_local!(static PARTS: Cell<Option<Parts>> = const { Cell::new(None) });
    let app = || {
        let parts: Parts = (use_focus_state(), use_state(|| 0), use_state(String::new));
        PARTS.set(Some(parts));
        let (focus, shown, text) = parts;
        VStack::new()
            .child(Button::new("Add"))
            .maybe_child((*shown.read() > 0).then(|| {
                TextField::new(text, "Name")
                    .focused(focus, 1)
                    .into_element()
            }))
            .maybe_child((*shown.read() > 1).then(|| {
                TextField::new(text, "Mail")
                    .focused(focus, 2)
                    .into_element()
            }))
    };
    let (mut window, ()) = TestingRunner::new(app, Size2D::new(300.0, 200.0), |_| {}, 1.0);
    window.sync_and_update();
    let turn = |window: &mut TestingRunner, act: &dyn Fn(Parts)| {
        window.run_in(|| act(PARTS.get().expect("the parts")));
        window.sync_and_update();
        window.sync_and_update();
        window.run_in(|| PARTS.get().expect("the parts").0.get())
    };
    let appeared = turn(&mut window, &|(focus, mut shown, _)| {
        shown.set(1);
        focus.set(Some(1));
    });
    assert_eq!(appeared, Some(1));
    turn(&mut window, &|(focus, ..)| focus.set(Some(2)));
    window.press_key(Key::Named(NamedKey::Tab));
    window.sync_and_update();
    let late = turn(&mut window, &|(_, mut shown, _)| shown.set(2));
    assert_eq!(late, None);
}
