use super::*;

fn places(rows: usize, starts: &[usize]) -> RowPlaces {
    RowPlaces {
        rows,
        height: 24.0,
        inset: 10.0,
        starts: Rc::new(starts.to_vec()),
        header: 28.0,
        gap: 20.0,
    }
}

#[test]
fn the_rows_on_screen_start_past_the_inset_and_end_at_the_last_row() {
    let (long, short) = (places(1000, &[]), places(3, &[]));
    assert_eq!(long.between(0.0, 100.0), 0..4);
    assert_eq!(long.between(58.0, 158.0), 2..7);
    assert_eq!(short.between(0.0, 100.0), 0..3);
    assert_eq!(short.between(0.0, 0.0), 0..0);
    assert_eq!(places(0, &[]).between(0.0, 100.0), 0..0);
}

#[test]
fn the_rows_of_a_section_stand_under_its_header() {
    use RowItem::{Header, Row};
    // Two rows, a section without any, and one row; the last two headers stand a gap under what comes before.
    let places = places(3, &[0, 2, 2]);
    let items: Vec<RowItem> = (0..places.slots()).map(|slot| places.item(slot)).collect();
    let expected = [Header(0), Row(0), Row(1), Header(1), Header(2), Row(2)];
    assert_eq!(items, expected);
    let tops = [0, 1, 2].map(|row| places.top(row));
    assert_eq!(tops, [38.0, 62.0, 182.0]);
    let heights: f32 = (0..places.slots()).map(|slot| places.height_of(slot)).sum();
    assert_eq!(places.end(), 10.0 + heights);
    assert_eq!(
        (0..3).map(|row| places.slot(row)).collect::<Vec<_>>(),
        [1, 2, 5]
    );
    assert_eq!(
        [20.0, 40.0, 100.0, 190.0, 300.0].map(|y| places.row_at(y)),
        [None, Some(0), None, Some(2), None]
    );
    assert_eq!(places.between(0.0, 120.0), 0..2);
    assert_eq!(places.between(70.0, 190.0), 1..3);
    assert_eq!(places.span(2), (182.0 - 10.0 - 28.0, 206.0));
    assert_eq!([0, 1, 2].map(|row| places.run_start(row)), [0, 0, 2]);
}

#[test]
fn columns_stand_in_their_order_and_a_moved_one_never_passes_the_fixed() {
    assert_eq!(super::arranged(&[0, 2, 1], &[], 3), vec![0, 2, 1]);
    assert_eq!(super::arranged(&[0, 2], &[1], 4), vec![0, 2, 3]);
    assert_eq!(super::arranged(&[], &[], 2), vec![0, 1]);
    assert_eq!(
        super::moved_column(&[0, 1, 2, 3], 3, 1, &[0]),
        vec![0, 3, 1, 2]
    );
    assert_eq!(
        super::moved_column(&[0, 1, 2, 3], 2, 0, &[0]),
        vec![0, 2, 1, 3]
    );
    assert_eq!(super::moved_column(&[0, 1, 2], 1, 9, &[0]), vec![0, 2, 1]);
}

#[test]
fn a_divider_fits_a_later_column_with_the_shift_its_cells_start_with() {
    let fit = |position, icon| super::divider_fit(80.0, position, icon, (6.0, 4.0));
    assert_eq!(fit(0, None), 92.0);
    assert_eq!(fit(1, Some(20.0)), 96.0);
    assert_eq!(fit(0, Some(20.0)), 112.0);
}

#[test]
fn a_band_selects_the_rows_it_crosses_either_way() {
    // Rows 24 high below a 10 inset: 10..34 is row 0, 34..58 row 1, and so on.
    let crossed = |from: f32, to: f32, rows: usize| {
        let band = RowBand {
            from: (0.0, from),
            to: (0.0, to),
            kept: Vec::new(),
            moved: true,
        };
        band.rows(&places(rows, &[]))
    };
    assert_eq!(crossed(40.0, 90.0, 10), [1, 2, 3]);
    assert_eq!(crossed(90.0, 40.0, 10), [1, 2, 3]);
    // The inset above the first row is no row's.
    assert!(crossed(0.0, 5.0, 10).is_empty());
    // A band below the last row reaches it but no further.
    assert_eq!(crossed(30.0, 900.0, 3), [0, 1, 2]);
    assert!(crossed(500.0, 900.0, 3).is_empty());
}

fn rows(names: &[&str]) -> Vec<Vec<String>> {
    names.iter().map(|name| vec![name.to_string()]).collect()
}

