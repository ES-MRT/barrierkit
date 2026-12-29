use std::hash::{DefaultHasher, Hash, Hasher};

use ctdesign::{Rgba, smoothstep};
use freya_core::prelude::*;
use freya_engine::prelude::{BlendMode, Color4f, Paint, Point as SkPoint};

use crate::canvas::{Canvas, CanvasContext};
use crate::styles::{ControlState, Paints, ShapeStyle};

// Skia's patch blends its corners linearly; a cell is drawn as this many smaller patches a side so the eased blend shows.
const STEPS: usize = 8;

/// SwiftUI's `MeshGradient`: a grid of `width` by `height` colors, each at its unit point, blended across the view.
#[derive(Clone, PartialEq)]
pub struct MeshGradient {
    width: usize,
    height: usize,
    points: Vec<(f32, f32)>,
    colors: Vec<ShapeStyle>,
    smooths_colors: bool,
}

impl MeshGradient {
    /// `points` and `colors` run row by row and hold `width * height` items each; a mesh with another count draws nothing.
    pub fn new(
        width: usize,
        height: usize,
        points: Vec<(f32, f32)>,
        colors: Vec<ShapeStyle>,
    ) -> Self {
        Self {
            width,
            height,
            points,
            colors,
            smooths_colors: true,
        }
    }

    /// `false` blends in straight lines between the points; the default holds each color around its point.
    pub fn smooths_colors(mut self, smooths_colors: bool) -> Self {
        self.smooths_colors = smooths_colors;
        self
    }
}

impl Component for MeshGradient {
    fn render(&self) -> impl IntoElement {
        let paints = Paints::current(ControlState::default());
        let mesh = Mesh {
            width: self.width,
            height: self.height,
            points: self.points.clone(),
            colors: self.colors.iter().map(|tone| paints.color(tone)).collect(),
            smooths_colors: self.smooths_colors,
        };
        let complete = self.width >= 2
            && self.height >= 2
            && mesh.points.len() == self.width * self.height
            && mesh.colors.len() == mesh.points.len();
        rect().expanded().maybe_child(complete.then(|| {
            Canvas::new(mesh.revision(), move |context: &mut CanvasContext| {
                mesh.paint(context)
            })
        }))
    }
}

struct Mesh {
    width: usize,
    height: usize,
    points: Vec<(f32, f32)>,
    colors: Vec<Rgba>,
    smooths_colors: bool,
}

impl Mesh {
    fn revision(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        (self.width, self.height, self.smooths_colors).hash(&mut hasher);
        self.points
            .iter()
            .flat_map(|&(x, y)| [x, y])
            .chain(
                self.colors
                    .iter()
                    .flat_map(|tone| [tone.r, tone.g, tone.b, tone.a]),
            )
            .for_each(|value| value.to_bits().hash(&mut hasher));
        hasher.finish()
    }

    fn cell(&self, row: usize, column: usize) -> Cell {
        let tone = |row: usize, column: usize| {
            let tone = self.colors[row * self.width + column];
            [tone.r, tone.g, tone.b, tone.a]
        };
        let along = |row: usize, column: usize| {
            if column == 0 || column + 1 == self.width {
                return Tone::default();
            }
            slope(
                tone(row, column - 1),
                tone(row, column),
                tone(row, column + 1),
            )
        };
        let down = |row: usize, column: usize| {
            if row == 0 || row + 1 == self.height {
                return Tone::default();
            }
            slope(
                tone(row - 1, column),
                tone(row, column),
                tone(row + 1, column),
            )
        };
        let corners = |of: &dyn Fn(usize, usize) -> Tone| {
            [0, 1].map(|r| [0, 1].map(|c| of(row + r, column + c)))
        };
        Cell {
            tones: corners(&tone),
            along: corners(&along),
            down: corners(&down),
            smooth: self.smooths_colors,
        }
    }

    fn paint(&self, context: &mut CanvasContext) {
        let paint = Paint::default();
        let place = |(x, y): (f32, f32)| SkPoint::new(x * context.width, y * context.height);
        for row in 0..self.height - 1 {
            for column in 0..self.width - 1 {
                let at = |r: usize, c: usize| (row + r) * self.width + column + c;
                let corners = [at(0, 0), at(0, 1), at(1, 1), at(1, 0)];
                let quad = corners.map(|index| place(self.points[index]));
                let cell = self.cell(row, column);
                let position = |u: f32, v: f32| {
                    between(
                        between(quad[0], quad[1], u),
                        between(quad[3], quad[2], u),
                        v,
                    )
                };
                let tone = |u: f32, v: f32| {
                    let tone = cell.tone(u, v);
                    Color4f::new(tone.r, tone.g, tone.b, tone.a).to_color()
                };
                for step in 0..STEPS * STEPS {
                    let part = |index: usize| index as f32 / STEPS as f32;
                    let (u0, v0) = (part(step % STEPS), part(step / STEPS));
                    let (u1, v1) = (u0 + part(1), v0 + part(1));
                    let (a, b, c, d) = (
                        position(u0, v0),
                        position(u1, v0),
                        position(u1, v1),
                        position(u0, v1),
                    );
                    let third = |from: SkPoint, to: SkPoint| between(from, to, 1.0 / 3.0);
                    let cubics = [
                        a,
                        third(a, b),
                        third(b, a),
                        b,
                        third(b, c),
                        third(c, b),
                        c,
                        third(c, d),
                        third(d, c),
                        d,
                        third(d, a),
                        third(a, d),
                    ];
                    let patch = [tone(u0, v0), tone(u1, v0), tone(u1, v1), tone(u0, v1)];
                    context
                        .canvas
                        .draw_patch(&cubics, &patch, None, BlendMode::Dst, &paint);
                }
            }
        }
    }
}

