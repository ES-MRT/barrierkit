use std::f64::consts::PI;

/// SwiftUI's `Spring`: a damped spring whose value is a pure function of time. Times are in seconds.
///
/// Its fields make any spring, also an overdamped one, as `Spring(mass:stiffness:damping:allowOverDamping: true)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    pub mass: f64,
    pub stiffness: f64,
    pub damping: f64,
}

/// SwiftUI's `Spring()`: 0.5 s without bounce.
impl Default for Spring {
    fn default() -> Self {
        Self::new(0.5, 0.0)
    }
}

impl Spring {
    /// `duration` is the period `2π / ω0`. `bounce` is 0 for none, up to 1; under 0 the spring is slower to arrive.
    pub const fn new(duration: f64, bounce: f64) -> Self {
        let omega = 2.0 * PI / duration.max(f64::EPSILON);
        let ratio = match bounce {
            ..0.0 => 1.0 / (1.0 + bounce.max(-0.999)),
            _ => 1.0 - bounce.min(1.0),
        };
        Self {
            mass: 1.0,
            stiffness: omega * omega,
            damping: 2.0 * ratio * omega,
        }
    }

    /// The value at `time`, from 0 toward `target`.
    pub fn value(&self, target: f64, initial_velocity: f64, time: f64) -> f64 {
        target + self.motion(-target, initial_velocity, time).0
    }

    /// The speed at `time`, from 0 toward `target`.
    pub fn velocity(&self, target: f64, initial_velocity: f64, time: f64) -> f64 {
        self.motion(-target, initial_velocity, time).1
    }

    /// Moves `value` and `velocity` on by `delta`. The solution is exact, so it does not depend on the frame rate.
    pub fn update(&self, value: &mut f64, velocity: &mut f64, target: f64, delta: f64) {
        let (offset, speed) = self.motion(*value - target, *velocity, delta);
        (*value, *velocity) = (target + offset, speed);
    }

    /// When the value stays within `epsilon` of `target`, at SwiftUI's own times; infinite for a spring that never rests.
    pub fn settling_duration(&self, target: f64, initial_velocity: f64, epsilon: f64) -> f64 {
        let (decay, square) = self.decay();
        if decay <= 0.0 {
            return f64::INFINITY;
        }
        // Measured: a bouncing spring settles with its envelope, any other at the first tenth of a second where it is
        // close enough, looked for in the first 100 seconds.
        if square < 0.0 {
            let reach = target.abs() + (initial_velocity - decay * target).abs();
            return (reach / epsilon).ln().max(0.0) / decay;
        }
        (1..=1002)
            .map(|tenth| f64::from(tenth) * 0.1)
            .find(|time| (self.value(target, initial_velocity, *time) - target).abs() < epsilon)
            .unwrap_or(f64::INFINITY)
    }

    // How fast the motion fades, and the square of its other rate: under 0 it swings.
    fn decay(&self) -> (f64, f64) {
        // A mass of 0 would divide by zero.
        let mass = self.mass.max(0.001);
        let decay = self.damping / (2.0 * mass);
        (decay, decay * decay - self.stiffness / mass)
    }

    /// The offset from the target and its speed after `time`.
    pub(super) fn motion(&self, offset: f64, speed: f64, time: f64) -> (f64, f64) {
        let (decay, square) = self.decay();
        let push = speed + decay * offset;
        // A critical spring made from a duration misses 0 by a rounding error.
        if square.abs() <= 1e-9 * decay * decay {
            let fade = (-decay * time).exp();
            let now = fade * (offset + push * time);
            return (now, fade * push - decay * now);
        }
        if square < 0.0 {
            let frequency = (-square).sqrt();
            let sine = push / frequency;
            let (sin, cos) = (frequency * time).sin_cos();
            let fade = (-decay * time).exp();
            let now = fade * (offset * cos + sine * sin);
            return (
                now,
                fade * frequency * (sine * cos - offset * sin) - decay * now,
            );
        }
        let root = square.sqrt();
        let (slow, fast) = (root - decay, -root - decay);
        let slow_part = (speed - fast * offset) / (slow - fast);
        let slow_now = slow_part * (slow * time).exp();
        let fast_now = (offset - slow_part) * (fast * time).exp();
        (slow_now + fast_now, slow * slow_now + fast * fast_now)
    }
}

/// SwiftUI's `UnitCurve`: how far a change is at a part of its time, both from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum UnitCurve {
    Linear,
    EaseIn,
    EaseOut,
    EaseInOut,
    CircularEaseIn,
    CircularEaseOut,
    CircularEaseInOut,
    /// `.bezier(startControlPoint:endControlPoint:)`.
    Bezier {
        start: (f32, f32),
        end: (f32, f32),
    },
}

