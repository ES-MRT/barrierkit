use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

use freya_core::prelude::*;

use super::{Spring, UnitCurve, now, use_reduced_motion};
use crate::app::use_animation_timeline;

/// One step of a [`KeyframeTrack`]. Times are in seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Keyframe {
    /// SwiftUI's `MoveKeyframe(to)`: there at once.
    Move(f64),
    /// SwiftUI's `LinearKeyframe(to, duration:, timingCurve:)`.
    Linear(f64, f64, UnitCurve),
    /// SwiftUI's `SpringKeyframe(to, duration:, spring:)`. It starts at the speed the value has, and ends where the
    /// spring is by then.
    Spring(f64, f64, Spring),
}

impl Keyframe {
    fn duration(&self) -> f64 {
        match self {
            Self::Move(_) => 0.0,
            Self::Linear(_, duration, _) | Self::Spring(_, duration, _) => *duration,
        }
    }
}

/// SwiftUI's `KeyframeTrack`: a value and the keyframes it goes through.
#[derive(Clone, Debug, PartialEq)]
pub struct KeyframeTrack {
    initial: f64,
    keyframes: Vec<Keyframe>,
}

impl KeyframeTrack {
    pub fn new(initial: f64, keyframes: impl IntoIterator<Item = Keyframe>) -> Self {
        Self {
            initial,
            keyframes: keyframes.into_iter().collect(),
        }
    }

    pub fn duration(&self) -> f64 {
        self.keyframes.iter().map(Keyframe::duration).sum()
    }

    /// The value at `time`. The last one stays.
    pub fn value(&self, time: f64) -> f64 {
        let (mut value, mut velocity, mut left) = (self.initial, 0.0, time.max(0.0));
        for keyframe in &self.keyframes {
            let duration = keyframe.duration();
            match *keyframe {
                Keyframe::Linear(to, _, curve) if left < duration => {
                    let progress = curve.value((left / duration) as f32);
                    return value + (to - value) * f64::from(progress);
                }
                Keyframe::Move(to) | Keyframe::Linear(to, ..) => (value, velocity) = (to, 0.0),
                Keyframe::Spring(to, _, spring) => {
                    spring.update(&mut value, &mut velocity, to, left.min(duration));
                }
            }
            left -= duration;
            if left < 0.0 {
                break;
            }
        }
        value
    }
}

/// SwiftUI's `KeyframeTimeline`: the tracks of `N` values that play together.
#[derive(Clone, Debug, PartialEq)]
pub struct KeyframeTimeline<const N: usize>([KeyframeTrack; N]);

impl<const N: usize> KeyframeTimeline<N> {
    pub fn new(tracks: [KeyframeTrack; N]) -> Self {
        Self(tracks)
    }

    pub fn duration(&self) -> f64 {
        self.0
            .iter()
            .map(KeyframeTrack::duration)
            .fold(0.0, f64::max)
    }

    pub fn value(&self, time: f64) -> [f64; N] {
        std::array::from_fn(|track| self.0[track].value(time))
    }
}

/// SwiftUI's `keyframeAnimator(initialValue:trigger:)`: `initial`, and the values of `keyframes` while they play after
/// each change of `trigger`. Under reduced motion it stays at `initial`.
pub fn use_keyframe_animator<T: Clone + PartialEq + 'static, const N: usize>(
    initial: [f64; N],
    trigger: T,
    keyframes: impl FnOnce() -> KeyframeTimeline<N>,
) -> [f64; N] {
    let reduced_motion = *use_reduced_motion().read();
    let last = use_hook(|| Rc::new(RefCell::new((trigger.clone(), None::<Instant>))));
    let mut last = last.borrow_mut();
    if last.0 != trigger {
        *last = (trigger, Some(now()));
    }
    let playing = last.1.filter(|_| !reduced_motion).and_then(|started| {
        let (timeline, time) = (keyframes(), now().duration_since(started).as_secs_f64());
        (time < timeline.duration()).then(|| timeline.value(time))
    });
    if playing.is_none() {
        last.1 = None;
    }
    use_animation_timeline(playing.is_some());
    playing.unwrap_or(initial)
}

#[cfg(test)]
mod tests;
