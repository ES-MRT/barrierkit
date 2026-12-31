use super::*;

#[test]
fn cmyk_black_and_white_map_to_rgb() {
    assert_eq!(ColorSpace::Cmyk.rgb(&[0.0, 0.0, 0.0, 1.0]), [0.0; 3]);
    assert_eq!(ColorSpace::Cmyk.rgb(&[0.0; 4]), [1.0; 3]);
}

#[test]
fn indexed_looks_up_its_palette() {
    let space = ColorSpace::Indexed {
        base: Rc::new(ColorSpace::Rgb),
        high: 1,
        lookup: vec![0, 0, 0, 255, 0, 0],
    };
    assert_eq!(space.rgb(&[1.0]), [1.0, 0.0, 0.0]);
    assert_eq!(space.rgb(&[9.0]), [1.0, 0.0, 0.0]);
}

#[test]
fn lab_white_is_white() {
    let white = lab(&[100.0, 0.0, 0.0]);
    assert!(white.iter().all(|channel| *channel > 0.99));
}
