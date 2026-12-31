use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};
use std::time::{Duration, Instant};

use ctdesign::GESTURE;
use freya_core::element::EventHandlerType;
use freya_core::events::name::EventName;
use freya_core::prelude::*;

use crate::platform::Timers;
use crate::scroll_physics::VelocityTracker;

pub type Point = (f32, f32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Down,
    Move,
    Up,
    Cancel,
}

/// One pointer or finger at an instant; times are milliseconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Input {
    pub id: u64,
    pub phase: Phase,
    pub at: Point,
    pub time: f64,
}

/// The states of `UIGestureRecognizer.State`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Possible,
    Began,
    Changed,
    Ended,
    Failed,
    Cancelled,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Step<V> {
    Idle,
    Began(V),
    Changed(V),
    Ended(V),
    Failed,
    Cancelled,
}

pub trait Recognizer {
    type Value;

    const TRACKPAD: bool = false;

    fn feed(&mut self, input: Input) -> Step<Self::Value>;

    fn deadline(&self) -> Option<f64> {
        None
    }

    fn elapse(&mut self, _now: f64) -> Step<Self::Value> {
        Step::Idle
    }

    fn state(&self) -> State;

    fn fail(&mut self);
}

fn distance(a: Point, b: Point) -> f32 {
    ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TapValue {
    pub location: Point,
}

#[derive(Clone, Debug)]
pub struct TapRecognizer {
    count: u32,
    taps: u32,
    down: Option<(u64, Point)>,
    last: Option<(Point, f64)>,
    state: State,
}

impl TapRecognizer {
    pub fn new(count: u32) -> Self {
        Self {
            count: count.max(1),
            taps: 0,
            down: None,
            last: None,
            state: State::Possible,
        }
    }

    fn reset(&mut self) {
        self.taps = 0;
        self.down = None;
        self.last = None;
    }
}

impl Recognizer for TapRecognizer {
    type Value = TapValue;

    fn feed(&mut self, input: Input) -> Step<TapValue> {
        match input.phase {
            Phase::Down => {
                self.state = State::Possible;
                if self.down.is_some() {
                    self.reset();
                    self.state = State::Failed;
                    return Step::Failed;
                }
                // A mouse clicks twice in one place, as `NSEvent.clickCount`; a finger lands wider.
                let is_mouse = input.id == 0;
                if self.last.is_some_and(|(at, time)| {
                    input.time - time > f64::from(GESTURE.tap_interval_ms)
                        || (is_mouse && distance(at, input.at) > GESTURE.tap_distance)
                }) {
                    self.taps = 0;
                }
                self.down = Some((input.id, input.at));
                Step::Idle
            }
            Phase::Move => match self.down {
                Some((id, at))
                    if id == input.id && distance(at, input.at) > GESTURE.tap_distance =>
                {
                    self.reset();
                    self.state = State::Failed;
                    Step::Failed
                }
                _ => Step::Idle,
            },
            Phase::Up => match self.down {
                Some((id, _)) if id == input.id => {
                    self.down = None;
                    self.taps += 1;
                    self.last = Some((input.at, input.time));
                    if self.taps == self.count {
                        self.reset();
                        self.state = State::Ended;
                        Step::Ended(TapValue { location: input.at })
                    } else {
                        Step::Idle
                    }
                }
                _ => Step::Idle,
            },
            Phase::Cancel => {
                self.reset();
                self.state = State::Failed;
                Step::Failed
            }
        }
    }

    fn deadline(&self) -> Option<f64> {
        match (self.last, self.down) {
            (Some((_, time)), None) if self.taps > 0 => {
                Some(time + f64::from(GESTURE.tap_interval_ms))
            }
            _ => None,
        }
    }

    fn elapse(&mut self, now: f64) -> Step<TapValue> {
        match self.deadline() {
            Some(deadline) if now > deadline => {
                self.reset();
                self.state = State::Failed;
                Step::Failed
            }
            _ => Step::Idle,
        }
    }

    fn state(&self) -> State {
        self.state
    }

    fn fail(&mut self) {
        self.reset();
        self.state = State::Failed;
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LongPressValue {
    pub location: Point,
}

#[derive(Clone, Debug)]
pub struct LongPressRecognizer {
    duration: f64,
    distance: f32,
    down: Option<(u64, Point, f64)>,
    state: State,
}

impl LongPressRecognizer {
    pub fn new(duration_ms: f32, maximum_distance: f32) -> Self {
        Self {
            duration: f64::from(duration_ms),
            distance: maximum_distance,
            down: None,
            state: State::Possible,
        }
    }
}

impl Recognizer for LongPressRecognizer {
    type Value = LongPressValue;

    fn feed(&mut self, input: Input) -> Step<LongPressValue> {
        match (input.phase, self.down) {
            (Phase::Down, None) => {
                self.state = State::Possible;
                self.down = Some((input.id, input.at, input.time));
                Step::Idle
            }
            (Phase::Move, Some((id, at, _)))
                if id == input.id && distance(at, input.at) > self.distance =>
            {
                self.fail();
                Step::Failed
            }
            (Phase::Up, Some((id, ..))) if id == input.id => {
                self.fail();
                Step::Failed
            }
            (Phase::Cancel, _) | (Phase::Down, Some(_)) => {
                self.fail();
                Step::Failed
            }
            _ => Step::Idle,
        }
    }

    fn deadline(&self) -> Option<f64> {
        self.down.map(|(_, _, time)| time + self.duration)
    }

    fn elapse(&mut self, now: f64) -> Step<LongPressValue> {
        match self.down {
            Some((_, at, time)) if now >= time + self.duration => {
                self.down = None;
                self.state = State::Ended;
                Step::Ended(LongPressValue { location: at })
            }
            _ => Step::Idle,
        }
    }

    fn state(&self) -> State {
        self.state
    }

    fn fail(&mut self) {
        self.down = None;
        self.state = State::Failed;
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DragValue {
    pub start_location: Point,
    pub location: Point,
    pub translation: Point,
    // Points per millisecond.
    pub velocity: Point,
}

impl DragValue {
    /// Where the drag would end if it went on at the speed it has.
    pub fn predicted_end_translation(&self) -> Point {
        let thrown = |along: f32, speed: f32| along + speed * GESTURE.drag_throw_ms;
        (
            thrown(self.translation.0, self.velocity.0),
            thrown(self.translation.1, self.velocity.1),
        )
    }
}

#[derive(Default)]
pub struct DragRecognizer {
    minimum_distance: f32,
    touches_only: bool,
    down: Option<(u64, Point)>,
    since: f64,
    began: bool,
    x: VelocityTracker,
    y: VelocityTracker,
    last: Point,
    state: Option<State>,
}

impl DragRecognizer {
    /// A mouse does not begin it: the pan of a scroll view takes fingers only.
    pub fn touches_only(mut self, touches_only: bool) -> Self {
        self.touches_only = touches_only;
        self
    }

    pub fn new(minimum_distance: f32) -> Self {
        Self {
            minimum_distance,
            ..Self::default()
        }
    }

    fn value(&self, start: Point, at: Point, time: f64) -> DragValue {
        let time = (time - self.since) as f32;
        DragValue {
            start_location: start,
            location: at,
            translation: (at.0 - start.0, at.1 - start.1),
            velocity: (self.x.velocity(time), self.y.velocity(time)),
        }
    }

    fn clear(&mut self) {
        self.down = None;
        self.began = false;
        self.x.clear();
        self.y.clear();
    }
}

impl Recognizer for DragRecognizer {
    type Value = DragValue;

    fn feed(&mut self, input: Input) -> Step<DragValue> {
        match (input.phase, self.down) {
            (Phase::Down, None) if self.touches_only && input.id == 0 => {
                self.state = Some(State::Failed);
                Step::Failed
            }
            (Phase::Down, None) => {
                self.state = Some(State::Possible);
                self.down = Some((input.id, input.at));
                self.since = input.time;
                self.last = input.at;
                self.x.clear();
                self.y.clear();
                self.x.push(0.0, 0.0);
                self.y.push(0.0, 0.0);
                // shortcut: it wins the press before the views above are asked, a high-priority gesture too; when one
                // must beat it, begin at the global pointer down.
                if self.minimum_distance <= 0.0 {
                    self.began = true;
                    self.state = Some(State::Began);
                    return Step::Began(self.value(input.at, input.at, input.time));
                }
                Step::Idle
            }
            (Phase::Move, Some((id, start))) if id == input.id => {
                let time = (input.time - self.since) as f32;
                self.x.push(time, input.at.0 - self.last.0);
                self.y.push(time, input.at.1 - self.last.1);
                self.last = input.at;
                let value = self.value(start, input.at, input.time);
                if self.began {
                    self.state = Some(State::Changed);
                    Step::Changed(value)
                } else if distance(start, input.at) >= self.minimum_distance {
                    self.began = true;
                    self.state = Some(State::Began);
                    Step::Began(value)
                } else {
                    Step::Idle
                }
            }
            (Phase::Up, Some((id, start))) if id == input.id => {
                let value = self.value(start, input.at, input.time);
                let began = self.began;
                self.clear();
                if began {
                    self.state = Some(State::Ended);
                    Step::Ended(value)
                } else {
                    self.state = Some(State::Failed);
                    Step::Failed
                }
            }
            (Phase::Cancel, Some(_)) => {
                let began = self.began;
                self.clear();
                if began {
                    self.state = Some(State::Cancelled);
                    Step::Cancelled
                } else {
                    self.state = Some(State::Failed);
                    Step::Failed
                }
            }
            _ => Step::Idle,
        }
    }

    fn state(&self) -> State {
        self.state.unwrap_or(State::Possible)
    }

    fn fail(&mut self) {
        self.clear();
        self.state = Some(State::Failed);
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MagnifyValue {
    pub magnification: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RotateValue {
    // Radians, positive turning from +x toward +y, from the first angle.
    pub rotation: f32,
}

struct Pair {
    fingers: [Option<(u64, Point)>; 2],
    first: f32,
    began: bool,
    state: State,
}

impl Pair {
    fn new() -> Self {
        Self {
            fingers: [None, None],
            first: 0.0,
            began: false,
            state: State::Possible,
        }
    }

    fn feed(
        &mut self,
        input: Input,
        measure: impl Fn(Point, Point) -> f32,
        change: impl Fn(f32, f32) -> f32,
        threshold: f32,
    ) -> Option<(State, f32)> {
        match input.phase {
            Phase::Down => {
                let slot = self.fingers.iter_mut().find(|slot| slot.is_none())?;
                *slot = Some((input.id, input.at));
                if let [Some((_, a)), Some((_, b))] = self.fingers {
                    self.first = measure(a, b);
                    self.began = false;
                    self.state = State::Possible;
                }
                None
            }
            Phase::Move => {
                for slot in self.fingers.iter_mut().flatten() {
                    if slot.0 == input.id {
                        slot.1 = input.at;
                    }
                }
                let [Some((_, a)), Some((_, b))] = self.fingers else {
                    return None;
                };
                let amount = change(self.first, measure(a, b));
                if self.began {
                    self.state = State::Changed;
                    Some((State::Changed, amount))
                } else if (amount - neutral(&change)).abs() >= threshold {
                    self.began = true;
                    self.state = State::Began;
                    Some((State::Began, amount))
                } else {
                    None
                }
            }
            Phase::Up | Phase::Cancel => {
                let paired = self.fingers.iter().flatten().count() == 2;
                let ours = self.fingers.iter().flatten().any(|(id, _)| *id == input.id);
                if !ours {
                    return None;
                }
                let began = self.began;
                let amount = match self.fingers {
                    [Some((_, a)), Some((_, b))] if paired => change(self.first, measure(a, b)),
                    _ => 0.0,
                };
                *self = Self::new();
                if began && input.phase == Phase::Up {
                    self.state = State::Ended;
                    Some((State::Ended, amount))
                } else if began {
                    self.state = State::Cancelled;
                    Some((State::Cancelled, amount))
                } else {
                    None
                }
            }
        }
    }
}

fn neutral(change: &impl Fn(f32, f32) -> f32) -> f32 {
    change(1.0, 1.0)
}

fn pair_step<V>(result: Option<(State, f32)>, value: impl Fn(f32) -> V) -> Step<V> {
    match result {
        Some((State::Began, amount)) => Step::Began(value(amount)),
        Some((State::Changed, amount)) => Step::Changed(value(amount)),
        Some((State::Ended, amount)) => Step::Ended(value(amount)),
        Some((State::Cancelled, _)) => Step::Cancelled,
        _ => Step::Idle,
    }
}

pub struct MagnifyRecognizer {
    pair: Pair,
    minimum_delta: f32,
}

impl MagnifyRecognizer {
    pub fn new(minimum_delta: f32) -> Self {
        Self {
            pair: Pair::new(),
            minimum_delta,
        }
    }
}

impl Recognizer for MagnifyRecognizer {
    type Value = MagnifyValue;
    const TRACKPAD: bool = true;

    fn feed(&mut self, input: Input) -> Step<MagnifyValue> {
        let result = self.pair.feed(
            input,
            distance,
            |first, now| now / first.max(f32::EPSILON),
            self.minimum_delta,
        );
        pair_step(result, |magnification| MagnifyValue { magnification })
    }

    fn state(&self) -> State {
        self.pair.state
    }

    fn fail(&mut self) {
        self.pair = Pair::new();
        self.pair.state = State::Failed;
    }
}

pub struct RotateRecognizer {
    pair: Pair,
    minimum_delta: f32,
}

impl RotateRecognizer {
    pub fn new(minimum_delta: f32) -> Self {
        Self {
            pair: Pair::new(),
            minimum_delta,
        }
    }
}

fn angle(a: Point, b: Point) -> f32 {
    (b.1 - a.1).atan2(b.0 - a.0)
}

fn turned(first: f32, now: f32) -> f32 {
    let delta = (now - first) % std::f32::consts::TAU;
    if delta > std::f32::consts::PI {
        delta - std::f32::consts::TAU
    } else if delta < -std::f32::consts::PI {
        delta + std::f32::consts::TAU
    } else {
        delta
    }
}

impl Recognizer for RotateRecognizer {
    type Value = RotateValue;
    const TRACKPAD: bool = true;

    fn feed(&mut self, input: Input) -> Step<RotateValue> {
        let result = self.pair.feed(input, angle, turned, self.minimum_delta);
        pair_step(result, |rotation| RotateValue { rotation })
    }

    fn state(&self) -> State {
        self.pair.state
    }

    fn fail(&mut self) {
        self.pair = Pair::new();
        self.pair.state = State::Failed;
    }
}

/// What a `SequenceGesture` has: the first alone, then the first and the second once it can begin.
#[derive(Clone, Debug, PartialEq)]
pub enum SequenceValue<A, B> {
    First(A),
    Second(A, Option<B>),
}

pub struct SequenceRecognizer<A: Recognizer, B: Recognizer> {
    first: A,
    second: B,
    done: Option<A::Value>,
    awaiting_press: bool,
    last: Option<Input>,
    state: State,
}

impl<A: Recognizer, B: Recognizer> SequenceRecognizer<A, B> {
    pub fn new(first: A, second: B) -> Self {
        Self {
            first,
            second,
            done: None,
            awaiting_press: false,
            last: None,
            state: State::Possible,
        }
    }
}

impl<A: Recognizer, B: Recognizer> SequenceRecognizer<A, B>
where
    A::Value: Clone,
    B::Value: Clone,
{
    fn first_step(
        &mut self,
        step: Step<A::Value>,
        released: bool,
        now: f64,
    ) -> Step<SequenceValue<A::Value, B::Value>> {
        match step {
            Step::Idle => Step::Idle,
            Step::Failed => {
                self.state = State::Failed;
                Step::Failed
            }
            Step::Cancelled => {
                self.state = State::Cancelled;
                Step::Cancelled
            }
            Step::Began(value) | Step::Changed(value) => {
                self.state = State::Changed;
                Step::Changed(SequenceValue::First(value))
            }
            Step::Ended(value) => {
                self.done = Some(value.clone());
                self.state = State::Changed;
                self.awaiting_press = released;
                if let (false, Some(last)) = (released, self.last) {
                    self.second.feed(Input {
                        phase: Phase::Down,
                        time: now,
                        ..last
                    });
                }
                Step::Changed(SequenceValue::Second(value, None))
            }
        }
    }

    fn second_step(
        &mut self,
        step: Step<B::Value>,
        released: bool,
    ) -> Step<SequenceValue<A::Value, B::Value>> {
        let Some(first) = self.done.clone() else {
            return Step::Idle;
        };
        let step = match step {
            Step::Began(value) | Step::Changed(value) => {
                self.state = State::Changed;
                Step::Changed(SequenceValue::Second(first, Some(value)))
            }
            Step::Ended(value) => {
                self.state = State::Ended;
                Step::Ended(SequenceValue::Second(first, Some(value)))
            }
            Step::Cancelled => {
                self.state = State::Cancelled;
                Step::Cancelled
            }
            Step::Failed | Step::Idle if released => {
                self.state = State::Ended;
                Step::Ended(SequenceValue::Second(first, None))
            }
            Step::Failed => {
                self.state = State::Failed;
                Step::Failed
            }
            Step::Idle => Step::Idle,
        };
        if matches!(step, Step::Ended(_) | Step::Cancelled | Step::Failed) {
            self.reset();
        }
        step
    }

    fn reset(&mut self) {
        self.first.fail();
        self.second.fail();
        self.done = None;
        self.awaiting_press = false;
    }
}

impl<A: Recognizer, B: Recognizer> Recognizer for SequenceRecognizer<A, B>
where
    A::Value: Clone,
    B::Value: Clone,
{
    type Value = SequenceValue<A::Value, B::Value>;
    const TRACKPAD: bool = A::TRACKPAD || B::TRACKPAD;

    fn feed(&mut self, input: Input) -> Step<Self::Value> {
        self.last = Some(input);
        let released = matches!(input.phase, Phase::Up);
        if self.done.is_none() {
            let step = self.first.feed(input);
            return self.first_step(step, released, input.time);
        }
        if self.awaiting_press {
            if input.phase != Phase::Down {
                return Step::Idle;
            }
            self.awaiting_press = false;
        }
        let step = self.second.feed(input);
        self.second_step(step, released)
    }

    fn deadline(&self) -> Option<f64> {
        if self.done.is_none() {
            self.first.deadline()
        } else {
            self.second.deadline()
        }
    }

    fn elapse(&mut self, now: f64) -> Step<Self::Value> {
        if self.done.is_none() {
            let step = self.first.elapse(now);
            self.first_step(step, false, now)
        } else {
            let step = self.second.elapse(now);
            self.second_step(step, false)
        }
    }

    fn state(&self) -> State {
        self.state
    }

    fn fail(&mut self) {
        self.reset();
        self.state = State::Failed;
    }
}

/// How a gesture takes part in the arena, from the modifier that attached it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Priority {
    Normal,
    High,
    Simultaneous,
}

pub struct Callbacks<V> {
    changed: Vec<Callback<V, ()>>,
    ended: Option<Callback<V, ()>>,
    reset: Vec<Callback<(), ()>>,
}

impl<V> Default for Callbacks<V> {
    fn default() -> Self {
        Self {
            changed: Vec::new(),
            ended: None,
            reset: Vec::new(),
        }
    }
}

impl<V> Clone for Callbacks<V> {
    fn clone(&self) -> Self {
        Self {
            changed: self.changed.clone(),
            ended: self.ended.clone(),
            reset: self.reset.clone(),
        }
    }
}

/// A `@GestureState`: a state that goes back to its first value when the gesture that updates it is over.
#[derive(Clone, Copy, PartialEq)]
pub struct GestureState<T: 'static> {
    state: State2<T>,
    initial: T,
}

type State2<T> = freya_core::prelude::State<T>;

pub fn use_gesture_state<T: Clone + PartialEq + 'static>(initial: T) -> GestureState<T> {
    let state = use_state({
        let initial = initial.clone();
        move || initial
    });
    GestureState { state, initial }
}

impl<T: Clone + PartialEq + 'static> GestureState<T> {
    pub fn get(&self) -> T {
        self.state.read().clone()
    }
}

macro_rules! gesture {
    ($name:ident, $recognizer:ty, $value:ty, $new:expr) => {
        impl $name {
            /// Called as the gesture changes: when it begins and each time it moves.
            pub fn on_changed(mut self, callback: impl Into<Callback<$value, ()>>) -> Self {
                self.callbacks.changed.push(callback.into());
                self
            }

            pub fn on_ended(mut self, callback: impl Into<Callback<$value, ()>>) -> Self {
                self.callbacks.ended = Some(callback.into());
                self
            }

            /// Like SwiftUI's `updating`: `update` changes `state` while the gesture does, and it goes back
            /// to its first value when the gesture ends.
            pub fn updating<T: Clone + PartialEq + 'static>(
                mut self,
                state: GestureState<T>,
                update: impl Fn(&$value, &mut T) + 'static,
            ) -> Self {
                let mut target = state.state;
                self.callbacks
                    .changed
                    .push(Callback::new(move |value: $value| {
                        let mut next = target.peek().clone();
                        update(&value, &mut next);
                        target.set(next);
                    }));
                let (mut target, initial) = (state.state, state.initial);
                self.callbacks.reset.push(Callback::new(move |()| {
                    target.set(initial.clone());
                }));
                self
            }
        }

        impl Gesture for $name {
            type Recognizer = $recognizer;
            type Value = $value;

            fn recognizer(&self) -> $recognizer {
                $new(self)
            }

            fn callbacks(&self) -> Callbacks<$value> {
                self.callbacks.clone()
            }
        }
    };
}

pub trait Gesture {
    type Recognizer: Recognizer<Value = Self::Value> + 'static;
    type Value: 'static;

    fn recognizer(&self) -> Self::Recognizer;

    fn callbacks(&self) -> Callbacks<Self::Value>;

    /// `sequenced(before:)`: `next` can begin once `self` has ended.
    fn sequenced_before<B: Gesture>(self, next: B) -> SequenceGesture<Self, B>
    where
        Self: Sized,
    {
        SequenceGesture {
            first: self,
            second: next,
            callbacks: Callbacks::default(),
        }
    }
}

/// `TapGesture`: `count` taps in a row.
pub struct TapGesture {
    count: u32,
    callbacks: Callbacks<TapValue>,
}

impl TapGesture {
    pub fn new() -> Self {
        Self {
            count: 1,
            callbacks: Callbacks::default(),
        }
    }

    pub fn count(mut self, count: u32) -> Self {
        self.count = count;
        self
    }
}

impl Default for TapGesture {
    fn default() -> Self {
        Self::new()
    }
}

gesture!(TapGesture, TapRecognizer, TapValue, |g: &TapGesture| {
    TapRecognizer::new(g.count)
});

/// `LongPressGesture`: the pointer stays down in place for `minimum_duration`.
pub struct LongPressGesture {
    minimum_duration: f32,
    maximum_distance: f32,
    callbacks: Callbacks<LongPressValue>,
}

impl LongPressGesture {
    pub fn new() -> Self {
        Self {
            minimum_duration: GESTURE.long_press_ms,
            maximum_distance: GESTURE.long_press_distance,
            callbacks: Callbacks::default(),
        }
    }

    pub fn minimum_duration(mut self, milliseconds: f32) -> Self {
        self.minimum_duration = milliseconds;
        self
    }

    pub fn maximum_distance(mut self, distance: f32) -> Self {
        self.maximum_distance = distance;
        self
    }
}

impl Default for LongPressGesture {
    fn default() -> Self {
        Self::new()
    }
}

gesture!(
    LongPressGesture,
    LongPressRecognizer,
    LongPressValue,
    |g: &LongPressGesture| LongPressRecognizer::new(g.minimum_duration, g.maximum_distance)
);

/// `DragGesture`: the pointer moves `minimum_distance` with the button or the finger down; at 0 the press begins it.
pub struct DragGesture {
    minimum_distance: f32,
    touches_only: bool,
    callbacks: Callbacks<DragValue>,
}

impl DragGesture {
    pub fn new() -> Self {
        Self {
            minimum_distance: GESTURE.drag_distance,
            touches_only: false,
            callbacks: Callbacks::default(),
        }
    }

    /// Only a finger drags; a mouse does not (a scroll view's pan).
    pub fn touches_only(mut self) -> Self {
        self.touches_only = true;
        self
    }

    pub fn minimum_distance(mut self, distance: f32) -> Self {
        self.minimum_distance = distance;
        self
    }

    pub(crate) fn on_over(mut self, callback: impl Into<Callback<(), ()>>) -> Self {
        self.callbacks.reset.push(callback.into());
        self
    }
}

impl Default for DragGesture {
    fn default() -> Self {
        Self::new()
    }
}

gesture!(DragGesture, DragRecognizer, DragValue, |g: &DragGesture| {
    DragRecognizer::new(g.minimum_distance).touches_only(g.touches_only)
});

/// `MagnifyGesture`: two fingers moving apart or together.
pub struct MagnifyGesture {
    minimum_delta: f32,
    callbacks: Callbacks<MagnifyValue>,
}

impl MagnifyGesture {
    pub fn new() -> Self {
        Self {
            minimum_delta: GESTURE.magnify_delta,
            callbacks: Callbacks::default(),
        }
    }
}

impl Default for MagnifyGesture {
    fn default() -> Self {
        Self::new()
    }
}

gesture!(
    MagnifyGesture,
    MagnifyRecognizer,
    MagnifyValue,
    |g: &MagnifyGesture| MagnifyRecognizer::new(g.minimum_delta)
);

/// `RotateGesture`: two fingers turning around each other.
pub struct RotateGesture {
    minimum_delta: f32,
    callbacks: Callbacks<RotateValue>,
}

impl RotateGesture {
    pub fn new() -> Self {
        Self {
            minimum_delta: GESTURE.rotate_degrees.to_radians(),
            callbacks: Callbacks::default(),
        }
    }
}

impl Default for RotateGesture {
    fn default() -> Self {
        Self::new()
    }
}

gesture!(
    RotateGesture,
    RotateRecognizer,
    RotateValue,
    |g: &RotateGesture| RotateRecognizer::new(g.minimum_delta)
);

/// `SequenceGesture`: the first gesture, then the second from where the first ended.
pub struct SequenceGesture<A: Gesture, B: Gesture> {
    first: A,
    second: B,
    callbacks: Callbacks<SequenceValue<A::Value, B::Value>>,
}

impl<A: Gesture, B: Gesture> SequenceGesture<A, B> {
    pub fn on_changed(
        mut self,
        callback: impl Into<Callback<SequenceValue<A::Value, B::Value>, ()>>,
    ) -> Self {
        self.callbacks.changed.push(callback.into());
        self
    }

    pub fn on_ended(
        mut self,
        callback: impl Into<Callback<SequenceValue<A::Value, B::Value>, ()>>,
    ) -> Self {
        self.callbacks.ended = Some(callback.into());
        self
    }
}

impl<A: Gesture, B: Gesture> Gesture for SequenceGesture<A, B>
where
    A::Value: Clone,
    B::Value: Clone,
{
    type Recognizer = SequenceRecognizer<A::Recognizer, B::Recognizer>;
    type Value = SequenceValue<A::Value, B::Value>;

    fn recognizer(&self) -> Self::Recognizer {
        SequenceRecognizer::new(self.first.recognizer(), self.second.recognizer())
    }

    fn callbacks(&self) -> Callbacks<Self::Value> {
        self.callbacks.clone()
    }
}

// The pointers of a window: who has claimed each one. A gesture that begins claims its pointer, so the
// gestures of the views above it, which see the event later, fail; a high-priority gesture that can still
// begin keeps the others from delivering until it fails.
#[derive(Default)]
struct Pointer {
    claimed: Option<u64>,
    finished: bool,
    contenders: Vec<(u64, Priority, bool)>,
    held: Vec<(u64, Box<dyn FnOnce()>)>,
}

impl Pointer {
    fn can_begin(&self, rank: Priority) -> bool {
        self.contenders
            .iter()
            .any(|(_, priority, possible)| *possible && *priority == rank)
    }

    fn outranked(&self, id: u64) -> bool {
        self.contenders
            .iter()
            .take_while(|(other, ..)| *other != id)
            .any(|(_, priority, possible)| *possible && *priority == Priority::Normal)
    }

    fn rank(&self, id: u64) -> usize {
        self.contenders
            .iter()
            .position(|(other, ..)| *other == id)
            .unwrap_or(usize::MAX)
    }

    fn settled(&mut self, id: u64) {
        if let Some(entry) = self.contenders.iter_mut().find(|(other, ..)| *other == id) {
            entry.2 = false;
        }
    }
}

thread_local! {
    static POINTERS: RefCell<HashMap<u64, Pointer>> = RefCell::new(HashMap::new());
    static NEXT_ENGINE: Cell<u64> = const { Cell::new(1) };
    static CLOCK: Instant = Instant::now();
}

fn now_ms() -> f64 {
    CLOCK.with(|clock| clock.elapsed().as_secs_f64() * 1000.0)
}

fn with_pointer<R>(id: u64, run: impl FnOnce(&mut Pointer) -> R) -> R {
    POINTERS.with(|pointers| run(pointers.borrow_mut().entry(id).or_default()))
}

struct Engine<R: Recognizer> {
    id: u64,
    priority: Priority,
    recognizer: R,
    origin: Point,
    armed: bool,
    callbacks: Callbacks<R::Value>,
    hovered: bool,
    cursor: Point,
    pinch: Option<(f32, f32)>,
}

fn pointer_input(event: &PointerEventData, phase: Phase, origin: Point) -> (Input, u64) {
    let (id, global) = match event {
        PointerEventData::Mouse(mouse) => (0, mouse.global_location),
        PointerEventData::Touch(touch) => (touch.finger_id + 1, touch.global_location),
    };
    let at = ((global.x as f32) - origin.0, (global.y as f32) - origin.1);
    (
        Input {
            id,
            phase,
            at,
            time: now_ms(),
        },
        id,
    )
}

impl<R: Recognizer + 'static> Engine<R>
where
    R::Value: Clone + 'static,
{
    fn handle(engine: &Rc<RefCell<Self>>, input: Input, pointer: u64) {
        if input.phase == Phase::Down {
            with_pointer(pointer, |state| {
                if state.finished {
                    *state = Pointer::default();
                }
                let (id, priority) = (engine.borrow().id, engine.borrow().priority);
                // One finger never begins a pinch or a rotation, so no gesture waits for those to fail.
                state.contenders.push((id, priority, !R::TRACKPAD));
            });
        }
        let step = engine.borrow_mut().recognizer.feed(input);
        Self::settle(engine, step, pointer);
        Self::arm(engine, pointer);
        if matches!(input.phase, Phase::Up | Phase::Cancel) {
            with_pointer(pointer, |state| state.finished = true);
        }
    }

    fn arm(engine: &Rc<RefCell<Self>>, pointer: u64) {
        {
            let mut engine = engine.borrow_mut();
            if engine.armed || engine.recognizer.deadline().is_none() {
                return;
            }
            engine.armed = true;
        }
        let engine = engine.clone();
        let ticker = RenderingTicker::get();
        let waker = try_consume_root_context::<Timers>()
            .map(|timers| (timers, Platform::get().current_window()));
        spawn(async move {
            let mut woken_for = None;
            loop {
                let deadline = engine.borrow().recognizer.deadline();
                // The ticker fires only after a drawn frame, so a still press asks for one at its deadline.
                if let (Some((timers, window)), Some(deadline)) = (&waker, deadline)
                    && (woken_for != Some(deadline) || now_ms() >= deadline)
                {
                    woken_for = Some(deadline);
                    let window = window.clone();
                    let delay = Duration::from_secs_f64((deadline - now_ms()).max(0.0) / 1000.0);
                    timers.after(delay, move || window.send(UserEvent::RequestRedraw));
                }
                ticker.tick().await;
                let (step, more) = {
                    let mut engine = engine.borrow_mut();
                    let step = engine.recognizer.elapse(now_ms());
                    (step, engine.recognizer.deadline().is_some())
                };
                Self::settle(&engine, step, pointer);
                if !more {
                    engine.borrow_mut().armed = false;
                    break;
                }
            }
        });
    }

    fn settle(engine: &Rc<RefCell<Self>>, step: Step<R::Value>, pointer: u64) {
        let (id, priority) = {
            let engine = engine.borrow();
            (engine.id, engine.priority)
        };
        let deliver = |step: Step<R::Value>| -> Box<dyn FnOnce()> {
            let engine = engine.clone();
            Box::new(move || {
                let callbacks = engine.borrow().callbacks.clone();
                match step {
                    Step::Began(value) | Step::Changed(value) => {
                        for changed in &callbacks.changed {
                            changed.call(value.clone());
                        }
                    }
                    Step::Ended(value) => {
                        for changed in &callbacks.changed {
                            changed.call(value.clone());
                        }
                        if let Some(ended) = &callbacks.ended {
                            ended.call(value);
                        }
                        for reset in &callbacks.reset {
                            reset.call(());
                        }
                    }
                    Step::Cancelled | Step::Failed => {
                        for reset in &callbacks.reset {
                            reset.call(());
                        }
                    }
                    Step::Idle => {}
                }
            })
        };
        match step {
            Step::Idle => {}
            Step::Failed | Step::Cancelled => {
                deliver(step)();
                let released = with_pointer(pointer, |state| {
                    state.settled(id);
                    if !state.can_begin(Priority::High) && state.claimed.is_none() {
                        let mut held = std::mem::take(&mut state.held);
                        held.sort_by_key(|(holder, _)| state.rank(*holder));
                        held
                    } else {
                        Vec::new()
                    }
                });
                if let Some(&(holder, _)) = released.first() {
                    let blocked = with_pointer(pointer, |state| state.outranked(holder));
                    if blocked {
                        with_pointer(pointer, |state| state.held.extend(released));
                    } else {
                        let (won, others): (Vec<_>, Vec<_>) = released
                            .into_iter()
                            .partition(|(owner, _)| *owner == holder);
                        with_pointer(pointer, |state| {
                            state.claimed = Some(holder);
                            state.held.extend(others);
                        });
                        won.into_iter().for_each(|(_, delivery)| delivery());
                    }
                }
            }
            recognized => {
                if priority == Priority::Simultaneous {
                    deliver(recognized)();
                    return;
                }
                enum Fate {
                    Deliver,
                    Hold,
                    Fail,
                }
                let fate = with_pointer(pointer, |state| match state.claimed {
                    Some(owner) if owner != id => {
                        state.settled(id);
                        Fate::Fail
                    }
                    _ if priority != Priority::High
                        && (state.can_begin(Priority::High) || state.outranked(id)) =>
                    {
                        Fate::Hold
                    }
                    _ => {
                        state.settled(id);
                        state.claimed = Some(id);
                        state.held.clear();
                        Fate::Deliver
                    }
                });
                match fate {
                    Fate::Deliver => deliver(recognized)(),
                    Fate::Hold => {
                        with_pointer(pointer, |state| state.held.push((id, deliver(recognized))))
                    }
                    Fate::Fail => {
                        engine.borrow_mut().recognizer.fail();
                        deliver(Step::Failed)();
                    }
                }
            }
        }
    }
}

/// A pinch or a rotation on a trackpad, as the runner reads it: `Magnify` carries the change in magnification
/// (`NSEvent.magnification`) and `Rotate` the change in degrees, counter-clockwise (`NSEvent.rotation`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TrackpadKind {
    Magnify(f32),
    Rotate(f32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrackpadPhase {
    Began,
    Changed,
    Ended,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trackpad {
    pub phase: TrackpadPhase,
    pub kind: TrackpadKind,
}

type Target = (Weak<dyn Any>, Box<dyn Fn(Trackpad)>);

thread_local! {
    static TRACKPAD_TARGETS: RefCell<Vec<Target>> = RefCell::new(Vec::new());
}

const TRACKPAD_FINGER: u64 = 1 << 48;
const TRACKPAD_SPAN: f32 = 100.0;

/// Gives a trackpad pinch or rotation to the `MagnifyGesture` and `RotateGesture` of the views under the
/// pointer, as the two fingers it stands for. The macOS runner calls it; the Wayland one has no source yet.
pub fn trackpad(event: Trackpad) {
    TRACKPAD_TARGETS.with(|targets| {
        let mut list = std::mem::take(&mut *targets.borrow_mut());
        list.retain(|(engine, _)| engine.strong_count() > 0);
        for (_, send) in list.iter().rev() {
            send(event);
        }
        list.append(&mut targets.borrow_mut());
        *targets.borrow_mut() = list;
    });
}

fn add_trackpad_target(target: Target) {
    TRACKPAD_TARGETS.with(|targets| {
        let mut targets = targets.borrow_mut();
        targets.retain(|(engine, _)| engine.strong_count() > 0);
        targets.push(target);
    });
}

impl<R: Recognizer + 'static> Engine<R>
where
    R::Value: Clone + 'static,
{
    fn trackpad(engine: &Rc<RefCell<Self>>, event: Trackpad) {
        let began = engine.borrow().pinch.is_none();
        if began && !engine.borrow().hovered {
            return;
        }
        let center = engine.borrow().cursor;
        let fingers = |scale: f32, turned: f32| {
            let half = TRACKPAD_SPAN * scale / 2.0;
            let (sin, cos) = turned.sin_cos();
            [
                (center.0 - half * cos, center.1 - half * sin),
                (center.0 + half * cos, center.1 + half * sin),
            ]
        };
        let send = |phase: Phase, at: [Point; 2]| {
            for (index, at) in at.into_iter().enumerate() {
                let id = TRACKPAD_FINGER + index as u64;
                let input = Input {
                    id,
                    phase,
                    at,
                    time: now_ms(),
                };
                Self::handle(engine, input, id);
            }
        };
        if began && event.phase != TrackpadPhase::Ended {
            engine.borrow_mut().pinch = Some((1.0, 0.0));
            send(Phase::Down, fingers(1.0, 0.0));
        }
        let Some((scale, turned)) = engine.borrow().pinch else {
            return;
        };
        let (scale, turned) = match event.kind {
            TrackpadKind::Magnify(delta) => ((scale + delta).max(0.05), turned),
            TrackpadKind::Rotate(degrees) => (scale, turned - degrees.to_radians()),
        };
        engine.borrow_mut().pinch = Some((scale, turned));
        if event.phase == TrackpadPhase::Ended {
            send(Phase::Up, fingers(scale, turned));
            engine.borrow_mut().pinch = None;
        } else {
            send(Phase::Move, fingers(scale, turned));
        }
    }
}

// The other buttons of a mouse make no gesture, as in SwiftUI.
fn is_main_button(event: &PointerEventData) -> bool {
    event
        .button()
        .is_none_or(|button| button == MouseButton::Left)
}

#[doc(hidden)]
pub trait Handlers {
    fn down(&self, event: &PointerEventData);
    fn moved(&self, event: &PointerEventData);
    fn up(&self, event: &PointerEventData);
    fn cancel(&self, event: &TouchEventData);
    fn hover(&self, event: &PointerEventData, inside: bool);
}

struct Wired<G: Gesture> {
    engine: Rc<RefCell<Engine<G::Recognizer>>>,
}

impl<G: Gesture> Wired<G>
where
    G::Value: Clone,
{
    fn feed(&self, event: &PointerEventData, phase: Phase) {
        let origin = self.engine.borrow().origin;
        let (input, pointer) = pointer_input(event, phase, origin);
        Engine::handle(&self.engine, input, pointer);
    }
}

impl<G: Gesture> Handlers for Wired<G>
where
    G::Value: Clone,
{
    fn down(&self, event: &PointerEventData) {
        if !is_main_button(event) {
            return;
        }
        let local = event.element_location();
        let (global, _) = pointer_input(event, Phase::Down, (0.0, 0.0));
        self.engine.borrow_mut().origin =
            (global.at.0 - local.x as f32, global.at.1 - local.y as f32);
        self.feed(event, Phase::Down);
    }

    fn moved(&self, event: &PointerEventData) {
        let local = event.element_location();
        self.engine.borrow_mut().cursor = (local.x as f32, local.y as f32);
        self.feed(event, Phase::Move);
    }

    fn hover(&self, event: &PointerEventData, inside: bool) {
        let mut engine = self.engine.borrow_mut();
        engine.hovered = inside;
        if inside {
            let local = event.element_location();
            engine.cursor = (local.x as f32, local.y as f32);
        }
    }

    fn up(&self, event: &PointerEventData) {
        if is_main_button(event) {
            self.feed(event, Phase::Up);
        }
    }

    fn cancel(&self, event: &TouchEventData) {
        let origin = self.engine.borrow().origin;
        let pointer = event.finger_id + 1;
        let input = Input {
            id: pointer,
            phase: Phase::Cancel,
            at: (
                event.global_location.x as f32 - origin.0,
                event.global_location.y as f32 - origin.1,
            ),
            time: now_ms(),
        };
        Engine::handle(&self.engine, input, pointer);
    }
}

/// What a gesture modifier takes: one gesture, or gestures put together.
pub trait Attachable {
    #[doc(hidden)]
    fn handlers(self, priority: Priority) -> Vec<Box<dyn Handlers>>;

    /// Both recognize at once.
    fn simultaneously<O: Attachable>(self, other: O) -> Combined
    where
        Self: Sized,
    {
        Combined(
            [
                self.handlers(Priority::Simultaneous),
                other.handlers(Priority::Simultaneous),
            ]
            .into_iter()
            .flatten()
            .collect(),
        )
    }

    /// `self` is tried first: while it can still begin, `other` waits, and when it does, `other` fails.
    fn exclusively<O: Attachable>(self, other: O) -> Combined
    where
        Self: Sized,
    {
        Combined(
            [
                self.handlers(Priority::Normal),
                other.handlers(Priority::Normal),
            ]
            .into_iter()
            .flatten()
            .collect(),
        )
    }
}

pub struct Combined(Vec<Box<dyn Handlers>>);

impl Attachable for Combined {
    fn handlers(self, _: Priority) -> Vec<Box<dyn Handlers>> {
        self.0
    }
}

impl<G: Gesture + 'static> Attachable for G
where
    G::Value: Clone,
{
    fn handlers(self, priority: Priority) -> Vec<Box<dyn Handlers>> {
        let engine = use_hook(|| {
            let id = NEXT_ENGINE.with(|next| next.replace(next.get() + 1));
            let engine = Rc::new(RefCell::new(Engine {
                id,
                priority,
                recognizer: self.recognizer(),
                origin: (0.0, 0.0),
                armed: false,
                callbacks: self.callbacks(),
                hovered: false,
                cursor: (0.0, 0.0),
                pinch: None,
            }));
            if <G::Recognizer as Recognizer>::TRACKPAD {
                let weak = Rc::downgrade(&engine);
                add_trackpad_target((
                    weak.clone(),
                    Box::new(move |event| {
                        if let Some(engine) = weak.upgrade() {
                            Engine::trackpad(&engine, event);
                        }
                    }),
                ));
            }
            engine
        });
        {
            let mut wired = engine.borrow_mut();
            wired.callbacks = self.callbacks();
            wired.priority = priority;
        }
        vec![Box::new(Wired::<G> { engine })]
    }
}

/// Attaches gestures to a view: what `.gesture`, `.simultaneous_gesture` and `.high_priority_gesture` do. None begins
/// on a view that is not `enabled`.
pub(crate) fn attach<E: EventHandlersExt>(
    mut element: E,
    gesture: impl Attachable,
    priority: Priority,
    enabled: bool,
) -> E {
    let entered = earlier(&mut element, EventName::PointerEnter);
    let left = earlier(&mut element, EventName::PointerLeave);
    let pressed = earlier(&mut element, EventName::PointerDown);
    let dragged = earlier(&mut element, EventName::GlobalPointerMove);
    let released = earlier(&mut element, EventName::GlobalPointerUp);
    let cancelled = earlier(&mut element, EventName::TouchCancel);
    let handlers: Rc<Vec<Box<dyn Handlers>>> = Rc::new(gesture.handlers(priority));
    let (down, moved, up) = (handlers.clone(), handlers.clone(), handlers.clone());
    let (enter, leave, cancel) = (handlers.clone(), handlers.clone(), handlers);
    element
        .on_pointer_enter(move |event: Event<PointerEventData>| {
            enter
                .iter()
                .for_each(|handler| handler.hover(&event, enabled));
            entered(event);
        })
        .on_pointer_leave(move |event: Event<PointerEventData>| {
            leave
                .iter()
                .for_each(|handler| handler.hover(&event, false));
            left(event);
        })
        // The gestures a view already had hear the press first: of two that can begin, the one attached first wins.
        .on_pointer_down(move |event: Event<PointerEventData>| {
            let data = event.data().clone();
            pressed(event);
            if enabled {
                down.iter().for_each(|handler| handler.down(&data));
            }
        })
        .on_global_pointer_move(move |event: Event<PointerEventData>| {
            moved.iter().for_each(|handler| handler.moved(&event));
            dragged(event);
        })
        .on_global_pointer_up(move |event: Event<PointerEventData>| {
            up.iter().for_each(|handler| handler.up(&event));
            released(event);
        })
        .on_touch_cancel(move |event: Event<TouchEventData>| {
            cancel.iter().for_each(|handler| handler.cancel(&event));
            cancelled(event);
        })
}

/// Data of an event an element hears through one handler.
pub(crate) trait Heard: Sized {
    fn handler(handler: EventHandlerType) -> Option<EventHandler<Event<Self>>>;
}

macro_rules! heard {
    ($($data:ty => $kind:ident),+ $(,)?) => {
        $(impl Heard for $data {
            fn handler(handler: EventHandlerType) -> Option<EventHandler<Event<Self>>> {
                match handler {
                    EventHandlerType::$kind(handler) => Some(handler),
                    _ => None,
                }
            }
        })+
    };
}

heard!(
    PointerEventData => Pointer,
    MouseEventData => Mouse,
    TouchEventData => Touch,
    KeyboardEventData => Keyboard,
);

// The handler an element already has for `name`: a second one replaces it.
pub(crate) fn earlier<D: Heard + 'static>(
    element: &mut impl EventHandlersExt,
    name: EventName,
) -> impl Fn(Event<D>) + 'static {
    let handler = element
        .event_handlers_mut()
        .remove(&name)
        .and_then(D::handler);
    move |event| {
        if let Some(handler) = &handler {
            handler.call(event);
        }
    }
}

/// SwiftUI's `HoverPhase`: where the pointer is over a view, in its points, or that it left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HoverPhase {
    Active(Point),
    Ended,
}

/// What `.on_continuous_hover` does. A press that began on the view stops it until the release, as in SwiftUI.
pub(crate) fn use_continuous_hover<E: EventHandlersExt>(
    mut element: E,
    perform: Callback<HoverPhase, ()>,
) -> E {
    let is_held = use_hook(|| Rc::new(Cell::new(false)));
    let is_inside = use_hook(|| Rc::new(Cell::new(false)));
    let down = earlier(&mut element, EventName::MouseDown);
    let over = earlier(&mut element, EventName::MouseMove);
    let left = earlier(&mut element, EventName::PointerLeave);
    let released = earlier(&mut element, EventName::GlobalPointerUp);
    let (held, inside, moved) = (is_held.clone(), is_inside.clone(), perform.clone());
    let (pressed, leaving, leave) = (is_held.clone(), is_inside.clone(), perform.clone());
    let released_hold = is_held.clone();
    element
        .on_mouse_down(move |event: Event<MouseEventData>| {
            down(event);
            pressed.set(true);
        })
        .on_mouse_move(move |event: Event<MouseEventData>| {
            let at = event.element_location;
            over(event);
            inside.set(true);
            if !held.get() {
                moved.call(HoverPhase::Active((at.x as f32, at.y as f32)));
            }
        })
        .on_pointer_leave(move |event: Event<PointerEventData>| {
            left(event);
            if leaving.replace(false) && !is_held.get() {
                leave.call(HoverPhase::Ended);
            }
        })
        .on_global_pointer_up(move |event: Event<PointerEventData>| {
            released(event);
            if released_hold.replace(false) && !is_inside.get() {
                perform.call(HoverPhase::Ended);
            }
        })
}

#[cfg(test)]
mod tests {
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
            let follow =
                drag().on_changed(move |drag: DragValue| left.set(drag.translation.0 / 2.0));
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
}
