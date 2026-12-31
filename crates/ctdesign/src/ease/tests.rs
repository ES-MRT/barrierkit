use super::*;

#[test]
fn core_animation_default_reaches_four_fifths_at_half_time() {
    assert!((ease_default(0.5) - 0.8024).abs() < 2e-3);
}

#[test]
fn cubic_bezier_starts_at_zero_ends_at_one_and_overshoots() {
    let overshoot = |progress| cubic_bezier(0.0, 0.13, 0.53, 1.11, progress);
    assert!(overshoot(0.0).abs() < 1e-3);
    assert!((overshoot(1.0) - 1.0).abs() < 1e-3);
    assert!((1..100).any(|i| overshoot(i as f32 / 100.0) > 1.0));
}
