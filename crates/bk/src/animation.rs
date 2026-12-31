use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use ctdesign::SPRING_CROSSFADE_REACH;
use freya_animation::prelude::{AnimDirection, AnimatedValue, use_animation_transition};
use freya_core::prelude::*;

use crate::styles::Animation;

mod curves;
mod keyframes;
mod phases;

pub use curves::{Spring, UnitCurve};
pub use keyframes::{Keyframe, KeyframeTimeline, KeyframeTrack, use_keyframe_animator};
pub use phases::{AnimatedPhase, use_phase_animator};

// A linear value from `from` to `to` that reads the time since it started: Freya's loop adds each frame's whole milliseconds, which runs a 250 ms curve 10 % long and unevenly at 180 Hz.
#[derive(Clone, Copy, Default, PartialEq)]
pub(crate) struct Clock {
    from: f32,
    to: f32,
    duration: Duration,
    start: Option<Instant>,
    value: f32,
}

impl Clock {
    pub(crate) fn new(from: f32, to: f32) -> Self {
        Self {
            from,
            to,
            value: from,
            ..Self::default()
        }
    }

    pub(crate) fn time(self, ms: u64) -> Self {
        Self {
            duration: Duration::from_millis(ms),
            ..self
        }
    }

    pub(crate) fn value(&self) -> f32 {
        self.value
    }

    fn fraction(&self) -> f32 {
        let elapsed = self
            .start
            .map_or(Duration::ZERO, |start| now().duration_since(start));
        if elapsed >= self.duration {
            1.0
        } else {
            elapsed.as_secs_f32() / self.duration.as_secs_f32()
        }
    }

    fn ends(&self, direction: AnimDirection) -> (f32, f32) {
        match direction {
            AnimDirection::Forward => (self.from, self.to),
            AnimDirection::Reverse => (self.to, self.from),
        }
    }
}

impl AnimatedValue for Clock {
    fn prepare(&mut self, direction: AnimDirection) {
        self.start = Some(now());
        self.value = self.ends(direction).0;
    }

    fn is_finished(&self, _: u128, _: AnimDirection) -> bool {
        self.fraction() >= 1.0
    }

    fn advance(&mut self, _: u128, direction: AnimDirection) {
        let (from, to) = self.ends(direction);
        self.value = from + (to - from) * self.fraction();
    }

    fn finish(&mut self, direction: AnimDirection) {
        self.value = self.ends(direction).1;
    }

    fn into_reversed(self) -> Self {
        Self {
            from: self.to,
            to: self.from,
            ..self
        }
    }
}

pub fn use_reduced_motion() -> State<bool> {
    use_reactive(&crate::theme::resolved().reduced_motion)
}

/// The time that animations run on.
pub(crate) fn now() -> Instant {
    let now = Instant::now();
    if cfg!(test) { test_clock(now) } else { now }
}

// A busy machine draws few frames, and a test would miss the middle of an animation: in one, a step lasts a frame at most.
fn test_clock(now: Instant) -> Instant {
    thread_local! {
        static LAST: Cell<Option<(Instant, Instant)>> = const { Cell::new(None) };
    }
    let (read, shown) = LAST.get().unwrap_or((now, now));
    let shown = shown + (now - read).min(Duration::from_millis(16));
    LAST.set(Some((now, shown)));
    shown
}

const TRANSACTION_WINDOW: Duration = Duration::from_millis(100);

thread_local! {
    static NESTING: Cell<u32> = const { Cell::new(0) };
    static TRANSACTION: Cell<Option<(Instant, Animation)>> = const { Cell::new(None) };
    static SPEED: Cell<f32> = const { Cell::new(1.0) };
}

// Freya's State has one write path the kit cannot tag, so the outermost call of a turn decides (docs/barrierkit/14-animations.md#implicit-animation).
pub fn with_animation<R>(animation: Animation, body: impl FnOnce() -> R) -> R {
    let depth = NESTING.get();
    NESTING.set(depth + 1);
    let result = body();
    NESTING.set(depth);
    if depth == 0 {
        TRANSACTION.set(Some((now(), animation)));
    }
    result
}

