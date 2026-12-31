use super::*;

#[test]
fn pdf_matrices_map_to_skia_order() {
    let matrix = matrix_of(&[1.0, 2.0, 3.0, 4.0, 5.0, 6.0]).unwrap();
    let point = matrix.map_point((1.0, 1.0));
    assert_eq!((point.x, point.y), (9.0, 12.0));
}

#[test]
fn a_degenerate_matrix_is_not_drawn() {
    assert!(!finite(&Matrix::scale((0.0, 0.0))));
    assert!(!finite(&Matrix::new_all(
        f32::NAN,
        0.0,
        0.0,
        0.0,
        1.0,
        0.0,
        0.0,
        0.0,
        1.0
    )));
    assert!(finite(&Matrix::new_identity()));
}
