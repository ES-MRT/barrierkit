use std::time::Duration;

use freya_testing::TestingRunner;

use super::*;
use crate::animation::with_animation;

const SPRING: Animation = Animation::Spring {
    duration_ms: 500,
    bounce: 0.0,
};

fn data(value: f64, top: f64) -> Data {
    Data {
        series: vec![Series::new("a", vec![value])],
        domain: (0.0, top),
        ticks: vec![(0.0, 1.0), (top, 1.0)],
    }
}

fn change(start: Instant, from: Data, to: Data) -> Change {
    Change {
        start,
        animation: SPRING,
        from,
        to,
    }
}

#[test]
fn data_that_change_midway_go_on_from_what_is_drawn_at_the_same_speed() {
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let (first, second, third) = (data(20.0, 100.0), data(80.0, 200.0), data(50.0, 60.0));
    let mut changes = vec![change(start, first, second.clone())];
    let shown = |target: &Data, changes: &[Change], ms| {
        let data = blended(target, changes, at(ms));
        (data.value(0, 0), data.domain.1)
    };
    let before = shown(&second, &changes, 99);
    let turn = shown(&second, &changes, 100);
    changes.push(change(at(100), second, third.clone()));
    let same = shown(&third, &changes, 100);
    assert!((same.0 - turn.0).abs() < 1e-9 && (same.1 - turn.1).abs() < 1e-9);
    let after = shown(&third, &changes, 101);
    assert!((after.0 - turn.0) > 0.5 * (turn.0 - before.0));
    assert!((after.1 - turn.1) > 0.5 * (turn.1 - before.1));
    assert_eq!(shown(&third, &changes, 5000), (50.0, 60.0));
}

// The marks at 25, 100 and the top of a bar that goes from 20 to 80, 465 ms into a linear second in Swift Charts on macOS 27.3.
#[test]
fn axis_marks_fade_as_they_move_in_a_straight_line_from_one_scale_to_the_other() {
    let start = Instant::now();
    let scale = |value: f64, ticks: [f64; 4]| Data {
        ticks: ticks.map(|tick| (tick, 1.0)).to_vec(),
        ..data(value, ticks[3])
    };
    let first = scale(20.0, [0.0, 25.0, 50.0, 75.0]);
    let second = scale(80.0, [0.0, 50.0, 100.0, 200.0]);
    let changes = [Change {
        animation: Animation::Custom {
            duration_ms: 1000,
            curve: std::convert::identity,
        },
        ..change(start, first, second.clone())
    }];
    let shown = blended(&second, &changes, start + Duration::from_millis(465));
    let place = |value: f64| value / shown.domain.1;
    for (tick, at, opacity) in [
        (0.0, 0.0, 1.0),
        (25.0, 0.237, 0.535),
        (50.0, 0.473, 1.0),
        (75.0, 0.710, 0.535),
        (100.0, 0.946, 0.465),
    ] {
        assert!((place(tick) - at).abs() < 0.01, "{tick} {}", place(tick));
        assert!((shown.shows(tick) - opacity).abs() < 0.01, "{tick}");
    }
    let done = blended(&second, &changes, start + Duration::from_secs(2));
    assert_eq!(done.ticks, second.ticks);
}

#[test]
fn new_points_grow_from_zero() {
    let start = Instant::now();
    let grown = Data {
        series: vec![Series::new("a", vec![20.0, 8.0])],
        ..data(20.0, 100.0)
    };
    let changes = [change(start, data(20.0, 100.0), grown.clone())];
    assert_eq!(
        blended(&grown, &changes, start).series[0].values,
        [20.0, 0.0]
    );
}

#[test]
fn data_move_only_inside_with_animation() {
    fn app(seen: Rc<RefCell<Vec<f64>>>, value: State<f64>) -> impl IntoElement {
        let shown = use_animated_data(data(*value.read(), 100.0), Animation::None);
        seen.borrow_mut().push(shown.value(0, 0));
        rect()
    }
    let seen = Rc::new(RefCell::new(Vec::new()));
    let shown = seen.clone();
    let (mut runner, mut value) = TestingRunner::new(
        move || app(shown.clone(), use_consume()),
        (100.0, 100.0).into(),
        |runner| {
            let still = crate::theme::resolved_with(|config| config.reduced_motion = false);
            runner.provide_root_context(|| State::create(still));
            runner.provide_root_context(|| State::create(0.0f64))
        },
        1.0,
    );
    runner.sync_and_update();
    value.set(40.0);
    runner.poll_n(Duration::from_millis(5), 10);
    assert!(
        seen.borrow()
            .iter()
            .all(|value| [0.0, 40.0].contains(value))
    );
    with_animation(Animation::Ease { duration_ms: 400 }, || value.set(90.0));
    runner.poll_n(Duration::from_millis(5), 100);
    assert!(
        seen.borrow()
            .iter()
            .any(|value| (40.1..89.9).contains(value))
    );
    assert_eq!(seen.borrow().last(), Some(&90.0));
}
