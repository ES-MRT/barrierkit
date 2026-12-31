use std::borrow::Cow;

use ctdesign::{CHART, Rgba};
use freya_core::data::LayoutData;
use freya_core::element::{ElementExt, RenderContext};
use freya_core::prelude::*;
use freya_core::tree::DiffModifies;
use freya_engine::prelude::{PaintStyle, Path, PathBuilder, Rect as SkRect};
use torin::prelude::{Direction, Position, Size};

use crate::charts::plot::paint;
use crate::charts::scale::{sector_angles, sector_at};
use crate::charts::{Marks, format_value, ink, legend_entry, series_color};
use crate::style::text;
use crate::styles::{ChartStyle, ControlState, Paints, Theme, resolve};

#[derive(PartialEq)]
struct Sectors {
    angles: Vec<(f32, f32)>,
    colors: Vec<Rgba>,
    inner: f32,
    selected: Option<usize>,
    marks: Marks,
    layout: LayoutData,
}

impl ElementExt for Sectors {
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
        let (cx, cy) = (area.center().x, area.center().y);
        let outer = area.width().min(area.height()) / 2.0;
        let inner = outer * self.inner;
        let scale = context.scale_factor as f32;
        let (inset, radius) = (
            self.marks.sector_inset * scale,
            self.marks.sector_radius * scale,
        );
        for (i, ((start, sweep), color)) in self.angles.iter().zip(&self.colors).enumerate() {
            let Some(path) = sector_path((cx, cy), (inner, outer), (*start, *sweep), inset, radius)
            else {
                continue;
            };
            let mut fill = paint(*color, PaintStyle::Fill, 0.0);
            if self.selected.is_some_and(|selected| selected != i) {
                fill.set_alpha_f(color.a * self.marks.unselected_opacity);
            }
            context.canvas.draw_path(&path, &fill);
        }
    }
}

fn circle((cx, cy): (f32, f32), radius: f32) -> SkRect {
    SkRect::new(cx - radius, cy - radius, cx + radius, cy + radius)
}

// `inset` moves both straight sides in, parallel to their radius; a sector it leaves nothing of has no path.
fn sector_path(
    center: (f32, f32),
    (inner, outer): (f32, f32),
    (start, sweep): (f32, f32),
    inset: f32,
    radius: f32,
) -> Option<Path> {
    let mut path = PathBuilder::new();
    // Skia's arcTo adds a single point for a sweep of exactly 360 degrees.
    if sweep >= 360.0 {
        path.add_circle(center, outer, None);
        if inner > 0.0 {
            path.add_circle(center, inner, skia_safe::PathDirection::CCW);
        }
        return Some(path.detach());
    }
    let half = (sweep.min(180.0) / 2.0).to_radians().sin();
    let inner = inner.max(inset / half.max(f32::EPSILON));
    if sweep <= 0.0 || inner >= outer {
        return None;
    }
    let radius = radius.min((outer - inner) / 2.0);
    let outer_radius = radius.min((outer * half - inset) / (1.0 + half));
    let inner_radius = radius.min((inner * half - inset).max(0.0) / (1.0 - half).max(f32::EPSILON));
    let turn = |radius: f32, distance: f32| {
        ((inset + radius) / distance.max(f32::EPSILON))
            .min(1.0)
            .asin()
            .to_degrees()
    };
    let outer_turn = turn(outer_radius, outer - outer_radius);
    let inner_turn = turn(inner_radius, inner + inner_radius);
    let corner = |angle: f32, distance: f32, radius: f32| {
        let (sin, cos) = angle.to_radians().sin_cos();
        circle(
            (center.0 + distance * cos, center.1 + distance * sin),
            radius,
        )
    };
    let end = start + sweep;
    let (outer_start, outer_end) = (start + outer_turn, end - outer_turn);
    let (inner_start, inner_end) = (start + inner_turn, end - inner_turn);
    let outer_corner = |angle| corner(angle, outer - outer_radius, outer_radius);
    let inner_corner = |angle| corner(angle, inner + inner_radius, inner_radius);
    for (oval, from, sweep) in [
        (outer_corner(outer_start), start - 90.0, 90.0 + outer_turn),
        (circle(center, outer), outer_start, outer_end - outer_start),
        (outer_corner(outer_end), outer_end, 90.0 + outer_turn),
        (inner_corner(inner_end), end + 90.0, 90.0 - inner_turn),
        (circle(center, inner), inner_end, inner_start - inner_end),
        (
            inner_corner(inner_start),
            inner_start + 180.0,
            90.0 - inner_turn,
        ),
    ] {
        path.arc_to(oval, from, sweep, false);
    }
    path.close();
    Some(path.detach())
}

