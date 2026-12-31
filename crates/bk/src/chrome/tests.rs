use super::*;

#[test]
fn the_pointer_at_the_top_arms_the_bar_which_stays_until_the_pointer_is_well_below_it() {
    let (edge, below) = (
        ctdesign::FULLSCREEN_BAR.reveal_edge,
        ctdesign::FULLSCREEN_BAR.hide_below,
    );
    assert_eq!(
        edge_reveal(EdgeReveal::Hidden, 300.0, 52.0),
        EdgeReveal::Hidden
    );
    assert_eq!(
        edge_reveal(EdgeReveal::Hidden, edge, 52.0),
        EdgeReveal::Arming
    );
    assert_eq!(
        edge_reveal(EdgeReveal::Arming, 20.0, 52.0),
        EdgeReveal::Hidden
    );
    assert_eq!(
        edge_reveal(EdgeReveal::Shown, 52.0 + below, 52.0),
        EdgeReveal::Shown
    );
    assert_eq!(
        edge_reveal(EdgeReveal::Shown, 53.0 + below, 52.0),
        EdgeReveal::Hidden
    );
}