fn shown(slots: &[Slot], progress: f32) -> Vec<(String, f32, f32)> {
    let mut top = 0.0;
    slots
        .iter()
        .map(|slot| {
            let at = top + slot.shift_at(progress);
            top += slot.grow_at(progress);
            (slot.key.0[0].clone(), at, slot.grow_at(progress))
        })
        .collect()
}

#[test]
fn inserted_row_grows_and_rows_below_start_where_they_were() {
    let slots = rearranged(
        &settled(&rows(&["a", "c"])),
        1.0,
        &rows(&["a", "b", "c"]),
        |_| None,
    );
    assert_eq!(
        shown(&slots, 0.0),
        [
            ("a".into(), 0.0, 1.0),
            ("b".into(), 1.0, 0.0),
            ("c".into(), 1.0, 1.0)
        ]
    );
    assert_eq!(shown(&slots, 1.0)[2], ("c".into(), 2.0, 1.0));
}

#[test]
fn removed_row_stays_in_place_and_collapses() {
    let slots = rearranged(
        &settled(&rows(&["a", "b", "c"])),
        1.0,
        &rows(&["a", "c"]),
        |_| None,
    );
    assert_eq!(slots[1].row, None);
    assert_eq!(shown(&slots, 0.0)[2], ("c".into(), 2.0, 1.0));
    assert_eq!(shown(&slots, 1.0)[2], ("c".into(), 1.0, 1.0));
}

#[test]
fn moved_rows_slide_from_their_old_place() {
    let slots = rearranged(
        &settled(&rows(&["a", "b", "c"])),
        1.0,
        &rows(&["c", "a", "b"]),
        |_| None,
    );
    let start: Vec<f32> = shown(&slots, 0.0).iter().map(|(_, at, _)| *at).collect();
    assert_eq!(start, [2.0, 0.0, 1.0]);
}

#[test]
fn a_disclosed_run_slides_in_showing_its_last_rows_first() {
    let mut slots = rearranged(
        &settled(&rows(&["a", "d"])),
        1.0,
        &rows(&["a", "b", "c", "d"]),
        |_| None,
    );
    slide_runs(&mut slots, false);
    let heights: Vec<f32> = slots.iter().map(|slot| slot.height_at(0.5)).collect();
    assert_eq!(heights, [1.0, 0.0, 1.0, 1.0]);
}

#[test]
fn of_two_rows_that_change_places_the_one_that_goes_up_is_in_front_until_they_stop() {
    let front = |slots: &[Slot]| -> Vec<(String, bool)> {
        slots
            .iter()
            .map(|slot| (slot.key.0[0].clone(), slot.front))
            .collect()
    };
    let old = settled(&rows(&["a", "b", "c"]));
    let down = rearranged(&old, 1.0, &rows(&["b", "c", "a"]), |_| None);
    assert_eq!(
        front(&down),
        [("b".into(), true), ("c".into(), true), ("a".into(), false)]
    );
    let back = rearranged(&down, 0.5, &rows(&["a", "b", "c"]), |_| None);
    assert_eq!(
        front(&back),
        [("a".into(), false), ("b".into(), true), ("c".into(), true)]
    );
}

#[test]
fn a_moved_row_is_drawn_whole_and_an_inserted_one_only_below_the_row_before_it() {
    let clips = |slot: &Slot| {
        let slot = slot.clone();
        let (window, ()) = freya_testing::TestingRunner::new(
            move || {
                placed(
                    Some(rect().height(Size::px(24.0)).into_element()),
                    &slot,
                    0.5,
                    24.0,
                )
            },
            torin::prelude::Size2D::new(100.0, 100.0),
            |_| {},
            1.0,
        );
        window
            .find_many(|_, element| {
                freya_core::elements::rect::Rect::try_downcast(element).map(|rect| {
                    rect.effect
                        .is_some_and(|effect| effect.overflow == Overflow::Clip)
                })
            })
            .contains(&true)
    };
    let moved = rearranged(
        &settled(&rows(&["a", "b"])),
        1.0,
        &rows(&["b", "a"]),
        |_| None,
    );
    assert!(moved.iter().all(|slot| !clips(slot)));
    let mut inserted = rearranged(&settled(&rows(&["a"])), 1.0, &rows(&["a", "b"]), |_| None);
    slide_runs(&mut inserted, true);
    assert!(clips(&inserted[1]));
}

