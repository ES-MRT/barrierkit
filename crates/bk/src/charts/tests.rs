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
