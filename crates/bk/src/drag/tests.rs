use super::*;

#[test]
fn an_image_alone_centers_on_the_pointer_without_name_or_badge() {
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"><rect width="8" height="8"/></svg>"#;
    let picture = DragPicture::image(Bytes::from_static(svg.as_bytes()), 48.0);
    assert_eq!(picture.bounds(), (-24.0, -24.0, 48.0, 48.0));
    let (raster, _) = picture.raster(&[None], 2.0).unwrap();
    assert_eq!((raster.width(), raster.height()), (96, 96));
}

fn tile(left: f32, top: f32) -> DragTile {
    DragTile {
        icon: (left, top, 64.0),
        image: None,
        lines: vec![("a.txt".into(), 30.0)],
        backing: (left + 13.0, top + 70.0, 38.0, 17.0),
    }
}

#[test]
fn a_drag_picture_holds_its_tiles_and_a_badge_only_for_several_items() {
    let picture = DragPicture {
        tiles: vec![tile(-32.0, -40.0)],
        font: ctdesign::CALLOUT,
        backing: Rgba::TRANSPARENT,
        ink: Rgba::TRANSPARENT,
        radius: 4.0,
        badge: Rgba::TRANSPARENT,
    };
    assert_eq!(picture.bounds(), (-32.0, -40.0, 64.0, 87.0));
    let several = DragPicture {
        tiles: vec![tile(-32.0, -40.0), tile(80.0, -40.0)],
        ..picture
    };
    let badge = DRAG.badge_y + DRAG.badge_size / 2.0;
    assert_eq!(
        several.bounds(),
        (-32.0, -40.0, 176.0, 87.0f32.max(badge + 40.0))
    );
}
