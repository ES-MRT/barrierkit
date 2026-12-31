use freya_testing::TestingRunner;
use torin::prelude::Size2D;

use super::*;
use crate::adornments::Link;
use crate::compact::IconButton;
use crate::controls::Button;
use crate::media::{MediaButton, RoundButton};
use crate::menu::CheckState;
use crate::modifiers::{EnvironmentModifiers, StyleModifiers};
use crate::popup_button::PopUpButton;
use crate::styles::{ButtonStyle, Role, ShapeStyle, StateValue};

fn window(disabled: bool, view: impl Fn() -> Element + 'static) -> TestingRunner {
    let (mut window, ()) = TestingRunner::new(
        move || rect().child(view()).disabled(disabled),
        Size2D::new(200.0, 60.0),
        |_| {},
        1.0,
    );
    window.sync_and_update();
    window
}

fn picture(disabled: bool, view: fn() -> Element) -> Vec<u8> {
    window(disabled, view).render().to_vec()
}

fn pressed(view: fn() -> Element) -> Vec<u8> {
    let mut window = window(false, view);
    window.move_cursor((8.0, 8.0));
    window.press_cursor((8.0, 8.0));
    window.sync_and_update();
    window.render().to_vec()
}

fn width(view: impl Fn() -> Element + 'static) -> f32 {
    window(false, view)
        .find(|node, element| {
            (element.accessibility().builder.role() != AccessibilityRole::GenericContainer)
                .then(|| node.layout().area.width())
        })
        .unwrap()
}

fn hidden_label(style: ButtonStyle) -> ButtonStyle {
    ButtonStyle {
        label: StateValue::new(ShapeStyle::Clear),
        ..style
    }
}

#[test]
fn the_right_button_does_not_press_a_button() {
    let press = |button| {
        let mut window = window(false, || Button::new("Open").into_element());
        window.move_cursor((8.0, 8.0));
        window.send_event(freya_core::integration::PlatformEvent::Mouse {
            name: freya_core::integration::MouseEventName::MouseDown,
            cursor: (8.0, 8.0).into(),
            button: Some(button),
        });
        window.sync_and_update();
        window.render().to_vec()
    };
    assert!(press(MouseButton::Left) != press(MouseButton::Right));
}

#[test]
fn a_borderless_button_darkens_its_label_while_pressed_and_draws_no_bezel() {
    let button = || {
        Button::new("Edit")
            .style(ButtonStyle::borderless)
            .into_element()
    };
    let bezel = || {
        Button::new("Edit")
            .style(|style| hidden_label(style.borderless()))
            .into_element()
    };
    let icon = || IconButton::new(Symbol::Trash, "Trash").into_element();
    assert!(pressed(button) != picture(false, button));
    assert!(pressed(bezel) == picture(false, bezel));
    assert!(pressed(icon) != picture(false, icon));
}

#[test]
fn a_menu_button_of_a_lone_symbol_keeps_the_label_color_and_no_bezel_while_pressed() {
    let menu = || MenuButton::system_image("More", Symbol::Ellipsis, Vec::new()).into_element();
    let labeled = || {
        MenuButton::system_image("More", Symbol::Ellipsis, Vec::new())
            .style(|style| MenuButtonStyle {
                chevron: StateValue::new(ShapeStyle::Role(Role::Label)),
                ..style
            })
            .into_element()
    };
    assert!(picture(false, menu) == picture(false, labeled));
    assert!(pressed(menu) == picture(false, menu));
}

#[test]
fn a_borderless_button_in_a_control_group_keeps_the_label_color_and_a_pressed_fill() {
    let group = || {
        ControlGroup::new("Edit")
            .child(Button::new("Cut").style(ButtonStyle::borderless))
            .into_element()
    };
    let labeled = || {
        ControlGroup::new("Edit")
            .child(Button::new("Cut").style(|style| ButtonStyle {
                label: StateValue::new(ShapeStyle::Role(Role::Label)),
                ..style.borderless()
            }))
            .into_element()
    };
    let bezel = || {
        ControlGroup::new("Edit")
            .child(Button::new("Cut").style(|style| hidden_label(style.borderless())))
            .into_element()
    };
    assert!(picture(false, group) == picture(false, labeled));
    assert!(pressed(bezel) != picture(false, bezel));
}

#[test]
fn a_destructive_button_darkens_while_pressed_and_stays_red_while_disabled() {
    let red = || {
        Button::new("Delete")
            .style(ButtonStyle::destructive)
            .into_element()
    };
    let plain = || Button::new("Delete").into_element();
    assert!(pressed(red) != picture(false, red));
    assert!(picture(true, red) != picture(true, plain));
}

