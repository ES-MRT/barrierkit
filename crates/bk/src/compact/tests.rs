use freya_testing::{TestingRunner, prelude::*};
use torin::prelude::{Area, Size2D};

use crate::buttons::MenuButton;
use crate::menu::MenuItem;
use crate::prelude::*;

// Back and Forward start off and turn on after the first navigation, as the window's history grows.
fn history_button() -> impl IntoElement {
    let mut enabled = use_state(|| false);
    use_side_effect(move || enabled.set(true));
    IconButton::new(Symbol::ChevronLeft, "Back")
        .disabled(!*enabled.read())
        .menu(vec![MenuItem::action("page", "Page")], |_: String| {})
}

// Finder's search: a press opens the circle, typing shows the suggestions, a token then fills the field.
fn search_with_suggestions() -> impl IntoElement {
    let (mut presented, mut value) = (use_state(|| false), use_state(String::new));
    let mut tokens = use_state(Vec::<String>::new);
    use_side_effect(move || {
        if !*presented.read() {
            presented.set(true);
        } else if value.read().is_empty() {
            value.set("fxq".into());
        } else if tokens.read().is_empty() {
            tokens.set(vec!["Kind".into()]);
        }
    });
    super::ToolbarSearch::new(value, "Search")
        .collapsed(true)
        .is_presented(presented)
        .tokens(tokens)
        .search_suggestions(
            vec![("Filenames".into(), vec![("name".into(), "Name".into())])],
            |_: String| {},
        )
}

#[test]
fn the_toolbar_search_opens_and_types_without_changing_its_hooks() {
    let (mut window, _) = TestingRunner::new(
        search_with_suggestions,
        Size2D::new(400.0, 100.0),
        |_| {},
        1.0,
    );
    for _ in 0..6 {
        window.sync_and_update();
    }
}

// The box of a bar's open or collapsed search; the glass lies a HAIRLINE inside it.
fn search_box(style: WindowToolbarStyle, collapsed: bool) -> (f32, f32) {
    let (mut window, area) = TestingRunner::new(
        move || {
            super::use_toolbar_items(Some(style));
            let value = use_state(String::new);
            let mut area = use_consume::<State<Area>>();
            rect()
                .on_sized(move |event: Event<SizedEventData>| area.set(event.area))
                .child(super::ToolbarSearch::new(value, "Search").collapsed(collapsed))
        },
        Size2D::new(600.0, 100.0),
        |runner| runner.provide_root_context(|| State::create(Area::default())),
        1.0,
    );
    window.sync_and_update();
    let area = *area.peek();
    (area.width(), area.height())
}

#[test]
fn the_toolbar_search_is_as_high_as_the_bars_items_and_opens_from_its_circle() {
    for (style, glass) in [
        (WindowToolbarStyle::Unified, 36.0),
        (WindowToolbarStyle::UnifiedCompact, 24.0),
        (WindowToolbarStyle::Expanded, 28.0),
    ] {
        let height = glass + 2.0 * ctdesign::HAIRLINE;
        assert_eq!(search_box(style, false).1, height, "{style:?}");
        assert_eq!(search_box(style, true).1, height, "{style:?}");
    }
    let circle = search_box(WindowToolbarStyle::UnifiedCompact, true);
    assert_eq!(circle.0, circle.1);
}

fn compact_group_width(count: usize) -> f32 {
    let (mut window, area) = TestingRunner::new(
        move || {
            super::use_toolbar_items(Some(WindowToolbarStyle::UnifiedCompact));
            let mut area = use_consume::<State<Area>>();
            rect()
                .on_sized(move |event: Event<SizedEventData>| area.set(event.area))
                .child(ToolGroup::new().children(
                    (0..count).map(|_| IconButton::new(Symbol::Plus, "Add").into_element()),
                ))
        },
        Size2D::new(600.0, 100.0),
        |runner| runner.provide_root_context(|| State::create(Area::default())),
        1.0,
    );
    window.sync_and_update();
    area.peek().width()
}

#[test]
fn a_compact_bars_group_reaches_past_its_slots_and_draws_no_divider() {
    assert_eq!(compact_group_width(1), 26.0);
    assert_eq!(compact_group_width(2), 2.0 * 36.0 - 3.0);
    assert_eq!(compact_group_width(3), 3.0 * 36.0 - 3.0);
}

