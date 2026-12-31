use std::borrow::Cow;

use ctdesign::{CHART, Rgba};
use freya_core::data::LayoutData;
use freya_core::element::{ElementExt, RenderContext};
use freya_core::tree::DiffModifies;
use freya_engine::prelude::{
    Canvas, Paint, PaintStyle, PathBuilder, PathEffect, RRect, Rect as SkRect,
};

use crate::charts::scale::{Linear, Window, monotone_controls, stack};
use crate::charts::{Interpolation, MarkKind, Marks, Series, values};

#[derive(PartialEq)]
pub(super) struct Plot {
    pub kind: MarkKind,
    pub series: Vec<Series>,
    pub colors: Vec<Rgba>,
    pub stacked: bool,
    pub interpolation: Interpolation,
    pub y_domain: (f64, f64),
    pub categorical: bool,
    pub rules: Vec<(f64, Rgba)>,
    pub grid: Grid,
    pub hover: Option<usize>,
    pub hover_ink: Rgba,
    pub halo: Rgba,
    pub window: Window,
    pub horizontal: bool,
    pub marks: Marks,
    pub layout: LayoutData,
}

pub(super) fn position(categorical: bool, index: usize) -> f64 {
    index as f64 + if categorical { 0.5 } else { 0.0 }
}

/// `rows` and `columns` are fractions of the data area from its top and its leading side, each with its opacity; the columns run on below it by `overhang`.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Grid {
    pub rows: Vec<(f32, f32)>,
    pub columns: Vec<(f32, f32)>,
    pub overhang: f32,
    pub color: Rgba,
}

impl Grid {
    pub fn draw(&self, canvas: &Canvas, area: SkRect, width: f32, scale: f32) {
        let line = |opacity: f32| {
            let color = Rgba {
                a: self.color.a * opacity,
                ..self.color
            };
            paint(color, PaintStyle::Stroke, width * scale)
        };
        for (row, opacity) in &self.rows {
            let y = area.top + row * area.height();
            canvas.draw_line((area.left, y), (area.right, y), &line(*opacity));
        }
        let dash = CHART.grid_dash * scale;
        for (column, opacity) in &self.columns {
            let x = area.left + column * area.width();
            let mut line = line(*opacity);
            line.set_path_effect(PathEffect::dash(&[dash, dash], 0.0));
            canvas.draw_line(
                (x, area.top),
                (x, area.bottom + self.overhang * scale),
                &line,
            );
        }
    }
}

pub(super) fn paint(color: Rgba, style: PaintStyle, width: f32) -> Paint {
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    paint.set_style(style);
    paint.set_stroke_width(width);
    paint.set_color(crate::theme::color(color));
    paint
}

pub(super) fn mix(a: Rgba, b: Rgba, t: f32) -> Rgba {
    Rgba {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: a.a + (b.a - a.a) * t,
    }
}

pub(super) fn shade(color: Rgba, light: f32) -> Rgba {
    Rgba {
        r: color.r * light,
        g: color.g * light,
        b: color.b * light,
        ..color
    }
}

pub(super) fn normalized(values: impl Iterator<Item = f64>) -> (f64, f64) {
    let (min, max) = values.fold((f64::MAX, f64::MIN), |(min, max), value| {
        (min.min(value), max.max(value))
    });
    (min, (max - min).max(f64::EPSILON))
}

#[derive(Clone, Copy, PartialEq)]
enum Side {
    Top,
    Right,
    Bottom,
    Left,
}

impl Plot {
    fn bands(&self) -> Vec<Vec<(f64, f64)>> {
        if self.stacked {
            return stack(&values(&self.series));
        }
        let base = self.y_domain.0.max(0.0);
        self.series
            .iter()
            .map(|series| series.values.iter().map(|value| (base, *value)).collect())
            .collect()
    }

    fn count(&self) -> usize {
        self.series
            .iter()
            .map(|s| s.values.len())
            .max()
            .unwrap_or(0)
    }

    fn bar(&self, series: usize) -> (f32, f32) {
        let filled = 1.0 - self.marks.bar_gap;
        if self.stacked || self.series.len() < 2 {
            return (-filled / 2.0, filled);
        }
        let share = filled / self.series.len() as f32;
        let width = share * filled;
        let center = share * (series as f32 + 0.5) - filled / 2.0;
        (center - width / 2.0, width)
    }

    fn ends_bar(&self, series: usize, index: usize) -> bool {
        let end = self.series[series].values[index];
        !self.stacked
            || self.series[series + 1..]
                .iter()
                .all(|above| above.values.get(index).is_none_or(|next| next * end <= 0.0))
    }

