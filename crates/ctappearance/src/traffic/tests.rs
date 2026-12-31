use super::*;

#[test]
fn a_press_dragged_off_and_back_fires_and_one_from_the_gap_or_released_there_does_not() {
    let close = Some(ButtonKind::Close);
    let mut lights = TrafficPointer::default();
    lights.on_press(close, true);
    lights.on_leave_button();
    assert_eq!(lights.pressed_visual(), None);
    lights.on_button_enter(ButtonKind::Close);
    assert_eq!(lights.pressed_visual(), close);
    assert_eq!(lights.on_release(close, true), close);

    lights.on_press(close, true);
    lights.on_leave_button();
    assert_eq!(lights.on_release(None, true), None);
    lights.on_button_enter(ButtonKind::Close);
    assert_eq!(lights.pressed_visual(), None);
    assert_eq!(lights.on_release(close, true), None);
}

mod layout {
    use super::*;

    #[test]
    fn a_dialog_greys_out_close_alone_even_under_the_pointer() {
        let looks = ctdesign::TRAFFIC_LIGHTS_LIGHT;
        let input = TrafficInput {
            focused: true,
            group_hovered: true,
            pressed: Some(ButtonKind::Close),
            zoom_supported: true,
            close_blocked: true,
            ..TrafficInput::default()
        };
        let lights = visual(&looks, input);
        assert_eq!(lights.map(|light| light.lit), [false, true, true]);
        assert_eq!(lights[0].scale, 1.0);
    }

    #[test]
    fn a_gnome_layout_keeps_its_side_and_order_and_drops_what_is_not_a_window_button() {
        let leading = ButtonLayout::from(String::from("close,minimize,maximize:"));
        assert!(!leading.trailing);
        assert_eq!(
            leading.kinds(),
            [
                ButtonKind::Close,
                ButtonKind::Minimize,
                ButtonKind::Maximize
            ]
        );
        let trailing = ButtonLayout::from(String::from("appmenu:minimize,maximize,close"));
        assert!(trailing.trailing);
        assert_eq!(
            trailing.kinds(),
            [
                ButtonKind::Minimize,
                ButtonKind::Maximize,
                ButtonKind::Close
            ]
        );
        assert_eq!(String::from(trailing), ":minimize,maximize,close");
        let only_close = ButtonLayout::from(String::from("icon:close,close"));
        assert_eq!(only_close.kinds(), [ButtonKind::Close]);
        assert_eq!(ButtonLayout::from(String::new()).span(400.0), None);
    }

    #[test]
    fn trailing_buttons_mirror_the_leading_ones_against_the_right_edge() {
        let leading = ButtonLayout::default();
        let trailing = ButtonLayout::from(String::from(":close,minimize,maximize"));
        let (left, right) = leading.span(400.0).unwrap();
        assert_eq!(trailing.span(400.0), Some((400.0 - right, 400.0 - left)));
        assert_eq!(leading.button_x(0, 400.0), button_rect(0).0);
        assert!(trailing.button_x(0, 400.0) < trailing.button_x(2, 400.0));
    }
}
