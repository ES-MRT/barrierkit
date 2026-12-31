use std::borrow::Cow;
use std::f64::consts::TAU;

use ctdesign::{CHART, Rgba};
use freya_core::data::LayoutData;
use freya_core::element::{ElementExt, RenderContext};
use freya_core::prelude::*;
use freya_core::tree::DiffModifies;
use freya_engine::prelude::{PaintStyle, PathBuilder, Rect as SkRect};
use torin::prelude::{Alignment, Direction, Position, Size};

use crate::charts::plot::{Grid, paint, position};
use crate::charts::scale::{monotone_samples, nice_ticks, stream_bands};
use crate::charts::{
    Marks, Series, axis_label, category_edges, centered_label, described, format_value, framed,
    ink, label_overhang, label_step, legend_entry, series_color, series_text, value_label,
};
use crate::styles::{ChartStyle, ControlState, Paints, Theme, resolve};

const SAMPLES_PER_STEP: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Geometry {
    center: (f64, f64),
    inner: f64,
    outer: f64,
    width: f64,
    height: f64,
    polar: bool,
    margin: f64,
}

impl Geometry {
    fn new((width, height): (f64, f64), polar: bool, hole: f32, margin: f64) -> Self {
        let outer = width.min(height) / 2.0;
        Self {
            center: (width / 2.0, height / 2.0),
            inner: outer * f64::from(hole),
            outer,
            width,
            height,
            polar,
            margin,
        }
    }

    fn place(&self, t: f64, fraction: f64) -> (f32, f32) {
        if self.polar {
            let angle = t * TAU - TAU / 4.0;
            let radius = self.inner + fraction * (self.outer - self.inner);
            (
                (self.center.0 + radius * angle.cos()) as f32,
                (self.center.1 + radius * angle.sin()) as f32,
            )
        } else {
            (
                ((self.margin + t * (1.0 - 2.0 * self.margin)) * self.width) as f32,
                ((1.0 - fraction) * self.height) as f32,
            )
        }
    }

    fn time_at(&self, x: f64, y: f64) -> f64 {
        if self.polar {
            let angle = (y - self.center.1).atan2(x - self.center.0) + TAU / 4.0;
            angle.rem_euclid(TAU) / TAU
        } else {
            let fraction = x / self.width.max(1.0);
            ((fraction - self.margin) / (1.0 - 2.0 * self.margin).max(f64::EPSILON)).clamp(0.0, 1.0)
        }
    }
}

// The wiggle baseline is not periodic, so the clock keeps one step open at twelve instead of joining the ends.
fn time_span(count: usize, polar: bool) -> f64 {
    if polar {
        count.max(1) as f64
    } else {
        count.saturating_sub(1).max(1) as f64
    }
}

#[derive(PartialEq)]
struct Stream {
    bands: Vec<Vec<(f64, f64)>>,
    domain: (f64, f64),
    margin: f64,
    grid: Option<Grid>,
    colors: Vec<Rgba>,
    polar: bool,
    hover: Option<usize>,
    guide: Rgba,
    marks: Marks,
    layout: LayoutData,
}

impl ElementExt for Stream {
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
        let geometry = Geometry::new(
            (f64::from(area.width()), f64::from(area.height())),
            self.polar,
            self.marks.stream_hole,
            self.margin,
        );
        let offset = (area.min_x(), area.min_y());
        let at = |(x, y): (f32, f32)| (x + offset.0, y + offset.1);
        let (min, max) = self.domain;
        let span = (max - min).max(f64::EPSILON);
        if let Some(grid) = &self.grid {
            let bounds = SkRect::new(area.min_x(), area.min_y(), area.max_x(), area.max_y());
            grid.draw(canvas, bounds, self.marks.grid_width, scale);
        }
        let count = self.bands.first().map_or(0, Vec::len);
        if count < 2 {
            return;
        }
        let steps = time_span(count, self.polar);

        let guide = paint(
            self.guide,
            PaintStyle::Stroke,
            self.marks.grid_width * scale,
        );
        if self.polar {
            for ring in 0..=CHART.guide_rings {
                let fraction = f64::from(ring) / f64::from(CHART.guide_rings);
                let radius = (geometry.inner + fraction * (geometry.outer - geometry.inner)) as f32;
                canvas.draw_circle(
                    at((geometry.center.0 as f32, geometry.center.1 as f32)),
                    radius,
                    &guide,
                );
            }
        }

