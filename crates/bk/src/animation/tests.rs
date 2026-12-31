use ctdesign::ease_in_out;

use super::*;

// A busy machine draws few frames, and a test would miss the middle of an animation: in one, a step lasts a frame at most.
pub(crate) fn now() -> Instant {
    thread_local! {
        static LAST: Cell<Option<(Instant, Instant)>> = const { Cell::new(None) };
    }
    let now = Instant::now();
    let (read, shown) = LAST.get().unwrap_or((now, now));
    let shown = shown + (now - read).min(Duration::from_millis(16));
    LAST.set(Some((now, shown)));
    shown
}

const TIMED: Animation = Animation::Custom {
    duration_ms: 400,
    curve: ease_in_out,
};

#[test]
fn a_timed_change_inside_with_animation_adds_to_what_is_left_of_the_last_one() {
    let rising = Segment::new(0.0, 1.0, 0.0, TIMED);
    let back = rising.retarget_adding(0.4, 0.0, TIMED);
    let again = back.retarget_adding(0.5, 1.0, TIMED);
    assert!((back.value(0.0) - rising.value(0.4)).abs() < 1e-5);
    assert!(back.value(0.05) > back.value(0.0));
    assert!((again.value(0.0) - back.value(0.5)).abs() < 1e-5);
    assert_eq!((back.value(1.0), again.value(1.0)), (0.0, 1.0));
    assert_eq!((back.duration_ms(), again.duration_ms()), (400, 400));
}

#[test]
fn a_symbol_fade_runs_with_the_spring_and_ends_before_it() {
    let spring = Animation::default();
    let settles = Segment::new(0.0, 1.0, 0.0, spring).duration_ms();
    let fade = Segment::reaching(0.0, 1.0, 0.0, spring, SPRING_CROSSFADE_REACH);
    let at = |ms: f32| fade.value(ms / fade.duration_ms() as f32);
    assert!(fade.duration_ms() < 310 && settles > 500);
    assert!((at(137.0) - 0.5).abs() < 0.03 && (at(250.0) - 0.9).abs() < 0.03);
    assert!((at(fade.duration_ms() as f32 - 1.0) - 1.0).abs() < 0.01);
}

#[test]
fn a_spring_settles_where_a_search_of_its_whole_time_finds_it() {
    for bounce in [0.0, 0.15, 0.5, 0.9] {
        for (from, speed) in [(0.0, 0.0), (0.0, 40.0), (1.0, -3.0), (0.9, 9.0)] {
            let half = Duration::from_millis(500);
            let spring = SpringAnimation::moving(from, 1.0, half, bounce, speed);
            let omega = spring.spring.stiffness.sqrt() as f32;
            let limit = SETTLED * (from - 1.0).abs().max(speed.abs() / omega);
            let moves = |step: &u32| {
                let (offset, speed) = spring.offset(*step as f32 * SETTLING_STEP);
                offset.abs() > limit || speed.abs() > limit * omega
            };
            let last = (0..2400).rev().find(moves).map_or(0, |step| step + 1);
            let settling = spring.settling_duration().as_secs_f32();
            let whole = last as f32 * SETTLING_STEP;
            assert!((settling - whole).abs() < 0.002, "{bounce} {from} {speed}");
        }
    }
}
