use super::*;

fn mesh(width: usize, levels: &[f32], smooths_colors: bool) -> Mesh {
    let gray = |level: &f32| Rgba {
        r: *level,
        g: *level,
        b: *level,
        a: 1.0,
    };
    Mesh {
        width,
        height: levels.len() / width,
        points: Vec::new(),
        colors: levels.iter().map(gray).collect(),
        smooths_colors,
    }
}

// The SwiftUI levels were read at the center of a pixel, in cells 128 wide.
fn levels(mesh: &Mesh, column: usize) -> [f32; 5] {
    [0.0, 32.0, 64.0, 96.0, 127.0]
        .map(|x| mesh.cell(0, column).tone((x + 0.5) / 128.0, 0.0).r * 255.0)
}

fn near(shown: [f32; 5], swiftui: [f32; 5]) {
    for (shown, swiftui) in shown.iter().zip(swiftui) {
        assert!((shown - swiftui).abs() < 1.6, "{shown} {swiftui}");
    }
}

// Read on macOS 27.3 from the colors of a SwiftUI mesh 600 wide whose middle point is off center.
#[test]
fn a_bent_side_is_the_curve_swiftui_draws() {
    let points = [0.0, 0.5, 1.0].map(|y| [0.0, 0.5, 1.0].map(|x| (x, y)));
    let mut mesh = Mesh {
        points: points.concat(),
        ..mesh(3, &[0.0; 9], false)
    };
    mesh.points[4] = (0.6, 0.4);
    for (row, v, x) in [
        (0, 0.25, 317.5),
        (0, 0.5, 336.6),
        (0, 0.75, 352.2),
        (1, 0.25, 355.6),
        (1, 0.5, 339.5),
        (1, 0.75, 318.5),
    ] {
        let shown = mesh.sides(row, 0).position(1.0, v)[0] * 600.0;
        assert!((shown - x).abs() < 1.0, "{shown} {x}");
    }
}

#[test]
fn a_ramp_goes_through_its_middle_color_without_a_stop() {
    let ramp = [0.0, 60.0 / 255.0, 1.0, 0.0, 60.0 / 255.0, 1.0];
    let mesh = mesh(3, &ramp, true);
    near(levels(&mesh, 0), [0.0, 3.0, 14.0, 33.0, 60.0]);
    near(levels(&mesh, 1), [60.0, 109.0, 174.0, 230.0, 255.0]);
}

#[test]
fn the_brightest_color_holds_around_its_point() {
    let mesh = mesh(3, &[0.0, 1.0, 0.0, 0.0, 1.0, 0.0], true);
    near(levels(&mesh, 0), [0.0, 41.0, 129.0, 216.0, 255.0]);
    near(levels(&mesh, 1), [255.0, 214.0, 126.0, 38.0, 0.0]);
}

#[test]
fn without_smoothing_the_blend_is_straight() {
    let mesh = mesh(3, &[0.0, 1.0, 0.0, 0.0, 1.0, 0.0], false);
    near(levels(&mesh, 0), [0.0, 64.0, 128.0, 191.0, 255.0]);
    assert_eq!(mesh.cell(0, 0).tone(1.0, 0.5), mesh.colors[1]);
}
