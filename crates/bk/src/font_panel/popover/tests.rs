use freya_testing::TestingRunner;
use torin::prelude::Size2D;

use super::*;

#[test]
fn the_arrows_choose_a_size_in_the_panel() {
    thread_local! {
        static SIZE: std::cell::Cell<Option<f32>> = const { std::cell::Cell::new(None) };
    }
    fn sizes() -> impl IntoElement {
        Column {
            label: "Size",
            width: Size::fill(),
            top: None,
            rows: FONT_PANEL.sizes.iter().map(f32::to_string).collect(),
            chosen: Some(0),
            on_choose: Callback::new(|index: usize| SIZE.set(Some(FONT_PANEL.sizes[index]))),
        }
    }
    let (mut window, _) = TestingRunner::new(sizes, Size2D::new(100.0, 200.0), |_| {}, 1.0);
    window.sync_and_update();
    for key in [NamedKey::Tab, NamedKey::ArrowDown] {
        window.press_key(Key::Named(key));
        window.sync_and_update();
    }
    assert_eq!(SIZE.get(), Some(FONT_PANEL.sizes[1]));
}

#[test]
fn a_size_typed_in_the_panel_reaches_the_app() {
    thread_local! {
        static SIZE: std::cell::Cell<Option<f32>> = const { std::cell::Cell::new(None) };
    }
    fn panel() -> impl IntoElement {
        FontPanel {
            initial: FontChoice {
                family: "Helvetica".into(),
                size: 1.0,
                bold: false,
                italic: false,
            },
            on_change: Callback::new(|font: FontChoice| SIZE.set(Some(font.size))),
        }
    }
    let (mut window, _) = TestingRunner::new(panel, Size2D::new(600.0, 400.0), |_| {}, 1.0);
    window.sync_and_update();
    let field = window
        .find(|node, element| {
            (element.accessibility().builder.role() == AccessibilityRole::TextInput)
                .then(|| node.layout().area.center())
        })
        .expect("the size field");
    window.click_cursor((f64::from(field.x), f64::from(field.y)));
    window.sync_and_update();
    window.write_text("2");
    window.sync_and_update();
    assert_eq!(SIZE.get(), Some(12.0));
}
