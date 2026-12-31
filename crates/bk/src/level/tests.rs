use std::cell::Cell;

use freya_core::integration::{MouseEventName, PlatformEvent};
use freya_testing::TestingRunner;
use torin::prelude::Size2D;

use super::*;
use crate::controls::{CircularSlider, Slider};

thread_local! {
    static HEARD: Cell<usize> = const { Cell::new(0) };
    static VALUE: Cell<Option<State<f32>>> = const { Cell::new(None) };
}

#[test]
fn only_the_main_button_moves_a_slider_and_its_arrows_do_not_scroll_the_page() {
    fn page(control: fn(State<f32>) -> Element) -> Element {
        let value = use_state(|| 0.5f32);
        VALUE.set(Some(value));
        rect()
            .on_key_down(|event: Event<KeyboardEventData>| {
                HEARD.set(HEARD.get() + usize::from(event.key == Key::Named(NamedKey::ArrowDown)))
            })
            .child(control(value))
            .into_element()
    }
    for app in [
        || page(|value| LevelSlider::new("Level", value).into_element()),
        || page(|value| Slider::new("Slider", value).into_element()),
        || page(|value| CircularSlider::new("Dial", value).into_element()),
    ] {
        let (mut window, _) = TestingRunner::new(app, Size2D::new(200.0, 100.0), |_| {}, 1.0);
        window.sync_and_update();
        window.sync_and_update();
        let value = VALUE.get().expect("the page rendered");
        for name in [MouseEventName::MouseDown, MouseEventName::MouseUp] {
            window.send_event(PlatformEvent::Mouse {
                name,
                cursor: (12.0, 5.0).into(),
                button: Some(MouseButton::Right),
            });
            window.sync_and_update();
        }
        assert_eq!(*value.peek(), 0.5);
        for key in [NamedKey::Tab, NamedKey::ArrowDown] {
            window.press_key(Key::Named(key));
            window.sync_and_update();
        }
        assert!(*value.peek() < 0.5);
        assert_eq!(HEARD.get(), 0);
    }
}
