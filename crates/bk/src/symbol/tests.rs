use super::*;
use std::cell::Cell;

#[test]
fn a_name_without_its_own_glyph_draws_the_nearest_one() {
    assert_eq!(nearest("trash"), Symbol::Trash);
    assert_eq!(nearest("trash.fill"), Symbol::Trash);
    assert_eq!(nearest("star.fill"), Symbol::StarFill);
    assert_eq!(nearest("gamecontroller"), Symbol::GameController);
    assert_eq!(nearest("no.such.symbol"), Symbol::Circle);
    let named = Image::system(Symbol::Named("no.such.symbol")).font_size(16.0);
    let glyph = named.resolve(2.0).unwrap();
    assert_eq!((glyph.width, glyph.height), (20.0, 20.0));
}

#[test]
fn every_drawn_symbol_has_a_path_skia_reads() {
    for symbol in Symbol::DRAWN {
        let path = skia_safe::utils::parse_path::from_svg(symbol.path());
        assert!(path.is_some(), "{symbol:?}");
    }
}

#[test]
fn a_full_cache_keeps_what_was_used_last() {
    let mut cache = RecentCache::new(256);
    for frame in 0..1000_u32 {
        for visible in 0..50 {
            if cache.get(&visible).is_none() {
                assert!(frame == 0, "item {visible} was evicted at frame {frame}");
                cache.insert(visible, ());
            }
        }
        cache.insert(1000 + frame, ());
    }
}

#[test]
fn a_weighted_cache_drops_the_oldest_until_the_rest_fit() {
    let mut cache = RecentCache::weighted(100, |bytes: &usize| *bytes);
    for bytes in [40, 41, 19] {
        cache.insert(bytes, ());
    }
    cache.insert(40, ());
    cache.insert(30, ());
    let held = |cache: &mut RecentCache<usize, ()>, key| cache.get(&key).is_some();
    assert!([40, 19, 30].iter().all(|key| held(&mut cache, *key)));
    assert!(!held(&mut cache, 41));
    cache.insert(101, ());
    assert!(!held(&mut cache, 101) && cache.weight == 0);
}

// Skia reads a PNG's size from its header; the check never reaches the pixels, which this one lacks.
#[test]
fn a_picture_whose_header_declares_too_many_pixels_gives_nothing() {
    let header = |side: u32, checksum: u32| {
        let side = side.to_be_bytes();
        [
            b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".as_slice(),
            &side,
            &side,
            &[8, 6, 0, 0, 0],
            &checksum.to_be_bytes(),
            b"\0\0\0\0IDAT\x35\xaf\x06\x1e",
        ]
        .concat()
    };
    let (fits, huge) = (header(8192, 0x72aaca59), header(30_000, 0x6627f8ba));
    assert!(encoded_image(&fits).is_some());
    assert!(SkImage::from_encoded(SkData::new_copy(&huge)).is_some());
    assert!(encoded_image(&huge).is_none());
}

#[test]
fn a_picture_decodes_no_larger_than_its_box_and_never_grows() {
    let mut surface = raster_n32_premul((400, 200)).unwrap();
    let png = surface
        .image_snapshot()
        .encode(None, EncodedImageFormat::PNG, None)
        .unwrap();
    let size = |side: u32| {
        let picture = decoded_picture(png.as_bytes(), (side, side)).unwrap().image;
        (picture.width(), picture.height())
    };
    assert_eq!(size(100), (100, 50));
    assert_eq!(size(1000), (400, 200));
}

#[test]
fn a_picture_scrolled_back_shows_at_once_and_one_on_screen_stays_while_it_grows() {
    thread_local! {
        static SIDE: Cell<Option<State<Option<f32>>>> = const { Cell::new(None) };
    }
    let mut surface = raster_n32_premul((64, 64)).unwrap();
    let png = surface
        .image_snapshot()
        .encode(None, EncodedImageFormat::PNG, None)
        .unwrap();
    let bytes = Bytes::copy_from_slice(png.as_bytes());
    let (mut window, _) = freya_testing::TestingRunner::new(
        move || {
            let side = use_state(|| Some(16.0));
            SIDE.set(Some(side));
            let picture = |side| Image::data(bytes.clone()).frame(side, side).into_element();
            rect().maybe_child((*side.read()).map(picture))
        },
        torin::prelude::Size2D::new(100.0, 100.0),
        |_| {},
        1.0,
    );
    let shown = |window: &mut freya_testing::TestingRunner| {
        window.sync_and_update();
        window.find(|_, element| {
            freya_core::elements::image::Image::try_downcast(element)
                .map(|element| element.image_handle.image.width())
        })
    };
    let mut side = SIDE.get().expect("the picture's side");
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    while shown(&mut window).is_none() {
        assert!(
            std::time::Instant::now() < deadline,
            "the picture never came"
        );
        window.poll_n(Duration::from_millis(1), 1);
    }
    window.run_in(|| side.set(None));
    assert_eq!(shown(&mut window), None);
    window.run_in(|| side.set(Some(16.0)));
    assert_eq!(shown(&mut window), Some(16));
    window.run_in(|| side.set(Some(32.0)));
    assert!(shown(&mut window).is_some());
}

