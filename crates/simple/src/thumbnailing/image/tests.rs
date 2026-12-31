use super::*;

// A `width` × `height` PNG, red on its left half and blue on its right, with `exif` in an `eXIf` chunk.
fn picture(width: i32, height: i32, exif: Option<&[u8]>) -> Vec<u8> {
    let mut surface = surfaces::raster_n32_premul((width, height)).unwrap();
    let canvas = surface.canvas();
    canvas.clear(skia_safe::Color::BLUE);
    let mut red = Paint::default();
    red.set_color(skia_safe::Color::RED);
    canvas.draw_rect(Rect::from_iwh(width / 2, height), &red);
    let png = surface
        .image_snapshot()
        .encode(None, EncodedImageFormat::PNG, None)
        .unwrap()
        .as_bytes()
        .to_vec();
    let Some(exif) = exif else {
        return png;
    };
    let header = crate::thumbnailing::png::SIGNATURE.len() + 25;
    [
        &png[..header],
        &crate::thumbnailing::png::chunk(b"eXIf", exif),
        &png[header..],
    ]
    .concat()
}

fn decode(png: &[u8]) -> Image {
    Image::from_encoded(Data::new_copy(png)).unwrap()
}

fn red_at(image: &Image, x: i32, y: i32) -> bool {
    let info = ImageInfo::new((1, 1), ColorType::RGBA8888, AlphaType::Premul, None);
    let mut pixel = [0u8; 4];
    assert!(image.read_pixels(
        &info,
        &mut pixel,
        4,
        (x, y),
        skia_safe::image::CachingHint::Disallow
    ));
    pixel[0] > 200 && pixel[2] < 50
}

#[test]
fn a_picture_shrinks_to_its_longer_side_and_never_grows() {
    let made = decode(&thumbnail(&picture(400, 200, None), 128).unwrap());
    assert_eq!((made.width(), made.height()), (128, 64));
    assert!(red_at(&made, 5, 32) && !red_at(&made, 120, 32));
    let small = decode(&thumbnail(&picture(40, 20, None), 128).unwrap());
    assert_eq!((small.width(), small.height()), (40, 20));
}

#[test]
fn the_exif_orientation_turns_the_picture_upright() {
    // Orientation 6: the stored pixels turn a quarter clockwise, so the red left half ends on top.
    let exif = b"MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0";
    let made = decode(&thumbnail(&picture(400, 200, Some(exif)), 128).unwrap());
    assert_eq!((made.width(), made.height()), (64, 128));
    assert!(red_at(&made, 32, 5) && !red_at(&made, 32, 120));
}

#[test]
fn a_header_past_the_pixel_limit_or_a_broken_file_gives_nothing() {
    let mut huge = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    huge.extend(40_000u32.to_be_bytes());
    huge.extend(40_000u32.to_be_bytes());
    assert!(thumbnail(&huge, 128).is_none());
    assert!(thumbnail(b"not a picture", 128).is_none());
    let picture = picture(40, 20, None);
    let _ = thumbnail(&picture[..picture.len() / 2], 128);
}

#[test]
fn an_svg_keeps_its_proportions_at_the_size_asked() {
    let wide = br#"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="100"><rect width="100" height="100" fill="red"/></svg>"#;
    let made = decode(&svg(wide, 128).unwrap());
    assert_eq!((made.width(), made.height()), (128, 64));
    assert!(red_at(&made, 10, 32) && !red_at(&made, 120, 32));
    let boxed = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 20"/>"#;
    let made = decode(&svg(boxed, 128).unwrap());
    assert_eq!((made.width(), made.height()), (64, 128));
    assert!(svg(br#"<svg xmlns="http://www.w3.org/2000/svg"/>"#, 128).is_none());
    assert!(svg(b"not svg", 128).is_none());
}

fn green_jpeg(width: i32, height: i32) -> Data {
    let mut surface = surfaces::raster_n32_premul((width, height)).unwrap();
    surface.canvas().clear(skia_safe::Color::GREEN);
    surface
        .image_snapshot()
        .encode(None, EncodedImageFormat::JPEG, 90)
        .unwrap()
}

#[test]
fn a_jpeg_is_never_smaller_than_the_size_asked() {
    // 256 of 1600 is 0.16 of it, and the nearest eighth gives 200 pixels.
    let made = decode(&thumbnail(green_jpeg(1600, 1200).as_bytes(), 256).unwrap());
    assert_eq!((made.width(), made.height()), (256, 192));
}

#[test]
fn the_exif_thumbnail_serves_a_size_it_covers_and_a_picture_of_its_shape() {
    let jpeg = green_jpeg(200, 100);
    let mut exif = b"MM\0*\0\0\0\x08\0\0\0\0\0\x0e\0\x02".to_vec();
    exif.extend([0x02, 0x01, 0, 4, 0, 0, 0, 1, 0, 0, 0, 44]);
    exif.extend([0x02, 0x02, 0, 4, 0, 0, 0, 1]);
    exif.extend((jpeg.len() as u32).to_be_bytes());
    exif.extend([0; 4]);
    exif.extend(jpeg.as_bytes());
    let green = |png: &[u8]| {
        let info = ImageInfo::new((1, 1), ColorType::RGBA8888, AlphaType::Premul, None);
        let mut pixel = [0u8; 4];
        decode(png).read_pixels(
            &info,
            &mut pixel,
            4,
            (10, 10),
            skia_safe::image::CachingHint::Disallow,
        );
        pixel[1] > 200 && pixel[0] < 50
    };
    let wide = picture(400, 200, Some(&exif));
    assert!(green(&thumbnail(&wide, 128).unwrap()));
    assert!(!green(&thumbnail(&wide, 256).unwrap()));
    let square = picture(400, 400, Some(&exif));
    assert!(!green(&thumbnail(&square, 128).unwrap()));
}
