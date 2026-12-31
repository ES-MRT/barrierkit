use super::*;

#[test]
fn a_wheel_click_moves_three_lines_whether_it_carries_value120_or_only_degrees() {
    let three_lines = 3.0 * f64::from(ctdesign::SCROLL_PHYSICS.line_step);
    let high_res = AxisScroll {
        absolute: 15.0,
        value120: 120,
        ..AxisScroll::default()
    };
    let legacy = AxisScroll {
        absolute: 15.0,
        discrete: 1,
        ..AxisScroll::default()
    };
    let half = AxisScroll {
        absolute: 7.5,
        value120: 60,
        ..AxisScroll::default()
    };
    assert_eq!(wheel_points(&high_res), three_lines);
    assert_eq!(wheel_points(&legacy), three_lines);
    assert_eq!(wheel_points(&half), three_lines / 2.0);
}

#[test]
fn the_menu_key_and_shift_f10_ask_for_the_contextual_menu() {
    let opens = |keysym, modifiers| opens_menu(&map_key(keysym, None), modifiers);
    assert!(opens(Keysym::Menu, Modifiers::empty()));
    assert!(opens(Keysym::F10, Modifiers::SHIFT));
    assert!(!opens(Keysym::F10, Modifiers::empty()));
}
