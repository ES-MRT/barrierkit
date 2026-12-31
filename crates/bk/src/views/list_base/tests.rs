use super::*;
use crate::platform::use_owned_timers;

#[test]
fn shift_extends_from_the_anchor_kept_last_and_command_toggles_one_item() {
    assert_eq!(select(&[1, 2], 5, Modifiers::empty()), [5]);
    assert_eq!(select(&[1], 3, Modifiers::SHIFT), [2, 3, 1]);
    assert_eq!(select(&[4], 2, Modifiers::SHIFT), [3, 2, 4]);
    assert_eq!(select(&[], 3, Modifiers::SHIFT), [3]);
    assert_eq!(select(&[1, 2], 2, Modifiers::CONTROL), [1]);
    assert_eq!(select(&[1], 2, Modifiers::META), [1, 2]);
}

#[test]
fn a_drag_near_an_edge_scrolls_more_the_nearer_it_is() {
    let shown = (50.0, 450.0);
    assert_eq!(autoscroll(250.0, shown, 20.0), 0.0);
    assert_eq!(autoscroll(445.0, shown, 20.0), 15.0);
    assert_eq!(autoscroll(55.0, shown, 20.0), -15.0);
    // Over the bars, outside the band, nothing scrolls.
    assert_eq!(autoscroll(460.0, shown, 20.0), 0.0);
}

#[test]
fn arrows_pass_over_unselectable_items_and_stay_when_none_is_left() {
    let down = |from: Option<usize>| Some(from.map_or(0, |at| (at + 1).min(3)));
    let selectable = |index: usize| index == 0 || index == 2;
    assert_eq!(step_to_selectable(None, down, selectable), Some(0));
    assert_eq!(step_to_selectable(Some(0), down, selectable), Some(2));
    assert_eq!(step_to_selectable(Some(2), down, selectable), None);
}

#[test]
fn tab_leaves_a_view_unless_it_selects_and_finds_an_item() {
    use crate::views::collection::CollectionView;
    use crate::views::{table::Table, tree};
    thread_local! {
        static CHOSEN: Cell<Option<State<Vec<usize>>>> = const { Cell::new(None) };
    }
    type View = fn(Vec<&'static str>, State<Vec<usize>>, bool) -> Element;
    let views: [View; 3] = [
        |names, chosen, selects| {
            let rows = names.iter().map(|name| vec![name.to_string()]);
            let table = Table::new("Files", ["Name"]).rows(rows.collect());
            table.selection(chosen).tab_selects(selects).into()
        },
        |names, chosen, selects| {
            let icons = CollectionView::new("Files").items(names);
            icons.selection(chosen).tab_selects(selects).into()
        },
        |names, chosen, selects| {
            let nodes = names.into_iter().map(tree::TreeNode::new).collect();
            let columns = tree::Browser::new("Files", nodes);
            columns.selection(chosen).tab_selects(selects).into()
        },
    ];
    let after_tab = |view: View, names: Vec<&'static str>, selects: bool| {
        let window = move || {
            let chosen = use_state(|| (0..names.len().min(1)).collect::<Vec<_>>());
            CHOSEN.set(Some(chosen));
            rect()
                .child(crate::controls::Button::new("Back"))
                .child(view(names.clone(), chosen, selects))
        };
        let size = torin::prelude::Size2D::new(400.0, 300.0);
        let (mut window, _) = freya_testing::TestingRunner::new(window, size, |_| {}, 1.0);
        window.sync_and_update();
        let mut tab = || {
            window.press_key(Key::Named(NamedKey::Tab));
            window.sync_and_update().focus
        };
        let (_, focus) = (tab(), tab());
        let kept = tab() == focus;
        let chosen = CHOSEN.get().expect("the selection");
        (kept, chosen.peek().clone())
    };
    for view in views {
        let names = || vec!["a.txt", "b.txt"];
        assert_eq!(after_tab(view, names(), false), (false, vec![0]));
        assert_eq!(after_tab(view, names(), true), (true, vec![1]));
        assert_eq!(after_tab(view, vec![], true), (false, vec![]));
    }
}