#[test]
fn change_midway_starts_from_the_rows_shown() {
    let first = rearranged(
        &settled(&rows(&["a", "c"])),
        1.0,
        &rows(&["a", "b", "c"]),
        |_| None,
    );
    let second = rearranged(&first, 0.5, &rows(&["a", "c"]), |_| None);
    assert_eq!(shown(&second, 0.0), shown(&first, 0.5));
}

#[test]
fn an_outline_tables_rows_are_outline_rows_an_assistive_app_can_select() {
    thread_local! {
        static OUTLINE: Cell<Option<State<bool>>> = const { Cell::new(None) };
        static SELECTION: Cell<Option<State<Vec<usize>>>> = const { Cell::new(None) };
    }
    fn files() -> impl IntoElement {
        let (outline, selection) = (use_state(|| false), use_state(|| vec![1]));
        OUTLINE.set(Some(outline));
        SELECTION.set(Some(selection));
        let table = Table::new("Files", ["Name"])
            .rows(vec![vec!["Fotos".into()], vec!["nota.txt".into()]])
            .selection(selection);
        let rows = vec![
            DisclosureTableRow {
                level: 0,
                expanded: Some(false),
            },
            DisclosureTableRow {
                level: 0,
                expanded: None,
            },
        ];
        match *outline.read() {
            true => table.disclosure_rows(rows, |_| {}),
            false => table,
        }
    }
    let (mut window, _) = freya_testing::TestingRunner::new(
        files,
        torin::prelude::Size2D::new(400.0, 300.0),
        |_| {},
        1.0,
    );
    window.sync_and_update();
    // An update names only what changed: turning the table into an outline renews it and its rows.
    let (mut outline, selection) = (
        OUTLINE.get().expect("the outline flag"),
        SELECTION.get().expect("the selection"),
    );
    window.run_in(|| outline.set(true));
    let update = window.sync_and_update();
    let found = |role| {
        update
            .nodes
            .iter()
            .filter(move |(_, node)| node.role() == role)
            .collect::<Vec<_>>()
    };
    assert_eq!(found(AccessibilityRole::Tree).len(), 1);
    let rows = found(AccessibilityRole::TreeItem);
    assert_eq!(rows.len(), 2);
    // AccessKit's macOS adapter turns a set of AXSelected into a click on an item-like node that can be
    // clicked and has a selected state (accesskit_macos `setAccessibilitySelected:`).
    assert!(rows.iter().all(|(_, row)| {
        row.is_selected().is_some() && row.supports_action(accesskit::Action::Click)
    }));
    // The folder and its chevron, named after it, say they are closed; a file says nothing.
    let mut open: Vec<_> = rows.iter().map(|(_, row)| row.is_expanded()).collect();
    open.sort();
    assert_eq!(open, [None, Some(false)]);
    let chevrons = found(AccessibilityRole::Button);
    let [(_, chevron)] = &chevrons[..] else {
        panic!("{} chevrons", chevrons.len());
    };
    assert_eq!(
        (chevron.label(), chevron.is_expanded()),
        (Some("Fotos"), Some(false))
    );
    let (unselected, _) = rows
        .iter()
        .find(|(_, row)| row.is_selected() == Some(false))
        .expect("the row not selected");
    window.send_accessibility_action(accesskit::ActionRequest {
        action: accesskit::Action::Click,
        target_tree: accesskit::TreeId::ROOT,
        target_node: *unselected,
        data: None,
    });
    window.sync_and_update();
    assert_eq!(*selection.peek(), vec![0]);
}

thread_local! {
    static SEEN: std::cell::RefCell<Vec<std::ops::Range<usize>>> =
        const { std::cell::RefCell::new(Vec::new()) };
    static ASKED: Cell<usize> = const { Cell::new(0) };
}

#[test]
fn a_long_table_asks_values_and_reports_only_the_rows_on_screen() {
    fn files() -> impl IntoElement {
        Table::new("Files", ["Name", "Kind"])
            .rows((0..10_000).map(|row| vec![format!("{row}")]).collect())
            .value(1, |row| {
                ASKED.set(ASKED.get() + 1);
                format!("kind {row}")
            })
            .on_scroll_target_visibility_change(|rows: std::ops::Range<usize>| {
                SEEN.with_borrow_mut(|seen| seen.push(rows))
            })
    }
    let (mut window, _) = freya_testing::TestingRunner::new(
        files,
        torin::prelude::Size2D::new(400.0, 300.0),
        |_| {},
        1.0,
    );
    for _ in 0..3 {
        window.sync_and_update();
    }
    let shown = SEEN
        .with_borrow(|seen| seen.last().cloned())
        .expect("a report");
    assert_eq!(shown.start, 0);
    assert!((1..20).contains(&shown.end), "{shown:?}");
    assert!(ASKED.get() < 100, "{} values asked", ASKED.get());
}