/// The animation of the `with_animation` whose changes are being drawn.
pub(crate) fn transaction() -> Option<Animation> {
    TRANSACTION
        .get()
        .filter(|(at, _)| now().duration_since(*at) <= TRANSACTION_WINDOW)
        .map(|(_, animation)| animation)
}

pub(crate) fn effective(animation: Animation, reduced_motion: bool) -> Animation {
    if reduced_motion {
        Animation::None
    } else {
        animation.speed(SPEED.get())
    }
}

pub fn set_animation_speed(speed: f32) {
    SPEED.set(speed.max(0.01));
}

#[derive(Clone)]
struct Segment {
    to: f32,
    path: Path,
}

#[derive(Clone)]
enum Path {
    Spring {
        spring: SpringAnimation,
        duration_ms: u64,
    },
    Timed(Vec<Remainder>),
}

// A distance to the target that a timed curve takes to zero.
#[derive(Clone, Copy)]
struct Remainder {
    distance: f32,
    elapsed_ms: f32,
    animation: Animation,
}

impl Remainder {
    fn left_ms(&self) -> f32 {
        self.animation.duration_ms() as f32 - self.elapsed_ms
    }

    fn after(&self, elapsed_ms: f32) -> f32 {
        let fraction = (self.elapsed_ms + elapsed_ms) / self.animation.duration_ms() as f32;
        self.distance * (1.0 - self.animation.progress(fraction.min(1.0)))
    }
}

impl Segment {
    fn new(from: f32, to: f32, velocity: f32, animation: Animation) -> Self {
        Self::reaching(from, to, velocity, animation, 1.0)
    }

    // A `reach` past 1 aims the spring beyond `to`, in as much more time, and ends where it crosses `to`.
    fn reaching(from: f32, to: f32, velocity: f32, animation: Animation, reach: f32) -> Self {
        let path = match animation {
            Animation::Spring {
                duration_ms,
                bounce,
            } => {
                let spring = SpringAnimation::moving(
                    from,
                    from + (to - from) * reach,
                    Duration::from_millis(duration_ms).mul_f32(reach),
                    bounce,
                    velocity,
                );
                let duration = if reach > 1.0 {
                    spring.crossing(to)
                } else {
                    spring.settling_duration()
                };
                Path::Spring {
                    spring,
                    duration_ms: duration.as_millis() as u64,
                }
            }
            _ => Path::Timed(vec![Remainder {
                distance: from - to,
                elapsed_ms: 0.0,
                animation,
            }]),
        };
        Self { to, path }
    }

    fn duration_ms(&self) -> u64 {
        match &self.path {
            Path::Spring { duration_ms, .. } => *duration_ms,
            Path::Timed(remainders) => remainders
                .iter()
                .map(Remainder::left_ms)
                .fold(0.0, f32::max)
                .ceil() as u64,
        }
    }

    fn value(&self, fraction: f32) -> f32 {
        let fraction = fraction.clamp(0.0, 1.0);
        if fraction == 1.0 {
            return self.to;
        }
        let elapsed_ms = fraction * self.duration_ms() as f32;
        match &self.path {
            Path::Spring { spring, .. } => {
                spring.value(Duration::from_secs_f32(elapsed_ms / 1000.0))
            }
            Path::Timed(remainders) => {
                self.to + remainders.iter().map(|r| r.after(elapsed_ms)).sum::<f32>()
            }
        }
    }

    fn velocity(&self, fraction: f32) -> f32 {
        let seconds = self.duration_ms() as f32 / 1000.0;
        match &self.path {
            Path::Spring { spring, .. } => {
                spring.velocity(Duration::from_secs_f32(fraction.clamp(0.0, 1.0) * seconds))
            }
            Path::Timed(_) => {
                let step = 1.0 / 600.0;
                let (before, after) = ((fraction - step).max(0.0), (fraction + step).min(1.0));
                (self.value(after) - self.value(before))
                    / ((after - before) * seconds).max(f32::EPSILON)
            }
        }
    }