#[test]
fn a_column_fits_its_widest_text_as_if_it_had_shaped_them_all() {
    let window = freya_testing::launch_test(rect);
    window.run_in(|| {
        let font = ctdesign::BODY;
        let mixed = (0..300).map(|index| {
            let (kerned, thin) = ("AVATo. ".repeat(index % 5), "il i ".repeat(index % 13));
            (format!("{kerned}{thin}{index}"), (index % 3) as f32)
        });
        let others = [
            "مرحبا بالعالم مرحبا بالعالم",
            "日本語のファイル",
            "",
            "👩‍👩‍👧 é  ",
        ];
        let texts: Vec<(String, f32)> = mixed
            .chain(others.map(|text| (text.to_owned(), 0.0)))
            .collect();
        for texts in [&texts[..], &texts[300..], &texts[302..303], &[]] {
            let shaped = texts
                .iter()
                .map(|(text, room)| measure_face(text, font) + room);
            let all = shaped.fold(0.0, f32::max);
            assert_eq!(
                widest(texts.iter().map(|(text, room)| (text, *room)), font),
                all
            );
        }
    });
}

#[test]
fn type_select_takes_the_first_prefix_match_or_the_next_name() {
    let names = ["Aplicaciones", "Descargas", "Documentos", "Música"];
    assert_eq!(
        tab_select(["c", "A", "b"].into_iter(), Some(1), false),
        Some(2)
    );
    assert_eq!(
        tab_select(["c", "A", "b"].into_iter(), Some(1), true),
        Some(1)
    );
    assert_eq!(tab_select(["c", "A", "b"].into_iter(), None, true), Some(0));
    assert_eq!(type_select(names.iter().copied(), "do"), Some(2));
    assert_eq!(type_select(names.iter().copied(), "D"), Some(1));
    assert_eq!(type_select(names.iter().copied(), "e"), Some(3));
    assert_eq!(type_select(names.iter().copied(), "z"), None);
}

#[test]
fn a_resting_drag_keeps_scrolling_until_its_hover_ends() {
    thread_local! {
        static OWNED: Cell<Option<OwnedTimers>> = const { Cell::new(None) };
    }
    fn owner() -> impl IntoElement {
        OWNED.set(Some(use_owned_timers()));
        rect()
    }
    let (timers, queue) = crate::platform::Timers::for_tests();
    let (mut runner, _) = freya_testing::TestingRunner::new(
        owner,
        torin::prelude::Size2D::new(100.0, 100.0),
        move |runner| {
            runner.provide_root_context(move || timers);
        },
        1.0,
    );
    runner.sync_and_update();
    let (resting, steps) = (RestingScroll::default(), Rc::new(Cell::new(0)));
    let owned = OWNED.get().expect("the owner's timers");
    let counted = steps.clone();
    let at = CursorPoint::new(3.0, 4.0);
    runner.run_in(|| {
        resting.hovered(owned, at, move |rests| {
            assert_eq!(rests, at);
            counted.set(counted.get() + 1);
        });
    });
    let tick = |runner: &mut freya_testing::TestingRunner| {
        let due: Vec<_> = queue.borrow_mut().drain(..).collect();
        for (_, callback) in due {
            runner.run_in(|| callback());
        }
    };
    std::thread::sleep(Duration::from_millis(DRAG.autoscroll_tick_ms as u64 + 10));
    tick(&mut runner);
    assert_eq!(steps.get(), 1);
    resting.stop();
    std::thread::sleep(Duration::from_millis(DRAG.autoscroll_tick_ms as u64 + 10));
    tick(&mut runner);
    tick(&mut runner);
    assert_eq!(steps.get(), 1);
}
