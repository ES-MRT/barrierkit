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
