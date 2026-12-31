#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Linear {
    pub domain: (f64, f64),
    pub range: (f64, f64),
}

impl Linear {
    pub fn map(&self, value: f64) -> f64 {
        let (d0, d1) = self.domain;
        let (r0, r1) = self.range;
        if d1 == d0 {
            return (r0 + r1) / 2.0;
        }
        r0 + (value - d0) / (d1 - d0) * (r1 - r0)
    }
}

pub fn nice_ticks(min: f64, max: f64, desired: usize) -> Vec<f64> {
    let (min, max) = if max > min {
        (min, max)
    } else {
        (min - 1.0, min + 1.0)
    };
    let raw = (max - min) / desired.max(1) as f64;
    let magnitude = 10f64.powf(raw.log10().floor());
    let step = [1.0, 2.0, 5.0, 10.0]
        .into_iter()
        .map(|factor| factor * magnitude)
        .find(|step| *step >= raw)
        .unwrap_or(10.0 * magnitude);
    if !(step > 0.0 && step.is_finite()) {
        return vec![min, max];
    }
    let first = (min / step).floor() as i64;
    let last = (max / step).ceil() as i64;
    (first..=last).map(|i| i as f64 * step).collect()
}

/// Where each value starts and ends; positive and negative ones each stack from zero, as d3's `stackOffsetDiverging`.
pub fn stack(series: &[&[f64]]) -> Vec<Vec<(f64, f64)>> {
    let len = series.iter().map(|values| values.len()).max().unwrap_or(0);
    let mut ends = vec![[0.0; 2]; len];
    series
        .iter()
        .map(|values| {
            values
                .iter()
                .zip(&mut ends)
                .map(|(value, ends)| {
                    let end = &mut ends[usize::from(*value < 0.0)];
                    let start = *end;
                    *end += value;
                    (start, *end)
                })
                .collect()
        })
        .collect()
}

pub fn sector_angles(values: &[f64]) -> Vec<(f32, f32)> {
    let total: f64 = values.iter().copied().filter(|v| *v > 0.0).sum();
    let mut start = -90.0f32;
    values
        .iter()
        .map(|value| {
            let sweep = if total > 0.0 {
                (value.max(0.0) / total * 360.0) as f32
            } else {
                0.0
            };
            let sector = (start, sweep);
            start += sweep;
            sector
        })
        .collect()
}

pub fn sector_at(angles: &[(f32, f32)], (dx, dy): (f32, f32), radii: (f32, f32)) -> Option<usize> {
    let distance = dx.hypot(dy);
    if distance < radii.0 || distance > radii.1 {
        return None;
    }
    let angle = (dy.atan2(dx).to_degrees() + 90.0).rem_euclid(360.0) - 90.0;
    angles
        .iter()
        .position(|(start, sweep)| (*start..start + sweep).contains(&angle))
}

pub fn monotone_controls(points: &[(f64, f64)]) -> Vec<[(f64, f64); 2]> {
    let n = points.len();
    if n < 2 {
        return Vec::new();
    }
    let slopes: Vec<f64> = points
        .windows(2)
        .map(|w| match w[1].0 - w[0].0 {
            0.0 => 0.0,
            dx => (w[1].1 - w[0].1) / dx,
        })
        .collect();
    let mut tangents = vec![0.0; n];
    tangents[0] = slopes[0];
    tangents[n - 1] = slopes[n - 2];
    for i in 1..n - 1 {
        tangents[i] = if slopes[i - 1] * slopes[i] <= 0.0 {
            0.0
        } else {
            (slopes[i - 1] + slopes[i]) / 2.0
        };
    }
    for i in 0..n - 1 {
        if slopes[i] == 0.0 {
            tangents[i] = 0.0;
            tangents[i + 1] = 0.0;
            continue;
        }
        let (a, b) = (tangents[i] / slopes[i], tangents[i + 1] / slopes[i]);
        let h = a.hypot(b);
        if h > 3.0 {
            tangents[i] = 3.0 / h * a * slopes[i];
            tangents[i + 1] = 3.0 / h * b * slopes[i];
        }
    }
    (0..n - 1)
        .map(|i| {
            let (x0, y0) = points[i];
            let (x1, y1) = points[i + 1];
            let dx = (x1 - x0) / 3.0;
            [
                (x0 + dx, y0 + tangents[i] * dx),
                (x1 - dx, y1 - tangents[i + 1] * dx),
            ]
        })
        .collect()
}

