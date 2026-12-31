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
