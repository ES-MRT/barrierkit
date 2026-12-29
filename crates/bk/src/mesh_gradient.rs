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

    fn sides(&self, row: usize, column: usize) -> Sides {
        let at = |row: usize, column: usize| self.points[row * self.width + column];
        Sides {
            along: [0, 1].map(|r| Side::new(column, self.width, |c| at(row + r, c))),
            down: [0, 1].map(|c| Side::new(row, self.height, |r| at(r, column + c))),
        }
    }

    fn paint(&self, context: &mut CanvasContext) {
        let paint = Paint::default();
        let place = |[x, y]: Place| SkPoint::new(x * context.width, y * context.height);
        for row in 0..self.height - 1 {
            for column in 0..self.width - 1 {
                let cell = self.cell(row, column);
                let sides = self.sides(row, column);
                let position = |u: f32, v: f32| place(sides.position(u, v));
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
type Place = [f32; 2];

/// One side of a cell, from a point of the mesh to the next one, in unit space.
struct Side {
    ends: [Place; 2],
    slopes: [Place; 2],
}

impl Side {
    // At a point SwiftUI bends the two sides that meet there toward their mean direction, each at its own length.
    fn new(index: usize, count: usize, point: impl Fn(usize) -> (f32, f32)) -> Self {
        let step = |from: usize| SkPoint::from(point(from + 1)) - SkPoint::from(point(from));
        let own = step(index);
        let slope = |other: Option<usize>| {
            let bent = other.map_or(own, |other| {
                direction(direction(own) + direction(step(other))) * own.length()
            });
            [bent.x, bent.y]
        };
        Self {
            ends: [point(index).into(), point(index + 1).into()],
            slopes: [
                slope(index.checked_sub(1)),
                slope(Some(index + 1).filter(|next| next + 1 < count)),
            ],
        }
    }

    fn at(&self, t: f32) -> Place {
        curve(self.ends, self.slopes, t)
    }
}

fn direction(step: SkPoint) -> SkPoint {
    let length = step.length();
    if length > 0.0 {
        step * (1.0 / length)
    } else {
        step
    }
}

/// The sides of one cell, along its rows and down its columns; its inside is their Coons patch.
struct Sides {
    along: [Side; 2],
    down: [Side; 2],
}

impl Sides {
    fn position(&self, u: f32, v: f32) -> Place {
        let across = mix(self.along[0].at(u), self.along[1].at(u), v);
        let down = mix(self.down[0].at(v), self.down[1].at(v), u);
        let straight = |row: usize| mix(self.along[row].ends[0], self.along[row].ends[1], u);
        let flat = mix(straight(0), straight(1), v);
        std::array::from_fn(|axis| across[axis] + down[axis] - flat[axis])
    }
}

fn mix<const N: usize>(from: [f32; N], to: [f32; N], t: f32) -> [f32; N] {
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

fn curve<const N: usize>(ends: [[f32; N]; 2], slopes: [[f32; N]; 2], t: f32) -> [f32; N] {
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

    // Read on macOS 27.3 from the colors of a SwiftUI mesh 600 wide whose middle point is off center.
    #[test]
    fn a_bent_side_is_the_curve_swiftui_draws() {
        let points = [0.0, 0.5, 1.0].map(|y| [0.0, 0.5, 1.0].map(|x| (x, y)));
        let mut mesh = Mesh {
            points: points.concat(),
            ..mesh(3, &[0.0; 9], false)
        };
        mesh.points[4] = (0.6, 0.4);
        for (row, v, x) in [
            (0, 0.25, 317.5),
            (0, 0.5, 336.6),
            (0, 0.75, 352.2),
            (1, 0.25, 355.6),
            (1, 0.5, 339.5),
            (1, 0.75, 318.5),
        ] {
            let shown = mesh.sides(row, 0).position(1.0, v)[0] * 600.0;
            assert!((shown - x).abs() < 1.0, "{shown} {x}");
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
