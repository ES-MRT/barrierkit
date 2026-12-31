use super::*;

#[test]
fn a_corner_band_wins_over_an_edge_and_the_middle_resizes_nothing() {
    let size = (800, 600);
    let corner = f64::from(ctdesign::WINDOW_RESIZE.corner);
    let at = |x, y| resize_edge_at((x, y), size);
    assert_eq!(at(1.0, 300.0), Some(WindowEdge::Left));
    assert_eq!(at(1.0, 1.0), Some(WindowEdge::TopLeft));
    assert_eq!(at(corner - 0.5, 1.0), Some(WindowEdge::TopLeft));
    assert_eq!(at(799.5, 599.5), Some(WindowEdge::BottomRight));
    assert_eq!(at(400.0, 300.0), None);
}

#[test]
fn a_saved_size_fits_the_limits_and_a_zero_maximum_is_unbounded() {
    assert_eq!(within((10, 10), Some((100, 50)), Some((0, 40))), (100, 50));
    assert_eq!(within((900, 900), None, Some((800, 0))), (800, 900));
}

#[test]
fn a_configure_sizes_each_side_it_names_and_the_window_the_rest() {
    let own = (900, 600);
    assert_eq!(configured_size((1280, 720), own, None), (1280, 720));
    assert_eq!(configured_size((0, 0), own, None), own);
    assert_eq!(configured_size((0, 720), own, None), (900, 720));
    let first = |min, bounds| configured_size((0, 0), own, Some((min, bounds)));
    assert_eq!(first(None, Some((800, 0))), (800, 600));
    assert_eq!(first(Some((850, 0)), Some((800, 500))), (850, 500));
}

#[test]
fn a_closed_window_saves_the_size_it_would_come_back_to() {
    let last = SavedSize {
        width: 700,
        height: 500,
        maximized: false,
    };
    let shown = |maximized, fullscreen| WindowStatus {
        maximized,
        fullscreen,
        ..WindowStatus::default()
    };
    let saved = |shown| saved_size(shown, (1280, 800), || last);
    assert_eq!(saved(shown(true, true)), None);
    assert_eq!(
        saved(shown(true, false)),
        Some(SavedSize {
            maximized: true,
            ..last
        })
    );
    assert_eq!(
        saved(shown(false, false)),
        Some(SavedSize {
            width: 1280,
            height: 800,
            maximized: false
        })
    );
}
