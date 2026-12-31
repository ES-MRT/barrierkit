use super::*;

fn close(a: [f64; 3], b: [f64; 3]) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-9)
}

#[test]
fn a_zero_pose_is_the_front_view() {
    let front = Pose {
        azimuth: 0.0,
        inclination: 0.0,
    };
    assert!(close(project([1.0, 2.0, 3.0], front), [1.0, 2.0, 3.0]));
}

#[test]
fn a_quarter_turn_sends_x_away_from_the_viewer() {
    let side = Pose {
        azimuth: 90.0,
        inclination: 0.0,
    };
    assert!(close(project([1.0, 0.0, 0.0], side), [0.0, 0.0, -1.0]));
}

#[test]
fn faces_are_painted_back_to_front() {
    assert_eq!(back_to_front(&[0.5, -2.0, 1.0]), vec![1, 0, 2]);
}
#[test]
fn the_top_view_looks_down_the_y_axis() {
    let top = View::Top.pose().unwrap();
    assert!(close(project([0.0, 1.0, 0.0], top), [0.0, 0.0, 1.0]));
}

#[test]
fn the_isometric_view_shows_the_three_axes_equally() {
    let iso = View::Isometric.pose().unwrap();
    let lengths: Vec<f64> = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]
        .iter()
        .map(|axis| {
            let [x, y, _] = project(*axis, iso);
            x.hypot(y)
        })
        .collect();
    assert!(lengths.iter().all(|l| (l - lengths[0]).abs() < 1e-9));
}

#[test]
fn fit_centers_a_mesh_and_keeps_its_proportions() {
    let fitted = fit(&[[0.0, 0.0, 0.0], [4.0, 2.0, 0.0]]);
    assert_eq!(fitted, vec![[-1.0, -0.5, 0.0], [1.0, 0.5, 0.0]]);
}

#[test]
fn a_surface_grid_splits_each_cell_in_two_triangles() {
    let (vertices, triangles) = surface_triangles(&[vec![0.0, 1.0, 2.0], vec![1.0, 2.0, 3.0]]);
    assert_eq!((vertices.len(), triangles.len()), (6, 4));
}
#[test]
fn orbiting_wraps_azimuth_and_stops_inclination_at_the_poles() {
    let camera = Camera::at(Pose {
        azimuth: 170.0,
        inclination: 80.0,
    })
    .orbit(40.0, 40.0, 0.5);
    assert_eq!(
        (camera.pose.azimuth, camera.pose.inclination),
        (-170.0, 90.0)
    );
}

#[test]
fn the_wheel_zoom_stays_inside_its_limits() {
    let camera = Camera::at(View::Front.pose().unwrap());
    assert_eq!(camera.zoom_by(10_000.0, 0.01, (0.4, 4.0)).zoom, 4.0);
    assert_eq!(camera.zoom_by(-10_000.0, 0.01, (0.4, 4.0)).zoom, 0.4);
}

#[test]
fn slider_fractions_map_back_to_the_same_value() {
    for value in [-180.0, -12.5, 0.0, 90.0, 180.0] {
        let fraction = to_unit(value, (-180.0, 180.0));
        assert!((from_unit(fraction, (-180.0, 180.0)) - value).abs() < 1e-4);
    }
}
