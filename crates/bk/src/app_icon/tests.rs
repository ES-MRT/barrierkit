use ctappearance::icon_plate::tile;
use ctdesign::SETTINGS;

use super::*;

const SIDE: usize = 20;

fn bitmap(pixel: impl Fn(usize, usize) -> [u8; 4]) -> Vec<u8> {
    (0..SIDE * SIDE)
        .flat_map(|index| pixel(index % SIDE, index / SIDE))
        .collect()
}

fn red_plate_with_white_card(x: usize, y: usize) -> [u8; 4] {
    let inner = 2..SIDE - 2;
    let corner = !inner.contains(&x) && !inner.contains(&y);
    match (corner, (8..14).contains(&x) && (6..16).contains(&y)) {
        (true, _) => [0, 0, 0, 0],
        (false, true) => [255, 255, 255, 255],
        (false, false) => [255, 84, 43, 255],
    }
}

const CANVAS: usize = 64;

fn drawn(shape: impl Fn(&Canvas, &Paint)) -> Vec<u8> {
    let mut surface = raster_n32_premul((CANVAS as i32, CANVAS as i32)).unwrap();
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    paint.set_color(Color::from_rgb(40, 40, 46));
    shape(surface.canvas(), &paint);
    read(&surface.image_snapshot()).unwrap().bytes
}

#[test]
fn a_tile_plate_ramps_down_lights_its_top_and_bottom_rows_and_drops_a_shadow_below() {
    let drawn = |tint: Rgba| {
        let (plate, _) = tile(IconStyle::Default, false, Rgba::TRANSPARENT, tint);
        let image = draw_tile_plate(&plate, 20.0, 4.5, 1.0).unwrap();
        (read(&image).unwrap().bytes, image.width() as usize)
    };
    let (gray, width) = drawn(SETTINGS.tile_gray);
    let margin = (width - 20) / 2;
    let at = |bytes: &[u8], x: usize, y: usize, channel: usize| {
        i32::from(bytes[(y * width + x) * 4 + channel])
    };
    let red = |row: usize| at(&gray, margin + 10, margin + row, 0);
    assert!((10..=16).contains(&(red(0) - red(1))));
    assert!((5..=10).contains(&(red(19) - red(18))));
    assert!((10..=14).contains(&(red(1) - red(18))));
    assert_eq!(red(10), at(&gray, margin, margin + 10, 0));
    let shadow = |x: usize, y: usize| at(&gray, x, y, 3);
    assert!((38..=48).contains(&shadow(margin + 10, margin + 20)));
    assert!((12..=20).contains(&shadow(margin + 10, margin - 1)));
    assert!((20..=30).contains(&shadow(margin - 1, margin + 10)));
    let (black, _) = drawn(SETTINGS.tile_black);
    let ring = at(&black, margin, margin + 10, 0) - at(&black, margin + 1, margin + 10, 0);
    assert!((15..=21).contains(&ring));
}

#[test]
fn only_the_continuous_body_on_the_macos_grid_fills_the_plate() {
    let side = CANVAS as f32;
    let (body, origin, body_side, radius) = grid_body(side);
    let grid = drawn(|canvas, paint| {
        canvas.draw_path(&body, paint);
    });
    assert!(on_grid(&grid, CANVAS));
    let full_bleed = drawn(|canvas, paint| {
        let tile = SkRect::from_xywh(origin.0, origin.1, body_side, body_side);
        canvas.draw_rrect(
            RRect::new_rect_xy(tile, 0.077 * body_side, 0.077 * body_side),
            paint,
        );
    });
    assert!(!on_grid(&full_bleed, CANVAS));
    let edge_to_edge = drawn(|canvas, paint| {
        canvas.draw_path(
            &continuous_square((0.0, 0.0), side, ICON_PLATE.corner * side),
            paint,
        );
    });
    assert!(!on_grid(&edge_to_edge, CANVAS));
    let round = drawn(|canvas, paint| {
        canvas.draw_circle((side / 2.0, side / 2.0), body_side / 2.0, paint);
    });
    assert!(!on_grid(&round, CANVAS));
    let glyph = drawn(|canvas, paint| {
        canvas.draw_path(&continuous_square((24.0, 24.0), 16.0, radius / 3.0), paint);
    });
    assert!(!on_grid(&glyph, CANVAS));
    assert!(!on_grid(&grid[..CANVAS * 4 * 60], CANVAS));
}

#[test]
fn a_mark_in_the_plate_color_inside_the_art_stays() {
    let white = [255, 255, 255, 255];
    let plate = bitmap(|x, y| {
        let reach = (x as f32 - 10.0).hypot(y as f32 - 10.0);
        if (3.0..6.0).contains(&reach) {
            [20, 90, 220, 255]
        } else {
            white
        }
    });
    let bounds = [0, 0, SIDE, SIDE];
    let colors = (Rgba::rgb8(255, 255, 255), Rgba::rgb8(255, 255, 255));
    let drawn = without_plate(&plate, SIDE, bounds, colors);
    let alpha = |x: usize, y: usize| drawn[(y * SIDE + x) * 4 + 3];
    assert_eq!(alpha(10, 10), 255);
    assert_eq!(alpha(14, 10), 255);
    assert_eq!(alpha(1, 10), 0);
}

#[test]
fn the_plate_color_is_the_most_common_one_and_only_what_is_drawn_on_it_stays() {
    let plate = bitmap(red_plate_with_white_card);
    let bounds = [0, 0, SIDE, SIDE];
    let colors = plate_colors(&plate, SIDE, bounds).unwrap();
    assert_eq!(colors.0.to_rgba8(), [255, 84, 43, 255]);
    assert_eq!(colors.1.to_rgba8(), [255, 84, 43, 255]);
    let drawn = without_plate(&plate, SIDE, bounds, colors);
    let alpha = |x: usize, y: usize| drawn[(y * SIDE + x) * 4 + 3];
    assert_eq!(alpha(10, 10), 255);
    assert_eq!(alpha(3, 10), 0);
}

#[test]
fn a_dark_mark_on_the_removed_plate_turns_white_and_one_inside_a_card_stays_dark() {
    let ink = [20, 20, 23, 255];
    let plate = bitmap(|x, y| match (x, y) {
        (4, 10) | (11, 10) => ink,
        _ => red_plate_with_white_card(x, y),
    });
    let bounds = [0, 0, SIDE, SIDE];
    let drawn = without_plate(
        &plate,
        SIDE,
        bounds,
        plate_colors(&plate, SIDE, bounds).unwrap(),
    );
    let lit = dark_on_plate_as_white(&plate, &drawn, SIDE);
    let pixel = |x: usize, y: usize| lit[(y * SIDE + x) * 4..][..4].to_vec();
    assert_eq!(pixel(4, 10), [255, 255, 255, 255]);
    assert_eq!(pixel(11, 10), ink);
}