    fn bar_shape(&self, rect: SkRect, end: Option<Side>, scale: f32) -> RRect {
        let radius = self.marks.bar_radius * scale;
        let corner = |sides: [Side; 2]| {
            let radius = if end.is_some_and(|end| sides.contains(&end)) {
                radius
            } else {
                0.0
            };
            (radius, radius).into()
        };
        RRect::new_rect_radii(
            rect,
            &[
                corner([Side::Top, Side::Left]),
                corner([Side::Top, Side::Right]),
                corner([Side::Bottom, Side::Right]),
                corner([Side::Bottom, Side::Left]),
            ],
        )
    }

    fn marks_area(&self, area: SkRect, scale: f32) -> SkRect {
        if self.kind == MarkKind::Bar {
            return area;
        }
        let overhang = (self.marks.point_size / 2.0 + self.marks.rule_width) * scale;
        let last = if self.categorical {
            self.count() as f64
        } else {
            self.count().saturating_sub(1) as f64
        };
        let shows_first = self.window.start <= 0.0;
        let shows_last = self.window.start + self.window.span >= last;
        SkRect::new(
            area.left - if shows_first { overhang } else { 0.0 },
            area.top - overhang,
            area.right + if shows_last { overhang } else { 0.0 },
            area.bottom + overhang,
        )
    }
}

impl ElementExt for Plot {
    fn changed(&self, other: &std::rc::Rc<dyn ElementExt>) -> bool {
        !crate::style_diff(self, other).is_empty()
    }

    fn diff(&self, other: &std::rc::Rc<dyn ElementExt>) -> DiffModifies {
        crate::style_diff(self, other)
    }