fn between(from: SkPoint, to: SkPoint, t: f32) -> SkPoint {
    from + (to - from) * t
}

type Tone = [f32; 4];

fn mix(from: Tone, to: Tone, t: f32) -> Tone {
    std::array::from_fn(|channel| from[channel] + (to[channel] - from[channel]) * t)
}

// The slope at a color between two others: their mean step, or flat where it is the highest or the lowest.
fn slope(before: Tone, at: Tone, after: Tone) -> Tone {
    std::array::from_fn(|channel| {
        if (at[channel] - before[channel]) * (after[channel] - at[channel]) > 0.0 {
            (after[channel] - before[channel]) / 2.0
        } else {
            0.0
        }
    })
}

fn curve(ends: [Tone; 2], slopes: [Tone; 2], t: f32) -> Tone {
    let (near, far) = (t * (1.0 - t) * (1.0 - t), t * t * (t - 1.0));
    let line = mix(ends[0], ends[1], smoothstep(t));
    std::array::from_fn(|channel| {
        line[channel] + near * slopes[0][channel] + far * slopes[1][channel]
    })
}

/// One cell: `[row][column]` holds its corners, and the slopes of the color there along the row and down the column.
struct Cell {
    tones: [[Tone; 2]; 2],
    along: [[Tone; 2]; 2],
    down: [[Tone; 2]; 2],
    smooth: bool,
}

impl Cell {
    fn tone(&self, u: f32, v: f32) -> Rgba {
        let [r, g, b, a] = if self.smooth {
            let across = |row: usize| curve(self.tones[row], self.along[row], u);
            let down = |row: usize| mix(self.down[row][0], self.down[row][1], smoothstep(u));
            curve([across(0), across(1)], [down(0), down(1)], v)
        } else {
            let across = |row: usize| mix(self.tones[row][0], self.tones[row][1], u);
            mix(across(0), across(1), v)
        }
        .map(|channel| channel.clamp(0.0, 1.0));
        Rgba { r, g, b, a }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mesh(width: usize, levels: &[f32], smooths_colors: bool) -> Mesh {
        let gray = |level: &f32| Rgba {
            r: *level,
            g: *level,
            b: *level,
            a: 1.0,
        };
        Mesh {
            width,
            height: levels.len() / width,
            points: Vec::new(),
            colors: levels.iter().map(gray).collect(),
            smooths_colors,
        }
    }

    // The SwiftUI levels were read at the center of a pixel, in cells 128 wide.
    fn levels(mesh: &Mesh, column: usize) -> [f32; 5] {
        [0.0, 32.0, 64.0, 96.0, 127.0]
            .map(|x| mesh.cell(0, column).tone((x + 0.5) / 128.0, 0.0).r * 255.0)
    }

    fn near(shown: [f32; 5], swiftui: [f32; 5]) {
        for (shown, swiftui) in shown.iter().zip(swiftui) {
            assert!((shown - swiftui).abs() < 1.6, "{shown} {swiftui}");
        }
    }

    #[test]
    fn a_ramp_goes_through_its_middle_color_without_a_stop() {
        let ramp = [0.0, 60.0 / 255.0, 1.0, 0.0, 60.0 / 255.0, 1.0];
        let mesh = mesh(3, &ramp, true);
        near(levels(&mesh, 0), [0.0, 3.0, 14.0, 33.0, 60.0]);
        near(levels(&mesh, 1), [60.0, 109.0, 174.0, 230.0, 255.0]);
    }

    #[test]
    fn the_brightest_color_holds_around_its_point() {
        let mesh = mesh(3, &[0.0, 1.0, 0.0, 0.0, 1.0, 0.0], true);
        near(levels(&mesh, 0), [0.0, 41.0, 129.0, 216.0, 255.0]);
        near(levels(&mesh, 1), [255.0, 214.0, 126.0, 38.0, 0.0]);
    }

    #[test]
    fn without_smoothing_the_blend_is_straight() {
        let mesh = mesh(3, &[0.0, 1.0, 0.0, 0.0, 1.0, 0.0], false);
        near(levels(&mesh, 0), [0.0, 64.0, 128.0, 191.0, 255.0]);
        assert_eq!(mesh.cell(0, 0).tone(1.0, 0.5), mesh.colors[1]);
    }
}