        for (band, color) in self.bands.iter().zip(&self.colors) {
            let edge = |pick: fn(&(f64, f64)) -> f64| {
                let points: Vec<(f64, f64)> = band
                    .iter()
                    .enumerate()
                    .map(|(i, v)| (i as f64, pick(v)))
                    .collect();
                monotone_samples(&points, SAMPLES_PER_STEP)
            };
            let (upper, lower) = (edge(|v| v.1), edge(|v| v.0));
            let mut path = PathBuilder::new();
            for (i, (t, value)) in upper.iter().chain(lower.iter().rev()).enumerate() {
                let point = at(geometry.place(t / steps, (value - min) / span));
                if i == 0 {
                    path.move_to(point);
                } else {
                    path.line_to(point);
                }
            }
            path.close();
            let path = path.detach();
            canvas.draw_path(&path, &paint(*color, PaintStyle::Fill, 0.0));
        }

        if let Some(i) = self.hover.filter(|i| *i < count) {
            let t = i as f64 / steps;
            let ray = paint(
                self.guide,
                PaintStyle::Stroke,
                self.marks.rule_width * scale,
            );
            canvas.draw_line(at(geometry.place(t, 0.0)), at(geometry.place(t, 1.0)), &ray);
        }
    }
}

#[derive(PartialEq)]
pub struct StreamChart {
    label: Cow<'static, str>,
    series: Vec<Series>,
    polar: bool,
    unit: Cow<'static, str>,
    x_labels: Vec<String>,
    size: f32,
    style: Theme,
}

impl StreamChart {
    pub fn new(label: impl Into<Cow<'static, str>>) -> Self {
        Self {
            label: label.into(),
            series: Vec::new(),
            polar: false,
            unit: "".into(),
            x_labels: Vec::new(),
            size: CHART.height,
            style: Theme::tengen(),
        }
    }

    pub fn style(mut self, restyle: impl Fn(ChartStyle) -> ChartStyle + 'static) -> Self {
        self.style = self.style.style(restyle);
        self
    }

    pub fn series(mut self, series: Series) -> Self {
        self.series.push(series);
        self
    }

    pub fn polar(mut self, polar: bool) -> Self {
        self.polar = polar;
        self
    }

    pub fn unit(mut self, unit: impl Into<Cow<'static, str>>) -> Self {
        self.unit = unit.into();
        self
    }

    pub fn x_labels(mut self, labels: Vec<String>) -> Self {
        self.x_labels = labels;
        self
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }
}

