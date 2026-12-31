use std::cell::RefCell;

use freya_core::integration::{FileEventName, PlatformEvent};
use freya_testing::TestingRunner;
use torin::prelude::{CursorPoint, Size2D};

use super::*;
use crate::platform::{WindowControls, WindowOptions};

thread_local! {
    static DROPPED: RefCell<Vec<(Vec<PathBuf>, Option<usize>)>> = const { RefCell::new(Vec::new()) };
}

fn list() -> impl IntoElement {
    List::new("Files", vec!["a".into(), "b".into(), "c".into()]).drop_destination(
        |_| true,
        |dropped: (Vec<PathBuf>, Option<usize>)| {
            DROPPED.with(|kept| kept.borrow_mut().push(dropped))
        },
    )
}

fn sections() -> impl IntoElement {
    List::new("Fruit", Vec::new())
        .section("One", vec!["a".into(), "b".into()])
        .section("Two", vec!["c".into(), "d".into()])
}

#[test]
fn plain_sections_touch_and_their_header_lines_run_edge_to_edge() {
    let plain = || {
        List::new("Fruit", Vec::new())
            .style(|_| TableStyle::plain_list())
            .section("One", vec!["a".into(), "b".into()])
            .section("Two", vec!["c".into()])
    };
    let (mut window, ()) = TestingRunner::new(plain, Size2D::new(300.0, 300.0), |_| {}, 1.0);
    window.sync_and_update();
    window.sync_and_update();
    let lines = window.find_many(|node, element| {
        let area = node.layout().visible_area();
        (freya_core::elements::rect::Rect::try_downcast(element).is_some()
            && area.height() == ctdesign::HAIRLINE)
            .then_some((area.min_x(), area.max_y()))
    });
    // Each divider is a line inside a padded box as high as it.
    let lines: Vec<_> = lines.into_iter().skip(1).step_by(2).collect();
    assert_eq!(lines, [(0.0, 28.0), (8.0, 52.0), (8.0, 76.0), (0.0, 104.0)]);
}

#[test]
fn section_titles_start_with_the_rows_and_a_line_ends_every_section_but_the_last() {
    let (mut window, ()) = TestingRunner::new(sections, Size2D::new(300.0, 300.0), |_| {}, 1.0);
    window.sync_and_update();
    window.sync_and_update();
    let starts: Vec<f32> = window.find_many(|node, element| {
        freya_core::elements::label::Label::try_downcast(element)
            .map(|_| node.layout().visible_area().min_x())
    });
    assert_eq!(starts, [TABLE.row_inset + TABLE.padding_x; 6]);
    let lines = window.find_many(|node, element| {
        let area = node.layout().visible_area();
        (freya_core::elements::rect::Rect::try_downcast(element).is_some()
            && (area.min_x(), area.height()) == (starts[0], ctdesign::HAIRLINE))
            .then_some((area.max_x(), area.max_y()))
    });
    assert_eq!(
        lines,
        [38.0, 62.0, 86.0, 134.0, 158.0].map(|bottom| (284.0, bottom))
    );
}

#[test]
fn files_dropped_on_a_list_row_reach_its_index() {
    let (controls, timers) = WindowControls::detached(&WindowOptions::new("Files", "files"));
    let (mut window, ()) = TestingRunner::new(
        list,
        Size2D::new(300.0, 200.0),
        move |runner| {
            runner.provide_root_context(move || timers);
            runner.provide_root_context(move || controls);
        },
        1.0,
    );
    window.sync_and_update();
    let at = CursorPoint::new(50.0, f64::from(TABLE.row_inset + TABLE.row_height * 1.5));
    for (name, paths) in [
        (FileEventName::FileHover, vec![]),
        (FileEventName::FileDrop, vec![PathBuf::from("/tmp/a.txt")]),
        (FileEventName::FileHoverCancelled, vec![]),
    ] {
        window.send_event(PlatformEvent::File {
            name,
            cursor: at,
            file_paths: paths,
        });
        window.sync_and_update();
    }
    let dropped = DROPPED.with(|kept| kept.borrow().clone());
    assert_eq!(dropped, vec![(vec![PathBuf::from("/tmp/a.txt")], Some(1))]);
}

