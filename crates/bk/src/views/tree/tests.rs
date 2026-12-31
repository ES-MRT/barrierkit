use super::*;

#[test]
fn a_press_toggles_or_extends_rows_only_in_the_column_of_the_paths_last_node() {
    let plain = (false, false);
    let (command, shift) = ((true, false), (false, true));
    // A plain press chooses one row; so do ⌘ and ⇧ in another column.
    assert_eq!(
        pressed(&[1, 2], &[2], &[1, 5], plain),
        (vec![1, 5], vec![5])
    );
    assert_eq!(pressed(&[1, 2], &[2], &[0], command), (vec![0], vec![0]));
    // ⌘ adds a row and leads with it, then removes rows down to none, which leaves the column's node.
    assert_eq!(
        pressed(&[1, 2], &[2], &[1, 5], command),
        (vec![1, 5], vec![2, 5])
    );
    assert_eq!(
        pressed(&[1, 5], &[2, 5], &[1, 5], command),
        (vec![1, 2], vec![2])
    );
    assert_eq!(pressed(&[1, 2], &[2], &[1, 2], command), (vec![1], vec![]));
    // ⇧ chooses the range from the last chosen row.
    assert_eq!(
        pressed(&[1, 2], &[2], &[1, 5], shift),
        (vec![1, 5], vec![2, 3, 4, 5])
    );
}

#[test]
fn rows_group_under_their_open_folders() {
    let nodes = vec![
        TreeNode::new("a")
            .expanded(true)
            .child(TreeNode::new("b").expanded(true).child(TreeNode::new("c"))),
        TreeNode::new("d").expanded(true).child(TreeNode::new("e")),
        TreeNode::new("f"),
    ];
    let made = RefCell::new(Vec::new());
    let rows = visible_rows(&nodes, &open_paths(&nodes))
        .into_iter()
        .map(|(path, _)| (path, rect().into_element()));
    let top = branches(rows, |folder, rows| {
        made.borrow_mut().push((folder, rows.len()));
        rect().into_element()
    });
    assert_eq!(top.len(), 5);
    assert_eq!(
        made.into_inner(),
        [(vec![0, 0], 1), (vec![0], 2), (vec![1], 1)]
    );
}

fn titles(window: &freya_testing::TestingRunner) -> Vec<(String, f32, f32)> {
    window.find_many(|node, element| {
        freya_core::elements::label::Label::try_downcast(element).map(|label| {
            let area = node.layout().area;
            (label.text.to_string(), area.min_x(), area.min_y())
        })
    })
}

fn folders() -> impl IntoElement {
    let leaf = |name: &'static str| TreeNode::new(name).icon(Image::system(Symbol::Document));
    OutlineView::new(
        "Files",
        vec![
            TreeNode::new("Folder")
                .icon(Image::system(Symbol::Folder))
                .expanded(true)
                .child(leaf("Inside")),
            leaf("File"),
            leaf("Last"),
        ],
    )
}

fn folders_window() -> freya_testing::TestingRunner {
    let (mut window, ()) = freya_testing::TestingRunner::new(
        folders,
        torin::prelude::Size2D::new(300.0, 200.0),
        |_| {},
        1.0,
    );
    window.sync_and_update();
    window.sync_and_update();
    window
}

#[test]
fn a_folder_and_a_file_of_one_level_start_their_titles_at_the_same_point() {
    let titles = titles(&folders_window());
    assert_eq!(titles[0].1, titles[2].1);
}

#[test]
fn a_row_with_a_document_is_a_point_taller_than_one_with_a_folder() {
    let titles = titles(&folders_window());
    assert_eq!(titles[3].2 - titles[2].2, DISCLOSURE.row_height + 1.0);
}