    fn retarget(&self, fraction: f32, to: f32, animation: Animation, reach: f32) -> Self {
        let (from, velocity) = (self.value(fraction), self.velocity(fraction));
        Self::reaching(from, to, velocity, animation, reach)
    }

    // SwiftUI runs a timed curve over what is left of the one before it, so the value keeps its pace while it turns.
    fn retarget_adding(&self, fraction: f32, to: f32, animation: Animation) -> Self {
        let added = Self::new(self.to, to, 0.0, animation);
        let (Path::Timed(running), Path::Timed(new)) = (&self.path, added.path) else {
            return self.retarget(fraction, to, animation, 1.0);
        };
        let elapsed_ms = fraction.clamp(0.0, 1.0) * self.duration_ms() as f32;
        let running = running.iter().map(|remainder| Remainder {
            elapsed_ms: remainder.elapsed_ms + elapsed_ms,
            ..*remainder
        });
        let path = running.filter(|r| r.left_ms() > 0.0).chain(new).collect();
        Self {
            to,
            path: Path::Timed(path),
        }
    }
}

// An animated length on whole device pixels: what moves with it keeps its place on the grid, so no view shifts a pixel against its neighbours (docs/barrierkit/04-appearance-and-tokens.md#pixel-grid).
pub(crate) fn pixel_aligned(length: f32) -> f32 {
    let scale = *Platform::get().current_window().scale_factor.read() as f32;
    (length * scale).round() / scale
}

pub fn use_animated(target: f32, animation: Animation) -> f32 {
    follow(target, animation, true, true, 1.0)
}

pub fn use_animated_opacity(target: f32, animation: Animation) -> f32 {
    follow(target, animation, true, false, 1.0)
}

// For what macOS animates under Reduce Motion too.
pub(crate) fn use_animated_always(target: f32, animation: Animation) -> f32 {
    follow(target, animation, false, false, 1.0)
}

pub(crate) fn use_animated_own(target: f32, animation: Animation) -> f32 {
    follow(target, animation, false, true, 1.0)
}

// How much of a content that changes inside `with_animation` shows: a spring's fade ends before the spring settles.
pub(crate) fn use_animated_content(target: f32) -> f32 {
    follow(target, Animation::None, true, true, SPRING_CROSSFADE_REACH)
}

fn follow(target: f32, animation: Animation, transactional: bool, moves: bool, reach: f32) -> f32 {
    let segment = use_hook(|| Rc::new(RefCell::new(Segment::new(target, target, 0.0, animation))));
    let mut serial = use_state(|| 0u32);
    let elapsed = use_animation_transition(serial, {
        let segment = segment.clone();
        move |_: u32, _| Clock::new(0.0, 1.0).time(segment.borrow().duration_ms())
    });
    // Freya restarts the clock one render after the serial changes; that render still reads the old one, finished.
    let held = use_hook(|| Rc::new(Cell::new(None::<f32>)));
    let fraction = elapsed.get().value();
    if let Some(held) = held.take()
        && fraction >= 1.0
    {
        return held;
    }
    let shown = segment.borrow().value(fraction);
    if segment.borrow().to != target {
        let transaction = transaction().filter(|_| transactional);
        let animation = effective(
            transaction.unwrap_or(animation),
            moves && crate::theme::resolved().reduced_motion,
        );
        let animates = animation.duration_ms() > 0;
        let next = if transaction.is_some() && animates && reach == 1.0 {
            segment
                .borrow()
                .retarget_adding(fraction, target, animation)
        } else {
            segment
                .borrow()
                .retarget(fraction, target, animation, reach)
        };
        segment.replace(next);
        held.set(animates.then_some(shown));
        *serial.write() += 1;
    }
    if segment.borrow().duration_ms() == 0 {
        target
    } else {
        shown
    }
}

