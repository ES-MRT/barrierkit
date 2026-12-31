use super::*;

fn lines(name: &str, width: f32) -> Vec<String> {
    name_lines(name, width, 2, |text| text.chars().count() as f32)
}

#[test]
fn name_lines_keeps_a_name_that_fits_on_one_line() {
    assert_eq!(lines("Aplicaciones", 12.0), ["Aplicaciones"]);
}

#[test]
fn name_lines_wraps_at_the_last_space_and_cuts_the_rest_in_the_middle() {
    assert_eq!(
        lines("Imágenes y fotos.png", 12.0),
        ["Imágenes y", "fotos.png"]
    );
    assert_eq!(
        lines("Un nombre de carpeta bastante largo", 12.0),
        ["Un nombre de", "carpe…largo"]
    );
}

#[test]
fn name_lines_breaks_after_a_hyphen_before_inside_a_word() {
    assert_eq!(lines("OneDrive-Personal", 16.0), ["OneDrive-", "Personal"]);
    assert_eq!(
        lines("Un-dos tres-cuatro", 12.0),
        ["Un-dos tres-", "cuatro"]
    );
}

#[test]
fn name_lines_breaks_inside_a_word_wider_than_the_line() {
    assert_eq!(
        lines("Supercalifragilisticoespialidoso.txt", 12.0),
        ["Supercalifra", "gilis…o.txt"]
    );
}

// Visual rows of these items, whatever their tops.
fn visual(rows: &[Range<usize>]) -> Vec<GridRow> {
    rows.iter().map(|row| (row.clone(), 0.0)).collect()
}

#[test]
fn grid_step_moves_by_one_across_and_by_a_row_down() {
    let rows = visual(&[0..5, 5..7]);
    assert_eq!(grid_step(None, &rows, NamedKey::ArrowDown), Some(0));
    assert_eq!(grid_step(Some(4), &rows, NamedKey::ArrowRight), Some(5));
    assert_eq!(grid_step(Some(0), &rows, NamedKey::ArrowLeft), Some(0));
    assert_eq!(grid_step(Some(1), &rows, NamedKey::ArrowDown), Some(6));
    assert_eq!(grid_step(Some(3), &rows, NamedKey::ArrowDown), Some(6));
    assert_eq!(grid_step(Some(6), &rows, NamedKey::ArrowDown), Some(6));
    assert_eq!(grid_step(Some(6), &rows, NamedKey::ArrowUp), Some(1));
    assert_eq!(grid_step(Some(2), &rows, NamedKey::ArrowUp), Some(2));
    assert_eq!(grid_step(None, &[], NamedKey::ArrowDown), None);
}

#[test]
fn grid_step_crosses_sections_by_visual_row() {
    let rows = visual(&[0..2, 2..7, 7..9]);
    assert_eq!(grid_step(Some(1), &rows, NamedKey::ArrowDown), Some(3));
    assert_eq!(grid_step(Some(6), &rows, NamedKey::ArrowDown), Some(8));
    assert_eq!(grid_step(Some(5), &rows, NamedKey::ArrowUp), Some(1));
}

#[test]
fn grid_hits_take_the_items_whose_icon_or_name_a_band_touches() {
    let grid = Grid {
        padding: 10.0,
        tile: (112.0, 112.0),
        icon_box: 70.0,
        label_top: 73.0,
        label_inset: 4.0,
        label_height: 32.0,
        trailing: false,
        rows: Rc::new(vec![(0..5, 10.0), (5..7, 122.0)]),
        cells: None,
        columns: 5,
        height: 244.0,
    };
    let across_first_icons: Vec<usize> = grid.hits((20.0, 20.0, 150.0, 30.0)).collect();
    assert_eq!(across_first_icons, [0, 1]);
    let between_tiles: Vec<usize> = grid.hits((110.0, 20.0, 125.0, 30.0)).collect();
    assert!(between_tiles.is_empty());
    let second_row: Vec<usize> = grid.hits((40.0, 130.0, 50.0, 140.0)).collect();
    assert_eq!(second_row, [5]);
}