thread_local! {
    static RENAMED: std::cell::RefCell<Vec<usize>> = const { std::cell::RefCell::new(Vec::new()) };
}

#[test]
fn a_band_that_rests_at_the_edge_goes_on_scrolling_and_choosing_until_its_release() {
    thread_local! {
        static CHOSEN: Cell<Option<State<Vec<usize>>>> = const { Cell::new(None) };
    }
    let files = || {
        let chosen = use_state(Vec::new);
        CHOSEN.set(Some(chosen));
        Table::new("Files", ["Name"])
            .rows((0..100).map(|row| vec![row.to_string()]).collect())
            .selection(chosen)
    };
    let (timers, queue) = crate::platform::Timers::for_tests();
    let (mut window, _) = freya_testing::TestingRunner::new(
        files,
        torin::prelude::Size2D::new(400.0, 300.0),
        move |runner| {
            runner.provide_root_context(move || timers);
        },
        1.0,
    );
    window.sync_and_update();
    window.sync_and_update();
    let count = || CHOSEN.get().expect("the selection").peek().len();
    let rest = |window: &mut freya_testing::TestingRunner| {
        std::thread::sleep(std::time::Duration::from_millis(
            DRAG.autoscroll_tick_ms as u64 + 10,
        ));
        let due: Vec<_> = queue.borrow_mut().drain(..).collect();
        for (_, callback) in due {
            window.run_in(|| callback());
        }
        window.sync_and_update();
        count()
    };
    window.press_cursor((300.0, 60.0));
    window.move_cursor((300.0, 298.0));
    window.sync_and_update();
    let moved = count();
    assert!(rest(&mut window).max(rest(&mut window)) > moved);
    window.release_cursor((300.0, 298.0));
    window.sync_and_update();
    let released = count();
    assert_eq!(rest(&mut window), released);
}

#[test]
fn a_click_near_the_edge_that_trembles_chooses_its_row_and_scrolls_nothing() {
    thread_local! {
        static CHOSEN: Cell<Option<State<Vec<usize>>>> = const { Cell::new(None) };
    }
    let files = || {
        let chosen = use_state(Vec::new);
        CHOSEN.set(Some(chosen));
        Table::new("Files", ["Name"])
            .rows((0..100).map(|row| vec![row.to_string()]).collect())
            .selection(chosen)
    };
    let (timers, queue) = crate::platform::Timers::for_tests();
    let (mut window, _) = freya_testing::TestingRunner::new(
        files,
        torin::prelude::Size2D::new(400.0, 300.0),
        move |runner| {
            runner.provide_root_context(move || timers);
        },
        1.0,
    );
    window.sync_and_update();
    window.sync_and_update();
    let chosen = || CHOSEN.get().expect("the selection").peek().clone();
    window.click_cursor((300.0, 290.0));
    window.sync_and_update();
    let still = chosen();
    assert_eq!(still.len(), 1);
    window.press_cursor((300.0, 290.0));
    window.move_cursor((300.0, 291.0));
    window.sync_and_update();
    for _ in 0..3 {
        std::thread::sleep(std::time::Duration::from_millis(
            DRAG.autoscroll_tick_ms as u64 + 10,
        ));
        let due: Vec<_> = queue.borrow_mut().drain(..).collect();
        for (_, callback) in due {
            window.run_in(|| callback());
        }
        window.sync_and_update();
    }
    window.release_cursor((300.0, 291.0));
    window.sync_and_update();
    assert_eq!(chosen(), still);
}

#[test]
fn the_cells_stay_mounted_when_a_band_starts() {
    use crate::elements::tests::Counted;
    let files = || {
        let chosen = use_state(Vec::new);
        Table::new("Files", ["Name", "Tags"])
            .rows(
                (0..5)
                    .map(|row| vec![row.to_string(), String::new()])
                    .collect(),
            )
            .cell(1, |_| Counted)
            .selection(chosen)
    };
    let (timers, _) = crate::platform::Timers::for_tests();
    let (mut window, ()) = freya_testing::TestingRunner::new(
        files,
        torin::prelude::Size2D::new(400.0, 300.0),
        move |runner| {
            runner.provide_root_context(move || timers);
        },
        1.0,
    );
    window.sync_and_update();
    window.sync_and_update();
    assert_ne!(Counted::take(), 0);
    window.press_cursor((300.0, 250.0));
    window.move_cursor((280.0, 200.0));
    window.sync_and_update();
    window.sync_and_update();
    assert_eq!(Counted::take(), 0);
}

