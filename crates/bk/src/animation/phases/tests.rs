use std::time::Duration;

use freya_testing::TestingRunner;

use super::*;

#[test]
fn it_starts_and_stops_between_other_hooks() {
    fn app(active: State<bool>) -> impl IntoElement {
        let phase = use_phase_animator(*active.read(), 3, 0.34, UnitCurve::EaseInOut);
        let after = use_hook(|| 7);
        assert_eq!((phase.is_some(), after), (*active.read(), 7));
        rect()
    }
    let (mut runner, mut active) = TestingRunner::new(
        || app(use_consume()),
        (100.0, 100.0).into(),
        |runner| runner.provide_root_context(|| State::create(true)),
        1.0,
    );
    for is_active in [false, true, false] {
        runner.sync_and_update();
        active.set(is_active);
        runner.poll_n(Duration::from_millis(5), 4);
    }
}

#[test]
fn phases_go_round() {
    let at = |time| AnimatedPhase::at(time, 3, 0.34, UnitCurve::EaseInOut);
    assert_eq!((at(0.0).from, at(0.0).to), (0, 1));
    assert_eq!((at(0.8).from, at(0.8).to), (2, 0));
    let half = at(0.17).mix(|phase| if phase == 1 { 1.0 } else { 0.0 });
    assert!((half - 0.5).abs() < 1e-3);
    assert_eq!(AnimatedPhase::at(1.0, 0, 0.0, UnitCurve::Linear).to, 0);
}
