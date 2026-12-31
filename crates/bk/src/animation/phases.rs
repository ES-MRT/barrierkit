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
mod tests;
