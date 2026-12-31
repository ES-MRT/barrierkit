mod chart3d;
mod heat;
mod motion;
mod plot;
mod scale;
mod sector;
mod space;
mod stream;

use std::borrow::Cow;

use ctdesign::{CHART, Rgba};
use freya_core::element::ElementExt;
use freya_core::prelude::*;
use torin::prelude::{Alignment, Content, Direction, Gaps, Position, Size};

use crate::i18n;
use crate::style::text;
use crate::styles::Painted;
use crate::styles::{
    ChartStyle, ControlState, LayoutDirection, Paints, ShapeStyle, StateValue, Theme, Visibility,
    resolve,
};
use crate::theme::color;
use motion::{Data, use_animated_data};
use plot::Grid;
use scale::{Window, nice_ticks};

pub use chart3d::Chart3D;
pub use heat::HeatMap;
pub use sector::SectorChart;
pub use stream::StreamChart;

#[derive(Clone, Debug, PartialEq)]
pub struct Series {
    pub name: String,
    pub values: Vec<f64>,
}

impl Series {
    pub fn new(name: impl Into<String>, values: Vec<f64>) -> Self {
        Self {
            name: name.into(),
            values,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkKind {
    Line,
    Area,
    Bar,
    Point,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Interpolation {
    #[default]
    Linear,
    Monotone,
    Step,
}

#[derive(PartialEq)]
pub struct Chart {
    label: Cow<'static, str>,
    kind: MarkKind,
    series: Vec<Series>,
    stacked: bool,
    interpolation: Interpolation,
    y_domain: Option<(f64, f64)>,
    unit: Cow<'static, str>,
    x_labels: Vec<String>,
    rules: Vec<(f64, String)>,
    height: f32,
    scrollable: bool,
    horizontal: bool,
    legend: Visibility,
    style: Theme,
}

impl Chart {
    pub fn new(label: impl Into<Cow<'static, str>>, kind: MarkKind) -> Self {
        Self {
            label: label.into(),
            kind,
            series: Vec::new(),
            stacked: false,
            interpolation: Interpolation::default(),
            y_domain: None,
            unit: "".into(),
            x_labels: Vec::new(),
            rules: Vec::new(),
            height: CHART.height,
            scrollable: false,
            horizontal: false,
            legend: Visibility::Automatic,
            style: Theme::tengen(),
        }
    }

    pub fn style(mut self, restyle: impl Fn(ChartStyle) -> ChartStyle + 'static) -> Self {
        self.style = self.style.style(restyle);
        self
    }

    pub fn scrollable(mut self, scrollable: bool) -> Self {
        self.scrollable = scrollable;
        self
    }

    pub fn horizontal(mut self, horizontal: bool) -> Self {
        self.horizontal = horizontal;
        self
    }

    pub fn series(mut self, series: Series) -> Self {
        self.series.push(series);
        self
    }

    pub fn stacked(mut self, stacked: bool) -> Self {
        self.stacked = stacked;
        self
    }

    pub fn interpolation(mut self, interpolation: Interpolation) -> Self {
        self.interpolation = interpolation;
        self
    }

    pub fn y_domain(mut self, min: f64, max: f64) -> Self {
        self.y_domain = Some((min, max));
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

    pub fn rule(mut self, value: f64, label: impl Into<String>) -> Self {
        self.rules.push((value, label.into()));
        self
    }

    pub fn chart_legend(mut self, visibility: Visibility) -> Self {
        self.legend = visibility;
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }

    fn extent(&self) -> (f64, f64) {
        let from_zero = |(min, max): (f64, f64), value: f64| (min.min(value), max.max(value));
        let (min, max) = if self.stacked {
            scale::stack(&values(&self.series))
                .iter()
                .flatten()
                .map(|(_, end)| *end)
                .fold((0.0, 0.0), from_zero)
        } else {
            values(&self.series)
                .into_iter()
                .flatten()
                .copied()
                .fold((0.0, 0.0), from_zero)
        };
        (min, if max > min { max } else { min + 1.0 })
    }

    fn category(&self, index: usize) -> String {
        self.x_labels.get(index).cloned().unwrap_or_default()
    }

    fn count(&self) -> usize {
        self.series
            .iter()
            .map(|s| s.values.len())
            .max()
            .unwrap_or(0)
    }
}

fn values(series: &[Series]) -> Vec<&[f64]> {
    series.iter().map(|series| &*series.values).collect()
}

fn range_text(values: impl Iterator<Item = f64>, unit: &str) -> Option<String> {
    let (min, max) = values.fold((f64::MAX, f64::MIN), |(min, max), value| {
        (min.min(value), max.max(value))
    });
    (min <= max).then(|| {
        i18n::text!(
            "chart-range",
            min = format_value(min, unit),
            max = format_value(max, unit)
        )
    })
}

fn series_text(series: &[Series], unit: &str) -> Option<String> {
    let texts: Vec<String> = series
        .iter()
        .filter_map(|Series { name, values }| {
            let last = format_value(*values.last()?, unit);
            let range = range_text(values.iter().copied(), unit)?;
            Some(format!("{name} {last}, {range}").trim_start().to_owned())
        })
        .collect();
    (!texts.is_empty()).then(|| texts.join("; "))
}

// A text of its own and not the value of the figure: AccessKit gives AT-SPI only the numeric value of a node.
fn described(plot: impl ElementExt, data: Option<String>) -> Rect {
    rect()
        .expanded()
        .map(data, |plot, data| {
            plot.a11y_role(AccessibilityRole::Label)
                .a11y_builder(|node| node.set_value(data))
        })
        .child(crate::glass::leaf(plot))
}

pub fn format_value(value: f64, unit: &str) -> String {
    let digits = if value.fract() == 0.0 || value.abs() >= 100.0 {
        0
    } else if value.abs() >= 10.0 {
        1
    } else {
        2
    };
    format!("{value:.digits$}{unit}")
}

#[derive(Clone, Copy, PartialEq)]
struct Marks {
    line_width: f32,
    point_size: f32,
    rule_width: f32,
    grid_width: f32,
    bar_gap: f32,
    bar_radius: f32,
    sector_inset: f32,
    sector_radius: f32,
    heat_gap: f32,
    heat_radius: f32,
    stream_hole: f32,
    area_opacity: f32,
    unselected_opacity: f32,
    hover_opacity: f32,
}

impl Marks {
    fn of(style: &ChartStyle) -> Self {
        Self {
            line_width: style.line_width,
            point_size: style.point_size,
            rule_width: style.rule_width,
            grid_width: style.grid_width,
            bar_gap: style.bar_gap,
            bar_radius: style.bar_radius,
            sector_inset: style.sector_inset,
            sector_radius: style.sector_radius,
            heat_gap: style.heat_gap,
            heat_radius: style.heat_radius,
            stream_hole: style.stream_hole,
            area_opacity: style.area_opacity,
            unselected_opacity: style.unselected_opacity,
            hover_opacity: style.hover_opacity,
        }
    }
}

fn ink(paints: &Paints, paint: &StateValue<ShapeStyle>) -> Rgba {
    paints.color(paint.resolve(ControlState::default()))
}

fn series_color(style: &ChartStyle, paints: &Paints, index: usize) -> Rgba {
    style
        .series
        .get(index % style.series.len().max(1))
        .map_or(Rgba::TRANSPARENT, |paint| paints.color(paint))
}

fn axis_label(label: String, style: &ChartStyle, paints: &Paints) -> Element {
    text(label, style.font, ink(paints, &style.axis_label)).into_element()
}

fn value_label(center: f32, style: &ChartStyle, label: Element) -> Element {
    let top = center - style.font.line_height as f32 / 2.0;
    rect()
        .position(Position::new_absolute().top(top).left(style.axis_gap))
        .child(label)
        .into_element()
}

fn centered_label(center: f32, style: &ChartStyle, label: Element) -> Element {
    rect()
        .position(
            Position::new_absolute()
                .left(center - style.axis_width / 2.0)
                .top(0.0),
        )
        .width(Size::px(style.axis_width))
        .main_align(Alignment::Center)
        .direction(Direction::Horizontal)
        .child(label)
        .into_element()
}

fn label_step(labels: &[String]) -> usize {
    (labels.len() / 6).max(1)
}

// Where labels are skipped, each is centered on a category too narrow for it, over its edge.
fn label_overhang(labels: &[String], style: &ChartStyle) -> f32 {
    if label_step(labels) == 1 {
        style.spacing + style.font.line_height as f32
    } else {
        0.0
    }
}

fn category_edges(labels: &[String], count: usize) -> impl Iterator<Item = usize> {
    let edges = if labels.is_empty() { 0 } else { count + 1 };
    let step = label_step(labels);
    (0..edges).filter(move |edge| edge % step == 0 || *edge == count)
}

fn framed(
    style: &ChartStyle,
    height: f32,
    area: Rect,
    horizontal: bool,
    value_labels: Vec<Element>,
    category_labels: Vec<Element>,
) -> Rect {
    let line = style.font.line_height as f32;
    let side = if horizontal {
        style.axis_width * 2.0
    } else {
        style.axis_width
    };
    let (side_children, bottom_labels) = if horizontal {
        (category_labels, value_labels)
    } else {
        (value_labels, category_labels)
    };
    let side_labels = rect()
        .width(Size::px(side))
        .height(Size::fill())
        .children(side_children);
    let plot_row = rect()
        .width(Size::fill())
        .height(Size::px(height))
        .direction(Direction::Horizontal)
        .content(Content::flex());
    let plot_row = if horizontal {
        plot_row.child(side_labels).child(area)
    } else {
        plot_row.child(area).child(side_labels)
    };
    let padding = if horizontal {
        Gaps::new(0.0, 0.0, 0.0, side)
    } else {
        Gaps::new(0.0, side, 0.0, 0.0)
    };
    rect()
        .width(Size::fill())
        .direction(Direction::Vertical)
        .spacing(style.spacing)
        .child(plot_row)
        .maybe(!bottom_labels.is_empty(), |el| {
            el.child(
                rect()
                    .width(Size::fill())
                    .height(Size::px(line))
                    .padding(padding)
                    .children(bottom_labels),
            )
        })
}

impl Component for Chart {
    fn render(&self) -> impl IntoElement {
        let style: ChartStyle = resolve(&self.style);
        let paints = Paints::current(ControlState::default());
        let mut hover = use_state(|| None::<usize>);
        let mut selected = use_state(|| None::<usize>);
        let mut pressed = use_state(|| None::<(usize, Window)>);
        let mut size = use_state(|| (0.0f32, 0.0f32));
        let mut window = use_state(|| None::<Window>);
        let mut drag = use_state(|| None::<(f64, Window)>);
        let (lo, hi) = self.y_domain.unwrap_or_else(|| self.extent());
        let ticks: Vec<f64> = nice_ticks(lo, hi, CHART.ticks as usize)
            .into_iter()
            .filter(|tick| self.y_domain.is_none_or(|(a, b)| (a..=b).contains(tick)))
            .collect();
        let domain = self.y_domain.unwrap_or((
            ticks.first().copied().unwrap_or(lo),
            ticks.last().copied().unwrap_or(hi),
        ));
        let Data {
            series,
            domain,
            ticks,
        } = use_animated_data(
            Data {
                series: self.series.clone(),
                domain,
                ticks: ticks.into_iter().map(|tick| (tick, 1.0)).collect(),
            },
            style.animation,
        );
        let count = self.count();
        let kind = self.kind;
        let horizontal = self.horizontal && kind == MarkKind::Bar;
        let categorical = kind == MarkKind::Bar || !self.x_labels.is_empty();
        let total = if categorical {
            count as f64
        } else {
            count.saturating_sub(1) as f64
        };
        let view = window
            .read()
            .map_or(Window::full(total), |w| w.pan(0.0, total));
        let index_at = move |(x, y): (f64, f64), (w, h): (f32, f32)| -> usize {
            let last = count.saturating_sub(1);
            if horizontal {
                return ((y / f64::from(h.max(1.0)) * count as f64) as usize).min(last);
            }
            let at = view.position((x / f64::from(w.max(1.0))).clamp(0.0, 1.0));
            let sample = if categorical { at } else { at.round() };
            (sample.max(0.0) as usize).min(last)
        };

        let colors: Vec<_> = (0..self.series.len())
            .map(|index| series_color(&style, &paints, index))
            .collect();
        let line = style.font.line_height as f32;
        let value_fraction =
            |tick: f64| ((tick - domain.0) / (domain.1 - domain.0).max(f64::EPSILON)) as f32;
        let values = ticks
            .iter()
            .map(|(tick, shown)| (value_fraction(*tick), *shown as f32));
        let grid = if horizontal {
            let rows = if self.x_labels.is_empty() {
                0
            } else {
                count + 1
            };
            Grid {
                rows: (0..rows)
                    .map(|row| (row as f32 / count.max(1) as f32, 1.0))
                    .collect(),
                columns: values.collect(),
                overhang: 0.0,
                color: ink(&paints, &style.grid),
            }
        } else {
            Grid {
                rows: values
                    .map(|(fraction, shown)| (1.0 - fraction, shown))
                    .collect(),
                columns: category_edges(&self.x_labels, count)
                    .map(|edge| (view.fraction(edge as f64) as f32, 1.0))
                    .filter(|(fraction, _)| (0.0..=1.0).contains(fraction))
                    .collect(),
                overhang: label_overhang(&self.x_labels, &style),
                color: ink(&paints, &style.grid),
            }
        };
        let plot = plot::Plot {
            kind,
            series,
            colors: colors.clone(),
            stacked: self.stacked,
            interpolation: self.interpolation,
            y_domain: domain,
            categorical,
            rules: self
                .rules
                .iter()
                .map(|(v, _)| (*v, ink(&paints, &style.rule)))
                .collect(),
            grid,
            hover: hover.read().or(*selected.read()),
            hover_ink: ink(&paints, &style.hover),
            halo: ink(&paints, &style.halo),
            marks: Marks::of(&style),
            window: view,
            horizontal,
            layout: crate::glass::layout(Size::fill(), Size::fill(), Position::default()),
        };

        let at = hover.read().or(*selected.read());
        let selection = selected.read().filter(|i| *i < count);
        let readout = self.series.iter().enumerate().map(|(s, series)| {
            let value = at
                .or(series.values.len().checked_sub(1))
                .and_then(|i| series.values.get(i))
                .map(|v| format_value(*v, &self.unit))
                .unwrap_or_default();
            legend_entry(
                &style,
                &paints,
                colors[s],
                format!("{} {value}", series.name),
            )
        });

        let (plot_width, plot_height) = *size.read();
        let value_labels: Vec<Element> = ticks
            .iter()
            .map(|(tick, shown)| {
                let fraction = value_fraction(*tick);
                let label = text(
                    format_value(*tick, &self.unit),
                    style.font,
                    ink(&paints, &style.axis_label),
                )
                .opacity(*shown as f32)
                .into_element();
                if horizontal {
                    centered_label(fraction * plot_width, &style, label)
                } else {
                    value_label((1.0 - fraction) * self.height, &style, label)
                }
            })
            .collect();
        let category_labels: Vec<Element> = self
            .x_labels
            .iter()
            .enumerate()
            .filter(|(i, _)| horizontal || i % label_step(&self.x_labels) == 0)
            .map(|(i, label)| {
                let fraction = if horizontal {
                    (i as f32 + 0.5) / count.max(1) as f32
                } else {
                    view.fraction(plot::position(categorical, i)) as f32
                };
                (fraction, label)
            })
            .filter(|(fraction, _)| plot_width > 0.0 && (0.0..=1.0).contains(fraction))
            .map(|(fraction, label)| {
                let label = axis_label(label.clone(), &style, &paints);
                if horizontal {
                    let top = (fraction * plot_height - line / 2.0)
                        .clamp(0.0, (plot_height - line).max(0.0));
                    rect()
                        .position(Position::new_absolute().top(top).right(style.axis_gap))
                        .child(label)
                        .into_element()
                } else {
                    centered_label(fraction * plot_width, &style, label)
                }
            })
            .collect();

        let rule_labels: Vec<Element> = self
            .rules
            .iter()
            .filter(|_| plot_width > 0.0)
            .map(|(value, label)| {
                let label = axis_label(label.clone(), &style, &paints);
                let position = if horizontal {
                    Position::new_absolute()
                        .top(0.0)
                        .left(value_fraction(*value) * plot_width + style.axis_gap)
                } else {
                    Position::new_absolute()
                        .left(style.axis_gap)
                        .top(((1.0 - value_fraction(*value)) * plot_height - line).max(0.0))
                };
                rect().position(position).child(label).into_element()
            })
            .collect();
        let annotation = selection.filter(|_| plot_width > 0.0).map(|i| {
            let values = self.series.iter().enumerate().filter_map(|(s, series)| {
                series.values.get(i).map(|v| {
                    legend_entry(
                        &style,
                        &paints,
                        colors[s],
                        format!("{} {}", series.name, format_value(*v, &self.unit)),
                    )
                })
            });
            let position = if horizontal {
                Position::new_absolute()
                    .right(style.axis_gap)
                    .top(plot_height * i as f32 / count.max(1) as f32)
            } else {
                let fraction = view.fraction(plot::position(categorical, i)) as f32;
                if fraction < 0.5 {
                    Position::new_absolute()
                        .top(0.0)
                        .left(fraction * plot_width + style.axis_gap)
                } else {
                    Position::new_absolute()
                        .top(0.0)
                        .right((1.0 - fraction) * plot_width + style.axis_gap)
                }
            };
            let (padding_x, padding_y) = style.tooltip_padding;
            let line_box = style.font.line_height as f32 + 2.0 * padding_y;
            rect()
                .position(position)
                .direction(Direction::Vertical)
                .spacing(style.spacing)
                .padding(Gaps::new_symmetric(padding_y, padding_x))
                .corner_radius(style.tooltip_shape.corner_radius(
                    line_box,
                    line_box,
                    LayoutDirection::LeftToRight,
                ))
                .painted(&paints, &style.tooltip_background)
                .bordered(&paints, style.tooltip_border.as_ref())
                .a11y_role(AccessibilityRole::Tooltip)
                .child(text(
                    self.category(i),
                    style.font,
                    ink(&paints, &style.tooltip_label),
                ))
                .children(values)
                .into_element()
        });

        let scrollable = self.scrollable && !horizontal;
        let mut area = rect()
            .width(Size::flex(1.0))
            .height(Size::fill())
            .on_sized(move |event: Event<SizedEventData>| {
                let area = event.area.size;
                size.set_if_modified((area.width, area.height));
            })
            .on_pointer_move(move |event: Event<PointerEventData>| {
                let point = event.element_location();
                hover.set_if_modified(Some(index_at((point.x, point.y), *size.peek())));
            })
            .on_pointer_leave(move |_| hover.set_if_modified(None))
            .on_mouse_down(move |event: Event<MouseEventData>| {
                let point = event.element_location;
                pressed.set(Some((index_at((point.x, point.y), *size.peek()), view)));
                if scrollable {
                    drag.set(Some((event.global_location.x, view)));
                }
            })
            .on_mouse_up(move |event: Event<MouseEventData>| {
                let point = event.element_location;
                let index = index_at((point.x, point.y), *size.peek());
                if pressed.take() == Some((index, view)) {
                    let next = (*selected.peek() != Some(index)).then_some(index);
                    selected.set(next);
                }
            })
            .child(described(plot, series_text(&self.series, &self.unit)))
            .children(rule_labels)
            .maybe_child(annotation);
        if scrollable {
            area = area
                .on_wheel(move |event: Event<WheelEventData>| {
                    let width = f64::from(size.peek().0.max(1.0));
                    let next = if event.delta_x.abs() > event.delta_y.abs() {
                        view.pan(-event.delta_x / width * view.span, total)
                    } else {
                        let factor = (event.delta_y * f64::from(CHART.wheel_zoom)).exp();
                        let fraction = (event.element_location.x / width).clamp(0.0, 1.0);
                        view.zoom_at(fraction, factor, total, f64::from(CHART.scroll_min_span))
                    };
                    window.set(Some(next));
                })
                .on_global_pointer_move(move |event: Event<PointerEventData>| {
                    let Some((x, from)) = *drag.peek() else {
                        return;
                    };
                    let width = f64::from(size.peek().0.max(1.0));
                    let moved = event.global_location().x - x;
                    window.set(Some(from.pan(-moved / width * from.span, total)));
                })
                .on_global_pointer_up(move |_| drag.set_if_modified(None));
        }

        rect()
            .width(Size::fill())
            .direction(Direction::Vertical)
            .spacing(style.spacing)
            .a11y_role(AccessibilityRole::Figure)
            .a11y_alt(&*self.label)
            .child(framed(
                &style,
                self.height,
                area,
                horizontal,
                value_labels,
                category_labels,
            ))
            .maybe_child((self.legend != Visibility::Hidden).then(|| {
                rect()
                    .width(Size::fill())
                    .direction(Direction::Horizontal)
                    .spacing(style.legend_gap)
                    .children(readout)
            }))
    }
}

fn legend_entry(style: &ChartStyle, paints: &Paints, swatch: Rgba, label: String) -> Element {
    let size = style.legend_swatch;
    rect()
        .direction(Direction::Horizontal)
        .cross_align(Alignment::Center)
        .spacing(style.spacing)
        .child(
            rect()
                .width(Size::px(size))
                .height(Size::px(size))
                .corner_radius(style.legend_shape.corner_radius(
                    size,
                    size,
                    LayoutDirection::LeftToRight,
                ))
                .background(color(swatch)),
        )
        .child(text(label, style.font, ink(paints, &style.legend_label)))
        .into_element()
}

#[cfg(test)]
mod tests {
    use freya_testing::TestingRunner;
    use torin::prelude::Size2D;

    use super::*;

    #[test]
    fn a_chart_with_its_legend_hidden_is_as_high_as_its_plot() {
        let height = |visibility| {
            let (mut window, ()) = TestingRunner::new(
                move || {
                    Chart::new("CPU", MarkKind::Line)
                        .series(Series::new("a", vec![1.0, 2.0]))
                        .height(50.0)
                        .chart_legend(visibility)
                },
                Size2D::new(300.0, 200.0),
                |_| {},
                1.0,
            );
            window.sync_and_update();
            window
                .find(|node, element| {
                    (element.accessibility().builder.role() == AccessibilityRole::Figure)
                        .then(|| node.layout().area.height())
                })
                .expect("the chart")
        };
        assert_eq!(height(Visibility::Hidden), 50.0);
        assert!(height(Visibility::Automatic) > 50.0);
    }

    #[test]
    fn a_chart_reads_out_each_series_with_its_last_value_and_its_range() {
        let series = [
            Series::new("User", vec![4.0, 55.0, 12.0]),
            Series::new("System", Vec::new()),
            Series::new("", vec![1.5]),
        ];
        let range = |values: [f64; 2]| range_text(values.into_iter(), "%").expect("a range");
        assert!(range([55.0, 4.0]).find("4%") < range([55.0, 4.0]).find("55%"));
        assert_eq!(
            series_text(&series, "%"),
            Some(format!(
                "User 12%, {}; 1.50%, {}",
                range([4.0, 55.0]),
                range([1.5, 1.5])
            ))
        );
        assert_eq!(series_text(&series[1..2], "%"), None);
        let app = || {
            Chart::new("CPU", MarkKind::Line)
                .series(Series::new("User", vec![4.0, 12.0]))
                .chart_legend(Visibility::Hidden)
        };
        let (mut window, ()) = TestingRunner::new(app, Size2D::new(300.0, 200.0), |_| {}, 1.0);
        window.sync_and_update();
        let read = window.find(|_, element| {
            let accessibility = element.accessibility();
            let node = &accessibility.builder;
            (node.role() == AccessibilityRole::Label)
                .then(|| node.value().map(str::to_owned))
                .flatten()
        });
        assert_eq!(
            read,
            series_text(&[Series::new("User", vec![4.0, 12.0])], "")
        );
    }

    #[test]
    fn an_empty_chart_spans_zero_to_one() {
        let chart = Chart::new("vacío", MarkKind::Line).series(Series::new("a", vec![0.0, 0.0]));
        assert_eq!(chart.extent(), (0.0, 1.0));
    }

    #[test]
    fn values_keep_two_digits_below_ten_one_below_a_hundred_none_above() {
        assert_eq!(format_value(4.256, "%"), "4.26%");
        assert_eq!(format_value(42.25, ""), "42.2");
        assert_eq!(format_value(512.7, " MB"), "513 MB");
        assert_eq!(format_value(20.0, ""), "20");
    }
}
