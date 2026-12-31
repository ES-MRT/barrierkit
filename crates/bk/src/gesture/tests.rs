use freya_testing::TestingRunner;
use torin::prelude::{Position, Size, Size2D};

use super::*;
use crate::modifiers::{EnvironmentModifiers, ViewModifiers};

thread_local! {
    static HEARD: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

fn heard() -> Vec<String> {
    HEARD.with(|heard| std::mem::take(&mut *heard.borrow_mut()))
}

fn say(text: String) {
    HEARD.with(|heard| heard.borrow_mut().push(text));
}

fn hover(phase: HoverPhase) {
    say(format!("{phase:?}"));
}

fn drag() -> DragGesture {
    DragGesture::new()
        .minimum_distance(0.0)
        .on_changed(|drag: DragValue| say(format!("drag {:?}", drag.location)))
        .on_ended(|drag: DragValue| say(format!("end {:?}", drag.translation)))
}

fn square() -> Rect {
    rect().width(Size::px(50.0)).height(Size::px(50.0))
}

#[test]
fn a_drag_of_no_distance_begins_at_the_press_and_stops_the_hover() {
    let hover_last: fn() -> Rect = || square().gesture(drag()).on_continuous_hover(hover);
    let hover_first: fn() -> Rect = || square().on_continuous_hover(hover).gesture(drag());
    for view in [hover_last, hover_first] {
        let (mut window, ()) = TestingRunner::new(view, Size2D::new(200.0, 100.0), |_| {}, 1.0);
        window.sync_and_update();
        window.move_cursor((10.0, 10.0));
        assert_eq!(heard(), ["Active((10.0, 10.0))"]);
        window.press_cursor((10.0, 10.0));
        assert_eq!(heard(), ["drag (10.0, 10.0)"]);
        window.move_cursor((90.0, 20.0));
        assert_eq!(heard(), ["drag (90.0, 20.0)"]);
        window.release_cursor((90.0, 20.0));
        assert_eq!(heard(), ["drag (90.0, 20.0)", "end (80.0, 10.0)", "Ended"]);
    }
}

fn shown(view: fn() -> Rect) -> TestingRunner {
    let (mut window, ()) = TestingRunner::new(view, Size2D::new(200.0, 100.0), |_| {}, 1.0);
    window.sync_and_update();
    window
}

fn tap(name: &'static str) -> TapGesture {
    TapGesture::new().on_ended(move |_| say(name.to_owned()))
}

#[test]
fn of_two_gestures_on_a_view_the_first_that_can_begin_wins() {
    let mut window = shown(|| {
        let drag = DragGesture::new().on_ended(|_| say("drag".to_owned()));
        square()
            .gesture(tap("tap"))
            .gesture(tap("late"))
            .gesture(drag)
    });
    window.click_cursor((10.0, 10.0));
    assert_eq!(heard(), ["tap"]);
    window.press_cursor((10.0, 10.0));
    window.move_cursor((40.0, 10.0));
    window.release_cursor((40.0, 10.0));
    assert_eq!(heard(), ["drag"]);
}

#[test]
fn a_pinch_does_not_hold_the_gestures_of_one_finger_back() {
    for view in [
        (|| square().gesture(MagnifyGesture::new()).gesture(tap("tap"))) as fn() -> Rect,
        || {
            square()
                .gesture(tap("tap"))
                .child(square().high_priority_gesture(MagnifyGesture::new()))
        },
    ] {
        shown(view).click_cursor((10.0, 10.0));
        assert_eq!(heard(), ["tap"]);
    }
}

#[test]
fn a_disabled_view_begins_no_gesture() {
    #[derive(PartialEq)]
    struct Tapped;
    impl Component for Tapped {
        fn render(&self) -> impl IntoElement {
            square().gesture(tap("tap"))
        }
    }
    for (disabled, taps) in [(true, 0), (false, 1)] {
        let view = move || Tapped.disabled(disabled);
        let (mut window, ()) = TestingRunner::new(view, Size2D::new(200.0, 100.0), |_| {}, 1.0);
        window.sync_and_update();
        window.click_cursor((10.0, 10.0));
        assert_eq!(heard().len(), taps);
    }
}

#[test]
fn two_clicks_far_apart_are_not_a_double_tap() {
    let ends = |second: Point| {
        let mut double = TapRecognizer::new(2);
        let mut time = 0.0;
        let mut last = Step::Idle;
        for (phase, at) in [
            (Phase::Down, (0.0, 0.0)),
            (Phase::Up, (0.0, 0.0)),
            (Phase::Down, second),
            (Phase::Up, second),
        ] {
            last = double.feed(Input {
                id: 0,
                phase,
                at,
                time,
            });
            time += 20.0;
        }
        matches!(last, Step::Ended(_))
    };
    assert!(ends((2.0, 0.0)));
    assert!(!ends((GESTURE.tap_distance + 1.0, 0.0)));
}

#[test]
fn a_drag_keeps_its_start_when_its_view_moves_away_and_the_pointer_comes_back_over_it() {
    let lagging = || {
        let mut left = use_state(|| 0.0);
        let follow = drag().on_changed(move |drag: DragValue| left.set(drag.translation.0 / 2.0));
        let place = Position::new_absolute().left(*left.read());
        rect().child(square().position(place).gesture(follow))
    };
    let (mut window, _) = TestingRunner::new(lagging, Size2D::new(200.0, 100.0), |_| {}, 1.0);
    window.sync_and_update();
    window.press_cursor((10.0, 10.0));
    window.move_cursor((110.0, 10.0));
    window.move_cursor((70.0, 10.0));
    window.move_cursor((10.0, 10.0));
    window.release_cursor((10.0, 10.0));
    let heard = heard();
    let pointer = [10, 110, 70, 10, 10].map(|x| format!("drag ({x}.0, 10.0)"));
    assert_eq!(heard[..5], pointer);
    assert_eq!(heard[5], "end (0.0, 0.0)");
}

#[test]
fn a_touches_only_drag_fails_on_a_mouse_down_and_begins_under_a_finger() {
    let input = |id, phase, x| Input {
        id,
        phase,
        at: (x, 0.0),
        time: 0.0,
    };
    let mut drag = DragRecognizer::new(10.0).touches_only(true);
    assert_eq!(drag.feed(input(0, Phase::Down, 0.0)), Step::Failed);
    assert_eq!(drag.feed(input(1, Phase::Down, 0.0)), Step::Idle);
    assert!(matches!(
        drag.feed(input(1, Phase::Move, 20.0)),
        Step::Began(_)
    ));
    assert_eq!(drag.feed(input(1, Phase::Cancel, 20.0)), Step::Cancelled);
}