#[derive(PartialEq)]
pub struct SectorChart {
    label: Cow<'static, str>,
    slices: Vec<(String, f64)>,
    donut: bool,
    unit: Cow<'static, str>,
    size: f32,
    style: Theme,
}

impl SectorChart {
    pub fn new(label: impl Into<Cow<'static, str>>) -> Self {
        Self {
            label: label.into(),
            slices: Vec::new(),
            donut: false,
            unit: "".into(),
            size: CHART.height,
            style: Theme::tengen(),
        }
    }

    pub fn style(mut self, restyle: impl Fn(ChartStyle) -> ChartStyle + 'static) -> Self {
        self.style = self.style.style(restyle);
        self
    }

    pub fn slice(mut self, name: impl Into<String>, value: f64) -> Self {
        self.slices.push((name.into(), value));
        self
    }

    pub fn donut(mut self, donut: bool) -> Self {
        self.donut = donut;
        self
    }

    pub fn unit(mut self, unit: impl Into<Cow<'static, str>>) -> Self {
        self.unit = unit.into();
        self
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }
}

impl Component for SectorChart {
    fn render(&self) -> impl IntoElement {
        let style: ChartStyle = resolve(&self.style);
        let paints = Paints::current(ControlState::default());
        let mut selected = use_state(|| None::<usize>);
        let values: Vec<f64> = self.slices.iter().map(|(_, v)| *v).collect();
        let total: f64 = values.iter().filter(|value| **value > 0.0).sum();
        let colors: Vec<Rgba> = (0..values.len())
            .map(|index| series_color(&style, &paints, index))
            .collect();
        let angles = sector_angles(&values);
        let hovered = selected.read().and_then(|i| self.slices.get(i));
        let size = self.size;
        let inner = if self.donut { style.sector_inner } else { 0.0 };
        let hit_angles = angles.clone();
        let sectors = Sectors {
            angles,
            colors: colors.clone(),
            inner,
            selected: *selected.read(),
            marks: Marks::of(&style),
            layout: crate::glass::layout(Size::fill(), Size::fill(), Position::default()),
        };
        let legend = self.slices.iter().enumerate().map(|(i, (name, value))| {
            let share = if total > 0.0 {
                value / total * 100.0
            } else {
                0.0
            };
            legend_entry(
                &style,
                &paints,
                colors[i],
                format!(
                    "{name} {} · {}",
                    format_value(*value, &self.unit),
                    format_value(share, "%")
                ),
            )
        });
        rect()
            .direction(Direction::Vertical)
            .spacing(style.group_spacing)
            .a11y_role(AccessibilityRole::Figure)
            .a11y_alt(&*self.label)
            .child(
                rect()
                    .width(Size::px(self.size))
                    .height(Size::px(self.size))
                    .center()
                    .on_pointer_move(move |event: Event<PointerEventData>| {
                        let point = event.element_location();
                        let offset = (point.x as f32 - size / 2.0, point.y as f32 - size / 2.0);
                        let radii = (size / 2.0 * inner, size / 2.0);
                        selected.set_if_modified(sector_at(&hit_angles, offset, radii));
                    })
                    .on_pointer_leave(move |_| selected.set_if_modified(None))
                    .child(crate::glass::leaf(sectors))
                    .maybe(self.donut, |el| {
                        el.child(
                            rect()
                                .position(Position::new_absolute().top(0.0).left(0.0))
                                .width(Size::px(self.size))
                                .height(Size::px(self.size))
                                .center()
                                .direction(Direction::Vertical)
                                .child(text(
                                    hovered
                                        .map_or(format_value(total, &self.unit), |(_, value)| {
                                            format_value(*value, &self.unit)
                                        }),
                                    style.value_font,
                                    ink(&paints, &style.legend_label),
                                ))
                                .maybe_child(hovered.map(|(name, _)| {
                                    text(name.clone(), style.font, ink(&paints, &style.axis_label))
                                })),
                        )
                    }),
            )
            .child(
                rect()
                    .direction(Direction::Vertical)
                    .spacing(style.spacing)
                    .children(legend),
            )
    }
}

#[cfg(test)]
mod tests;
