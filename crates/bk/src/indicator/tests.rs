use freya_testing::TestingRunner;

use super::*;
use crate::styles::ControlStyle;

fn paint(bar: CapacityIndicator) -> &'static str {
    let style = CapacityIndicatorStyle::tengen();
    let level = bar.level(&style);
    if std::ptr::eq(level, &style.critical) {
        "red"
    } else if std::ptr::eq(level, &style.warning) {
        "yellow"
    } else {
        "green"
    }
}

#[test]
fn a_full_bar_is_red_only_when_the_app_sets_its_limits() {
    TestingRunner::new(
        || {
            let bar = |value| CapacityIndicator::new("Disk", value);
            let rising = |value| bar(value).warning_value(0.5).critical_value(0.8);
            let falling = |value| bar(value).warning_value(0.4).critical_value(0.2);
            assert_eq!(paint(bar(1.0)), "green");
            assert_eq!(
                [0.4, 0.5, 0.8].map(|value| paint(rising(value))),
                ["green", "yellow", "red"]
            );
            assert_eq!(
                [0.5, 0.4, 0.2].map(|value| paint(falling(value))),
                ["green", "yellow", "red"]
            );
            rect()
        },
        (10.0, 10.0).into(),
        |_| {},
        1.0,
    );
}

fn texts(gauge: fn() -> Gauge) -> Vec<(String, f32)> {
    let (mut window, ()) = TestingRunner::new(
        move || gauge().into_element(),
        (100.0, 100.0).into(),
        |_| {},
        1.0,
    );
    window.sync_and_update();
    window.find_many(|node, element| {
        Label::try_downcast(element)
            .map(|label| (label.text.to_string(), node.layout().area.width()))
    })
}

#[test]
fn an_open_gauge_names_itself_and_a_closed_one_does_not() {
    let names = |gauge| -> Vec<String> { texts(gauge).into_iter().map(|(text, _)| text).collect() };
    assert_eq!(names(|| Gauge::new("CPU", 0.4, "40")), ["40", "CPU"]);
    assert_eq!(
        names(|| Gauge::new("CPU", 0.4, "40").capacity(true)),
        ["40"]
    );
    assert_eq!(names(|| Gauge::new("", 0.4, "40")), ["40"]);
}

#[test]
fn a_long_value_shrinks_to_fit_the_gauge() {
    let width = texts(|| Gauge::new("", 0.4, "1,024,000"))[0].1;
    assert!(width <= GAUGE.content_width + 1.0, "{width}");
}
