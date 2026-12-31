use super::*;

#[test]
fn the_flow_clock_starts_at_twelve_and_runs_clockwise() {
    let clock = Geometry::new((200.0, 200.0), true, CHART.stream_hole, 0.0);
    let (x, y) = clock.place(0.0, 1.0);
    assert!((x - 100.0).abs() < 1e-3 && y.abs() < 1e-3);
    let (x, _) = clock.place(0.25, 1.0);
    assert!((x - 200.0).abs() < 1e-3);
}

#[test]
fn categories_leave_half_of_one_at_each_side_of_the_stream() {
    let stream = Geometry::new((200.0, 100.0), false, CHART.stream_hole, 0.125);
    assert_eq!(
        (stream.place(0.0, 0.0).0, stream.place(1.0, 0.0).0),
        (25.0, 175.0)
    );
    assert_eq!(
        (stream.time_at(100.0, 0.0), stream.time_at(10.0, 0.0)),
        (0.5, 0.0)
    );
}

#[test]
fn pointer_angle_maps_back_to_the_same_time() {
    let clock = Geometry::new((200.0, 200.0), true, CHART.stream_hole, 0.0);
    for t in [0.0, 0.2, 0.5, 0.85] {
        let (x, y) = clock.place(t, 0.5);
        assert!((clock.time_at(f64::from(x), f64::from(y)) - t).abs() < 1e-4);
    }
}