#[test]
fn unplaced_items_take_the_next_cells_no_tile_overlaps_in_reading_order() {
    assert_eq!(placed(&[], 3, 2), [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0)]);
    assert_eq!(
        placed(&[None, Some((0.0, 0.0)), None], 3, 4),
        [(1.0, 0.0), (0.0, 0.0), (2.0, 0.0)]
    );
    // A tile half a cell over blocks both cells it touches.
    assert_eq!(
        placed(&[Some((0.5, 0.0)), None], 2, 4),
        [(0.5, 0.0), (2.0, 0.0)]
    );
    assert_eq!(covered((1.0, 2.0)).collect::<Vec<_>>(), [(1, 2)]);
    assert_eq!(covered((0.5, 1.0)).count(), 2);
}

#[test]
fn snapping_takes_the_nearest_free_cell_by_points() {
    let square = (1.0, 1.0);
    assert_eq!(nearest_free_cell((1.3, 0.2), &taken([]), square), (1, 0));
    assert_eq!(
        nearest_free_cell((1.3, 0.2), &taken([(1.0, 0.0)]), square),
        (2, 0)
    );
    assert_eq!(nearest_free_cell((-2.0, -1.0), &taken([]), square), (0, 0));
    // A tie goes to the same row, then left.
    assert_eq!(
        nearest_free_cell((1.0, 1.0), &taken([(1.0, 1.0)]), square),
        (0, 1)
    );
    // Finder's rows are taller than its columns are wide: the cell beside can be nearer.
    let blocked = taken([(1.0, 0.0)]);
    assert_eq!(nearest_free_cell((1.0, 0.1), &blocked, square), (1, 1));
    assert_eq!(
        nearest_free_cell((1.0, 0.1), &blocked, (126.0, 158.0)),
        (0, 0)
    );
    // A cell two rings out can be nearer than a ring's corner.
    let ring = taken([(0.0, 0.0), (1.0, 0.0), (2.0, 0.0), (1.0, 1.0), (2.0, 1.0)]);
    assert_eq!(nearest_free_cell((1.49, 0.0), &ring, square), (3, 0));
    assert_eq!(
        nearest_free_cell((f32::NAN, 0.0), &ring, (0.0, 0.0)),
        (0, 1)
    );
}

#[test]
fn clean_up_moves_each_item_to_its_nearest_free_cell_in_reading_order() {
    let pitch = (126.0, 158.0);
    assert_eq!(
        clean_up(&[(0.4, 0.2), (2.6, 0.1)], &[0, 1], pitch),
        [(0.0, 0.0), (3.0, 0.0)]
    );
    assert_eq!(
        clean_up(&[(1.0, 1.0), (1.0, 1.0)], &[0, 1], pitch),
        [(1.0, 1.0), (0.0, 1.0)]
    );
    assert_eq!(clean_up(&[(1.0, 1.0)], &[0, 7], pitch), [(1.0, 1.0)]);
}

#[test]
fn clean_up_of_a_selection_leaves_the_other_items_where_they_are() {
    let pitch = (126.0, 158.0);
    // The item left out keeps its place, half a cell over, and blocks both cells it touches.
    assert_eq!(
        clean_up(&[(0.5, 0.0), (1.2, 0.1)], &[1], pitch),
        [(0.5, 0.0), (2.0, 0.0)]
    );
}

