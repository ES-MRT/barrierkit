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
mod tests {
    use super::*;

    const CENTER: (f32, f32) = (100.0, 100.0);

    fn covers(path: &Path, angle: f32, distance: f32) -> bool {
        let (sin, cos) = angle.to_radians().sin_cos();
        path.contains((CENTER.0 + distance * cos, CENTER.1 + distance * sin))
    }

    #[test]
    fn every_sector_meets_the_hole_and_the_rim_on_the_same_circles() {
        for (start, sweep) in [(-90.0, 150.0), (60.0, 97.0), (157.0, 65.0), (-90.0, 300.0)] {
            let path = sector_path(CENTER, (55.0, 90.0), (start, sweep), 0.0, 5.0).unwrap();
            for step in 2..=8 {
                let angle = start + sweep * step as f32 / 10.0;
                assert!(!covers(&path, angle, 54.5) && covers(&path, angle, 55.5));
                assert!(covers(&path, angle, 89.5) && !covers(&path, angle, 90.5));
            }
        }
    }

    #[test]
    fn a_sector_rounds_its_corners_by_the_radius() {
        let (inner, outer) = (55.0, 90.0);
        let square = sector_path(CENTER, (inner, outer), (0.0, 90.0), 0.0, 0.0).unwrap();
        let round = sector_path(CENTER, (inner, outer), (0.0, 90.0), 0.0, 5.0).unwrap();
        for (angle, distance) in [(0.5, 89.3), (89.5, 89.3), (0.5, 55.7), (89.5, 55.7)] {
            assert!(covers(&square, angle, distance));
            assert!(!covers(&round, angle, distance));
        }
        assert!(covers(&round, 0.5, 72.0) && covers(&round, 89.5, 72.0));
    }

    #[test]
    fn a_thin_sector_never_leaves_its_own_angles() {
        for inner in [0.0, 55.0] {
            for sweep in [0.1f32, 1.0, 4.0] {
                let path = sector_path(CENTER, (inner, 90.0), (0.0, sweep), 0.0, 5.0).unwrap();
                let bounds = path.compute_tight_bounds();
                assert!(bounds.is_finite() && !bounds.is_empty());
                assert!(bounds.top >= 99.99);
                assert!(bounds.bottom <= 100.01 + 90.0 * sweep.to_radians().sin());
                assert!(bounds.left >= 99.99 + inner * sweep.to_radians().cos());
                assert!(bounds.right <= 190.01);
            }
        }
    }

    #[test]
    fn the_gap_between_sectors_is_as_wide_at_the_hole_as_at_the_rim() {
        for (inner, sweep) in [(55.0, 60.0), (55.0, 250.0), (0.0, 60.0), (0.0, 250.0)] {
            let path = sector_path(CENTER, (inner, 90.0), (0.0, sweep), 1.5, 0.0).unwrap();
            for distance in [56.0f32, 72.0, 89.0] {
                let side = |gap: f32| (gap / distance).asin().to_degrees();
                assert!(!covers(&path, side(1.4), distance) && covers(&path, side(1.6), distance));
                assert!(covers(&path, sweep - side(1.6), distance));
                assert!(!covers(&path, sweep - side(1.4), distance));
            }
        }
    }

    #[test]
    fn a_sector_thinner_than_its_gap_shows_what_is_left_or_nothing() {
        let sector = |sweep| sector_path(CENTER, (55.0, 90.0), (0.0, sweep), 1.5, 5.0);
        assert!(sector(1.0).is_none() && sector(0.0).is_none());
        let bounds = sector(2.5).unwrap().compute_tight_bounds();
        assert!(bounds.is_finite() && bounds.left > 160.0 && bounds.right <= 190.01);
    }

    #[test]
    fn a_pie_sector_reaches_the_center() {
        for sweep in [60.0, 180.0, 270.0] {
            let path = sector_path(CENTER, (0.0, 90.0), (0.0, sweep), 0.0, 5.0).unwrap();
            assert!(covers(&path, sweep / 2.0, 0.5) && covers(&path, sweep / 2.0, 89.5));
        }
    }

    #[test]
    fn a_lone_sector_is_a_whole_ring() {
        let path = sector_path(CENTER, (55.0, 90.0), (-90.0, 360.0), 1.5, 5.0).unwrap();
        for angle in [-90.0, 0.0, 135.0] {
            assert!(covers(&path, angle, 72.0) && !covers(&path, angle, 54.0));
        }
    }
}
