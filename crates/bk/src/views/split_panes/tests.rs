use super::*;

#[test]
fn stacked_panes_split_on_the_device_pixel_above_the_middle() {
    assert_eq!(stacked_shares(&[0.5, 0.5], 299.0, 1.0), [149.0, 150.0]);
    assert_eq!(stacked_shares(&[0.5, 0.5], 299.0, 2.0), [149.5, 149.5]);
    assert_eq!(stacked_shares(&[0.7, 0.3], 0.0, 1.0), [0.7, 0.3]);
}

#[test]
fn the_keys_move_a_divider_the_focus_is_on() {
    thread_local!(static RATIOS: std::cell::RefCell<Vec<f32>> = const { std::cell::RefCell::new(Vec::new()) });
    for (direction, back, on) in [
        (
            Direction::Horizontal,
            NamedKey::ArrowLeft,
            NamedKey::ArrowRight,
        ),
        (Direction::Vertical, NamedKey::ArrowUp, NamedKey::ArrowDown),
    ] {
        let panes = move || {
            let mut ratios = use_state(|| vec![0.5, 0.5]);
            RATIOS.set(ratios.read().clone());
            let shown = ratios.read().clone();
            SplitPanes::new("Panes", direction)
                .pane(rect())
                .pane(rect())
                .ratios(shown)
                .on_ratios(move |next| ratios.set(next))
        };
        let size = torin::prelude::Size2D::new(1000.0, 1000.0);
        let (mut window, ()) = freya_testing::TestingRunner::new(panes, size, |_| {}, 1.0);
        window.sync_and_update();
        let mut first = |key| {
            window.press_key(Key::Named(key));
            window.sync_and_update();
            window.sync_and_update();
            RATIOS.with_borrow(|ratios| ratios[0])
        };
        assert_eq!(first(NamedKey::Tab), 0.5);
        assert!(first(on) > 0.5);
        assert_eq!(first(back), 0.5);
        assert!(first(back) < 0.5);
        assert!(first(NamedKey::End) > 0.8 && first(NamedKey::Home) < 0.2);
    }
}

#[test]
fn a_double_click_halves_the_room_of_the_two_panes_beside_the_divider() {
    let next = centered(&[0.2, 0.5, 0.3], 0);
    assert!((next[0] - 0.35).abs() < 1e-6);
    assert_eq!((next[0], next[2]), (next[1], 0.3));
    assert_eq!(centered(&[0.7, 0.3], 0), vec![0.5, 0.5]);
}

#[test]
fn a_divider_dragged_past_either_end_stops_at_the_narrowest_pane_and_keeps_the_pair() {
    let free = 1000.0;
    let narrowest = SPLIT_PANES.pane_min / free;
    let left = dragged(&[0.5, 0.5], 0, -free, free);
    assert!((left[0] - narrowest).abs() < 1e-6 && (left[0] + left[1] - 1.0).abs() < 1e-6);
    let right = dragged(&[0.5, 0.5], 0, free, free);
    assert!((right[1] - narrowest).abs() < 1e-6);
    assert_eq!(dragged(&[f32::NAN, 0.5], 0, 10.0, free)[1], 0.5);
}