impl UnitCurve {
    /// The value at `progress`, which is kept between 0 and 1.
    pub fn value(self, progress: f32) -> f32 {
        let progress = progress.clamp(0.0, 1.0);
        let circle = |at: f32| 1.0 - (1.0 - at * at).sqrt();
        match self {
            Self::Linear => progress,
            Self::EaseIn => ctdesign::cubic_bezier(0.42, 0.0, 1.0, 1.0, progress),
            Self::EaseOut => ctdesign::ease_out_appkit(progress),
            Self::EaseInOut => ctdesign::ease_in_ease_out(progress),
            Self::CircularEaseIn => circle(progress),
            Self::CircularEaseOut => 1.0 - circle(1.0 - progress),
            Self::CircularEaseInOut if progress < 0.5 => circle(progress * 2.0) / 2.0,
            Self::CircularEaseInOut => 1.0 - circle(2.0 - progress * 2.0) / 2.0,
            Self::Bezier { start, end } => {
                ctdesign::cubic_bezier(start.0, start.1, end.0, end.1, progress)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The expected numbers were printed by SwiftUI's `Spring` and `UnitCurve` on macOS 27.

    const SPRING: Spring = Spring {
        mass: 1.0,
        stiffness: 100.0,
        damping: 10.0,
    };

    #[track_caller]
    fn near(value: f64, expected: f64) {
        assert!((value - expected).abs() < 1e-5, "{value} is not {expected}");
    }

    #[test]
    fn springs_have_the_values_of_swiftui() {
        for (damping, velocity, expected) in [
            (10.0, 0.0, [0.104405, 0.849426, 1.074591, 0.999365]),
            (10.0, 10.0, [0.481751, 1.268705, 0.986648, 0.999627]),
            (20.0, 0.0, [0.090204, 0.593994, 0.959572, 0.999995]),
            (30.0, 0.0, [0.078867, 0.455504, 0.826595, 0.996196]),
        ] {
            let spring = Spring { damping, ..SPRING };
            for (time, expected) in [0.05, 0.2, 0.5, 1.5].into_iter().zip(expected) {
                near(spring.value(1.0, velocity, time), expected);
            }
        }
        near(SPRING.value(2.0, 3.0, 0.1), 0.840651);
        near(SPRING.velocity(2.0, 3.0, 0.1), 11.048722);
        let overdamped = Spring {
            damping: 30.0,
            ..SPRING
        };
        // SwiftUI prints 7.358635: it adds the target to the velocity of an overdamped spring, which is not how fast its
        // own value moves.
        near(overdamped.velocity(2.0, 3.0, 0.1), 5.358635);
    }

    #[test]
    fn a_duration_and_a_bounce_make_swiftuis_spring() {
        for (duration, bounce, damping) in [
            (0.5, 0.0, 25.132741),
            (0.5, 0.3, 17.592918),
            (0.5, -0.3, 35.903916),
            (0.8, -0.6, 39.269908),
        ] {
            near(Spring::new(duration, bounce).damping, damping);
        }
        near(Spring::new(0.5, 0.3).stiffness, 157.913670);
    }

    #[test]
    fn an_update_is_the_same_at_any_frame_rate() {
        let (mut value, mut velocity) = (0.5, 2.0);
        SPRING.update(&mut value, &mut velocity, 3.0, 0.1);
        near(value, 1.457451);
        near(velocity, 13.590065);
        for bounce in [-0.3, 0.0, 0.3] {
            let spring = Spring::new(0.5, bounce);
            let (mut value, mut velocity) = (0.0, 0.0);
            for _ in 0..20 {
                spring.update(&mut value, &mut velocity, 1.0, 0.01);
            }
            assert!((value - spring.value(1.0, 0.0, 0.2)).abs() < 1e-8);
            assert!((velocity - spring.velocity(1.0, 0.0, 0.2)).abs() < 1e-7);
        }
    }

    #[test]
    fn springs_settle_when_swiftui_says() {
        let settles = |damping: f64, target: f64, velocity: f64, epsilon: f64| {
            Spring { damping, ..SPRING }.settling_duration(target, velocity, epsilon)
        };
        near(settles(10.0, 1.0, 0.0, 0.001), 1.739903);
        near(settles(10.0, 2.0, 0.0, 0.001), 1.878532);
        near(settles(10.0, 2.0, 3.0, 0.01), 1.360479);
        near(settles(20.0, 1.0, 0.0, 0.001), 1.0);
        near(settles(30.0, 2.0, 0.0, 0.001), 2.1);
        assert_eq!(settles(0.0, 1.0, 0.0, 0.001), f64::INFINITY);
    }

    #[test]
    fn curves_have_the_values_of_swiftui() {
        use UnitCurve::*;
        for (curve, expected) in [
            (Linear, [0.1, 0.3, 0.5, 0.7, 0.9]),
            (EaseIn, [0.017027, 0.129577, 0.315357, 0.554813, 0.839428]),
            (EaseOut, [0.160572, 0.445187, 0.684643, 0.870423, 0.982973]),
            (EaseInOut, [0.019722, 0.187396, 0.5, 0.812604, 0.980278]),
            (
                CircularEaseIn,
                [0.005013, 0.046061, 0.133975, 0.285857, 0.564110],
            ),
            (
                CircularEaseOut,
                [0.435890, 0.714143, 0.866025, 0.953939, 0.994987],
            ),
            (CircularEaseInOut, [0.010102, 0.1, 0.5, 0.9, 0.989898]),
        ] {
            for (progress, expected) in [0.1, 0.3, 0.5, 0.7, 0.9].into_iter().zip(expected) {
                let value = curve.value(progress);
                assert!(
                    (value - expected).abs() < 1e-4,
                    "{curve:?} at {progress}: {value}"
                );
            }
        }
    }
}
