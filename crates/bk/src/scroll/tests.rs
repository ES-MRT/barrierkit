use super::*;

use std::cell::Cell;
use std::time::Duration;

use freya_testing::{TestingRunner, prelude::*};
use torin::prelude::{CursorPoint, Size2D};

use crate::prelude::*;

thread_local! {
    static SCROLLED: Cell<f32> = const { Cell::new(0.0) };
    static CONTENT_END: Cell<f32> = const { Cell::new(0.0) };
}

// A sideways scroll view under an inspector 100 pt wide, asked to show its end.
fn under_an_inspector() -> impl IntoElement {
    let shown = use_state(|| ScrollPosition::edge(Edge::Trailing));
    let content = rect()
        .width(Size::px(1000.0))
        .height(Size::px(50.0))
        .on_sized(|event: Event<SizedEventData>| CONTENT_END.set(event.area.max_x()));
    crate::environment::EnvironmentScope::new(
        SafeAreaInsets {
            trailing: 100.0,
            ..SafeAreaInsets::default()
        },
        ScrollView::new()
            .direction(Direction::Horizontal)
            .expanded()
            .scroll_position(shown)
            .child(content),
    )
}

#[test]
fn a_sideways_scroll_view_ends_its_range_at_an_inspector_over_its_trailing_edge() {
    let (mut window, _) =
        TestingRunner::new(under_an_inspector, Size2D::new(400.0, 100.0), |_| {}, 1.0);
    for _ in 0..4 {
        window.sync_and_update();
    }
    assert_eq!(CONTENT_END.get(), 300.0);
}

thread_local! {
    static POSITION: Cell<Option<State<ScrollPosition>>> = const { Cell::new(None) };
}

fn positioned() -> impl IntoElement {
    let position = use_state(ScrollPosition::default);
    POSITION.set(Some(position));
    ScrollView::new()
        .expanded()
        .scroll_position(position)
        .on_scroll_geometry_change(|geometry: ScrollGeometry| {
            SCROLLED.set(geometry.content_offset.1)
        })
        .child(rect().width(Size::fill()).height(Size::px(2000.0)))
}

fn open_positioned() -> (TestingRunner, State<ScrollPosition>) {
    SCROLLED.set(0.0);
    let (mut window, _) = TestingRunner::new(positioned, Size2D::new(1000.0, 600.0), |_| {}, 1.0);
    window.poll_n(Duration::from_millis(5), 10);
    (window, POSITION.get().expect("the position"))
}

fn poll_until(window: &mut TestingRunner, done: impl Fn() -> bool) {
    for _ in 0..2000 {
        if done() {
            return;
        }
        window.poll_n(Duration::from_millis(5), 1);
    }
    panic!("it never happened");
}

#[test]
fn a_scroll_position_set_with_an_animation_does_not_jump_to_its_end() {
    let (mut window, mut position) = open_positioned();
    let slow = Animation::Custom {
        duration_ms: 60_000,
        curve: |time| time,
    };
    window.run_in(|| with_animation(slow, || position.set(ScrollPosition::at(0.0, 600.0))));
    poll_until(&mut window, || SCROLLED.get() > 0.0);
    window.poll(Duration::from_millis(5), Duration::from_millis(300));
    assert!(SCROLLED.get() < 300.0, "{}", SCROLLED.get());
    assert!(!window.run_in(|| position.peek().is_positioned_by_user()));
}

#[test]
fn a_scroll_position_set_with_an_animation_arrives() {
    let (mut window, mut position) = open_positioned();
    let quick = Animation::Ease { duration_ms: 200 };
    window.run_in(|| with_animation(quick, || position.set(ScrollPosition::at(0.0, 600.0))));
    poll_until(&mut window, || SCROLLED.get() == 600.0);
}

#[test]
fn the_first_turn_of_the_wheel_moves_a_view_with_a_scroll_position() {
    let (mut window, position) = open_positioned();
    scroll(&mut window, WheelSource::Line, TouchPhase::Moved, -30.0);
    poll_until(&mut window, || SCROLLED.get() == 30.0);
    assert!(window.run_in(|| position.peek().is_positioned_by_user()));
}

#[test]
fn a_scroll_bar_fades_in_at_its_own_pace_inside_with_animation() {
    crate::animation::set_animation_speed(0.02);
    let (mut window, mut position) = open_positioned();
    let quick = Animation::Ease { duration_ms: 10 };
    window.run_in(|| with_animation(quick, || position.set(ScrollPosition::at(0.0, 600.0))));
    while SCROLLED.get() == 0.0 {
        window.run_in(|| with_animation(quick, || ()));
        window.poll_n(Duration::from_millis(5), 1);
    }
    window.poll(Duration::from_millis(5), Duration::from_millis(1000));
    let style: ScrollViewStyle = window.run_in(|| resolve(&Theme::tengen()));
    let ink = window.find(|node, element| {
        let area = node.layout().area;
        (area.width() == style.thumb_width && area.height() >= style.min_thumb_length)
            .then(|| element.style().background.clone())
    });
    let Some(Fill::Color(ink)) = ink else {
        panic!("no thumb")
    };
    assert!(f32::from(ink.a()) < 128.0 * style.thumb_opacity, "{ink:?}");
}

