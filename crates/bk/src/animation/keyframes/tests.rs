use std::time::Duration;

use freya_testing::TestingRunner;

use super::*;

#[test]
fn springs_after_springs_keep_their_speed() {
    // From SwiftUI's own `KeyframeTimeline`.
    let spring = Spring::new(0.3, 0.4);
    let track = KeyframeTrack::new(
        0.0,
        [
            Keyframe::Spring(1.0, 0.1, spring),
            Keyframe::Spring(2.0, 0.4, spring),
        ],
    );
    assert!((track.duration() - 0.5).abs() < 1e-9);
    for (time, value) in [
        (0.05, 0.3456826),
        (0.1, 0.8174620),
        (0.2, 1.9093255),
        (0.3, 2.1011837),
        (0.5, 1.9917250),
        (9.0, 1.9917250),
    ] {
        assert!((track.value(time) - value).abs() < 1e-4, "{time}");
    }
}

#[test]
fn a_line_starts_where_the_value_is() {
    let track = KeyframeTrack::new(
        0.0,
        [
            Keyframe::Move(4.0),
            Keyframe::Linear(2.0, 1.0, UnitCurve::Linear),
            Keyframe::Linear(3.0, 0.0, UnitCurve::Linear),
            Keyframe::Linear(0.0, 1.0, UnitCurve::EaseInOut),
        ],
    );
    assert_eq!(track.value(0.0), 4.0);
    assert_eq!(track.value(0.5), 3.0);
    assert!((track.value(1.5) - 1.5).abs() < 1e-3);
    assert_eq!(track.value(2.5), 0.0);
}

#[test]
fn it_plays_once_after_each_change_of_the_trigger() {
    fn app(seen: Rc<RefCell<Vec<f64>>>, trigger: State<u32>) -> impl IntoElement {
        let [value] = use_keyframe_animator([0.0], *trigger.read(), || {
            KeyframeTimeline::new([KeyframeTrack::new(
                0.0,
                [
                    Keyframe::Move(1.0),
                    Keyframe::Linear(2.0, 0.5, UnitCurve::Linear),
                ],
            )])
        });
        seen.borrow_mut().push(value);
        rect()
    }
    let seen = Rc::new(RefCell::new(Vec::new()));
    let shown = seen.clone();
    let (mut runner, mut trigger) = TestingRunner::new(
        move || app(shown.clone(), use_consume()),
        (100.0, 100.0).into(),
        |runner| runner.provide_root_context(|| State::create(0u32)),
        1.0,
    );
    runner.sync_and_update();
    assert!(seen.borrow().iter().all(|value| *value == 0.0));
    trigger.set(1);
    runner.poll_n(Duration::from_millis(5), 120);
    runner.sync_and_update();
    assert!(seen.borrow().iter().any(|value| (1.0..2.0).contains(value)));
    assert_eq!(seen.borrow().last(), Some(&0.0));
}