#[test]
fn a_picture_too_large_to_decode_is_not_turned() {
    let mut header = b"BM".to_vec();
    header.extend([54, 0, 54, 40].iter().flat_map(|n: &u32| n.to_le_bytes()));
    header.extend([20_000_u32, 20_000].iter().flat_map(|n| n.to_le_bytes()));
    header.extend([1_u16, 24].iter().flat_map(|n| n.to_le_bytes()));
    header.extend([0; 24]);
    assert_eq!(pixel_size(&header), Some((20_000, 20_000)));
    assert_eq!(rotated_png(&header, true), None);
}

#[test]
fn rotated_png_swaps_the_sides_and_moves_the_corners() {
    // A 4 × 2 picture, red at its top-left pixel.
    let mut surface = raster_n32_premul((4, 2)).unwrap();
    surface.canvas().clear(SkColor::WHITE);
    let mut red = Paint::default();
    red.set_color(SkColor::RED);
    surface
        .canvas()
        .draw_rect(SkRect::from_xywh(0.0, 0.0, 1.0, 1.0), &red);
    let png = surface
        .image_snapshot()
        .encode(None, EncodedImageFormat::PNG, None)
        .unwrap()
        .as_bytes()
        .to_vec();
    let red_at = |bytes: &[u8]| {
        let image = SkImage::from_encoded(SkData::new_copy(bytes)).unwrap();
        let (width, height) = (image.width(), image.height());
        let mut surface = raster_n32_premul((width, height)).unwrap();
        surface.canvas().draw_image(&image, (0, 0), None);
        let info = ImageInfo::new(
            (width, height),
            ColorType::RGBA8888,
            AlphaType::Unpremul,
            None,
        );
        let mut pixels = vec![0u8; (width * height * 4) as usize];
        assert!(surface.read_pixels(&info, &mut pixels, width as usize * 4, (0, 0)));
        let at = pixels
            .chunks(4)
            .position(|pixel| pixel[0] > 200 && pixel[1] < 50)
            .unwrap() as i32;
        ((width, height), (at % width, at / width))
    };
    // Clockwise the top-left goes to the top-right; anticlockwise to the bottom-left.
    assert_eq!(red_at(&rotated_png(&png, true).unwrap()), ((2, 4), (1, 0)));
    assert_eq!(red_at(&rotated_png(&png, false).unwrap()), ((2, 4), (0, 3)));
}

#[test]
fn overlay_image_draws_the_overlay_in_its_ink_inside_its_box() {
    let png = |side: i32, color: SkColor| {
        let mut surface = raster_n32_premul((side, side)).unwrap();
        surface.canvas().clear(color);
        surface
            .image_snapshot()
            .encode(None, EncodedImageFormat::PNG, None)
            .unwrap()
            .as_bytes()
            .to_vec()
    };
    let (base, mark) = (png(8, SkColor::TRANSPARENT), png(4, SkColor::WHITE));
    let red = Rgba::rgb8(255, 0, 0);
    let out = overlay_image(&base, 8, &mark, (0.5, 0.5), (0.5, 0.5), red).unwrap();
    let image = SkImage::from_encoded(SkData::new_copy(&out)).unwrap();
    let mut surface = raster_n32_premul((8, 8)).unwrap();
    surface.canvas().draw_image(&image, (0, 0), None);
    let info = ImageInfo::new((8, 8), ColorType::RGBA8888, AlphaType::Unpremul, None);
    let mut pixels = vec![0u8; 8 * 8 * 4];
    assert!(surface.read_pixels(&info, &mut pixels, 8 * 4, (0, 0)));
    let at = |x: usize, y: usize| &pixels[(y * 8 + x) * 4..(y * 8 + x) * 4 + 4];
    assert_eq!(at(4, 4), [255, 0, 0, 255]);
    assert_eq!(at(0, 0)[3], 0);
}