fn window() -> impl IntoElement {
    let detail = rect()
        .width(Size::fill())
        .height(Size::fill())
        .child(
            ScrollView::new()
                .expanded()
                .on_scroll_geometry_change(|geometry: ScrollGeometry| {
                    SCROLLED.set(geometry.content_offset.1)
                })
                .child(rect().width(Size::fill()).height(Size::px(2000.0))),
        )
        .safe_area_bar(VerticalEdge::Top, Titlebar::new().title("Window"));
    SplitView::new(Sidebar::new(), detail).inspector(rect().expanded(), true)
}

fn scroll(window: &mut TestingRunner, source: WheelSource, phase: TouchPhase, delta_y: f64) {
    scroll_both(window, source, phase, (0.0, delta_y));
}

fn scroll_both(
    window: &mut TestingRunner,
    source: WheelSource,
    phase: TouchPhase,
    delta: (f64, f64),
) {
    window.send_event(PlatformEvent::Wheel {
        name: WheelEventName::Wheel,
        scroll: CursorPoint::from(delta),
        cursor: CursorPoint::from((480.0, 300.0)),
        source,
        phase,
    });
    window.sync_and_update();
    window.sync_and_update();
}

#[test]
fn a_negative_delta_scrolls_content_under_a_toolbar_beside_an_inspector_towards_the_end() {
    let (mut window, _) = TestingRunner::new(window, Size2D::new(1000.0, 600.0), |_| {}, 1.0);
    window.sync_and_update();
    scroll(&mut window, WheelSource::Line, TouchPhase::Moved, -30.0);
    assert_eq!(SCROLLED.get(), 30.0);
    scroll(&mut window, WheelSource::Pixel, TouchPhase::Started, -20.0);
    scroll(&mut window, WheelSource::Pixel, TouchPhase::Moved, -20.0);
    scroll(&mut window, WheelSource::Pixel, TouchPhase::Ended, 0.0);
    assert!(SCROLLED.get() >= 70.0, "{}", SCROLLED.get());
}

thread_local! {
    static OUTER: Cell<Direction> = const { Cell::new(Direction::Vertical) };
    static OFFSETS: Cell<[(f32, f32); 2]> = const { Cell::new([(0.0, 0.0); 2]) };
}

// A view that scrolls one way inside a view that scrolls the other.
fn crossed() -> impl IntoElement {
    let outer = OUTER.get();
    let inner = match outer {
        Direction::Vertical => Direction::Horizontal,
        Direction::Horizontal => Direction::Vertical,
    };
    let view = |place: usize, direction: Direction| {
        ScrollView::new()
            .direction(direction)
            .on_scroll_geometry_change(move |geometry: ScrollGeometry| {
                let mut offsets = OFFSETS.get();
                offsets[place] = geometry.content_offset;
                OFFSETS.set(offsets);
            })
    };
    let long = || {
        rect()
            .width(Size::px(3000.0))
            .height(Size::px(3000.0))
            .into_element()
    };
    view(0, outer).expanded().child(
        rect()
            .width(Size::px(3000.0))
            .height(Size::px(3000.0))
            .child(
                view(1, inner)
                    .width(Size::px(1000.0))
                    .height(Size::px(600.0))
                    .child(long()),
            ),
    )
}

#[test]
fn a_scroll_goes_to_the_view_of_its_axis_for_the_whole_gesture() {
    for (outer, along_inner, along_outer) in [
        (Direction::Vertical, (-20.0, 0.0), (0.0, -20.0)),
        (Direction::Horizontal, (0.0, -20.0), (-20.0, 0.0)),
    ] {
        OUTER.set(outer);
        OFFSETS.set([(0.0, 0.0); 2]);
        let (mut window, _) = TestingRunner::new(crossed, Size2D::new(1000.0, 600.0), |_| {}, 1.0);
        window.sync_and_update();
        let moved = |place: usize| {
            let (x, y) = OFFSETS.get()[place];
            x + y
        };
        // The fingers rest, start along the outer view and stray along the inner one.
        let mut gesture = |phase, delta| {
            scroll_both(&mut window, WheelSource::Pixel, phase, delta);
        };
        gesture(TouchPhase::Started, (0.0, 0.0));
        gesture(TouchPhase::Moved, along_outer);
        gesture(TouchPhase::Moved, along_inner);
        gesture(TouchPhase::Moved, along_outer);
        gesture(TouchPhase::Ended, (0.0, 0.0));
        assert!(moved(0) >= 40.0, "{outer:?} {:?}", OFFSETS.get());
        assert_eq!(moved(1), 0.0, "{outer:?} {:?}", OFFSETS.get());

        OFFSETS.set([(0.0, 0.0); 2]);
        gesture(TouchPhase::Started, along_inner);
        gesture(TouchPhase::Moved, along_inner);
        gesture(TouchPhase::Ended, (0.0, 0.0));
        assert_eq!(moved(0), 0.0, "{outer:?} {:?}", OFFSETS.get());
        assert!(moved(1) >= 40.0, "{outer:?} {:?}", OFFSETS.get());
    }
}