#[test]
fn a_closed_folder_slides_its_rows_away_before_they_go() {
    let mut window = folders_window();
    window.click_cursor((18.0, 22.0));
    window.sync_and_update();
    assert_eq!(titles(&window).len(), 4);
    window.poll_n(Duration::from_millis(10), 60);
    window.sync_and_update();
    assert_eq!(titles(&window).len(), 3);
}

#[test]
fn column_step_moves_within_a_column_and_between_columns() {
    let nodes = vec![
        TreeNode::new("a")
            .child(TreeNode::new("a1"))
            .child(TreeNode::new("a2")),
        TreeNode::new("b"),
    ];
    assert_eq!(column_step(&nodes, &[], NamedKey::ArrowDown), Some(vec![0]));
    assert_eq!(
        column_step(&nodes, &[0], NamedKey::ArrowDown),
        Some(vec![1])
    );
    assert_eq!(
        column_step(&nodes, &[1], NamedKey::ArrowDown),
        Some(vec![1])
    );
    assert_eq!(
        column_step(&nodes, &[0], NamedKey::ArrowRight),
        Some(vec![0, 0])
    );
    assert_eq!(column_step(&nodes, &[1], NamedKey::ArrowRight), None);
    assert_eq!(
        column_step(&nodes, &[0, 1], NamedKey::ArrowLeft),
        Some(vec![0])
    );
    assert_eq!(
        column_step(&nodes, &[0, 0], NamedKey::ArrowUp),
        Some(vec![0, 0])
    );
}

#[test]
fn column_keys_go_to_the_ends_and_tab_by_title() {
    let nodes = vec![
        TreeNode::new("c"),
        TreeNode::new("a").child(TreeNode::new("a1")),
        TreeNode::new("b"),
    ];
    assert_eq!(column_step(&nodes, &[1], NamedKey::Home), Some(vec![0]));
    assert_eq!(column_step(&nodes, &[1], NamedKey::End), Some(vec![2]));
    assert_eq!(tab_step(&nodes, &[1], false), Some(vec![2]));
    assert_eq!(tab_step(&nodes, &[2], false), Some(vec![0]));
    assert_eq!(tab_step(&nodes, &[2], true), Some(vec![1]));
    assert_eq!(tab_step(&nodes, &[], false), Some(vec![1]));
    assert_eq!(tab_step(&nodes, &[1, 0], false), Some(vec![1, 0]));
    assert_eq!(column_step(&nodes, &[], NamedKey::End), Some(vec![2]));
    assert_eq!(column_step(&nodes, &[], NamedKey::ArrowUp), None);
}

#[test]
fn keys_act_in_a_folders_own_column_while_none_of_its_rows_is_chosen() {
    let nodes = vec![
        TreeNode::new("a").child(TreeNode::new("a1")),
        TreeNode::new("b"),
    ];
    assert!(focus_inside(&nodes, &[0], &[]));
    assert!(!focus_inside(&nodes, &[0], &[0]));
    assert!(!focus_inside(&nodes, &[1], &[]));
    assert!(!focus_inside(&nodes, &[], &[]));
}

thread_local! {
    static FRAME: std::cell::Cell<Area> = std::cell::Cell::new(Area::default());
    static PATH: std::cell::Cell<Option<State<Vec<usize>>>> = const { std::cell::Cell::new(None) };
    static DEPTH: std::cell::Cell<Option<State<usize>>> = const { std::cell::Cell::new(None) };
}

use crate::modifiers::{VerticalEdge, ViewModifiers};

const BAR: f32 = 50.0;

