use super::*;

#[test]
fn a_submenu_anchors_on_its_row_inside_the_kits_shadow_margin() {
    let m = ctdesign::MENU_LIGHT;
    assert_eq!(
        submenu_anchor_rect(0, &[], m, 200.0 + 62.0, 0.0, 31.0),
        (31, (31.0 + m.padding) as i32, 200, m.item_height as u32)
    );
    assert_eq!(submenu_anchor_rect(0, &[], m, 200.0, 0.0, 0.0).2, 200);
}
