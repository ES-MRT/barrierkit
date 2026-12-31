use ctdesign::SETTINGS;
use freya_testing::TestingRunner;
use torin::prelude::Size2D;

use super::*;

#[test]
fn the_track_is_as_long_as_the_width_the_app_asks_for() {
    fn track(slider: fn() -> Slider) -> f32 {
        let (mut window, ()) = TestingRunner::new(slider, Size2D::new(300.0, 100.0), |_| {}, 1.0);
        for _ in 0..3 {
            window.sync_and_update();
        }
        let widths = window.find_many(|node, _| {
            let area = node.layout().area;
            (area.height() == SETTINGS.strength.track as f32).then_some(area.width())
        });
        widths.into_iter().fold(0.0, f32::max)
    }
    fn volume() -> Slider {
        Slider::new("Volume", use_state(|| 0.5))
    }
    assert_eq!(track(volume), SETTINGS.strength.width as f32);
    assert_eq!(track(|| volume().width(Size::px(120.0))), 120.0);
    assert_eq!(track(|| volume().width(Size::fill())), 300.0);
    assert_eq!(track(|| volume().width(Size::percent(50.0))), 150.0);
}
