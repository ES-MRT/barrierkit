use super::*;

#[test]
fn the_ring_of_the_chosen_tab_is_darker_at_its_sides() {
    // macOS 27.3: the ring over the strip, at the top and at the right of the chosen tab.
    for (mode, top, side) in [(0, 0.09, 0.29), (1, 0.02, 0.69)] {
        let edges = pill_edges(mode);
        let covered = |reaches: fn(&ShadowStyle) -> bool| {
            1.0 - edges
                .iter()
                .filter(|edge| reaches(edge))
                .map(|edge| 1.0 - edge.color.a)
                .product::<f32>()
        };
        assert!((covered(|edge| edge.spread >= 1.0) - top).abs() < 0.01);
        assert!((covered(|edge| edge.x + edge.spread >= 1.0) - side).abs() < 0.01);
    }
}