// Six columns of sixty folders, the path through the fiftieth of each, over a bar: wider and taller than the window.
fn deep_browser() -> impl IntoElement {
    let level = |below: Option<Vec<TreeNode>>| -> Vec<TreeNode> {
        (0..60)
            .map(|index| {
                let node = TreeNode::new(format!("{index}")).icon(Image::system(Symbol::Folder));
                match (index, &below) {
                    (50, Some(below)) => below.iter().cloned().fold(node, TreeNode::child),
                    _ => node.expandable(true),
                }
            })
            .collect()
    };
    let depth = use_state(|| 6);
    DEPTH.set(Some(depth));
    let mut nodes = level(None);
    for _ in 1..*depth.read() {
        nodes = level(Some(nodes));
    }
    let selection = use_state(Vec::new);
    PATH.set(Some(selection));
    rect()
        .expanded()
        .child(
            Browser::new("Columns", nodes)
                .selection(selection)
                .on_selection_frame(|frame| FRAME.set(frame)),
        )
        .safe_area_bar(VerticalEdge::Bottom, rect().height(Size::px(BAR)))
}

thread_local! {
    static DROPS: std::cell::RefCell<Vec<(Vec<PathBuf>, Vec<usize>)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

fn dropping_browser() -> impl IntoElement {
    let nodes = vec![
        TreeNode::new("folder").child(TreeNode::new("inside")),
        TreeNode::new("file"),
    ];
    Browser::new("x", nodes).drop_destination(
        |path: Vec<usize>| path == [0],
        |dropped: (Vec<PathBuf>, Vec<usize>)| DROPS.with(|drops| drops.borrow_mut().push(dropped)),
    )
}

fn drop_at(window: &mut freya_testing::TestingRunner, y: f64, path: &str) {
    use freya_core::integration::{FileEventName, PlatformEvent};
    for (name, files) in [
        (FileEventName::FileDrop, vec![PathBuf::from(path)]),
        (FileEventName::FileHoverCancelled, vec![]),
    ] {
        window.send_event(PlatformEvent::File {
            name,
            cursor: CursorPoint::new(30.0, y),
            file_paths: files,
        });
        window.sync_and_update();
    }
}

#[test]
fn only_rows_of_the_columns_shown_now_take_a_drag() {
    let shown = vec![(vec![], 0..3), (vec![1], 0..2), (vec![2], 40..80)];
    assert!(is_shown(&shown, &[2]));
    assert!(is_shown(&shown, &[1, 1]));
    assert!(!is_shown(&shown, &[1, 2]));
    assert!(!is_shown(&shown, &[0, 0]));
    assert!(!is_shown(&shown, &[]));
    assert!(is_shown(&shown, &[2, 40]));
    assert!(!is_shown(&shown, &[2, 39]));
}

#[test]
fn a_row_height_with_a_fraction_keeps_the_page_in_view() {
    assert_eq!(scrolled_page(-44_406, 24.67, 25), 72);
    assert_eq!(scrolled_page(-2_400, 24.0, 25), 4);
    assert_eq!(scrolled_page(10, 24.67, 0), 0);
}

#[test]
fn a_column_builds_the_page_in_view_and_one_each_side() {
    assert_eq!(built_rows(None, 10), 0..10);
    assert_eq!(built_rows(None, 1000), 0..2 * FIRST_PAGE_ROWS);
    assert_eq!(built_rows(Some((0, 20)), 1000), 0..40);
    assert_eq!(built_rows(Some((3, 20)), 1000), 40..100);
    assert_eq!(built_rows(Some((49, 20)), 1000), 960..1000);
}

#[test]
fn a_drop_reaches_the_folder_row_it_falls_on_or_else_its_column() {
    let size = torin::prelude::Size2D::new(600.0, 300.0);
    let (mut window, _) = freya_testing::TestingRunner::new(dropping_browser, size, |_| {}, 1.0);
    window.sync_and_update();
    drop_at(&mut window, 250.0, "/tmp/below.txt");
    drop_at(&mut window, 10.0, "/tmp/on.txt");
    let drops = DROPS.with(|drops| drops.borrow().clone());
    assert_eq!(drops[0], (vec![PathBuf::from("/tmp/below.txt")], vec![]));
    assert_eq!(drops[1], (vec![PathBuf::from("/tmp/on.txt")], vec![0]));
}

thread_local! {
    static SPRUNG_PATH: std::cell::Cell<Option<State<Vec<usize>>>> = const { std::cell::Cell::new(None) };
    static SPRUNG_ROWS: std::cell::Cell<Option<State<Vec<usize>>>> = const { std::cell::Cell::new(None) };
}

fn springing_browser() -> impl IntoElement {
    let nodes = vec![
        TreeNode::new("folder").child(TreeNode::new("inside")),
        TreeNode::new("a"),
        TreeNode::new("b"),
    ];
    let (path, rows) = (use_state(|| vec![2]), use_state(|| vec![1, 2]));
    SPRUNG_PATH.set(Some(path));
    SPRUNG_ROWS.set(Some(rows));
    Browser::new("x", nodes)
        .selection(path)
        .multiple_selection(rows)
        .drop_destination(
            |path: Vec<usize>| path == [0],
            |_: (Vec<PathBuf>, Vec<usize>)| {},
        )
}

#[test]
fn a_drag_that_ends_without_a_drop_chooses_the_path_and_rows_it_found_again() {
    use freya_core::integration::{FileEventName, PlatformEvent};
    let (timers, queue) = crate::platform::Timers::for_tests();
    let size = torin::prelude::Size2D::new(600.0, 300.0);
    let (mut window, _) = freya_testing::TestingRunner::new(
        springing_browser,
        size,
        move |runner| {
            runner.provide_root_context(move || timers);
        },
        1.0,
    );
    window.sync_and_update();
    let hover = |window: &mut freya_testing::TestingRunner, name| {
        window.send_event(PlatformEvent::File {
            name,
            cursor: CursorPoint::new(30.0, 10.0),
            file_paths: vec![],
        });
        window.sync_and_update();
    };
    let (path, rows) = (SPRUNG_PATH.get(), SPRUNG_ROWS.get());
    let (path, rows) = (path.expect("the browser's path"), rows.expect("its rows"));
    let chosen = || (path.peek().clone(), rows.peek().clone());
    hover(&mut window, FileEventName::FileHover);
    let due: Vec<_> = queue.borrow_mut().drain(..).collect();
    for (_, spring) in due {
        window.run_in(|| spring());
    }
    window.sync_and_update();
    assert_eq!(chosen(), (vec![0], vec![]));
    hover(&mut window, FileEventName::FileHoverCancelled);
    assert_eq!(chosen(), (vec![2], vec![1, 2]));
}

thread_local! {
    static LANDED: std::cell::RefCell<Vec<Vec<usize>>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

// Four columns, wider than the window: each level's "0" opens the next, and "1" is a folder of its own.
fn shortening_browser() -> impl IntoElement {
    let level = |below: Option<Vec<TreeNode>>| -> Vec<TreeNode> {
        let first = below
            .into_iter()
            .flatten()
            .fold(TreeNode::new("0"), TreeNode::child);
        vec![first, TreeNode::new("1").child(TreeNode::new("x"))]
    };
    let nodes = level(Some(level(Some(level(Some(level(None)))))));
    let path = use_state(|| vec![0, 0, 0]);
    Browser::new("x", nodes).selection(path).drop_destination(
        |_: Vec<usize>| true,
        |(_, target): (Vec<PathBuf>, Vec<usize>)| {
            LANDED.with(|landed| landed.borrow_mut().push(target))
        },
    )
}

#[test]
fn a_release_right_after_a_spring_that_shortens_the_path_drops_nowhere() {
    use freya_core::integration::{FileEventName, PlatformEvent};
    let (timers, queue) = crate::platform::Timers::for_tests();
    let size = torin::prelude::Size2D::new(600.0, 300.0);
    let (mut window, _) = freya_testing::TestingRunner::new(
        shortening_browser,
        size,
        move |runner| {
            runner.provide_root_context(move || timers);
        },
        1.0,
    );
    for _ in 0..4 {
        window.sync_and_update();
    }
    let y = (TABLE.body_inset + 1.5 * DISCLOSURE.row_height) as f64;
    let send = |window: &mut freya_testing::TestingRunner, name, x: f64, file: Option<&str>| {
        window.send_event(PlatformEvent::File {
            name,
            cursor: CursorPoint::new(x, y),
            file_paths: file.map(PathBuf::from).into_iter().collect(),
        });
        window.sync_and_update();
    };
    let drag = |window: &mut freya_testing::TestingRunner, moves: bool| {
        // The second column's folder "1" lies under x = 30 while the window shows the last three columns.
        send(window, FileEventName::FileHover, 30.0, None);
        let due: Vec<_> = queue.borrow_mut().drain(..).collect();
        for (_, spring) in due {
            window.run_in(|| spring());
        }
        for _ in 0..4 {
            window.sync_and_update();
        }
        let x = if moves { 31.0 } else { 30.0 };
        if moves {
            send(window, FileEventName::FileHover, x, None);
        }
        send(window, FileEventName::FileDrop, x, Some("/tmp/f.txt"));
        send(window, FileEventName::FileHoverCancelled, x, None);
        LANDED.with(|landed| landed.borrow_mut().drain(..).collect::<Vec<_>>())
    };
    assert_eq!(drag(&mut window, false), Vec::<Vec<usize>>::new());
    assert_eq!(drag(&mut window, true), vec![vec![0, 1]]);
}

#[test]
fn a_browser_shows_its_last_column_and_each_columns_chosen_row_above_the_bars() {
    let size = torin::prelude::Size2D::new(600.0, 300.0);
    let (mut window, _) = freya_testing::TestingRunner::new(deep_browser, size, |_| {}, 1.0);
    window.sync_and_update();
    let mut path = PATH.get().expect("the browser's path");
    // The path arrives after the browser first lays out, as an app's does once it lists the folders above.
    window.run_in(|| path.set(vec![50; 6]));
    for _ in 0..6 {
        window.sync_and_update();
    }
    let shown = || {
        let frame = FRAME.get();
        frame.min_x() >= 0.0
            && frame.max_x() <= size.width
            && frame.min_y() >= 0.0
            && frame.max_y() <= size.height - BAR
    };
    assert!(shown());
    // Another folder: fewer columns, and the nodes change with the path, as an app's do when it navigates.
    let mut depth = DEPTH.get().expect("the tree's depth");
    for levels in [3, 6] {
        window.run_in(|| {
            depth.set(levels);
            path.set(vec![50; levels]);
        });
        for _ in 0..6 {
            window.sync_and_update();
        }
        assert!(shown(), "after {levels} levels");
    }
}

fn two_columns() -> impl IntoElement {
    let folder =
        |index: usize| TreeNode::new(format!("{index}")).icon(Image::system(Symbol::Folder));
    let nodes = (0..10)
        .map(|index| match index {
            5 => (0..10).map(folder).fold(folder(index), TreeNode::child),
            _ => folder(index),
        })
        .collect();
    let selection = use_state(|| vec![5, 5]);
    Browser::new("Columns", nodes)
        .selection(selection)
        .on_selection_frame(|frame| FRAME.set(frame))
}

#[test]
fn dragging_a_columns_divider_sets_its_width_down_to_the_minimum() {
    let size = torin::prelude::Size2D::new(800.0, 300.0);
    let (mut window, _) = freya_testing::TestingRunner::new(two_columns, size, |_| {}, 1.0);
    let settle = |window: &mut freya_testing::TestingRunner| {
        for _ in 0..3 {
            window.sync_and_update();
        }
    };
    settle(&mut window);
    let before = FRAME.get().min_x();
    let divider = DISCLOSURE.column_width - DISCLOSURE.column_divider_inset - 5.0;
    let mut drag = |from: f64, to: f64| {
        window.press_cursor((from, 150.0));
        window.move_cursor((to, 150.0));
        window.release_cursor((to, 150.0));
        settle(&mut window);
        FRAME.get().min_x() - before
    };
    assert_eq!(drag(divider as f64, divider as f64 + 50.0), 50.0);
    // NSBrowser's `minColumnWidth`, 100 on macOS 27, stops a narrower drag.
    assert_eq!(
        drag(divider as f64 + 50.0, 0.0),
        DISCLOSURE.min_column_width - DISCLOSURE.column_width
    );
}

#[test]
fn double_clicking_a_columns_divider_fits_it_to_its_longest_name() {
    let size = torin::prelude::Size2D::new(800.0, 300.0);
    let (mut window, _) = freya_testing::TestingRunner::new(two_columns, size, |_| {}, 1.0);
    for _ in 0..3 {
        window.sync_and_update();
    }
    let before = FRAME.get().min_x();
    let divider = (DISCLOSURE.column_width - DISCLOSURE.column_divider_inset - 5.0) as f64;
    window.click_cursor((divider, 150.0));
    window.click_cursor((divider, 150.0));
    for _ in 0..3 {
        window.sync_and_update();
    }
    // One-digit names fit in the narrowest fitted width.
    assert_eq!(
        FRAME.get().min_x() - before,
        DISCLOSURE.fitted_column_width[0] - DISCLOSURE.column_width
    );
}

thread_local! {
    static RENAMED: std::cell::RefCell<Vec<Vec<usize>>> = const { std::cell::RefCell::new(Vec::new()) };
}

fn renamable() -> impl IntoElement {
    let path = use_state(|| vec![1]);
    Browser::new("Columns", vec![TreeNode::new("a"), TreeNode::new("b")])
        .selection(path)
        .prefers_default_focus(true)
        .rename_action(|path: Vec<usize>| RENAMED.with_borrow_mut(|renamed| renamed.push(path)))
}

fn draggable_renamable() -> impl IntoElement {
    let path = use_state(|| vec![0]);
    Browser::new(
        "Columns",
        vec![
            TreeNode::new("a name long enough to press"),
            TreeNode::new("b"),
        ],
    )
    .selection(path)
    .draggable(|_| DragPayload::Text(String::new()))
    .rename_action(|path: Vec<usize>| RENAMED.with_borrow_mut(|renamed| renamed.push(path)))
}

#[test]
fn a_drag_from_the_sole_chosen_name_starts_no_rename() {
    use freya_core::integration::{MouseEventName, PlatformEvent};
    let (timers, queue) = crate::platform::Timers::for_tests();
    let size = torin::prelude::Size2D::new(600.0, 300.0);
    let (mut window, _) = freya_testing::TestingRunner::new(
        draggable_renamable,
        size,
        move |runner| {
            runner.provide_root_context(move || timers);
        },
        1.0,
    );
    window.sync_and_update();
    let mouse = |window: &mut freya_testing::TestingRunner, name, x: f64| {
        window.send_event(PlatformEvent::Mouse {
            name,
            cursor: (x, 10.0).into(),
            button: Some(MouseButton::Left),
        });
        window.sync_and_update();
    };
    mouse(&mut window, MouseEventName::MouseDown, 40.0);
    mouse(
        &mut window,
        MouseEventName::MouseMove,
        40.0 + 2.0 * DRAG.threshold as f64,
    );
    let due: Vec<_> = queue.borrow_mut().drain(..).collect();
    assert!(!due.is_empty());
    for (_, pending) in due {
        window.run_in(|| pending());
    }
    assert!(RENAMED.with_borrow(|renamed| renamed.is_empty()));
}

#[test]
fn return_renames_the_sole_chosen_node() {
    let size = torin::prelude::Size2D::new(600.0, 300.0);
    let (mut window, _) = freya_testing::TestingRunner::new(renamable, size, |_| {}, 1.0);
    for _ in 0..3 {
        window.sync_and_update();
    }
    window.press_key(Key::Named(NamedKey::Enter));
    window.sync_and_update();
    assert_eq!(
        RENAMED.with_borrow(|renamed| renamed.clone()),
        vec![vec![1]]
    );
}

#[test]
fn a_right_press_on_another_row_leaves_it_the_only_one_chosen_and_return_renames_it() {
    use freya_core::integration::{MouseEventName, PlatformEvent};
    thread_local! {
        static ROWS: Cell<Option<State<Vec<usize>>>> = const { Cell::new(None) };
        static OPENED: Cell<(usize, usize)> = const { Cell::new((0, 0)) };
    }
    let columns = || {
        let (path, rows) = (use_state(|| vec![1]), use_state(|| vec![0, 1]));
        PATH.set(Some(path));
        ROWS.set(Some(rows));
        let nodes = ["a", "b", "c"].map(TreeNode::new).to_vec();
        let browser = Browser::new("Columns", nodes)
            .selection(path)
            .multiple_selection(rows)
            .prefers_default_focus(true)
            .primary_action(|_: Vec<usize>| OPENED.set((OPENED.get().0 + 1, OPENED.get().1)))
            .rename_action(|path: Vec<usize>| {
                RENAMED.with_borrow_mut(|renamed| renamed.push(path));
            });
        // The keys the app hears: ⌘↓ is the browser's.
        rect()
            .expanded()
            .on_key_down(|_| OPENED.set((OPENED.get().0, OPENED.get().1 + 1)))
            .child(browser)
    };
    let size = torin::prelude::Size2D::new(600.0, 300.0);
    let (mut window, _) = freya_testing::TestingRunner::new(columns, size, |_| {}, 1.0);
    for _ in 0..3 {
        window.sync_and_update();
    }
    let press = |window: &mut freya_testing::TestingRunner, row: f32| {
        let y = TABLE.body_inset + (row + 0.5) * DISCLOSURE.row_height;
        window.send_event(PlatformEvent::Mouse {
            name: MouseEventName::MouseDown,
            cursor: CursorPoint::new(60.0, f64::from(y)),
            button: Some(MouseButton::Right),
        });
        window.sync_and_update();
    };
    let (path, rows) = (PATH.get(), ROWS.get());
    let (path, rows) = (path.expect("the path"), rows.expect("the rows"));
    let chosen = || (path.peek().clone(), rows.peek().clone());
    press(&mut window, 0.0);
    assert_eq!(chosen(), (vec![0], vec![0, 1]));
    press(&mut window, 2.0);
    assert_eq!(chosen(), (vec![2], vec![2]));
    window.press_key(Key::Named(NamedKey::Enter));
    window.sync_and_update();
    assert_eq!(RENAMED.with_borrow(|renamed| renamed.clone()), [vec![2]]);
    window.send_event(PlatformEvent::Keyboard {
        name: freya_core::integration::KeyboardEventName::KeyDown,
        key: Key::Named(NamedKey::ArrowDown),
        code: Code::ArrowDown,
        modifiers: Modifiers::META,
    });
    window.sync_and_update();
    assert_eq!(OPENED.get(), (1, 0));
}

#[test]
fn an_assistive_app_can_press_a_columns_row() {
    let columns = || {
        Browser::new("Columns", vec![TreeNode::new("a"), TreeNode::new("b")])
            .selection(use_state(Vec::new))
    };
    let size = torin::prelude::Size2D::new(300.0, 200.0);
    let (mut window, ()) = freya_testing::TestingRunner::new(columns, size, |_| {}, 1.0);
    window.sync_and_update();
    let rows = window.find_many(|_, element| {
        let node = element.accessibility().builder.clone();
        (node.role() == AccessibilityRole::TreeItem)
            .then(|| node.supports_action(AccessibilityAction::Click))
    });
    assert_eq!(rows, [true, true]);
}