#[test]
fn a_free_move_keeps_offsets_inside_the_grid_or_snaps_to_free_cells() {
    let cells = [(0.0, 0.0), (1.0, 0.0), (2.0, 0.0)];
    let pitch = (1.0, 1.0);
    assert_eq!(
        moved(&cells, &[0], (1.5, 0.25), false, 4, pitch),
        [(1.5, 0.25), (1.0, 0.0), (2.0, 0.0)]
    );
    assert_eq!(
        moved(&cells, &[0], (1.4, 0.0), true, 4, pitch),
        [(1.0, 1.0), (1.0, 0.0), (2.0, 0.0)]
    );
    // The group stops at the edges: column 0, row 0 and the last column that fits.
    assert_eq!(
        moved(&cells, &[0, 1], (-1.0, -2.0), false, 4, pitch),
        [(0.0, 0.0), (1.0, 0.0), (2.0, 0.0)]
    );
    assert_eq!(
        moved(&cells, &[1, 2], (5.0, 1.0), false, 4, pitch),
        [(0.0, 0.0), (2.0, 1.0), (3.0, 1.0)]
    );
    // Dragged items leave their own cells free for each other.
    assert_eq!(
        moved(&cells, &[0, 1], (1.0, 0.0), true, 4, pitch),
        [(1.0, 0.0), (3.0, 0.0), (2.0, 0.0)]
    );
}

#[test]
fn free_tiles_hit_topmost_first_and_arrows_step_toward_the_nearest() {
    let grid = |cells: Vec<(f32, f32)>| Grid {
        padding: 10.0,
        tile: (112.0, 112.0),
        icon_box: 70.0,
        label_top: 73.0,
        label_inset: 4.0,
        label_height: 32.0,
        trailing: false,
        rows: Rc::new(Vec::new()),
        cells: Some(Rc::new(cells)),
        columns: 5,
        height: 244.0,
    };
    let overlapping = grid(vec![(1.0, 0.0), (1.0, 0.0), (0.0, 1.0)]);
    assert_eq!(overlapping.hits((160.0, 40.0, 160.0, 40.0)).last(), Some(1));
    let scattered = grid(vec![(0.0, 0.0), (2.0, 0.0), (1.0, 1.0), (2.2, 1.1)]);
    assert_eq!(scattered.free_step(None, NamedKey::ArrowRight), Some(0));
    assert_eq!(scattered.free_step(Some(0), NamedKey::ArrowRight), Some(1));
    assert_eq!(scattered.free_step(Some(0), NamedKey::ArrowDown), Some(2));
    assert_eq!(scattered.free_step(Some(1), NamedKey::ArrowLeft), Some(0));
    assert_eq!(scattered.free_step(Some(0), NamedKey::ArrowUp), None);
}

#[test]
fn a_collapsed_group_is_one_row_and_show_all_wraps_it() {
    // The style reads the theme, which lives in a window's context.
    let window = freya_testing::launch_test(rect);
    let rows = |expanded: &[usize]| {
        window.run_in(|| {
            let style: CollectionViewStyle = crate::styles::ControlStyle::tengen();
            let width = 2.0 * style.padding + 4.0 * style.tile_width;
            let shown = expanded.iter().copied().collect();
            let grid = Grid::new(&style, width, 10, &[0, 3], None, &shown);
            grid.rows
                .iter()
                .map(|(items, _)| items.clone())
                .collect::<Vec<_>>()
        })
    };
    assert_eq!(rows(&[]), vec![0..3, 3..10]);
    assert_eq!(rows(&[1]), vec![0..3, 3..7, 7..10]);
}

#[test]
fn only_the_rows_in_view_mount() {
    let window = freya_testing::launch_test(rect);
    let mounted = window.run_in(|| {
        let style: CollectionViewStyle = crate::styles::ControlStyle::tengen();
        let width = 2.0 * style.padding + 4.0 * style.tile_width;
        let grid = Grid::new(&style, width, 10_000, &[], None, &HashSet::new());
        let top = style.padding + 100.0 * style.tile_height;
        // A point and a band across one row look only at the tiles around them.
        let across = (0.0, top + 40.0, width, top + 41.0);
        assert!(grid.near((60.0, top + 40.0, 60.0, top + 40.0)).count() <= 9);
        assert!(grid.near(across).count() <= 12);
        assert_eq!(grid.hits(across).collect::<Vec<_>>(), [400, 401, 402, 403]);
        grid.mounted(top..top + 2.0 * style.tile_height)
    });
    assert_eq!(mounted, (400..408).collect::<Vec<_>>());
}