// The size of an item alone in a bar, over the window's native glass or without it.
fn item_size(
    style: WindowToolbarStyle,
    glass: bool,
    item: impl Fn() -> Element + 'static,
) -> (f32, f32) {
    let (mut window, area) = TestingRunner::new(
        move || {
            super::use_toolbar_items(Some(style));
            let mut area = use_consume::<State<Area>>();
            rect()
                .on_sized(move |event: Event<SizedEventData>| area.set(event.area))
                .child(item())
        },
        Size2D::new(600.0, 100.0),
        move |runner| {
            runner.provide_root_context(move || crate::platform::backdrop::NativeGlass(glass));
            runner.provide_root_context(|| State::create(Area::default()))
        },
        1.0,
    );
    window.sync_and_update();
    let area = *area.peek();
    (area.width(), area.height())
}

#[test]
fn a_lone_menu_button_is_as_large_as_the_icon_button_of_its_bar() {
    for style in [
        WindowToolbarStyle::Unified,
        WindowToolbarStyle::UnifiedCompact,
        WindowToolbarStyle::Expanded,
    ] {
        let icon = item_size(style, false, || {
            IconButton::new(Symbol::Folder, "Open").into_element()
        });
        let menu = item_size(style, false, || {
            MenuButton::system_image("Open", Symbol::Folder, vec![]).into_element()
        });
        assert_eq!(menu, icon, "{style:?}");
    }
}

#[test]
fn a_button_and_a_segmented_control_take_the_height_of_their_bars_glass() {
    for (style, height) in [
        (WindowToolbarStyle::Unified, 36.0),
        (WindowToolbarStyle::UnifiedCompact, 24.0),
        (WindowToolbarStyle::Expanded, 28.0),
    ] {
        let button = item_size(style, true, || Button::new("Open").into_element());
        let segments = item_size(style, true, || {
            SegmentedControl::new("View", use_state(|| 0))
                .segment("One")
                .segment("Two")
                .into_element()
        });
        assert_eq!((button.1, segments.1), (height, height), "{style:?}");
    }
}

#[test]
fn the_search_fills_its_capsule_and_its_clear_button_sits_half_a_height_from_the_end() {
    for style in [
        WindowToolbarStyle::Unified,
        WindowToolbarStyle::UnifiedCompact,
        WindowToolbarStyle::Expanded,
    ] {
        let (mut window, _) = TestingRunner::new(
            move || {
                super::use_toolbar_items(Some(style));
                let value = use_state(|| "text".to_string());
                rect().child(super::ToolbarSearch::new(value, "Search"))
            },
            Size2D::new(600.0, 100.0),
            |_| {},
            1.0,
        );
        window.sync_and_update();
        window.sync_and_update();
        let clear = ctdesign::SETTINGS.search_clear;
        // The disc is the inner box: the outer one keeps its place and offsets it.
        let discs = window.find_many(|node, _| {
            Some(node.layout().area).filter(|area| (area.width(), area.height()) == (clear, clear))
        });
        let disc = discs.last().expect("the clear button");
        let (width, height) = search_box(style, false);
        assert_eq!(width - disc.center().x, height / 2.0, "{style:?}");
    }
}

#[test]
fn a_button_with_a_menu_turns_on_without_changing_its_hooks() {
    let (mut window, _) =
        TestingRunner::new(history_button, Size2D::new(200.0, 100.0), |_| {}, 1.0);
    window.sync_and_update();
    window.sync_and_update();
    window.sync_and_update();
}

#[test]
fn an_icon_button_can_get_its_menu_after_it_shows() {
    fn button() -> impl IntoElement {
        let mut listed = use_state(|| false);
        use_side_effect(move || listed.set(true));
        let button = IconButton::new(Symbol::ChevronLeft, "Back");
        match *listed.read() {
            true => button.menu(vec![MenuItem::action("page", "Page")], |_: String| {}),
            false => button,
        }
    }
    let mut window = launch_test(button);
    window.sync_and_update();
    window.sync_and_update();
}