#[test]
fn pixel_size_reads_an_encoded_picture_and_refuses_other_bytes() {
    let mut surface = raster_n32_premul((3, 2)).unwrap();
    let png = surface
        .image_snapshot()
        .encode(None, EncodedImageFormat::PNG, None)
        .unwrap();
    assert_eq!(pixel_size(png.as_bytes()), Some((3, 2)));
    assert_eq!(pixel_size(b"not a picture"), None);
}

#[test]
fn an_svg_is_as_large_as_its_size_or_its_view_box() {
    let sized = br#"<svg xmlns="http://www.w3.org/2000/svg" width="400" height="300"/>"#;
    assert_eq!(pixel_size(sized), Some((400, 300)));
    let boxed = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 30 20"/>"#;
    assert_eq!(pixel_size(boxed), Some((30, 20)));
}

#[test]
fn an_svg_without_a_view_box_scales_to_its_side() {
    let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><rect width="16" height="16"/></svg>"#;
    let image = rasterize_svg(svg, 64).unwrap();
    let mut surface = raster_n32_premul((64, 64)).unwrap();
    surface.canvas().draw_image(&image, (0, 0), None);
    let info = ImageInfo::new((64, 64), ColorType::RGBA8888, AlphaType::Unpremul, None);
    let mut pixels = vec![0u8; 64 * 64 * 4];
    assert!(surface.read_pixels(&info, &mut pixels, 64 * 4, (0, 0)));
    assert_eq!(pixels[(60 * 64 + 60) * 4 + 3], 255);
}

#[test]
fn a_glyph_wider_than_the_grid_is_drawn_whole_at_its_own_size() {
    let wide = Symbol::SpeakerWave3Fill;
    let side = (10.0 * SYMBOL.grid * wide.grids_wide()) as i32;
    let mode = SymbolRenderingMode::Monochrome;
    let image = glyph_raster(wide, side as u32, SYMBOL.stroke, mode).unwrap();
    let mut surface = raster_n32_premul((side, side)).unwrap();
    surface.canvas().draw_image(&image, (0, 0), None);
    let info = ImageInfo::new((side, side), ColorType::RGBA8888, AlphaType::Unpremul, None);
    let mut pixels = vec![0u8; (side * side * 4) as usize];
    assert!(surface.read_pixels(&info, &mut pixels, (side * 4) as usize, (0, 0)));
    let inked = |x: i32| (0..side).any(|y| pixels[((y * side + x) * 4 + 3) as usize] > 127);
    // SF's speaker.wave.3.fill is 21 pt wide at 16 pt: 16.8 units of the grid, inside a box of 17.
    let ink: Vec<i32> = (0..side).filter(|&x| inked(x)).collect();
    assert_eq!((ink[0], ink[ink.len() - 1]), (1, 168));
}

#[test]
fn a_screen_is_tinted_at_a_quarter_of_the_ink_and_a_stand_is_solid_at_any_stroke() {
    let side = (10.0 * SYMBOL.grid) as i32;
    let mode = SymbolRenderingMode::Monochrome;
    let image = glyph_raster(Symbol::Display, side as u32, SYMBOL.stroke * 0.3, mode).unwrap();
    let mut surface = raster_n32_premul((side, side)).unwrap();
    surface.canvas().draw_image(&image, (0, 0), None);
    let info = ImageInfo::new((side, side), ColorType::RGBA8888, AlphaType::Unpremul, None);
    let mut pixels = vec![0u8; (side * side * 4) as usize];
    assert!(surface.read_pixels(&info, &mut pixels, (side * 4) as usize, (0, 0)));
    let alpha = |x: i32, y: i32| pixels[((y * side + x) * 4 + 3) as usize];
    assert!((63..=64).contains(&alpha(80, 69)));
    assert_eq!((alpha(80, 127), alpha(80, 150)), (255, 0));
}

#[test]
fn the_bands_of_a_joined_symbol_do_not_cancel_where_they_overlap() {
    let side = (10.0 * SYMBOL.grid) as i32;
    let mode = SymbolRenderingMode::Monochrome;
    let image = glyph_raster(Symbol::Network, side as u32, SYMBOL.stroke, mode).unwrap();
    let mut surface = raster_n32_premul((side, side)).unwrap();
    surface.canvas().draw_image(&image, (0, 0), None);
    let info = ImageInfo::new((side, side), ColorType::RGBA8888, AlphaType::Unpremul, None);
    let mut pixels = vec![0u8; (side * side * 4) as usize];
    assert!(surface.read_pixels(&info, &mut pixels, (side * 4) as usize, (0, 0)));
    // The end of a line of `network` under its ring: two bands deep, a hole by the even-odd rule.
    assert_eq!(pixels[((24 * side + 93) * 4 + 3) as usize], 255);
}

