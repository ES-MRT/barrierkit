use std::cell::RefCell;
use std::path::PathBuf;

use freya_testing::TestingRunner;
use torin::prelude::Size2D;

use super::*;
use crate::platform::WindowOptions;

thread_local! {
    static DROPPED: RefCell<Vec<(Vec<PathBuf>, bool)>> = const { RefCell::new(Vec::new()) };
}

fn window() -> impl IntoElement {
    use_tab_drop(|dropped: (Vec<PathBuf>, bool)| {
        DROPPED.with(|kept| kept.borrow_mut().push(dropped))
    });
    rect()
}

#[test]
fn a_tab_just_added_has_its_pill_in_the_first_frame_and_all_tabs_fill_the_track() {
    let inner = 600.0;
    // The first frame after "+": the spring still stands at the old count.
    let (others, last) = tab_widths(inner, 4.0, 5);
    assert!(last >= TAB_BAR.tab_height);
    assert!((others * 4.0 + last - inner).abs() < 0.01);
    assert_eq!(tab_widths(inner, 5.0, 5), (120.0, 120.0));
}

#[test]
fn a_tab_says_that_it_is_selected() {
    let (own, timers) = WindowControls::detached(&WindowOptions::new("Own", "own"));
    let tabs = vec![own.clone()];
    let bar = move || TabBar(tabs.clone());
    let (mut runner, ()) = TestingRunner::new(
        bar,
        Size2D::new(600.0, 60.0),
        move |runner| {
            runner.provide_root_context(move || timers);
            runner.provide_root_context(move || own);
        },
        1.0,
    );
    runner.sync_and_update();
    let tabs = runner.find_many(|_, element| {
        let node = &element.accessibility().builder;
        (node.role() == AccessibilityRole::Tab).then(|| node.is_selected())
    });
    assert_eq!(tabs, [Some(true)]);
}

#[test]
fn a_drop_on_a_tab_reaches_the_window_of_that_tab() {
    let (controls, timers) = WindowControls::detached(&WindowOptions::new("Tab", "tab"));
    let id = controls.id();
    let (mut runner, ()) = TestingRunner::new(
        window,
        Size2D::new(100.0, 100.0),
        move |runner| {
            runner.provide_root_context(move || timers);
            runner.provide_root_context(move || controls);
        },
        1.0,
    );
    runner.sync_and_update();
    assert!(deliver(&id, vec![PathBuf::from("/tmp/a.txt")], false));
    assert!(deliver(&id, vec![PathBuf::from("/tmp/Fotos")], true));
    let dropped = DROPPED.with(|kept| kept.borrow().clone());
    assert_eq!(
        dropped,
        vec![
            (vec![PathBuf::from("/tmp/a.txt")], false),
            (vec![PathBuf::from("/tmp/Fotos")], true)
        ]
    );
}
