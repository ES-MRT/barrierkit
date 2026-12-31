use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

use freya_core::prelude::*;

use crate::animation::{effective, transaction_at};
use crate::app::use_animation_timeline;
use crate::charts::Series;
use crate::styles::Animation;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Data {
    pub series: Vec<Series>,
    pub domain: (f64, f64),
    /// The marks of the value axis, each with how much of it shows.
    pub ticks: Vec<(f64, f64)>,
}

impl Data {
    fn span(&self) -> f64 {
        (self.domain.1 - self.domain.0).max(f64::EPSILON)
    }

    fn shows(&self, tick: f64) -> f64 {
        self.ticks
            .iter()
            .find(|(at, _)| *at == tick)
            .map_or(0.0, |(_, shown)| *shown)
    }

    fn value(&self, series: usize, index: usize) -> f64 {
        self.series
            .get(series)
            .and_then(|series| series.values.get(index))
            .copied()
            .unwrap_or(0.0)
    }
}

struct Change {
    start: Instant,
    animation: Animation,
    from: Data,
    to: Data,
}

impl Change {
    fn left(&self, now: Instant) -> f64 {
        let elapsed = now.saturating_duration_since(self.start).as_secs_f32() * 1000.0;
        let duration = self.animation.duration_ms() as f32;
        if elapsed >= duration {
            0.0
        } else {
            1.0 - f64::from(self.animation.progress(elapsed / duration))
        }
    }

    fn running(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.start).as_millis()
            < u128::from(self.animation.duration_ms())
    }
}

// SwiftUI adds up the animations of a value that changes again midway, so place and speed carry on (docs/research/macos-control-metrics.md).
// Swift Charts moves each place on the plot in a straight line from the old scale to the new one, so what blends is each value over its span.
fn blended(target: &Data, changes: &[Change], now: Instant) -> Data {
    let left: Vec<f64> = changes.iter().map(|change| change.left(now)).collect();
    let sum = |at: &dyn Fn(&Data) -> f64| {
        changes
            .iter()
            .zip(&left)
            .fold(at(target), |sum, (change, left)| {
                sum + left * (at(&change.from) - at(&change.to))
            })
    };
    let scale = sum(&|data| 1.0 / data.span()).max(f64::EPSILON);
    let moved = |at: &dyn Fn(&Data) -> f64| sum(&|data| at(data) / data.span()) / scale;
    let mut ticks: Vec<f64> = changes
        .iter()
        .flat_map(|change| [&change.from, &change.to])
        .chain([target])
        .flat_map(|data| data.ticks.iter().map(|(tick, _)| *tick))
        .collect();
    ticks.sort_by(f64::total_cmp);
    ticks.dedup();
    Data {
        series: target
            .series
            .iter()
            .enumerate()
            .map(|(s, series)| Series {
                name: series.name.clone(),
                values: (0..series.values.len())
                    .map(|i| moved(&|data| data.value(s, i)))
                    .collect(),
            })
            .collect(),
        domain: (moved(&|data| data.domain.0), moved(&|data| data.domain.1)),
        ticks: ticks
            .into_iter()
            .map(|tick| (tick, sum(&|data| data.shows(tick)).clamp(0.0, 1.0)))
            .filter(|(_, shown)| *shown > 0.0)
            .collect(),
    }
}

pub(super) fn use_animated_data(target: Data, animation: Animation) -> Data {
    let state = use_hook(|| Rc::new(RefCell::new((target.clone(), Vec::<Change>::new()))));
    let (last, changes) = &mut *state.borrow_mut();
    let now = Instant::now();
    if *last != target {
        let animation = effective(
            transaction_at(now).unwrap_or(animation),
            crate::theme::resolved().reduced_motion,
        );
        let from = std::mem::replace(last, target.clone());
        if animation.duration_ms() == 0 {
            changes.clear();
        } else {
            changes.push(Change {
                start: now,
                animation,
                from,
                to: target.clone(),
            });
        }
    }
    changes.retain(|change| change.running(now));
    use_animation_timeline(!changes.is_empty());
    if changes.is_empty() {
        return target;
    }
    blended(&target, changes, now)
}

#[cfg(test)]
mod tests {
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
}