pub fn use_switch_progress(on: State<bool>, animation: Animation) -> f32 {
    let animation = effective(animation, *use_reduced_motion().read());
    let duration_ms = use_reactive(&animation.duration_ms());
    let resume = use_hook(|| {
        let at = f32::from(u8::from(*on.peek()));
        Rc::new(Cell::new((at, at)))
    });
    let starts = resume.clone();
    let linear = use_animation_transition(on, move |_: bool, to: bool| {
        let (toward_on, toward_off) = starts.get();
        let (from, to) = if to {
            (toward_on, 1.0)
        } else {
            (toward_off, 0.0)
        };
        Clock::new(from, to).time((*duration_ms.peek() as f32 * (to - from).abs()) as u64)
    });
    let linear = linear.get().value();
    let progress = if *on.read() {
        animation.progress(linear)
    } else {
        1.0 - animation.progress(1.0 - linear)
    };
    let rest = f32::from(u8::from(*on.read()));
    resume.set(if linear == rest {
        (rest, rest)
    } else {
        (
            elapsed_at(animation, progress),
            1.0 - elapsed_at(animation, 1.0 - progress),
        )
    });
    progress
}

fn elapsed_at(animation: Animation, progress: f32) -> f32 {
    let (mut low, mut high) = (0.0f32, 1.0f32);
    for _ in 0..24 {
        let middle = (low + high) / 2.0;
        if animation.progress(middle) < progress {
            low = middle;
        } else {
            high = middle;
        }
    }
    (low + high) / 2.0
}

pub(crate) use ctdesign::{ease_in_out, ease_out};

// The value is within SETTLED of the travel from the settling duration on and exactly `to` after it.
const SETTLED: f32 = 0.001;
const SETTLING_LIMIT: f32 = 10.0;
const SETTLING_STEP: f32 = 1.0 / 240.0;

/// Core Animation's `CASpringAnimation`: a value that Freya moves from one number to another on a [`Spring`].
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SpringAnimation {
    from: f32,
    to: f32,
    spring: Spring,
    velocity: f32,
    settling: Duration,
    current: f32,
}

impl SpringAnimation {
    pub fn new(from: f32, to: f32, duration: Duration, bounce: f32) -> Self {
        Self::moving(from, to, duration, bounce, 0.0)
    }

    fn moving(from: f32, to: f32, duration: Duration, bounce: f32, velocity: f32) -> Self {
        Self {
            from,
            to,
            spring: Spring::new(duration.as_secs_f64(), f64::from(bounce.clamp(0.0, 0.95))),
            velocity,
            settling: Duration::ZERO,
            current: from,
        }
        .settled()
    }

    pub fn settling_duration(&self) -> Duration {
        self.settling
    }

    fn crossing(&self, value: f32) -> Duration {
        let ahead = value - self.from;
        let mut t = 0.0;
        while t < SETTLING_LIMIT && (self.to + self.offset(t).0 - value) * ahead < 0.0 {
            t += SETTLING_STEP;
        }
        Duration::from_secs_f32(t)
    }

    fn offset(&self, t: f32) -> (f32, f32) {
        let start = f64::from(self.from) - f64::from(self.to);
        let (offset, velocity) = (self.spring).motion(start, self.velocity.into(), t.into());
        (offset as f32, velocity as f32)
    }

    fn settled(mut self) -> Self {
        let omega = self.spring.stiffness.sqrt() as f32;
        let scale = (self.from - self.to).abs().max(self.velocity.abs() / omega);
        let (mut last, mut t) = (0.0, 0.0);
        while t < SETTLING_LIMIT && scale > 0.0 {
            let (y, v) = self.offset(t);
            if y.abs() > SETTLED * scale || v.abs() > SETTLED * scale * omega {
                last = t + SETTLING_STEP;
            } else if y.hypot(v / omega) < SETTLED * scale {
                // A damped spring only loses energy: neither passes its limit again.
                break;
            }
            t += SETTLING_STEP;
        }
        self.settling = Duration::from_millis((last * 1000.0).ceil() as u64);
        self
    }

    pub fn value(&self, elapsed: Duration) -> f32 {
        if elapsed >= self.settling {
            return self.to;
        }
        self.to + self.offset(elapsed.as_secs_f32()).0
    }

    pub fn velocity(&self, elapsed: Duration) -> f32 {
        if elapsed >= self.settling {
            return 0.0;
        }
        self.offset(elapsed.as_secs_f32()).1
    }