#[test]
fn a_band_at_rest_chooses_among_the_rows_there_are_now() {
    type Shown = (State<usize>, State<Vec<usize>>);
    thread_local!(static STATE: Cell<Option<Shown>> = const { Cell::new(None) });
    let files = || {
        let (count, chosen) = (use_state(|| 100), use_state(Vec::new));
        STATE.set(Some((count, chosen)));
        Table::new("Files", ["Name"])
            .rows(
                (0..*count.read())
                    .map(|row| vec![row.to_string()])
                    .collect(),
            )
            .selection(chosen)
    };
    let (timers, queue) = crate::platform::Timers::for_tests();
    let (mut window, _) = freya_testing::TestingRunner::new(
        files,
        torin::prelude::Size2D::new(400.0, 300.0),
        move |runner| {
            runner.provide_root_context(move || timers);
        },
        1.0,
    );
    window.sync_and_update();
    window.sync_and_update();
    let (mut count, mut chosen) = STATE.get().expect("the table");
    window.press_cursor((300.0, 60.0));
    window.move_cursor((300.0, 298.0));
    window.sync_and_update();
    assert!(chosen.peek().iter().any(|row| *row >= 5));
    window.run_in(|| {
        count.set(5);
        chosen.set(Vec::new());
    });
    window.sync_and_update();
    std::thread::sleep(std::time::Duration::from_millis(
        DRAG.autoscroll_tick_ms as u64 + 10,
    ));
    let due: Vec<_> = queue.borrow_mut().drain(..).collect();
    assert!(!due.is_empty());
    for (_, callback) in due {
        window.run_in(|| callback());
    }
    assert_eq!(*chosen.peek(), [1, 2, 3, 4]);
}

#[test]
fn a_right_press_on_the_sole_chosen_name_starts_no_rename() {
    use freya_core::integration::{MouseEventName, PlatformEvent};
    fn files() -> impl IntoElement {
        Table::new("Files", ["Name"])
            .rows(vec![vec!["uno".into()], vec!["dos".into()]])
            .selection(use_state(|| vec![0]))
            .rename_action(|row: usize| RENAMED.with_borrow_mut(|renamed| renamed.push(row)))
    }
    let (mut window, _) = freya_testing::TestingRunner::new(
        files,
        torin::prelude::Size2D::new(400.0, 300.0),
        |_| {},
        1.0,
    );
    window.sync_and_update();
    let name = (
        (TABLE.row_inset + TABLE.padding_x + 8.0) as f64,
        (TABLE.header_height + TABLE.body_inset + TABLE.row_height / 2.0) as f64,
    );
    // Without a timer context in the test runner, an armed rename panics on `Timers::get`.
    window.send_event(PlatformEvent::Mouse {
        name: MouseEventName::MouseDown,
        cursor: name.into(),
        button: Some(MouseButton::Right),
    });
    window.sync_and_update();
    assert!(RENAMED.with_borrow(|renamed| renamed.is_empty()));
}