#[test]
fn a_trailing_label_sits_right_of_the_icon_centered_on_it() {
    let window = freya_testing::launch_test(rect);
    let [icon, label] = window.run_in(|| {
        let style = CollectionViewStyle {
            label_position: Edge::Trailing,
            tile_height: 124.0,
            ..crate::styles::ControlStyle::tengen()
        };
        Grid::new(&style, 1000.0, 1, &[], None, &HashSet::new()).targets(0)
    });
    assert_eq!(icon.0 - COLLECTION.inset, COLLECTION.trailing_icon_inset);
    assert_eq!(label.0, icon.2 + COLLECTION.trailing_label_gap);
    assert_eq!(label.2 - label.0, COLLECTION.trailing_label_width);
    assert_eq!((icon.1 + icon.3) / 2.0, (label.1 + label.3) / 2.0);
}

use crate::symbol::{Image, Symbol};

thread_local! {
    static FRAMES: RefCell<Vec<Frame>> = const { RefCell::new(Vec::new()) };
    static CHOSEN: Cell<Option<State<Vec<usize>>>> = const { Cell::new(None) };
}

fn framed_grid() -> impl IntoElement {
    let selection = use_state(|| vec![0]);
    CHOSEN.set(Some(selection));
    CollectionView::new("Items")
        .items(["a", "b", "c"])
        .icons(|_| Image::system(Symbol::Folder))
        .selection(selection)
        .on_selection_frame(|frame| FRAMES.with_borrow_mut(|frames| frames.push(frame)))
}

#[test]
fn the_selection_frame_follows_the_last_selected_items_icon() {
    let (mut window, _) = freya_testing::TestingRunner::new(
        framed_grid,
        torin::prelude::Size2D::new(600.0, 400.0),
        |_| {},
        1.0,
    );
    window.sync_and_update();
    window.sync_and_update();
    let first = FRAMES.with_borrow(|frames| *frames.last().expect("the first item's frame"));
    let mut selection = CHOSEN.get().expect("the grid's selection");
    window.run_in(|| selection.set(vec![0, 2]));
    window.sync_and_update();
    window.sync_and_update();
    let last = FRAMES.with_borrow(|frames| *frames.last().expect("the last item's frame"));
    let style: CollectionViewStyle = window.run_in(crate::styles::ControlStyle::tengen);
    assert_eq!(last.size, first.size);
    assert_eq!(last.min_y(), first.min_y());
    assert_eq!(last.min_x() - first.min_x(), 2.0 * style.tile_width);
}

#[test]
fn a_symbol_without_a_size_fills_the_icon_box() {
    let window = freya_testing::launch_test(rect);
    window.run_in(|| {
        let sized = |view: Image| {
            let grid = CollectionView::new("Items").icons(move |_| view.clone());
            grid.icons.expect("the icons").call((0, 64.0))
        };
        let symbol = || Image::system(Symbol::Folder);
        assert!(sized(symbol()) == symbol().size(64.0).into_element());
        assert!(sized(symbol().size(32.0)) == symbol().size(32.0).into_element());
    });
}