    pub fn current(&self) -> f32 {
        self.current
    }
}

impl AnimatedValue for SpringAnimation {
    fn prepare(&mut self, direction: AnimDirection) {
        self.current = match direction {
            AnimDirection::Forward => self.from,
            AnimDirection::Reverse => self.to,
        };
    }

    fn is_finished(&self, index: u128, _: AnimDirection) -> bool {
        index >= self.settling.as_millis()
    }

    fn advance(&mut self, index: u128, direction: AnimDirection) {
        let elapsed = Duration::from_millis(index.min(self.settling.as_millis()) as u64);
        self.current = match direction {
            AnimDirection::Forward => self.value(elapsed),
            AnimDirection::Reverse => self.into_reversed().value(elapsed),
        };
    }

    fn finish(&mut self, direction: AnimDirection) {
        self.advance(self.settling.as_millis(), direction);
    }

    fn into_reversed(self) -> Self {
        let reversed = Self {
            from: self.to,
            to: self.from,
            velocity: 0.0,
            ..self
        };
        // Without velocity the offset only changes sign, so the settling is the same.
        if self.velocity == 0.0 {
            reversed
        } else {
            reversed.settled()
        }
    }
}

#[cfg(test)]
mod tests {
    use ctdesign::ease_in_out;

    use super::*;

    const TIMED: Animation = Animation::Custom {
        duration_ms: 400,
        curve: ease_in_out,
    };

    #[test]
    fn a_timed_change_inside_with_animation_adds_to_what_is_left_of_the_last_one() {
        let rising = Segment::new(0.0, 1.0, 0.0, TIMED);
        let back = rising.retarget_adding(0.4, 0.0, TIMED);
        let again = back.retarget_adding(0.5, 1.0, TIMED);
        assert!((back.value(0.0) - rising.value(0.4)).abs() < 1e-5);
        assert!(back.value(0.05) > back.value(0.0));
        assert!((again.value(0.0) - back.value(0.5)).abs() < 1e-5);
        assert_eq!((back.value(1.0), again.value(1.0)), (0.0, 1.0));
        assert_eq!((back.duration_ms(), again.duration_ms()), (400, 400));
    }

    #[test]
    fn a_symbol_fade_runs_with_the_spring_and_ends_before_it() {
        let spring = Animation::default();
        let settles = Segment::new(0.0, 1.0, 0.0, spring).duration_ms();
        let fade = Segment::reaching(0.0, 1.0, 0.0, spring, SPRING_CROSSFADE_REACH);
        let at = |ms: f32| fade.value(ms / fade.duration_ms() as f32);
        assert!(fade.duration_ms() < 310 && settles > 500);
        assert!((at(137.0) - 0.5).abs() < 0.03 && (at(250.0) - 0.9).abs() < 0.03);
        assert!((at(fade.duration_ms() as f32 - 1.0) - 1.0).abs() < 0.01);
    }

    #[test]
    fn a_spring_settles_where_a_search_of_its_whole_time_finds_it() {
        for bounce in [0.0, 0.15, 0.5, 0.9] {
            for (from, speed) in [(0.0, 0.0), (0.0, 40.0), (1.0, -3.0), (0.9, 9.0)] {
                let half = Duration::from_millis(500);
                let spring = SpringAnimation::moving(from, 1.0, half, bounce, speed);
                let omega = spring.spring.stiffness.sqrt() as f32;
                let limit = SETTLED * (from - 1.0).abs().max(speed.abs() / omega);
                let moves = |step: &u32| {
                    let (offset, speed) = spring.offset(*step as f32 * SETTLING_STEP);
                    offset.abs() > limit || speed.abs() > limit * omega
                };
                let last = (0..2400).rev().find(moves).map_or(0, |step| step + 1);
                let settling = spring.settling_duration().as_secs_f32();
                let whole = last as f32 * SETTLING_STEP;
                assert!((settling - whole).abs() < 0.002, "{bounce} {from} {speed}");
            }
        }
    }
}
