use super::*;

#[test]
fn a_popover_opens_on_the_side_its_arrow_edge_names_and_leading_follows_the_text_direction() {
    let (left, right) = (LayoutDirection::LeftToRight, LayoutDirection::RightToLeft);
    assert_eq!(Side::of(Edge::Leading, left), Side::Left);
    assert_eq!(Side::of(Edge::Leading, right), Side::Right);
    assert_eq!(Side::of(Edge::Trailing, right), Side::Left);
    for (edge, placement, band) in [
        (
            Edge::Top,
            (PopupAnchor::Top, PopupGravity::Top, (0, -6)),
            Gaps::new(0.0, 0.0, 12.0, 0.0),
        ),
        (
            Edge::Bottom,
            (PopupAnchor::Bottom, PopupGravity::Bottom, (0, 6)),
            Gaps::new(12.0, 0.0, 0.0, 0.0),
        ),
        (
            Edge::Leading,
            (PopupAnchor::Left, PopupGravity::Left, (-6, 0)),
            Gaps::new(0.0, 12.0, 0.0, 0.0),
        ),
        (
            Edge::Trailing,
            (PopupAnchor::Right, PopupGravity::Right, (6, 0)),
            Gaps::new(0.0, 0.0, 0.0, 12.0),
        ),
    ] {
        let side = Side::of(edge, left);
        assert_eq!(side.placement(6), placement, "{edge:?}");
        assert_eq!(side.arrow_band(12.0), band, "{edge:?}");
    }
}