thread_local! {
    static SPRUNG_DROPS: std::cell::RefCell<Vec<Option<usize>>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

// Six folders; its first item lies under (SPRUNG_X, SPRUNG_Y).
const SPRUNG_X: f64 = 60.0;
const SPRUNG_Y: f64 = 40.0;

fn sprung_view() -> impl IntoElement {
    CollectionView::new("x")
        .items((0..6).map(|index| format!("{index}")))
        .icons(|_| Image::system(Symbol::Folder))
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

thread_local! {
    static MOVES: Cell<usize> = const { Cell::new(0) };
}

// Four folders in a row, the space under them empty; a drag of the first carries /tmp/f.txt.
fn free_folders() -> impl IntoElement {
    CollectionView::new("x")
        .items((0..4).map(|index| format!("{index}")))
        .icons(|_| Image::system(Symbol::Folder))
        .selection(use_state(Vec::new))
        .free_positions(
            (0..4).map(|index| Some((index as f32, 0.0))).collect(),
            |_: Vec<(f32, f32)>| MOVES.set(MOVES.get() + 1),
        )
        .draggable(|_| DragPayload::Files(vec![PathBuf::from("/tmp/f.txt")]))
        .drop_destination(
            |_| true,
            |(_, target): (Vec<PathBuf>, Option<usize>)| {
                SPRUNG_DROPS.with(|drops| drops.borrow_mut().push(target))
            },
        )
        .primary_action(|_: Vec<usize>| {})
}

#[test]
fn a_drop_in_a_folder_the_drag_opened_goes_to_it_and_moves_no_item_of_the_old_one() {
    use freya_core::integration::{FileEventName, PlatformEvent};
    for space in [false, true] {
        let (timers, queue) = crate::platform::Timers::for_tests();
        let (mut window, _) = freya_testing::TestingRunner::new(
            free_folders,
            torin::prelude::Size2D::new(600.0, 300.0),
            move |runner| {
                runner.provide_root_context(move || timers);
            },
            1.0,
        );
        window.sync_and_update();
        window.sync_and_update();
        window.press_cursor((SPRUNG_X, SPRUNG_Y));
        window.move_cursor((SPRUNG_X + 20.0, SPRUNG_Y));
        window.sync_and_update();
        queue.borrow_mut().clear();
        let send = |window: &mut freya_testing::TestingRunner, name, (x, y), file| {
            window.send_event(PlatformEvent::File {
                name,
                cursor: CursorPoint::new(x, y),
                file_paths: Vec::from_iter(file),
            });
            window.sync_and_update();
        };
        let (second, empty) = ((SPRUNG_X + 112.0, SPRUNG_Y), (SPRUNG_X, 200.0));
        send(&mut window, FileEventName::FileHover, second, None);
        if space {
            window.press_key(Key::Character(" ".into()));
        } else {
            let due: Vec<_> = queue.borrow_mut().drain(..).collect();
            for (_, spring) in due {
                window.run_in(|| spring());
            }
        }
        window.sync_and_update();
        send(&mut window, FileEventName::FileHover, empty, None);
        let file = Some(PathBuf::from("/tmp/f.txt"));
        send(&mut window, FileEventName::FileDrop, empty, file);
        send(&mut window, FileEventName::FileHoverCancelled, empty, None);
        let drops = SPRUNG_DROPS.with(|drops| drops.borrow_mut().drain(..).collect::<Vec<_>>());
        assert_eq!((drops, MOVES.take()), (vec![None], 0), "space: {space}");
    }
}

thread_local! {
    static OPENED: RefCell<Vec<Vec<usize>>> = const { RefCell::new(Vec::new()) };
    static GENERATION: Cell<Option<State<usize>>> = const { Cell::new(None) };
}

// Four files in a row, the second one disabled, the first and the third chosen; a double click reports the items
// it opens and the render that made its action.
fn pressed_view() -> impl IntoElement {
    let (selection, generation) = (use_state(|| vec![0, 2]), use_state(|| 0));
    CHOSEN.set(Some(selection));
    GENERATION.set(Some(generation));
    let made_in = *generation.read();
    CollectionView::new("x")
        .items((0..4).map(|index| format!("{index}")))
        .selection(selection)
        .selection_disabled(|index| index == 1)
        .draggable(|_| DragPayload::Files(Vec::new()))
        .primary_action(move |items: Vec<usize>| {
            OPENED.with_borrow_mut(|opened| opened.push([&items[..], &[made_in]].concat()))
        })
}

fn pressed_window() -> (freya_testing::TestingRunner, Rc<Cell<usize>>) {
    let drags = Rc::new(Cell::new(0));
    let sent = drags.clone();
    let kit = KitSender(Rc::new(move |_| sent.set(sent.get() + 1)));
    let (mut window, _) = freya_testing::TestingRunner::new(
        pressed_view,
        torin::prelude::Size2D::new(600.0, 300.0),
        move |runner| {
            runner.provide_root_context(move || kit);
        },
        1.0,
    );
    window.sync_and_update();
    window.sync_and_update();
    (window, drags)
}

fn place(index: usize) -> (f64, f64) {
    (SPRUNG_X + index as f64 * 112.0, SPRUNG_Y)
}

#[test]
fn a_release_on_one_of_several_chosen_items_chooses_it_alone_and_a_double_click_opens_all() {
    let (mut window, drags) = pressed_window();
    let chosen = || CHOSEN.get().expect("the selection").peek().clone();
    window.press_cursor(place(2));
    window.sync_and_update();
    assert_eq!(chosen(), [0, 2]);
    window.release_cursor(place(2));
    window.sync_and_update();
    assert_eq!(chosen(), [2]);
    window.press_cursor(place(2));
    window.sync_and_update();
    assert_eq!(OPENED.take(), [[0, 2, 0]]);
    window.release_cursor(place(2));
    window.sync_and_update();
    // A drag from one of several takes them all and leaves them chosen.
    let mut selection = CHOSEN.get().expect("the selection");
    window.run_in(|| selection.set(vec![0, 2]));
    window.sync_and_update();
    window.press_cursor(place(0));
    window.move_cursor((SPRUNG_X + 30.0, SPRUNG_Y));
    window.release_cursor((SPRUNG_X + 30.0, SPRUNG_Y));
    window.sync_and_update();
    assert_eq!((chosen(), drags.get()), (vec![0, 2], 1));
}

#[test]
fn a_shift_click_leaves_the_disabled_items_out() {
    use freya_core::integration::{KeyboardEventName, PlatformEvent};
    let (mut window, _) = pressed_window();
    let mut selection = CHOSEN.get().expect("the selection");
    window.run_in(|| selection.set(vec![9, 0]));
    window.send_event(PlatformEvent::Keyboard {
        name: KeyboardEventName::KeyDown,
        key: Key::Named(NamedKey::Shift),
        code: Code::ShiftLeft,
        modifiers: Modifiers::SHIFT,
    });
    window.sync_and_update();
    window.press_cursor(place(3));
    window.sync_and_update();
    assert_eq!(*selection.peek(), [2, 3, 0]);
}

#[test]
fn a_tile_that_looks_the_same_runs_the_actions_of_the_last_render() {
    let (mut window, _) = pressed_window();
    let click = |window: &mut freya_testing::TestingRunner| {
        window.press_cursor(place(3));
        window.release_cursor(place(3));
        window.sync_and_update();
        window.sync_and_update();
    };
    // The item is chosen and focused, so its tile has nothing to draw again before the second click.
    click(&mut window);
    let mut generation = GENERATION.get().expect("the generation");
    window.run_in(|| generation.set(7));
    window.sync_and_update();
    window.sync_and_update();
    click(&mut window);
    assert_eq!(OPENED.take(), [[3, 7]]);
}

#[test]
fn an_assistive_press_chooses_an_item_and_neither_opens_nor_drags_it() {
    let (mut window, drags) = pressed_window();
    let mut selection = CHOSEN.get().expect("the selection");
    // The item redraws once chosen, so the update names it.
    window.run_in(|| selection.set(vec![3]));
    let update = window.sync_and_update();
    window.run_in(|| selection.set(vec![0]));
    let (target_node, _) = update
        .nodes
        .iter()
        .find(|(_, node)| node.label() == Some("3"))
        .expect("the last item");
    for _ in 0..2 {
        window.send_accessibility_action(accesskit::ActionRequest {
            action: accesskit::Action::Click,
            target_tree: accesskit::TreeId::ROOT,
            target_node: *target_node,
            data: None,
        });
        window.sync_and_update();
    }
    window.sync_and_update();
    window.move_cursor((300.0, 200.0));
    window.sync_and_update();
    let chosen = selection.peek().clone();
    assert_eq!((chosen, OPENED.take(), drags.get()), (vec![3], vec![], 0));
}
