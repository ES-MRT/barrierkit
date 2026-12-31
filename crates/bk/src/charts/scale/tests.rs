use super::*;

#[test]
fn a_span_too_small_or_endless_for_a_step_gives_only_its_ends() {
    assert_eq!(nice_ticks(0.0, 5e-324, 5), vec![0.0, 5e-324]);
    assert_eq!(nice_ticks(0.0, f64::INFINITY, 5), vec![0.0, f64::INFINITY]);
}

#[test]
fn the_sector_under_the_pointer_is_found_by_angle_and_ring() {
    let angles = sector_angles(&[1.0, 1.0, 2.0]);
    assert_eq!(sector_at(&angles, (10.0, -10.0), (0.0, 50.0)), Some(0));
    assert_eq!(sector_at(&angles, (10.0, 10.0), (0.0, 50.0)), Some(1));
    assert_eq!(sector_at(&angles, (-10.0, -1.0), (0.0, 50.0)), Some(2));
    assert_eq!(sector_at(&angles, (10.0, 0.0), (20.0, 50.0)), None);
    assert_eq!(sector_at(&angles, (60.0, 0.0), (0.0, 50.0)), None);
}

#[test]
fn nice_ticks_cover_the_data_with_round_steps() {
    assert_eq!(
        nice_ticks(0.0, 97.0, 5),
        vec![0.0, 20.0, 40.0, 60.0, 80.0, 100.0]
    );
    assert_eq!(nice_ticks(0.3, 1.7, 4), vec![0.0, 0.5, 1.0, 1.5, 2.0]);
}

#[test]
fn a_flat_domain_still_gets_ticks() {
    let ticks = nice_ticks(5.0, 5.0, 4);
    assert!(ticks.first().unwrap() < &5.0 && ticks.last().unwrap() > &5.0);
}

#[test]
fn stacked_series_start_where_the_previous_ends() {
    let bands = stack(&[&[1.0, 2.0], &[3.0, 4.0]]);
    assert_eq!(bands[1], vec![(1.0, 4.0), (2.0, 6.0)]);
    let mixed = stack(&[&[10.0], &[-4.0], &[2.0], &[-1.0]]);
    assert_eq!(
        mixed.concat(),
        [(0.0, 10.0), (0.0, -4.0), (10.0, 12.0), (-4.0, -5.0)]
    );
}

#[test]
fn sectors_split_the_full_turn_by_share() {
    let sectors = sector_angles(&[1.0, 3.0]);
    assert_eq!(sectors, vec![(-90.0, 90.0), (0.0, 270.0)]);
}

#[test]
fn monotone_curve_never_overshoots_the_points() {
    let points = [(0.0, 0.0), (1.0, 10.0), (2.0, 10.0), (3.0, 0.0)];
    for [(_, a), (_, b)] in monotone_controls(&points) {
        assert!((0.0..=10.0).contains(&a) && (0.0..=10.0).contains(&b));
    }
}

#[test]
fn a_lone_stream_grows_evenly_about_the_center() {
    let (_, bands) = stream_bands(&[vec![2.0, 4.0, 6.0]]);
    assert_eq!(bands[0], vec![(-1.0, 1.0), (-2.0, 2.0), (-3.0, 3.0)]);
}

#[test]
fn steady_streams_keep_a_flat_baseline() {
    assert_eq!(wiggle_baseline(&[vec![1.0; 4], vec![3.0; 4]]), vec![0.0; 4]);
}

#[test]
fn inside_out_puts_the_earliest_peaks_in_the_middle() {
    let late = vec![0.0, 0.0, 9.0];
    let early = vec![9.0, 0.0, 0.0];
    let middle = vec![0.0, 9.0, 0.0];
    let order = inside_out(&[late, early, middle]);
    assert_eq!(order[order.len() / 2], 1);
}

#[test]
fn monotone_samples_pass_through_every_point() {
    let points = [(0.0, 0.0), (1.0, 4.0), (2.0, 1.0)];
    let samples = monotone_samples(&points, 4);
    assert_eq!(samples.len(), 9);
    assert_eq!(samples[4], (1.0, 4.0));
    assert_eq!(samples[8], (2.0, 1.0));
}
#[test]
fn zooming_keeps_the_point_under_the_pointer_in_place() {
    let window = Window::full(100.0).zoom_at(0.25, 2.0, 100.0, 4.0);
    assert_eq!(
        window,
        Window {
            start: 12.5,
            span: 50.0
        }
    );
    assert_eq!(window.position(0.25), 25.0);
}

#[test]
fn zoom_and_pan_never_leave_the_data() {
    let tight = Window::full(100.0).zoom_at(1.0, 1000.0, 100.0, 4.0);
    assert_eq!(
        tight,
        Window {
            start: 96.0,
            span: 4.0
        }
    );
    assert_eq!(tight.pan(50.0, 100.0).start, 96.0);
    assert_eq!(tight.pan(-500.0, 100.0).start, 0.0);
    assert_eq!(
        Window::full(100.0).zoom_at(0.5, 0.1, 100.0, 4.0),
        Window::full(100.0)
    );
}
