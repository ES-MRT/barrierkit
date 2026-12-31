use freya_testing::TestingRunner;
use torin::prelude::Size2D;

use super::*;

#[test]
fn an_assistive_app_can_press_the_lights_that_act() {
    let lights = || TrafficLights::new().close_only(true).on_action(|_| {});
    let (mut window, ()) = TestingRunner::new(lights, Size2D::new(100.0, 40.0), |_| {}, 1.0);
    window.sync_and_update();
    let lights = window.find_many(|_, element| {
        let node = element.accessibility().builder.clone();
        (node.role() == AccessibilityRole::Button).then(|| {
            (
                node.supports_action(AccessibilityAction::Click),
                node.is_disabled(),
            )
        })
    });
    assert_eq!(lights, [(true, false), (false, true), (false, true)]);
}