impl Component for StreamChart {
    fn render(&self) -> impl IntoElement {
        let style: ChartStyle = resolve(&self.style);
        let paints = Paints::current(ControlState::default());
        let hole = style.stream_hole;
        let mut hover = use_state(|| None::<usize>);
        let mut area_size = use_state(|| (0.0f64, 0.0f64));
        let values: Vec<Vec<f64>> = self.series.iter().map(|s| s.values.clone()).collect();
        let (order, bands) = stream_bands(&values);
        let colors: Vec<Rgba> = order
            .iter()
            .map(|i| series_color(&style, &paints, *i))
            .collect();
        let count = bands.first().map_or(0, Vec::len);
        let polar = self.polar;
        let extent = if count < 2 {
            (0.0, 1.0)
        } else {
            bands
                .iter()
                .flatten()
                .fold((f64::MAX, f64::MIN), |(lo, hi), (a, b)| {
                    (lo.min(*a), hi.max(*b))
                })
        };
        let ticks = nice_ticks(extent.0, extent.1, CHART.ticks as usize);
        let domain = match (ticks.first(), ticks.last()) {
            (Some(first), Some(last)) if !polar => (*first, *last),
            _ => extent,
        };
        let labels: &[String] = if polar { &[] } else { &self.x_labels };
        let margin = if labels.is_empty() {
            0.0
        } else {
            0.5 / count.max(1) as f64
        };
        let below = |tick: f64| ((domain.1 - tick) / (domain.1 - domain.0)) as f32;
        let along = |place: f64| (place / count.max(1) as f64) as f32;
        let grid = (!polar).then(|| Grid {
            rows: ticks.iter().map(|tick| (below(*tick), 1.0)).collect(),
            columns: category_edges(labels, count)
                .map(|edge| (along(edge as f64), 1.0))
                .collect(),
            overhang: label_overhang(labels, &style),
            color: ink(&paints, &style.grid),
        });
        let value_labels = ticks
            .iter()
            .map(|tick| {
                let label = axis_label(format_value(*tick, &self.unit), &style, &paints);
                value_label(below(*tick) * self.size, &style, label)
            })
            .collect();
        let width = area_size.read().0 as f32;
        let category_labels = labels
            .iter()
            .take(count)
            .enumerate()
            .filter(|(i, _)| width > 0.0 && i % label_step(labels) == 0)
            .map(|(i, label)| {
                let label = axis_label(label.clone(), &style, &paints);
                centered_label(along(position(true, i)) * width, &style, label)
            })
            .collect();
        let at = *hover.read();
        let legend = self.series.iter().enumerate().map(|(i, series)| {
            let value = at
                .or(count.checked_sub(1))
                .and_then(|j| series.values.get(j))
                .map(|v| format_value(*v, &self.unit))
                .unwrap_or_default();
            legend_entry(
                &style,
                &paints,
                series_color(&style, &paints, i),
                format!("{} {value}", series.name),
            )
        });
        let area = rect()
            .on_sized(move |event: Event<SizedEventData>| {
                let size = event.area.size;
                area_size.set_if_modified((f64::from(size.width), f64::from(size.height)));
            })
            .on_pointer_move(move |event: Event<PointerEventData>| {
                let point = event.element_location();
                let geometry = Geometry::new(*area_size.peek(), polar, hole, margin);
                let t = geometry.time_at(point.x, point.y);
                let index = (t * time_span(count, polar)).round() as usize;
                hover.set_if_modified(Some(index.min(count.saturating_sub(1))));
            })
            .on_pointer_leave(move |_| hover.set_if_modified(None))
            .child(described(
                Stream {
                    bands,
                    domain,
                    margin,
                    grid,
                    colors,
                    polar,
                    hover: at,
                    guide: ink(&paints, &style.grid),
                    marks: Marks::of(&style),
                    layout: crate::glass::layout(Size::fill(), Size::fill(), Position::default()),
                },
                series_text(&self.series, &self.unit),
            ));
        let plot = if polar {
            rect()
                .width(Size::fill())
                .main_align(Alignment::Center)
                .direction(Direction::Horizontal)
                .child(area.width(Size::px(self.size)).height(Size::px(self.size)))
        } else {
            framed(
                &style,
                self.size,
                area.width(Size::flex(1.0)).height(Size::fill()),
                false,
                value_labels,
                category_labels,
            )
        };
        rect()
            .width(Size::fill())
            .direction(Direction::Vertical)
            .spacing(style.spacing)
            .a11y_role(AccessibilityRole::Figure)
            .a11y_alt(&*self.label)
            .child(plot)
            .child(
                rect()
                    .width(Size::fill())
                    .direction(Direction::Horizontal)
                    .spacing(style.legend_gap)
                    .children(legend),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_flow_clock_starts_at_twelve_and_runs_clockwise() {
        let clock = Geometry::new((200.0, 200.0), true, CHART.stream_hole, 0.0);
        let (x, y) = clock.place(0.0, 1.0);
        assert!((x - 100.0).abs() < 1e-3 && y.abs() < 1e-3);
        let (x, _) = clock.place(0.25, 1.0);
        assert!((x - 200.0).abs() < 1e-3);
    }

    #[test]
    fn categories_leave_half_of_one_at_each_side_of_the_stream() {
        let stream = Geometry::new((200.0, 100.0), false, CHART.stream_hole, 0.125);
        assert_eq!(
            (stream.place(0.0, 0.0).0, stream.place(1.0, 0.0).0),
            (25.0, 175.0)
        );
        assert_eq!(
            (stream.time_at(100.0, 0.0), stream.time_at(10.0, 0.0)),
            (0.5, 0.0)
        );
    }

    #[test]
    fn pointer_angle_maps_back_to_the_same_time() {
        let clock = Geometry::new((200.0, 200.0), true, CHART.stream_hole, 0.0);
        for t in [0.0, 0.2, 0.5, 0.85] {
            let (x, y) = clock.place(t, 0.5);
            assert!((clock.time_at(f64::from(x), f64::from(y)) - t).abs() < 1e-4);
        }
    }
}