// Byron & Wattenberg, "Stacked Graphs – Geometry & Aesthetics" (2008): the baseline that minimizes weighted wiggle, as d3.stackOffsetWiggle.
fn wiggle_baseline(series: &[Vec<f64>]) -> Vec<f64> {
    let len = series.iter().map(Vec::len).min().unwrap_or(0);
    let mut baseline = vec![0.0; len];
    for j in 1..len {
        let (mut total, mut weighted) = (0.0, 0.0);
        let mut below = 0.0;
        for values in series {
            let change = values[j] - values[j - 1];
            weighted += values[j] * (below + change / 2.0);
            below += change;
            total += values[j];
        }
        baseline[j] = baseline[j - 1] - if total > 0.0 { weighted / total } else { 0.0 };
    }
    baseline
}

fn inside_out(series: &[Vec<f64>]) -> Vec<usize> {
    let peak = |values: &Vec<f64>| {
        values
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .map_or(0, |(i, _)| i)
    };
    let mut by_peak: Vec<usize> = (0..series.len()).collect();
    by_peak.sort_by_key(|i| peak(&series[*i]));
    let (mut top, mut bottom) = (Vec::new(), Vec::new());
    let (mut top_sum, mut bottom_sum) = (0.0, 0.0);
    for i in by_peak {
        let sum: f64 = series[i].iter().sum();
        if top_sum < bottom_sum {
            top.push(i);
            top_sum += sum;
        } else {
            bottom.push(i);
            bottom_sum += sum;
        }
    }
    bottom.reverse();
    bottom.into_iter().chain(top).collect()
}

pub fn stream_bands(series: &[Vec<f64>]) -> (Vec<usize>, Vec<Vec<(f64, f64)>>) {
    let order = inside_out(series);
    let ordered: Vec<Vec<f64>> = order.iter().map(|i| series[*i].clone()).collect();
    let baseline = wiggle_baseline(&ordered);
    let len = baseline.len();
    let totals: Vec<f64> = (0..len)
        .map(|j| ordered.iter().map(|v| v[j]).sum())
        .collect();
    let center = (0..len).map(|j| baseline[j] + totals[j] / 2.0).sum::<f64>() / len.max(1) as f64;
    let mut lower: Vec<f64> = baseline.iter().map(|b| b - center).collect();
    let bands = ordered
        .iter()
        .map(|values| {
            (0..len)
                .map(|j| {
                    let band = (lower[j], lower[j] + values[j]);
                    lower[j] = band.1;
                    band
                })
                .collect()
        })
        .collect();
    (order, bands)
}

pub fn monotone_samples(points: &[(f64, f64)], steps: usize) -> Vec<(f64, f64)> {
    let Some(first) = points.first() else {
        return Vec::new();
    };
    let mut samples = vec![*first];
    for (controls, (start, end)) in monotone_controls(points)
        .iter()
        .zip(points.iter().zip(&points[1..]))
    {
        for step in 1..=steps.max(1) {
            let t = step as f64 / steps.max(1) as f64;
            let u = 1.0 - t;
            let bezier = |a: f64, b: f64, c: f64, d: f64| {
                u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d
            };
            samples.push((
                bezier(start.0, controls[0].0, controls[1].0, end.0),
                bezier(start.1, controls[0].1, controls[1].1, end.1),
            ));
        }
    }
    samples
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Window {
    pub start: f64,
    pub span: f64,
}

impl Window {
    pub fn full(total: f64) -> Self {
        Self {
            start: 0.0,
            span: total.max(1.0),
        }
    }

    pub fn fraction(&self, position: f64) -> f64 {
        (position - self.start) / self.span
    }

    pub fn position(&self, fraction: f64) -> f64 {
        self.start + fraction * self.span
    }

    fn clamped(self, total: f64) -> Self {
        let span = self.span.min(total.max(1.0));
        Self {
            start: self.start.clamp(0.0, (total - span).max(0.0)),
            span,
        }
    }

    pub fn zoom_at(self, fraction: f64, factor: f64, total: f64, min_span: f64) -> Self {
        let anchor = self.position(fraction);
        let span = (self.span / factor).clamp(min_span.min(total), total.max(1.0));
        Self {
            start: anchor - fraction * span,
            span,
        }
        .clamped(total)
    }

    pub fn pan(self, delta: f64, total: f64) -> Self {
        Self {
            start: self.start + delta,
            ..self
        }
        .clamped(total)
    }
}

#[cfg(test)]
mod tests;
