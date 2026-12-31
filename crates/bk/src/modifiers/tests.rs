use std::any::Any;

use freya_testing::{TestingRunner, prelude::*};
use torin::prelude::{CursorPoint, Size2D};

use crate::platform::backdrop::{BackdropSupport, Declared};
use crate::prelude::*;

fn window() -> impl IntoElement {
    use_hook(|| provide_root_context(BackdropSupport(true)));
    use_hook(|| provide_root_context(crate::titlebar::ScrollFrames(State::create(Vec::new()))));
    crate::theme::use_appearance(|config| config.reduce_transparency = false);
    let scrolled = rect()
        .expanded()
        .child(
            ScrollView::new()
                .expanded()
                .child(rect().width(Size::fill()).height(Size::px(2000.0))),
        )
        .safe_area_bar(VerticalEdge::Top, Text::new("Title"));
    rect()
        .expanded()
        .child(scrolled)
        .safe_area_bar(VerticalEdge::Bottom, Text::new("Path"))
}

fn edge_holders(window: &mut TestingRunner) -> Vec<usize> {
    window.find_many(|node, _| {
        let edge = node.children().iter().any(|child| {
            (child.element().as_ref() as &dyn Any)
                .downcast_ref::<Declared>()
                .is_some()
        });
        edge.then(|| node.children().len())
    })
}

// The platform draws above an edge only the subtree of the edge's parent: a bar outside it blurs under the edge.
#[test]
fn each_bar_shares_the_parent_of_its_scroll_edge_so_it_draws_above_the_edge() {
    let (mut window, _) = TestingRunner::new(window, Size2D::new(600.0, 400.0), |_| {}, 1.0);
    window.sync_and_update();
    assert_eq!(
        edge_holders(&mut window).len(),
        1,
        "the top edge waits for content under it"
    );
    window.send_event(PlatformEvent::Wheel {
        name: WheelEventName::Wheel,
        scroll: CursorPoint::from((0.0, -30.0)),
        cursor: CursorPoint::from((300.0, 200.0)),
        source: WheelSource::Line,
        phase: TouchPhase::Moved,
    });
    for _ in 0..4 {
        window.sync_and_update();
    }
    let holders = edge_holders(&mut window);
    assert_eq!(holders.len(), 2, "one edge per bar: {holders:?}");
    assert!(holders.iter().all(|&children| children > 1), "{holders:?}");
}

#[test]
fn a_bar_stays_mounted_when_content_scrolls_under_it() {
    use crate::elements::tests::Counted;
    let window = || {
        use_hook(|| provide_root_context(BackdropSupport(true)));
        use_hook(|| provide_root_context(crate::titlebar::ScrollFrames(State::create(Vec::new()))));
        crate::theme::use_appearance(|config| config.reduce_transparency = false);
        let content = rect().width(Size::fill()).height(Size::px(2000.0));
        rect()
            .expanded()
            .child(ScrollView::new().expanded().child(content))
            .safe_area_bar(VerticalEdge::Top, rect().child(Counted))
    };
    let (mut window, _) = TestingRunner::new(window, Size2D::new(600.0, 400.0), |_| {}, 1.0);
    window.sync_and_update();
    Counted::take();
    window.send_event(PlatformEvent::Wheel {
        name: WheelEventName::Wheel,
        scroll: CursorPoint::from((0.0, -30.0)),
        cursor: CursorPoint::from((300.0, 200.0)),
        source: WheelSource::Line,
        phase: TouchPhase::Moved,
    });
    for _ in 0..4 {
        window.sync_and_update();
    }
    assert_eq!(edge_holders(&mut window).len(), 1);
    assert_eq!(Counted::take(), 0);
}