mod accessibility {
    use std::cell::Cell;

    use accesskit::{Action, ActionRequest, NodeId, Role, TreeId, TreeUpdate};
    use freya_testing::{TestingRunner, prelude::*};
    use torin::prelude::Size2D;

    use crate::prelude::*;
    use crate::views::collection::CollectionView;

    thread_local! {
        static PRESSED: Cell<u32> = const { Cell::new(0) };
        static LABEL: Cell<Option<State<&'static str>>> = const { Cell::new(None) };
        static SELECTION: Cell<Option<State<Vec<usize>>>> = const { Cell::new(None) };
    }

    // What a screen reader's press reaches: the bridge hands each request to Freya's accessibility tree.
    fn click(window: &mut TestingRunner, node: NodeId) {
        window.send_accessibility_action(ActionRequest {
            action: Action::Click,
            target_tree: TreeId::ROOT,
            target_node: node,
            data: None,
        });
        window.sync_and_update();
        window.sync_and_update();
    }

    fn node(update: &TreeUpdate, role: Role, label: &str) -> NodeId {
        update
            .nodes
            .iter()
            .find(|(_, node)| node.role() == role && node.label() == Some(label))
            .map(|(id, _)| *id)
            .unwrap_or_else(|| panic!("no {role:?} {label}"))
    }

    fn button_in_scroll_view() -> impl IntoElement {
        let label = use_state(|| "Go");
        LABEL.set(Some(label));
        ScrollView::new()
            .expanded()
            .child(Button::new(*label.read()).on_press(|_| PRESSED.set(PRESSED.get() + 1)))
    }

    #[test]
    fn a_button_inside_a_scroll_view_takes_an_accessibility_press() {
        let (mut window, _) = TestingRunner::new(
            button_in_scroll_view,
            Size2D::new(300.0, 200.0),
            |_| {},
            1.0,
        );
        window.sync_and_update();
        let mut label = LABEL.get().expect("the button's label");
        // A new label redraws the button, so the update names it.
        window.run_in(|| label.set("Open"));
        let update = window.sync_and_update();
        click(&mut window, node(&update, Role::Button, "Open"));
        assert_eq!(PRESSED.get(), 1);
    }

    fn grid() -> impl IntoElement {
        let selection = use_state(Vec::<usize>::new);
        SELECTION.set(Some(selection));
        CollectionView::new("Items")
            .items(["a", "b"])
            .icons(|_| Image::system(Symbol::Folder))
            .selection(selection)
    }

    #[test]
    fn a_collection_item_takes_an_accessibility_press_as_a_click() {
        let (mut window, _) = TestingRunner::new(grid, Size2D::new(600.0, 400.0), |_| {}, 1.0);
        window.sync_and_update();
        let mut selection = SELECTION.get().expect("the grid's selection");
        // A change of selection redraws every item, so the update names them.
        window.run_in(|| selection.set(vec![0, 1]));
        let update = window.sync_and_update();
        let b = node(&update, Role::ListItem, "b");
        window.run_in(|| selection.set(Vec::new()));
        window.sync_and_update();
        click(&mut window, b);
        assert_eq!(window.run_in(|| selection.peek().clone()), vec![1]);
    }

    thread_local!(static ON: Cell<Option<State<bool>>> = const { Cell::new(None) });

    #[test]
    fn a_switch_takes_an_accessibility_press_once() {
        let (mut window, _) = TestingRunner::new(
            || {
                let on = use_state(|| false);
                ON.set(Some(on));
                Switch::new("Wi-Fi", on)
            },
            Size2D::new(300.0, 200.0),
            |_| {},
            1.0,
        );
        window.sync_and_update();
        let mut on = ON.get().expect("the switch's state");
        // A change of state redraws the switch, so the update names it.
        window.run_in(|| on.set(true));
        let update = window.sync_and_update();
        click(&mut window, node(&update, Role::Switch, "Wi-Fi"));
        assert!(!window.run_in(|| *on.peek()));
    }
}
