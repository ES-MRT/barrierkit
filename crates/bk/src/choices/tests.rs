use std::cell::Cell;

use freya_testing::TestingRunner;
use torin::prelude::Size2D;

use super::*;
use crate::controls::{Button, SegmentedControl};
use crate::layout::LayoutDirectionScope;
use crate::styles::{StyleScope, TabType, TabViewStyle};
use crate::symbol::Symbol;
use crate::views::tabs::TabView;

type Case = fn(State<usize>, State<Option<usize>>) -> Element;
type Chosen = (State<usize>, State<Option<usize>>);

thread_local! {
    static CASE: Cell<Option<Case>> = const { Cell::new(None) };
    static CHOSEN: Cell<Option<Chosen>> = const { Cell::new(None) };
}

fn app() -> impl IntoElement {
    let one = use_state(|| 1);
    let maybe = use_state(|| None);
    CHOSEN.set(Some((one, maybe)));
    rect()
        .child(CASE.get().expect("a case")(one, maybe))
        .child(Button::new("After"))
}

fn open(case: Case) -> TestingRunner {
    CASE.set(Some(case));
    let (mut window, ()) = TestingRunner::new(app, Size2D::new(600.0, 600.0), |_| {}, 1.0);
    window.sync_and_update();
    window
}

fn press(window: &mut TestingRunner, key: NamedKey) -> Option<String> {
    window.press_key(Key::Named(key));
    window.sync_and_update();
    window.sync_and_update();
    window.run_in(|| {
        let focused = Platform::get().current_window().focused_accessibility_node;
        crate::accessibility::tests::name_of(&focused.peek())
    })
}

fn chosen() -> (usize, Option<usize>) {
    let (one, maybe) = CHOSEN.get().expect("the states");
    (*one.peek(), *maybe.peek())
}

fn tabs(selection: State<usize>, tab_type: TabType) -> Element {
    ["A", "B", "C"]
        .into_iter()
        .fold(TabView::new("Tabs").selection(selection), |tabs, title| {
            tabs.tab(Symbol::Gear, title, rect())
        })
        .style(move |style| TabViewStyle { tab_type, ..style })
        .into_element()
}

#[test]
fn tab_stops_once_in_a_group_and_the_arrows_choose_wrap_and_take_the_focus() {
    const SWATCH: Rgba = ctdesign::GLASS_CONTROL.selected_light;
    let cases: [Case; 7] = [
        |one, _| {
            RadioGroup::new("G", one)
                .option("A")
                .option("B")
                .option("C")
                .into_element()
        },
        |one, _| {
            SegmentedControl::new("G", one)
                .segment("A")
                .segment("B")
                .segment("C")
                .into_element()
        },
        |one, _| {
            ChoiceCards::new("G", one)
                .option("A", rect())
                .option("B", rect())
                .option("C", rect())
                .into_element()
        },
        |one, _| tabs(one, TabType::Toolbar),
        |one, _| tabs(one, TabType::TabBar),
        |one, _| tabs(one, TabType::Top),
        |one, _| tabs(one, TabType::Bottom),
    ];
    for (number, case) in cases.into_iter().enumerate() {
        let mut window = open(case);
        let steps = [
            (NamedKey::Tab, "B", 1),
            (NamedKey::ArrowRight, "C", 2),
            (NamedKey::ArrowDown, "A", 0),
            (NamedKey::ArrowLeft, "C", 2),
            (NamedKey::Tab, "After", 2),
        ];
        for (key, focused, one) in steps {
            let focus = press(&mut window, key);
            assert_eq!(focus.as_deref(), Some(focused), "{number} {key:?}");
            assert_eq!(chosen().0, one, "{number} {key:?}");
        }
    }

    let optional: [Case; 2] = [
        |_, maybe| {
            PalettePicker::new("G", &[("A", SWATCH), ("B", SWATCH)], maybe)
                .multicolor("Many")
                .into_element()
        },
        |_, maybe| {
            IconPicker::new("G", maybe)
                .group("First", [("Many", Image::system(Symbol::Gear))])
                .group("Empty", Vec::<(&str, Image)>::new())
                .group(
                    "Last",
                    ["A", "B"].map(|name| (name, Image::system(Symbol::Gear))),
                )
                .into_element()
        },
    ];
    for (number, case) in optional.into_iter().enumerate() {
        let mut window = open(case);
        let steps = [
            (NamedKey::Tab, "Many", None),
            (NamedKey::ArrowUp, "B", Some(2)),
            (NamedKey::ArrowDown, "Many", Some(0)),
            (NamedKey::Tab, "After", Some(0)),
        ];
        for (key, focused, maybe) in steps {
            let focus = press(&mut window, key);
            assert_eq!(focus.as_deref(), Some(focused), "{number} {key:?}");
            assert_eq!(chosen().1, maybe, "{number} {key:?}");
        }
    }
}