    fn layout(&'_ self) -> Cow<'_, LayoutData> {
        Cow::Borrowed(&self.layout)
    }

    fn render(&self, context: RenderContext) {
        let area = context.layout_node.visible_area();
        let scale = context.scale_factor as f32;
        let canvas = context.canvas;
        let (left, top, right, bottom) = (area.min_x(), area.min_y(), area.max_x(), area.max_y());
        let y = Linear {
            domain: self.y_domain,
            range: (f64::from(bottom), f64::from(top)),
        };
        let count = self.count();
        let bounds = SkRect::new(left, top, right, bottom);
        self.grid.draw(canvas, bounds, self.marks.grid_width, scale);
        canvas.save();
        canvas.clip_rect(self.marks_area(bounds, scale), None, Some(true));
        if self.horizontal {
            self.horizontal_bars(canvas, (left, top, right, bottom), scale);
            canvas.restore();
            return;
        }
        let width = right - left;
        let band = width / self.window.span as f32;
        let x =
            |i: usize| left + self.window.fraction(position(self.categorical, i)) as f32 * width;

        let bands = self.bands();
        for (s, values) in bands.iter().enumerate() {
            let color = self.colors[s % self.colors.len()];
            let points: Vec<(f64, f64)> = values
                .iter()
                .enumerate()
                .map(|(i, (_, upper))| (f64::from(x(i)), y.map(*upper)))
                .collect();
            match self.kind {
                MarkKind::Bar => {
                    let (offset, width) = self.bar(s);
                    let fill = paint(color, PaintStyle::Fill, 0.0);
                    for (i, (lower, upper)) in values.iter().enumerate() {
                        let x0 = x(i) + offset * band;
                        let (y0, y1) = (y.map(*upper) as f32, y.map(*lower) as f32);
                        let rect = SkRect::new(x0, y0.min(y1), x0 + width * band, y0.max(y1));
                        let end = self.ends_bar(s, i).then_some(if y0 <= y1 {
                            Side::Top
                        } else {
                            Side::Bottom
                        });
                        canvas.draw_rrect(self.bar_shape(rect, end, scale), &fill);
                    }
                }
                MarkKind::Point => {
                    let fill = paint(color, PaintStyle::Fill, 0.0);
                    for (px, py) in &points {
                        canvas.draw_circle(
                            (*px as f32, *py as f32),
                            self.marks.point_size * scale / 2.0,
                            &fill,
                        );
                    }
                }
                MarkKind::Line | MarkKind::Area => {
                    let line = self.line(&points);
                    if self.kind == MarkKind::Area {
                        let lowers: Vec<(f64, f64)> = values
                            .iter()
                            .enumerate()
                            .map(|(i, (lower, _))| (f64::from(x(i)), y.map(*lower)))
                            .collect();
                        let mut area = self.down_to(bottom, &points);
                        area.add_path(&self.down_to(bottom, &lowers).detach(), None);
                        area.set_fill_type(skia_safe::PathFillType::EvenOdd);
                        let fill = paint(
                            Rgba {
                                a: color.a * self.marks.area_opacity,
                                ..color
                            },
                            PaintStyle::Fill,
                            0.0,
                        );
                        canvas.draw_path(&area.detach(), &fill);
                    }
                    let mut stroke =
                        paint(color, PaintStyle::Stroke, self.marks.line_width * scale);
                    stroke.set_stroke_join(skia_safe::paint::Join::Round);
                    stroke.set_stroke_cap(skia_safe::paint::Cap::Round);
                    canvas.draw_path(&line.snapshot(), &stroke);
                }
            }
        }

        for (value, color) in &self.rules {
            let ry = y.map(*value) as f32;
            let rule = paint(*color, PaintStyle::Stroke, self.marks.rule_width * scale);
            canvas.draw_line((left, ry), (right, ry), &rule);
        }

        if let Some(i) = self.hover.filter(|i| *i < count) {
            let hx = x(i);
            let rule = paint(
                self.hover_ink,
                PaintStyle::Stroke,
                self.marks.rule_width * scale,
            );
            canvas.draw_line((hx, top), (hx, bottom), &rule);
            if self.kind != MarkKind::Bar {
                for (s, values) in bands.iter().enumerate() {
                    let Some((_, upper)) = values.get(i) else {
                        continue;
                    };
                    let color = self.colors[s % self.colors.len()];
                    let center = (hx, y.map(*upper) as f32);
                    let radius = self.marks.point_size * scale / 2.0;
                    canvas.draw_circle(
                        center,
                        radius + self.marks.rule_width * scale,
                        &paint(self.halo, PaintStyle::Fill, 0.0),
                    );
                    canvas.draw_circle(center, radius, &paint(color, PaintStyle::Fill, 0.0));
                }
            }
        }
        canvas.restore();
    }
}

impl Plot {
    fn horizontal_bars(
        &self,
        canvas: &skia_safe::Canvas,
        (left, top, right, bottom): (f32, f32, f32, f32),
        scale: f32,
    ) {
        let x = Linear {
            domain: self.y_domain,
            range: (f64::from(left), f64::from(right)),
        };
        let bands = self.bands();
        let count = self.count();
        let band = (bottom - top) / count.max(1) as f32;
        for (s, values) in bands.iter().enumerate() {
            let fill = paint(self.colors[s % self.colors.len()], PaintStyle::Fill, 0.0);
            let (offset, thickness) = self.bar(s);
            for (i, (lower, upper)) in values.iter().enumerate() {
                let y0 = top + band * (i as f32 + 0.5 + offset);
                let (x0, x1) = (x.map(*lower) as f32, x.map(*upper) as f32);
                let rect = SkRect::new(x0.min(x1), y0, x0.max(x1), y0 + thickness * band);
                let end =
                    self.ends_bar(s, i)
                        .then_some(if x0 <= x1 { Side::Right } else { Side::Left });
                canvas.draw_rrect(self.bar_shape(rect, end, scale), &fill);
            }
        }
        for (value, color) in &self.rules {
            let rx = x.map(*value) as f32;
            canvas.draw_line(
                (rx, top),
                (rx, bottom),
                &paint(*color, PaintStyle::Stroke, self.marks.rule_width * scale),
            );
        }
        if let Some(i) = self.hover.filter(|i| *i < count) {
            let mut highlight = paint(self.hover_ink, PaintStyle::Fill, 0.0);
            highlight.set_alpha_f(self.marks.hover_opacity);
            canvas.draw_rect(
                SkRect::new(
                    left,
                    top + band * i as f32,
                    right,
                    top + band * (i + 1) as f32,
                ),
                &highlight,
            );
        }
    }

    fn down_to(&self, bottom: f32, points: &[(f64, f64)]) -> PathBuilder {
        let mut path = self.line(points);
        if let (Some(first), Some(last)) = (points.first(), points.last()) {
            path.line_to((last.0 as f32, bottom));
            path.line_to((first.0 as f32, bottom));
            path.close();
        }
        path
    }