thread_local! {
    static DROPPED: std::cell::RefCell<Vec<std::path::PathBuf>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

fn drop_zone() -> impl IntoElement {
    rect()
        .width(Size::px(100.0))
        .height(Size::px(50.0))
        .drop_destination(|paths: Vec<std::path::PathBuf>| {
            DROPPED.with(|dropped| dropped.borrow_mut().extend(paths))
        })
}

fn file(
    window: &mut TestingRunner,
    name: freya_core::integration::FileEventName,
    y: f64,
    paths: &[&str],
) {
    window.send_event(freya_core::integration::PlatformEvent::File {
        name,
        cursor: torin::prelude::CursorPoint::new(40.0, y),
        file_paths: paths.iter().map(std::path::PathBuf::from).collect(),
    });
    window.sync_and_update();
}

#[test]
fn a_drop_destination_gets_the_files_dropped_on_it_when_the_drag_ends() {
    use freya_core::integration::FileEventName::*;
    let (mut window, _) = TestingRunner::new(drop_zone, Size2D::new(200.0, 200.0), |_| {}, 1.0);
    window.sync_and_update();
    file(&mut window, FileHover, 20.0, &[]);
    file(&mut window, FileDrop, 20.0, &["/tmp/a.txt"]);
    file(&mut window, FileDrop, 20.0, &["/tmp/b.txt"]);
    assert!(DROPPED.with(|dropped| dropped.borrow().is_empty()));
    file(&mut window, FileHoverCancelled, 20.0, &[]);
    assert_eq!(DROPPED.with(|dropped| dropped.borrow().len()), 2);
    // A drop outside the view never reaches it.
    file(&mut window, FileDrop, 150.0, &["/tmp/c.txt"]);
    file(&mut window, FileHoverCancelled, 150.0, &[]);
    assert_eq!(DROPPED.with(|dropped| dropped.borrow().len()), 2);
}

#[test]
fn a_hover_is_heard_beside_a_tooltip_and_a_tap() {
    thread_local! {
        static HEARD: std::cell::RefCell<Vec<bool>> = const { std::cell::RefCell::new(Vec::new()) };
    }
    fn view() -> impl IntoElement {
        rect()
            .width(Size::px(50.0))
            .height(Size::px(50.0))
            .on_hover(|over: bool| HEARD.with(|heard| heard.borrow_mut().push(over)))
            .help("Tip")
            .on_tap_gesture(1, |()| {})
    }
    let (controls, timers) =
        crate::platform::WindowControls::detached(&WindowOptions::new("a", "a"));
    let (mut window, _) = TestingRunner::new(
        view,
        Size2D::new(200.0, 200.0),
        move |runner| {
            runner.provide_root_context(move || timers);
            runner.provide_root_context(move || controls);
        },
        1.0,
    );
    window.sync_and_update();
    for at in [(10.0, 10.0), (150.0, 150.0)] {
        window.move_cursor(at);
        window.sync_and_update();
    }
    assert_eq!(HEARD.with(|heard| heard.take()), [true, false]);
}

#[test]
fn a_hover_of_a_view_lasts_while_the_pointer_is_over_a_button_in_it() {
    thread_local! {
        static HEARD: std::cell::RefCell<Vec<bool>> = const { std::cell::RefCell::new(Vec::new()) };
    }
    fn view() -> impl IntoElement {
        rect()
            .padding(20.0)
            .on_hover(|over: bool| HEARD.with(|heard| heard.borrow_mut().push(over)))
            .child(Button::new("Undo"))
    }
    let (mut window, ()) = TestingRunner::new(view, Size2D::new(300.0, 300.0), |_| {}, 1.0);
    window.sync_and_update();
    for at in [(10.0, 10.0), (30.0, 30.0), (10.0, 10.0), (250.0, 250.0)] {
        window.move_cursor(at);
        window.sync_and_update();
    }
    assert_eq!(HEARD.with(|heard| heard.take()), [true, false]);
}

#[test]
fn help_is_the_hint_of_a_view_unless_its_label_says_the_same() {
    let view = || {
        let named = |name: &str| rect().a11y_alt(name).help("Creates a folder");
        rect()
            .child(named("Add"))
            .child(named("Creates a folder"))
            .child(rect().accessibility_hint("Own").help("Creates a folder"))
    };
    let size = Size2D::new(100.0, 100.0);
    let (mut window, ()) = TestingRunner::new(view, size, |_| {}, 1.0);
    window.sync_and_update();
    let hints = window.find_many(|_, element| {
        let node = &element.accessibility().builder;
        node.description().map(str::to_owned)
    });
    assert_eq!(hints, ["Creates a folder", "Own"]);
}
