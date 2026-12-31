use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

use freya_core::prelude::*;

use crate::animation::{effective, now, transaction};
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
    let now = now();
    if *last != target {
        let animation = effective(
            transaction().unwrap_or(animation),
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
mod tests;
