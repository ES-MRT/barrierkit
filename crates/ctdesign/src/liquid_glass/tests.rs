use super::*;
use crate::{LIQUID_GLASS_CLEAR_LIGHT, LIQUID_GLASS_REGULAR_DARK};

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-3
}

#[test]
fn a_regular_glass_of_160_points_keeps_the_full_lens_and_blur() {
    let set = LIQUID_GLASS_REGULAR_DARK;
    let look = set.active.adapted(&set.scale, 160.0);
    assert_eq!(look.refraction, [-60.0, 20.0]);
    assert!(close(look.blur_opacity[0], 0.8) && close(look.blur_opacity[1], 0.4));
    assert_eq!(look.blur_distance[0], -80.0);
    assert_eq!(look.max_luma, 0.45);
}

#[test]
fn a_regular_glass_of_40_points_has_a_shallow_lens_and_no_deep_blur() {
    let set = LIQUID_GLASS_REGULAR_DARK;
    let look = set.active.adapted(&set.scale, 40.0);
    assert_eq!(look.refraction, [-20.0, 10.0]);
    assert_eq!(look.blur_opacity[0], 0.0);
    assert_eq!(look.max_luma, 0.6);
}

#[test]
fn a_small_rim_keeps_its_edge_and_weakens_its_shadow_and_clear_has_none() {
    let set = LIQUID_GLASS_REGULAR_DARK;
    let small = set.rim.adapted(&set.scale, 36.0);
    assert_eq!(small.levels(0.0, 90.0), set.rim.levels(0.0, 90.0));
    assert!(small.levels(3.0, 90.0).abs() < set.rim.levels(3.0, 90.0).abs() / 10.0);
    assert_eq!(set.rim.adapted(&set.scale, 200.0), set.rim);
    let clear = LIQUID_GLASS_CLEAR_LIGHT;
    assert_eq!(clear.rim.adapted(&clear.scale, 36.0).levels(3.0, 90.0), 0.0);
}

#[test]
fn the_rim_bins_are_centred_on_the_measured_layout() {
    assert_eq!(rim_center(0), -7.75);
    assert_eq!(rim_center(23), 3.75);
    assert_eq!(rim_center(24), 5.0);
    assert_eq!(rim_center(RIM_BINS - 1), 25.0);
}

#[test]
fn a_glass_of_64_points_is_small_and_one_just_larger_blurs() {
    let set = LIQUID_GLASS_REGULAR_DARK;
    let at = |shorter: f32| set.active.adapted(&set.scale, shorter);
    assert_eq!(at(64.0).blur_opacity[0], 0.0);
    assert_eq!(at(64.0).tone_delta, [0.0; 9]);
    assert!(at(66.0).blur_opacity[0] > 0.0);
    assert_eq!(at(66.0).tone_delta, set.active.tone_delta);
}

#[test]
fn the_rim_fades_to_nothing_past_its_last_bin() {
    let rim = LIQUID_GLASS_REGULAR_DARK.rim;
    let edge = rim.levels(25.0, 90.0);
    let half = rim.levels(26.0, 90.0);
    assert!((half - edge / 2.0).abs() < 1e-4, "{edge} {half}");
    assert_eq!(rim.levels(27.0, 90.0), 0.0);
}

#[test]
fn the_toolbar_rim_lights_its_top_rows_and_not_its_ends_or_outside() {
    let rim = GlassRim::toolbar_group_dark();
    let top = rim.levels(-0.5, 90.0);
    assert!(
        (top - GLASS_TOOLGROUP_RIM_DARK[0] * 255.0).abs() < 1.0,
        "{top}"
    );
    assert!((rim.levels(-1.5, 90.0) - GLASS_TOOLGROUP_RIM_DARK[1] * 255.0).abs() < 1.0);
    assert!(rim.levels(-0.5, 0.0) < 0.1);
    assert_eq!(rim.levels(1.0, 90.0), 0.0);
    assert_eq!(rim.levels(-4.0, 90.0), 0.0);
}

#[test]
fn the_reduced_toolbar_rim_is_one_point_inside_at_every_angle() {
    let rim = GlassRim::toolbar_group_reduced_dark();
    let line = (GLASS_TOOLGROUP_REDUCED_RIM_DARK.r - GLASS_TOOLGROUP_REDUCED_DARK.r) * 255.0;
    assert!((rim.levels(-0.5, 0.0) - line).abs() < 0.01);
    assert!((rim.levels(-0.5, 90.0) - line).abs() < 0.01);
    assert_eq!(rim.levels(-1.5, 90.0), 0.0);
    assert_eq!(rim.levels(0.5, 90.0), 0.0);
}
