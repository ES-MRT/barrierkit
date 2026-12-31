use std::time::Duration;

use freya_testing::TestingRunner;
use torin::prelude::Area;

use super::*;
use crate::views::list::List;

fn child(name: &'static str) -> Rect {
    rect()
        .a11y_alt(name)
        .width(Size::px(40.0))
        .height(Size::px(20.0))
}

fn area(window: &TestingRunner, name: &str) -> Option<Area> {
    window.find(|node, element| {
        (element.accessibility().builder.label() == Some(name)).then(|| node.layout().area)
    })
}

fn window(view: fn() -> Element) -> TestingRunner {
    let page = move || rect().width(Size::px(200.0)).child(view());
    let (mut window, ()) = TestingRunner::new(page, (200.0, 200.0).into(), |_| {}, 1.0);
    window.sync_and_update();
    window.sync_and_update();
    window
}

#[test]
fn a_group_box_hugs_its_content_unless_the_content_fills() {
    let hugging = || {
        GroupBox::new(Some("Box".into()))
            .child(child("a"))
            .into_element()
    };
    let filling = || {
        GroupBox::new(Some("Box".into()))
            .child(rect().width(Size::fill()).height(Size::px(20.0)))
            .into_element()
    };
    let wide = |view| area(&window(view), "Box").map(|area| area.width());
    assert_eq!(
        wide(hugging),
        Some(40.0 + 2.0 * ctdesign::GROUP_BOX.padding)
    );
    assert_eq!(wide(filling), Some(200.0));
}

#[test]
fn a_disclosure_group_centers_its_content_outside_a_list_alone() {
    let group = || {
        DisclosureGroup::new("Group")
            .expanded(true)
            .child(child("content"))
            .into_element()
    };
    let listed = || {
        List::new("Rows", vec!["Group".into()])
            .row(|_| {
                DisclosureGroup::new("Group")
                    .expanded(true)
                    .child(child("content"))
            })
            .into_element()
    };
    let middle = |view| area(&window(view), "content").map(|area| area.center().x);
    assert_eq!(middle(group), Some(100.0));
    assert!(middle(listed).is_some_and(|x| x < 90.0));
}

#[test]
fn a_disclosure_group_alone_opens_on_the_default_spring() {
    let view = || {
        DisclosureGroup::new("Group")
            .child(child("content"))
            .into_element()
    };
    let mut window = window(view);
    window.click_cursor((20.0, 8.0));
    window.sync_and_update();
    let early = (0..200).find_map(|_| {
        window.poll_n(Duration::from_millis(5), 1);
        area(&window, "content").map(|area| area.min_y())
    });
    window.poll_n(Duration::from_millis(5), 150);
    let settled = area(&window, "content").map(|area| area.min_y());
    assert!(early.is_some() && early < settled);
}
