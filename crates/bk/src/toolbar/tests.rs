use freya_testing::TestingRunner;
use torin::prelude::Size2D;

use super::*;
use crate::platform::{WindowControls, WindowOptions};
use crate::titlebar::Titlebar;

// As Fushi's Hide Toolbar: the bar's items come and go between renders, each with its tooltip.
fn bar() -> impl IntoElement {
    let mut shown = use_state(|| false);
    use_side_effect(move || {
        let now = *shown.peek();
        shown.set(!now);
    });
    let bar = Titlebar::new().title("Fotos");
    if *shown.read() {
        bar.toolbar(
            ToolbarItem::new(
                ToolbarItemPlacement::PrimaryAction,
                IconButton::new(crate::symbol::Symbol::Folder, "New Folder"),
            )
            .help("Create a new folder in the current location"),
        )
    } else {
        bar
    }
}

#[test]
fn items_with_tooltips_can_come_and_go_between_renders() {
    let (controls, timers) = WindowControls::detached(&WindowOptions::new("Fotos", "fotos"));
    let (mut window, ()) = TestingRunner::new(
        bar,
        Size2D::new(600.0, 120.0),
        move |runner| {
            runner.provide_root_context(move || timers);
            runner.provide_root_context(move || controls);
        },
        1.0,
    );
    for _ in 0..6 {
        window.sync_and_update();
    }
}

#[test]
fn a_press_on_an_item_is_not_a_press_on_the_bar() {
    thread_local!(static HEARD: std::cell::Cell<usize> = const { std::cell::Cell::new(0) });
    fn bar() -> impl IntoElement {
        rect().on_mouse_down(|_| HEARD.set(HEARD.get() + 1)).child(
            Titlebar::new()
                .toolbar_style(crate::titlebar::WindowToolbarStyle::UnifiedCompact)
                .toolbar(ToolbarItem::new(
                    ToolbarItemPlacement::PrimaryAction,
                    IconButton::new(crate::symbol::Symbol::Folder, "New Folder"),
                )),
        )
    }
    let (controls, timers) = WindowControls::detached(&WindowOptions::new("Fotos", "fotos"));
    let (mut window, ()) = TestingRunner::new(
        bar,
        Size2D::new(600.0, 120.0),
        move |runner| {
            runner.provide_root_context(move || timers);
            runner.provide_root_context(move || controls);
        },
        1.0,
    );
    window.sync_and_update();
    let item = window
        .find(|node, element| {
            (element.accessibility().builder.label() == Some("New Folder"))
                .then(|| node.layout().area.center())
        })
        .expect("the item");
    window.click_cursor((f64::from(item.x), f64::from(item.y)));
    window.sync_and_update();
    assert_eq!(HEARD.get(), 0);
    window.click_cursor((300.0, f64::from(item.y)));
    window.sync_and_update();
    assert_eq!(HEARD.get(), 1);
}