    fn line(&self, points: &[(f64, f64)]) -> PathBuilder {
        let mut path = PathBuilder::new();
        let Some(first) = points.first() else {
            return path;
        };
        path.move_to((first.0 as f32, first.1 as f32));
        match self.interpolation {
            Interpolation::Linear => {
                for (px, py) in &points[1..] {
                    path.line_to((*px as f32, *py as f32));
                }
            }
            Interpolation::Step => {
                for pair in points.windows(2) {
                    path.line_to((pair[1].0 as f32, pair[0].1 as f32));
                    path.line_to((pair[1].0 as f32, pair[1].1 as f32));
                }
            }
            Interpolation::Monotone => {
                for (controls, end) in monotone_controls(points).iter().zip(&points[1..]) {
                    path.cubic_to(
                        (controls[0].0 as f32, controls[0].1 as f32),
                        (controls[1].0 as f32, controls[1].1 as f32),
                        (end.0 as f32, end.1 as f32),
                    );
                }
            }
        }
        path
    }
}

#[cfg(test)]
mod tests {
    use skia_safe::rrect::Corner;
    use torin::prelude::{Position, Size};

    use super::*;
    use crate::styles::{ChartStyle, ControlStyle};

    fn plot(kind: MarkKind, window: Window) -> Plot {
        Plot {
            kind,
            series: vec![Series::new("a", vec![0.0; 11])],
            colors: vec![Rgba::TRANSPARENT],
            stacked: false,
            interpolation: Interpolation::default(),
            y_domain: (0.0, 1.0),
            categorical: kind == MarkKind::Bar,
            rules: Vec::new(),
            grid: Grid {
                rows: Vec::new(),
                columns: Vec::new(),
                overhang: 0.0,
                color: Rgba::TRANSPARENT,
            },
            hover: None,
            hover_ink: Rgba::TRANSPARENT,
            halo: Rgba::TRANSPARENT,
            window,
            horizontal: false,
            marks: Marks {
                point_size: 8.0,
                rule_width: 1.0,
                ..Marks::of(&ChartStyle::tengen())
            },
            layout: crate::glass::layout(Size::fill(), Size::fill(), Position::default()),
        }
    }

    #[test]
    fn a_mark_on_the_edge_of_the_data_is_drawn_whole() {
        let area = SkRect::new(0.0, 0.0, 200.0, 100.0);
        for kind in [MarkKind::Point, MarkKind::Line, MarkKind::Area] {
            let marks = plot(kind, Window::full(10.0)).marks_area(area, 2.0);
            assert_eq!(marks, SkRect::new(-10.0, -10.0, 210.0, 110.0));
        }
        let bars = plot(MarkKind::Bar, Window::full(11.0)).marks_area(area, 2.0);
        assert_eq!(bars, area);
    }

    #[test]
    fn a_bar_leaves_the_gap_of_its_category_and_again_that_of_its_group() {
        let near = |a: (f32, f32), b: (f32, f32)| {
            assert!((a.0 - b.0).abs() < 1e-5 && (a.1 - b.1).abs() < 1e-5);
        };
        let mut bars = plot(MarkKind::Bar, Window::full(11.0));
        near(bars.bar(0), (-0.35, 0.7));
        bars.series.push(Series::new("b", vec![0.0; 11]));
        near(bars.bar(0), (-0.2975, 0.245));
        near(bars.bar(1), (0.0525, 0.245));
        bars.stacked = true;
        near(bars.bar(1), (-0.35, 0.7));
    }

    #[test]
    fn only_the_far_end_of_a_whole_stack_is_round() {
        let mut bars = plot(MarkKind::Bar, Window::full(2.0));
        bars.stacked = true;
        bars.series = vec![
            Series::new("a", vec![3.0, 3.0, 3.0]),
            Series::new("b", vec![2.0, 0.0, -2.0]),
        ];
        assert!(!bars.ends_bar(0, 0) && bars.ends_bar(1, 0) && bars.ends_bar(0, 1));
        assert!(bars.ends_bar(0, 2) && bars.ends_bar(1, 2));
        let shape = bars.bar_shape(SkRect::from_wh(20.0, 40.0), Some(Side::Top), 2.0);
        assert_eq!(shape.radii(Corner::UpperLeft).x, 4.0);
        assert_eq!(shape.radii(Corner::LowerLeft).x, 0.0);
    }

    #[test]
    fn categories_leave_half_of_one_at_each_side() {
        assert_eq!(Window::full(4.0).fraction(position(true, 0)), 0.125);
        assert_eq!(Window::full(4.0).fraction(position(true, 3)), 0.875);
        assert_eq!(Window::full(3.0).fraction(position(false, 3)), 1.0);
    }

    #[test]
    fn a_scrolled_chart_cuts_the_marks_that_leave_its_window() {
        let area = SkRect::new(0.0, 0.0, 200.0, 100.0);
        let middle = Window {
            start: 3.0,
            span: 4.0,
        };
        let marks = plot(MarkKind::Line, middle).marks_area(area, 1.0);
        assert_eq!((marks.left, marks.right), (0.0, 200.0));
    }
}