thread_local! {
    static CHOSEN: std::cell::Cell<Option<State<Vec<usize>>>> = const { std::cell::Cell::new(None) };
    static BUILT: RefCell<std::collections::HashSet<usize>> = RefCell::default();
}

#[test]
fn the_arrows_and_the_band_cross_the_sections_and_only_the_rows_in_view_are_built() {
    use std::collections::HashSet;
    let fruit = || {
        let chosen = use_state(|| vec![1]);
        CHOSEN.set(Some(chosen));
        List::new("Fruit", Vec::new())
            .section("One", vec!["a".into(), "b".into()])
            .section("None", Vec::new())
            .section("Many", vec!["c".into(); 10_000])
            .row(|index| {
                BUILT.with_borrow_mut(|built| built.insert(index));
                crate::prelude::Text::new(format!("{index}"))
            })
            .selection(chosen)
    };
    let (timers, _) = crate::platform::Timers::for_tests();
    let (mut window, _) = TestingRunner::new(
        fruit,
        Size2D::new(300.0, 300.0),
        move |runner| {
            runner.provide_root_context(move || timers);
        },
        1.0,
    );
    window.sync_and_update();
    window.sync_and_update();
    let chosen = CHOSEN.get().expect("the selection");
    let (header, row) = (ctdesign::LIST_SECTION.header_height, TABLE.row_height);
    let below = TABLE.row_inset + 3.0 * header + 2.0 * ctdesign::LIST_SECTION.gap + 2.0 * row;
    // The band starts beside the first row and ends inside the first one of the last section.
    let at = |y: f32| (250.0, f64::from(y));
    window.press_cursor(at(TABLE.row_inset + header + row / 2.0));
    window.move_cursor(at(below + row / 2.0));
    window.sync_and_update();
    window.release_cursor(at(below + row / 2.0));
    window.sync_and_update();
    assert_eq!(*chosen.peek(), [0, 1, 2]);
    window.click_cursor(at(TABLE.row_inset + header + 1.5 * row));
    window.sync_and_update();
    assert_eq!(*chosen.peek(), [1]);
    let press = |window: &mut TestingRunner, key| {
        window.press_key(Key::Named(key));
        window.sync_and_update();
        window.sync_and_update();
    };
    press(&mut window, NamedKey::ArrowDown);
    assert_eq!(*chosen.peek(), [2]);
    press(&mut window, NamedKey::ArrowUp);
    assert_eq!(*chosen.peek(), [1]);
    let built = BUILT.with_borrow(HashSet::len);
    assert!(built < 20, "{built} rows built");
    // End scrolls to the last row, past every header.
    press(&mut window, NamedKey::End);
    assert!(BUILT.with_borrow(|built| built.contains(&10_001)));
}

#[test]
fn a_row_that_fills_its_height_keeps_the_height_of_the_style() {
    let filled = || {
        List::new("Rows", vec!["a".into(), "b".into()])
            .row(|index| {
                rect()
                    .expanded()
                    .child(crate::elements::Text::new(format!("Row {index}")))
            })
            .style(|style| TableStyle {
                row_height: 44.0,
                ..style
            })
    };
    let (mut window, ()) = TestingRunner::new(filled, Size2D::new(300.0, 300.0), |_| {}, 1.0);
    for _ in 0..6 {
        window.sync_and_update();
    }
    let tops = window.find_many(|node, element| {
        freya_core::elements::label::Label::try_downcast(element)
            .filter(|label| label.text.starts_with("Row"))
            .map(|_| node.layout().area.min_y())
    });
    assert_eq!(tops[1] - tops[0], 44.0);
}