#[test]
fn a_tile_draws_its_symbol_at_the_symbols_own_scale_about_the_tiles_centre() {
    let ink = |bytes: Bytes, side: i32| {
        let image = rasterize_svg(&bytes, side as u32).unwrap();
        let mut surface = raster_n32_premul((side, side)).unwrap();
        surface.canvas().draw_image(&image, (0, 0), None);
        let info = ImageInfo::new((side, side), ColorType::RGBA8888, AlphaType::Unpremul, None);
        let mut pixels = vec![0u8; (side * side * 4) as usize];
        assert!(surface.read_pixels(&info, &mut pixels, (side * 4) as usize, (0, 0)));
        let inked = |x: i32| (0..side).any(|y| pixels[((y * side + x) * 4 + 3) as usize] > 127);
        let columns: Vec<i32> = (0..side).filter(|&x| inked(x)).collect();
        (columns[0], columns[columns.len() - 1] + 1)
    };
    let mode = SymbolRenderingMode::Monochrome;
    let (left, right) = ink(source(Symbol::Gear, SYMBOL.fine_stroke, mode, None), 160);
    let (tile_left, tile_right) = ink(tile_source(Symbol::Gear, 20.0, 16.0), 200);
    let grown = (tile_right - tile_left) as f32 / (right - left) as f32;
    assert!((grown - Symbol::Gear.tile_scale()).abs() < 0.02, "{grown}");
    assert!((tile_left - (200 - tile_right)).abs() <= 1);
    let (left, right) = ink(source(Symbol::Wifi, SYMBOL.fine_stroke, mode, None), 160);
    assert_eq!(
        ink(tile_source(Symbol::Wifi, 20.0, 16.0), 200),
        (left + 20, right + 20)
    );
}

#[test]
fn a_translucent_ink_is_no_darker_where_a_filled_part_lies_under_the_stroke() {
    let side = (10.0 * SYMBOL.grid) as i32;
    let mode = SymbolRenderingMode::Monochrome;
    let bytes = source(Symbol::DesktopComputer, SYMBOL.stroke, mode, None);
    let mut dom = svg::Dom::from_bytes(&bytes, FontMgr::empty()).unwrap();
    dom.set_container_size((side, side));
    let mut root = dom.root();
    root.set_width(svg::Length::new(side as f32, svg::LengthUnit::PX));
    root.set_height(svg::Length::new(side as f32, svg::LengthUnit::PX));
    root.set_color(SkColor::from_argb(128, 0, 0, 0));
    let mut surface = raster_n32_premul((side, side)).unwrap();
    dom.render(surface.canvas());
    let info = ImageInfo::new((side, side), ColorType::RGBA8888, AlphaType::Unpremul, None);
    let mut pixels = vec![0u8; (side * side * 4) as usize];
    assert!(surface.read_pixels(&info, &mut pixels, (side * 4) as usize, (0, 0)));
    let alpha = |x: i32, y: i32| pixels[((y * side + x) * 4 + 3) as usize];
    let (outline, chin_edge, stand_edge) = (alpha(80, 22), alpha(80, 101), alpha(68, 127));
    assert_eq!(
        (outline, chin_edge, stand_edge, alpha(80, 60)),
        (128, 128, 128, 32)
    );
}

#[test]
fn the_pupil_of_an_eye_and_the_bar_of_a_folder_keep_their_size_at_every_weight() {
    for symbol in [Symbol::Eye, Symbol::Folder] {
        let svg = source(symbol, 2.0, SymbolRenderingMode::Monochrome, None);
        let outline = layer(subpaths(symbol.path())[0], symbol, 2.0, 0);
        assert!(String::from_utf8_lossy(&svg).contains(&outline));
    }
}

#[test]
fn a_template_raster_keeps_its_proportions_in_its_square() {
    let wide = raster_n32_premul((22, 15)).unwrap().image_snapshot();
    assert_eq!(fitted(&wide, 44), (44, 30));
    let square = raster_n32_premul((16, 16)).unwrap().image_snapshot();
    assert_eq!(fitted(&square, 34), (34, 34));
}
