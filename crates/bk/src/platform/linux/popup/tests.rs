use super::*;

#[test]
fn a_turned_popup_grows_to_hold_its_turned_material_and_keeps_its_centre() {
    let spec = PopupSpec {
        size: (100, 20),
        gravity: PopupGravity::BottomRight,
        turn: 90.0,
        ..PopupSpec::default()
    };
    let (grown, material) = turned(spec.clone());
    assert_eq!(
        (grown.size, material, grown.offset),
        ((20, 100), (100, 20), (40, -40))
    );
    let (grown, _) = turned(PopupSpec { turn: 10.0, ..spec });
    assert_eq!((grown.size, grown.offset), ((102, 38), (-1, -9)));
}

#[test]
fn a_popup_takes_its_material_inside_the_kits_margin_or_over_the_whole_system_framed_surface() {
    let popover = ctdesign::POPOVER.radius.round() as u32;
    assert_eq!(
        panel_shape(PopupSurface::Popover, 0, (226, 225)),
        (popover, (0, 0, 226, 225))
    );
    let margin = PopupFrame(PopupSurface::Menu).margin();
    assert_eq!(
        panel_shape(PopupSurface::Menu, margin, (200, 100)).1,
        (31, 31, 200, 100)
    );
}
