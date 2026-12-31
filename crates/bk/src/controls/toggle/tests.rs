use std::time::Duration;

use freya_testing::TestingRunner;
use torin::prelude::{Area, Size2D};

use super::*;
use crate::platform::{KnobOutbox, KnobSupport};

const KNOB: (f64, f64) = (30.0, 12.0);

fn switch(reduced_motion: bool) -> (TestingRunner, KnobOutbox) {
    let view = move || {
        crate::theme::use_appearance(move |config| config.reduced_motion = reduced_motion);
        Switch::new("Wi-Fi", use_state(|| false))
    };
    let (mut window, outbox) = TestingRunner::new(
        view,
        Size2D::new(200.0, 60.0),
        |runner| {
            runner.provide_root_context(|| KnobSupport(true));
            runner.provide_root_context(KnobOutbox::default)
        },
        1.0,
    );
    window.sync_and_update();
    (window, outbox)
}

fn part(window: &TestingRunner, (width, height): (f32, f32)) -> (Area, Fill) {
    window
        .find(|node, element| {
            let area = node.layout().area;
            let fill = element.style().background.clone();
            (area.width() == width && area.height() == height && fill != Fill::default())
                .then_some((area, fill))
        })
        .expect("the switch draws the part")
}

fn track(window: &TestingRunner) -> Fill {
    part(window, (ctdesign::SWITCH.width, ctdesign::SWITCH.height)).1
}

fn knob_x(window: &TestingRunner) -> f32 {
    let size = (ctdesign::SWITCH.knob_width, ctdesign::SWITCH.knob_height);
    part(window, size).0.min_x()
}

// Counts frames, not time: a busy machine draws few frames in the time an animation lasts.
fn wait(window: &mut TestingRunner, ms: u32) {
    window.poll_n(Duration::from_millis(5), ms / 5);
}

#[test]
fn the_track_fades_and_the_knob_slides_also_under_reduce_motion() {
    for reduced_motion in [false, true] {
        let (mut window, _) = switch(reduced_motion);
        let (off, start) = (track(&window), knob_x(&window));
        window.click_cursor(KNOB);
        let (half, middle) = (0..200)
            .find_map(|_| {
                wait(&mut window, 5);
                let now = (track(&window), knob_x(&window));
                (now.0 != off && now.1 > start).then_some(now)
            })
            .expect("the knob leaves its place");
        wait(&mut window, 900);
        let (on, end) = (track(&window), knob_x(&window));
        assert!(half != off && half != on);
        assert!(start < middle && middle < end);
    }
}

#[test]
fn a_held_knob_fades_into_glass_and_back() {
    let (mut window, outbox) = switch(false);
    window.press_cursor(KNOB);
    wait(&mut window, 400);
    let held = outbox.take().expect("a held knob is glass");
    assert_eq!(held.opacity, 1.0);
    window.release_cursor(KNOB);
    let released = (0..200).find_map(|_| {
        wait(&mut window, 5);
        let glass = outbox.take()?;
        let knob = glass.rects.first()?;
        (glass.opacity < 1.0 && knob.2 < held.rects[0].2).then_some(glass.opacity)
    });
    assert!(released.is_some_and(|opacity| opacity > 0.0));
    wait(&mut window, 900);
    assert!(outbox.take().is_some_and(|knobs| knobs.rects.is_empty()));
}

#[test]
fn a_held_knob_stays_as_it_is_under_reduce_motion() {
    let (mut window, outbox) = switch(true);
    window.press_cursor(KNOB);
    wait(&mut window, 100);
    assert!(outbox.take().is_none());
}