#[test]
fn a_new_choice_draws_again_only_the_options_that_changed() {
    thread_local! {
        static DRAWN: Cell<usize> = const { Cell::new(0) };
        static CHOSEN: Cell<Option<State<usize>>> = const { Cell::new(None) };
    }
    let app = || {
        let chosen = use_state(|| 0usize);
        CHOSEN.set(Some(chosen));
        let options: Vec<_> = (0..50).map(|index| index.to_string()).collect();
        let theme = use_hook(|| {
            Theme::tengen().style(|style: RadioGroupStyle| {
                DRAWN.set(DRAWN.get() + 1);
                style
            })
        });
        let group = RadioGroup::new("Size", chosen);
        StyleScope::new(theme, options.into_iter().fold(group, RadioGroup::option))
    };
    let size = Size2D::new(300.0, 2000.0);
    let (mut window, ()) = TestingRunner::new(app, size, |_| {}, 1.0);
    window.sync_and_update();
    window.sync_and_update();
    DRAWN.set(0);
    window.run_in(|| CHOSEN.get().expect("the choice").set(7));
    window.sync_and_update();
    window.sync_and_update();
    assert_eq!(DRAWN.get(), 3, "the group and the two options");
}

#[test]
fn the_ring_of_a_key_lies_around_the_ring_of_the_chosen_option() {
    let cases: [Case; 3] = [
        |one, _| {
            ChoiceCards::new("G", one)
                .option("A", rect())
                .option("B", rect())
                .into_element()
        },
        |_, maybe| {
            let swatch = ctdesign::GLASS_CONTROL.selected_light;
            PalettePicker::new("G", &[("A", swatch)], maybe).into_element()
        },
        |_, maybe| {
            IconPicker::new("G", maybe)
                .group("First", [("A", Image::system(Symbol::Gear))])
                .into_element()
        },
    ];
    for (number, case) in cases.into_iter().enumerate() {
        let mut window = open(case);
        let (_, mut maybe) = CHOSEN.get().expect("the states");
        window.run_in(|| {
            maybe.set(Some(0));
            let mut mode = Platform::get().current_window().navigation_mode;
            mode.set(NavigationMode::Keyboard);
        });
        press(&mut window, NamedKey::Tab);
        window.poll_n(std::time::Duration::from_millis(5), 120);
        let rings = window.find_many(|node, element| {
            let area = node.layout().area;
            let ringed = element.style().borders.iter().any(|border| {
                border.alignment == BorderAlignment::Outer
                    && border.width.top >= ctdesign::FOCUS_RING.width
            });
            ringed.then_some((area.min_x(), area.max_x()))
        });
        let [chosen, focused] = rings[..] else {
            panic!("{number}: {rings:?}")
        };
        let width = ctdesign::FOCUS_RING.width;
        assert!(focused.0 <= chosen.0 - width, "{number}: {rings:?}");
        assert!(focused.1 >= chosen.1 + width, "{number}: {rings:?}");
    }
}

#[test]
fn a_choice_made_elsewhere_leaves_the_focus_alone() {
    let mut window = open(|one, _| {
        RadioGroup::new("G", one)
            .option("A")
            .option("B")
            .option("C")
            .into_element()
    });
    press(&mut window, NamedKey::Tab);
    press(&mut window, NamedKey::ArrowDown);
    assert_eq!(press(&mut window, NamedKey::Tab).as_deref(), Some("After"));
    window.run_in(|| CHOSEN.get().expect("the states").0.set(0));
    window.sync_and_update();
    assert_eq!(press(&mut window, NamedKey::F5).as_deref(), Some("After"));
}

#[test]
fn the_left_arrow_moves_to_the_left_from_right_to_left_too() {
    let mut window = open(|one, _| {
        let group = RadioGroup::new("G", one)
            .option("A")
            .option("B")
            .option("C");
        LayoutDirectionScope::new(LayoutDirection::RightToLeft, group).into_element()
    });
    press(&mut window, NamedKey::Tab);
    assert_eq!(
        press(&mut window, NamedKey::ArrowLeft).as_deref(),
        Some("C")
    );
    assert_eq!(
        press(&mut window, NamedKey::ArrowDown).as_deref(),
        Some("A")
    );
}
