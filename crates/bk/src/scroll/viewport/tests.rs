use super::*;

#[test]
fn rows_of_one_height_and_of_several_agree_on_what_shows() {
    let fixed = ItemSize::from(20.0);
    let several = ItemSize::from(|_: usize| 20.0);
    for scrolled in [0.0, 10.0, 25.0, 1950.0] {
        let (rows, top) = visible_rows(&fixed, 50.0, scrolled, 100);
        let (same, same_top) = visible_rows(&several, 50.0, scrolled, 100);
        assert_eq!((rows.start, top), (same.start, same_top));
        assert!(rows.end >= same.end && rows.end <= same.end + 1);
    }
    assert_eq!(visible_rows(&fixed, 50.0, 25.0, 100), (1..4, -5.0));
    assert_eq!(visible_rows(&fixed, 50.0, 25.0, 2).0, 1..2);
    assert_eq!(total_height(&fixed, 50.0, 0.0, 100), 2000.0);
    assert_eq!(total_height(&several, 50.0, -30.0, 100), 2000.0);
}

#[test]
fn arrows_move_a_fifth_of_the_view_page_keys_a_view_and_home_and_end_to_its_ends() {
    let page = Size2D::new(100.0, 200.0);
    let step = |key, direction| key_step(&Key::Named(key), page, direction);
    let (vertical, horizontal) = (Direction::Vertical, Direction::Horizontal);
    assert_eq!(step(NamedKey::ArrowDown, vertical), Some((vertical, -40.0)));
    assert_eq!(
        step(NamedKey::ArrowRight, vertical),
        Some((horizontal, -20.0))
    );
    assert_eq!(step(NamedKey::PageUp, vertical), Some((vertical, 190.0)));
    assert_eq!(step(NamedKey::Enter, vertical), None);
    let (axis, end) = step(NamedKey::End, horizontal).unwrap();
    assert_eq!(axis, horizontal);
    let at = Point2D::new(-30.0 + end, -80.0);
    let end = clamped(at, Size2D::new(400.0, 400.0), page);
    assert_eq!(end, Point2D::new(-300.0, -80.0));
}
