use std::time::Duration;

use freya_testing::TestingRunner;
use torin::prelude::Size2D;

use super::*;

fn focus_ring(window: &TestingRunner) -> Option<(f32, f32)> {
    let rest = window.run_in(|| crate::theme::resolved().focus_ring);
    window.find(|_, element| {
        let style = element.style();
        let ring = style.borders.iter().find(|border| {
            border.alignment == BorderAlignment::Outer && border.width.top >= FOCUS_RING.width
        })?;
        let alpha = f32::from(ring.fill.a()) / 255.0;
        Some((alpha / rest.a, ring.width.top))
    })
}

#[test]
fn the_ring_of_a_key_closes_in_on_any_control_and_drops_at_once() {
    let app = || {
        rect()
            .child(crate::controls::Button::new("One"))
            .child(crate::controls::Checkbox::new("Two", use_state(|| false)))
    };
    let (mut window, ()) = TestingRunner::new(app, Size2D::new(200.0, 100.0), |_| {}, 1.0);
    window.sync_and_update();
    window.run_in(|| {
        Platform::get()
            .current_window()
            .navigation_mode
            .set(NavigationMode::Keyboard)
    });
    window.press_key(Key::Named(NamedKey::Tab));
    let (opacity, width) = (0..200)
        .find_map(|_| {
            window.poll_n(Duration::from_millis(1), 1);
            focus_ring(&window)
        })
        .expect("a ring");
    assert!(
        opacity < 1.0 && width > FOCUS_RING.width,
        "{opacity} {width}"
    );
    window.poll_n(Duration::from_millis(5), 120);
    let (opacity, width) = focus_ring(&window).expect("the ring at rest");
    assert!((opacity - 1.0).abs() < 0.02, "{opacity}");
    assert_eq!(width, FOCUS_RING.width);
    window.run_in(|| {
        Platform::get()
            .current_window()
            .navigation_mode
            .set(NavigationMode::NotKeyboard)
    });
    window.sync_and_update();
    window.sync_and_update();
    assert_eq!(focus_ring(&window), None);
}
