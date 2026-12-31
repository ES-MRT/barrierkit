use freya_core::prelude::*;

use super::{UnitCurve, now, use_reduced_motion};
use crate::app::use_animation_timeline;

/// Where a phase animator is: `progress` of the way from the phase `from` to the phase `to`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AnimatedPhase {
    pub from: usize,
    pub to: usize,
    pub progress: f64,
}

impl AnimatedPhase {
    fn at(time: f64, count: usize, duration: f64, curve: UnitCurve) -> Self {
        let steps = time.max(0.0) / duration.max(f64::EPSILON);
        let (phase, count) = (steps as usize, count.max(1));
        Self {
            from: phase % count,
            to: (phase + 1) % count,
            progress: curve.value(steps.fract() as f32).into(),
        }
    }

    /// A value that is `value(phase)` in each phase.
    pub fn mix(self, value: impl Fn(usize) -> f64) -> f64 {
        let from = value(self.from);
        from + (value(self.to) - from) * self.progress
    }
}

/// SwiftUI's `PhaseAnimator` without a trigger: `count` phases, round and round, `duration` seconds from each to the
/// next. `None` while it is not `active` and under reduced motion.
pub fn use_phase_animator(
    active: bool,
    count: usize,
    duration: f64,
    curve: UnitCurve,
) -> Option<AnimatedPhase> {
    let reduced_motion = *use_reduced_motion().read();
    let active = active && !reduced_motion;
    let start = use_hook(now);
    use_animation_timeline(active);
    active.then(|| {
        AnimatedPhase::at(
            now().duration_since(start).as_secs_f64(),
            count,
            duration,
            curve,
        )
    })
}

#[cfg(test)]
mod tests {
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
}
