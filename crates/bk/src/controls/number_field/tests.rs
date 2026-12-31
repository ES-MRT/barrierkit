use std::cell::Cell;
use std::time::Duration;

use torin::prelude::Size2D;

use super::{formatted, parsed};
use crate::prelude::*;
use crate::testing::TestWindow;

thread_local! {
    static VALUE: Cell<f64> = const { Cell::new(0.0) };
    static ORIGIN: Cell<(f64, f64)> = const { Cell::new((0.0, 0.0)) };
}

fn field() -> impl IntoElement {
    let value = use_state(|| 50.0);
    VALUE.set(*value.read());
    rect()
        .on_sized(|event: Event<SizedEventData>| {
            ORIGIN.set((event.area.min_x().into(), event.area.min_y().into()))
        })
        .child(NumberField::new("Number", value).range(0.0..=100.0))
}

fn settle(window: &mut TestWindow) {
    window.runner.poll_n(Duration::ZERO, 5);
}

fn press(window: &mut TestWindow, key: NamedKey) {
    window.runner.press_key(Key::Named(key));
    settle(window);
}

#[test]
fn the_keys_and_the_arrows_step_a_number_inside_its_range() {
    let app = Application::new("com.example.number").window("Number", field);
    let mut window = TestWindow::new(app, Size2D::new(300.0, 100.0));
    press(&mut window, NamedKey::ArrowUp);
    assert_eq!(VALUE.get(), 50.0, "a field without the focus takes no keys");
    let (x, y) = ORIGIN.get();
    window.runner.click_cursor((x + 30.0, y + 12.0));
    settle(&mut window);
    press(&mut window, NamedKey::ArrowUp);
    assert_eq!(VALUE.get(), 51.0);
    for _ in 0..6 {
        press(&mut window, NamedKey::PageDown);
    }
    assert_eq!(VALUE.get(), 0.0);
    window.runner.click_cursor((x + 70.0, y + 6.0));
    settle(&mut window);
    assert_eq!(VALUE.get(), 1.0);
}

#[test]
fn typed_numbers_are_rounded_and_held_in_range() {
    assert_eq!(parsed(" 49.6 ", 0, (0.0, 100.0)), Some(50.0));
    assert_eq!(parsed("0.00126", 4, (0.0001, 0.01)), Some(0.0013));
    assert_eq!(parsed("-3", 0, (0.0, 100.0)), Some(0.0));
    assert_eq!(parsed("ten", 0, (0.0, 100.0)), None);
    assert_eq!(parsed("inf", 0, (0.0, 100.0)), None);
    assert_eq!(formatted(0.0013, 5), "0.0013");
}