#[test]
fn a_link_dims_while_disabled_and_not_while_pressed() {
    let link = || Link::new("Learn more").into_element();
    let button = || {
        Button::new("Learn more")
            .style(ButtonStyle::link)
            .into_element()
    };
    for view in [link, button] {
        assert!(picture(true, view) != picture(false, view));
        assert!(pressed(view) == picture(false, view));
    }
}

#[test]
fn a_disabled_square_button_dims_once() {
    let square = || {
        Button::new("Button")
            .style(ButtonStyle::small_square)
            .into_element()
    };
    let half = || {
        rect()
            .opacity(0.5)
            .child(Button::new("Button").style(|style| ButtonStyle {
                label: StateValue::new(ShapeStyle::Role(Role::Label)),
                ..style.small_square()
            }))
            .into_element()
    };
    assert!(picture(true, square) == picture(false, half));
}

#[test]
fn a_combo_button_is_its_button_and_a_square_at_every_size() {
    for (size, height) in [
        (ControlSize::Mini, 16.0),
        (ControlSize::Regular, 24.0),
        (ControlSize::ExtraLarge, 36.0),
    ] {
        let combo = move || {
            ComboButton::new("Save", Vec::new())
                .size(size)
                .into_element()
        };
        let button = move || Button::new("Save").size(size).into_element();
        assert!((width(combo) - width(button) - height).abs() <= 1.0);
    }
}

#[test]
fn a_menu_button_is_as_wide_as_a_pull_down_button_at_every_size() {
    for size in [
        ControlSize::Mini,
        ControlSize::Small,
        ControlSize::Regular,
        ControlSize::Large,
        ControlSize::ExtraLarge,
    ] {
        let menu = move || {
            MenuButton::new("Pull", Vec::new())
                .size(size)
                .into_element()
        };
        let scoped = move || {
            MenuButton::new("Pull", Vec::new())
                .control_size(size)
                .into_element()
        };
        let pull_down = move || {
            PopUpButton::new("Pull", use_state(|| 0usize))
                .item("Pull")
                .pulls_down(true)
                .size(size)
                .into_element()
        };
        assert!((width(menu) - width(pull_down)).abs() <= 1.0, "{size:?}");
        assert_eq!(width(scoped), width(menu), "{size:?}");
    }
}

#[test]
fn a_disabled_menu_button_dims_its_bezel() {
    let bezel = || {
        MenuButton::new("Pull", Vec::new())
            .style(|style| MenuButtonStyle {
                label: StateValue::new(ShapeStyle::Clear),
                chevron: StateValue::new(ShapeStyle::Clear),
                ..style
            })
            .into_element()
    };
    assert!(picture(true, bezel) != picture(false, bezel));
}

#[test]
fn a_share_link_looks_like_a_button_with_the_share_symbol() {
    let share = || ShareLink::new("Share", "https://example.com").into_element();
    let button = || Button::system_image("Share", Symbol::SquareAndArrowUp).into_element();
    assert!(picture(false, share) == picture(false, button));
}

#[test]
fn the_media_buttons_change_while_pressed() {
    let views: [fn() -> Element; 3] = [
        || MediaButton::new("Play").into_element(),
        || {
            rect()
                .background(Color::BLACK)
                .child(RoundButton::new(Symbol::Heart, "Like"))
                .into_element()
        },
        || {
            RoundButton::new(Symbol::Heart, "Like")
                .selected(true)
                .into_element()
        },
    ];
    for view in views {
        assert!(pressed(view) != picture(false, view));
    }
}

#[test]
fn a_pop_up_opens_over_its_checked_item_and_a_pull_down_below() {
    let items = vec![
        MenuItem::action("icons", "Icons"),
        MenuItem::action("list", "List").with_check(CheckState::Checkbox(true)),
    ];
    assert_eq!(popped_over(&items, false), Some(1));
    assert_eq!(popped_over(&items, true), None);
    assert_eq!(popped_over(&items[..1], false), None);
}

#[test]
fn option_opens_the_alternate_menu_and_nothing_else_does() {
    let items = vec![MenuItem::action("group", "Group")];
    let alternate = vec![MenuItem::action("sort", "Sort")];
    assert_eq!(
        shown_items(&items, Some(&alternate), Modifiers::ALT),
        alternate
    );
    assert_eq!(
        shown_items(&items, Some(&alternate), Modifiers::empty()),
        items
    );
    assert_eq!(
        shown_items(&items, Some(&alternate), Modifiers::CONTROL),
        items
    );
    assert_eq!(shown_items(&items, None, Modifiers::ALT), items);
}