thread_local! {
    static SPRUNG_DROPS: std::cell::RefCell<Vec<Option<usize>>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

// Six folders; its first item lies under (SPRUNG_X, SPRUNG_Y).
const SPRUNG_X: f64 = 30.0;
const SPRUNG_Y: f64 = (TABLE.header_height + TABLE.body_inset + TABLE.row_height / 2.0) as f64;

fn sprung_view() -> impl IntoElement {
    Table::new("Files", ["Name"])
        .rows((0..6).map(|index| vec![format!("{index}")]).collect())
        .drop_destination(
            |_| true,
            |(_, target): (Vec<PathBuf>, Option<usize>)| {
                SPRUNG_DROPS.with(|drops| drops.borrow_mut().push(target))
            },
        )
        .primary_action(|_: Vec<usize>| {})
}

#[test]
fn a_release_right_after_a_spring_drops_into_the_view_not_on_the_item_under_it() {
    use freya_core::integration::{FileEventName, PlatformEvent};
    let (timers, queue) = crate::platform::Timers::for_tests();
    let (mut window, _) = freya_testing::TestingRunner::new(
        sprung_view,
        torin::prelude::Size2D::new(600.0, 300.0),
        move |runner| {
            runner.provide_root_context(move || timers);
        },
        1.0,
    );
    window.sync_and_update();
    let send = |window: &mut freya_testing::TestingRunner, name, x: f64, file: Option<&str>| {
        window.send_event(PlatformEvent::File {
            name,
            cursor: CursorPoint::new(x, SPRUNG_Y),
            file_paths: file.map(PathBuf::from).into_iter().collect(),
        });
        window.sync_and_update();
    };
    let drag = |window: &mut freya_testing::TestingRunner, moves: bool| {
        send(window, FileEventName::FileHover, SPRUNG_X, None);
        let due: Vec<_> = queue.borrow_mut().drain(..).collect();
        for (_, spring) in due {
            window.run_in(|| spring());
        }
        window.sync_and_update();
        let x = SPRUNG_X + f64::from(u8::from(moves));
        if moves {
            send(window, FileEventName::FileHover, x, None);
        }
        send(window, FileEventName::FileDrop, x, Some("/tmp/f.txt"));
        send(window, FileEventName::FileHoverCancelled, x, None);
        SPRUNG_DROPS.with(|drops| drops.borrow_mut().drain(..).collect::<Vec<_>>())
    };
    assert_eq!(drag(&mut window, false), vec![None]);
    assert_eq!(drag(&mut window, true), vec![Some(0)]);
}

#[test]
fn the_pointer_moves_and_widens_a_column_bands_rows_and_drags_one_from_where_it_was_pressed() {
    type Chosen = (
        State<Vec<usize>>,
        State<Vec<Option<f32>>>,
        State<Vec<usize>>,
    );
    thread_local! {
        static STATE: Cell<Option<Chosen>> = const { Cell::new(None) };
    }
    fn files() -> impl IntoElement {
        let (order, chosen) = (use_state(Vec::new), use_state(Vec::new));
        let widths = use_state(|| vec![Some(200.0), Some(100.0), Some(100.0)]);
        STATE.set(Some((order, widths, chosen)));
        Table::new("Files", ["Name", "Size", "Kind"])
            .rows(vec![vec!["uno".into(); 3]; 6])
            .column_order(order)
            .column_widths(widths)
            .selection(chosen)
            .draggable(|_| DragPayload::Files(Vec::new()))
    }
    let sent = Rc::new(RefCell::new(Vec::new()));
    let kit = KitSender(Rc::new({
        let sent = sent.clone();
        move |event| {
            if let crate::platform::Sent::Kit(event) = event
                && let Ok(drag) = event.downcast::<StartDrag>()
            {
                sent.borrow_mut().push(drag.picture);
            }
        }
    }));
    let (timers, _) = crate::platform::Timers::for_tests();
    let (mut window, _) = freya_testing::TestingRunner::new(
        files,
        torin::prelude::Size2D::new(600.0, 300.0),
        move |runner| {
            runner.provide_root_context(move || kit);
            runner.provide_root_context(move || timers);
        },
        1.0,
    );
    window.sync_and_update();
    window.sync_and_update();
    let (order, widths, chosen) = STATE.get().unwrap();
    let mut drag = |from: (f32, f32), to: (f32, f32)| {
        let at = |(x, y): (f32, f32)| (f64::from(x), f64::from(y));
        window.press_cursor(at(from));
        window.move_cursor(at(to));
        window.release_cursor(at(to));
        window.sync_and_update();
    };
    let title = TABLE.header_height / 2.0;
    let left = TABLE.row_inset;
    drag((left + 200.0, title), (left + 240.0, title));
    assert_eq!(*widths.peek(), [Some(240.0), Some(100.0), Some(100.0)]);
    drag((left + 290.0, title), (left + 400.0, title));
    assert_eq!(*order.peek(), [0, 2, 1]);
    let row =
        |index: f32| TABLE.header_height + TABLE.body_inset + (index + 0.5) * TABLE.row_height;
    drag((left + 150.0, row(1.0)), (left + 160.0, row(3.0)));
    assert_eq!(*chosen.peek(), [1, 2, 3]);
    assert!(sent.borrow().is_empty());
    let name = left + TABLE.padding_x + 4.0;
    drag((name, row(4.0)), (name + 20.0, row(4.0)));
    let sent = sent.borrow();
    let picture = sent[0].as_ref().unwrap();
    let line = picture.font.line_height as f32;
    let [tile] = &picture.tiles[..] else {
        panic!("one row is dragged");
    };
    assert!((tile.backing.1 + line / 2.0).abs() < 0.01);
}
