//! A picture's thumbnail as ImageIO makes one: the EXIF thumbnail when it is big enough, else the picture decoded
//! already scaled down, in sRGB and turned upright (docs/barrierkit/15-backdrops-and-media.md#thumbnails).

use skia_safe::codec::{
    EncodedOrigin, bmp_decoder, gif_decoder, ico_decoder, jpeg_decoder, png_decoder, wbmp_decoder,
    webp_decoder,
};
use skia_safe::codecs::Decoder;
use skia_safe::svg::{Dom, Length, LengthUnit};
use skia_safe::{
    AlphaType, Codec, ColorSpace, ColorType, CubicResampler, Data, EncodedImageFormat, FontMgr,
    Image, ImageInfo, Paint, Rect, SamplingOptions, Size, images, surfaces,
};

use crate::exif::Exif;
use crate::pdf::limits::MAX_IMAGE_PIXELS;
use crate::thumbnailing::declared::{declared_pixels, declared_size};

/// The MIME types [`thumbnail`] reads.
pub const TYPES: [&str; 7] = [
    "image/png",
    "image/jpeg",
    "image/gif",
    "image/webp",
    "image/bmp",
    "image/vnd.microsoft.icon",
    "image/vnd.wap.wbmp",
];

/// A PNG of the picture in `bytes`, upright, its longer side `pixels` or its own if smaller; None for a picture
/// Skia cannot read or one past 2²⁶ pixels.
pub fn thumbnail(bytes: &[u8], pixels: u32) -> Option<Vec<u8>> {
    let exif = Exif::find(bytes);
    let orientation = exif.as_ref().and_then(Exif::orientation).unwrap_or(1);
    let embedded = exif
        .as_ref()
        .and_then(Exif::thumbnail)
        .filter(|jpeg| codec(jpeg).is_some_and(|codec| longer_side(&codec) >= pixels))
        .filter(|jpeg| same_shape(jpeg, bytes));
    let source = match embedded {
        Some(jpeg) => jpeg,
        None if declared_pixels(bytes).is_some_and(|declared| declared > MAX_IMAGE_PIXELS) => {
            return None;
        }
        None => bytes,
    };
    let image = decoded(source, pixels)?;
    let png = upright(&image, origin(orientation), pixels)?.encode(
        None,
        EncodedImageFormat::PNG,
        None,
    )?;
    Some(png.as_bytes().to_vec())
}

// Only the decoders of TYPES: a file of any other format never reaches a codec.
fn codec(bytes: &[u8]) -> Option<Codec<'static>> {
    let decoders: [Decoder; 7] = [
        png_decoder::decoder(),
        jpeg_decoder::decoder(),
        gif_decoder::decoder(),
        webp_decoder::decoder(),
        bmp_decoder::decoder(),
        ico_decoder::decoder(),
        wbmp_decoder::decoder(),
    ];
    Codec::from_data_with_decoders(Data::new_copy(bytes), &decoders)
}

fn longer_side(codec: &Codec) -> u32 {
    let size = codec.dimensions();
    size.width.max(size.height).max(0) as u32
}

// Cameras must embed 160 × 120 (DCF, CIPA DC-009), so a 3:2 picture gets black bands there.
fn same_shape(embedded: &[u8], picture: &[u8]) -> bool {
    let ratio = |bytes| declared_size(bytes).map(|(width, height)| width as f64 / height as f64);
    let (Some(embedded), Some(picture)) = (ratio(embedded), ratio(picture)) else {
        return false;
    };
    (embedded / picture - 1.0).abs() < 0.02
}

// The first frame at the smallest size the codec decodes that still covers `pixels` (JPEG scales by 1/2, 1/4 and
// 1/8 as it decodes), converted from its ICC profile to sRGB.
fn decoded(bytes: &[u8], pixels: u32) -> Option<Image> {
    let mut codec = codec(bytes)?;
    let size = codec.dimensions();
    if (size.width.max(0) as u64) * (size.height.max(0) as u64) > MAX_IMAGE_PIXELS {
        return None;
    }
    let longer = longer_side(&codec).max(1);
    let scale = (pixels as f32 / longer as f32).min(1.0);
    // A JPEG takes the nearest eighth, which may fall short of `pixels`: then the next one covers it.
    let scaled = Some(codec.get_scaled_dimensions(scale))
        .filter(|size| size.width.max(size.height) as u32 >= pixels.min(longer))
        .unwrap_or_else(|| codec.get_scaled_dimensions((scale + 0.125).min(1.0)));
    let info = ImageInfo::new(
        scaled,
        ColorType::RGBA8888,
        AlphaType::Premul,
        ColorSpace::new_srgb(),
    );
    let row_bytes = info.min_row_bytes();
    let mut rgba = vec![0; info.compute_byte_size(row_bytes)];
    match codec.get_pixels_with_options(&info, &mut rgba, row_bytes, None) {
        skia_safe::codec::Result::Success | skia_safe::codec::Result::IncompleteInput => {}
        _ => return None,
    }
    images::raster_from_data(&info, Data::new_copy(&rgba), row_bytes)
}

/// A PNG of the SVG in `bytes`, its longer side `pixels`, its proportions kept, on a clear background; None for
/// an SVG Skia cannot parse or one with no size.
pub fn svg(bytes: &[u8], pixels: u32) -> Option<Vec<u8>> {
    let mut dom = Dom::from_bytes(bytes, FontMgr::new()).ok()?;
    let mut root = dom.root();
    let size = Some(root.intrinsic_size())
        .filter(|size| !size.is_empty())
        .or_else(|| root.view_box().map(|view_box| view_box.size()))
        .filter(|size| size.width.is_finite() && size.height.is_finite() && !size.is_empty())?;
    // An SVG with only a width and height draws in those pixels; a view box of that size makes it scale.
    if root.view_box().is_none() {
        root.set_view_box(Rect::from_size(size));
    }
    let scale = pixels as f32 / size.width.max(size.height);
    let fitted = |extent: f32| (extent * scale).round().max(1.0);
    let (width, height) = (fitted(size.width), fitted(size.height));
    root.set_width(Length::new(width, LengthUnit::PX));
    root.set_height(Length::new(height, LengthUnit::PX));
    dom.set_container_size(Size::new(width, height));
    let mut surface = surfaces::raster_n32_premul((width as i32, height as i32))?;
    dom.render(surface.canvas());
    let png = surface
        .image_snapshot()
        .encode(None, EncodedImageFormat::PNG, None)?;
    Some(png.as_bytes().to_vec())
}

fn origin(orientation: u16) -> EncodedOrigin {
    match orientation {
        2 => EncodedOrigin::TopRight,
        3 => EncodedOrigin::BottomRight,
        4 => EncodedOrigin::BottomLeft,
        5 => EncodedOrigin::LeftTop,
        6 => EncodedOrigin::RightTop,
        7 => EncodedOrigin::RightBottom,
        8 => EncodedOrigin::LeftBottom,
        _ => EncodedOrigin::TopLeft,
    }
}

// `image` turned by `origin` and fitted so its longer side is `pixels`, never enlarged.
fn upright(image: &Image, origin: EncodedOrigin, pixels: u32) -> Option<Image> {
    let scale = (pixels as f32 / image.width().max(image.height()) as f32).min(1.0);
    let fitted = |extent: i32| ((extent as f32 * scale).round() as i32).max(1);
    let (width, height) = (fitted(image.width()), fitted(image.height()));
    let shown = match origin.swaps_width_height() {
        true => (height, width),
        false => (width, height),
    };
    let mut surface = surfaces::raster_n32_premul(shown)?;
    let canvas = surface.canvas();
    canvas.concat(&origin.to_matrix(shown));
    canvas.draw_image_rect_with_sampling_options(
        image,
        None,
        Rect::from_iwh(width, height),
        SamplingOptions::from(CubicResampler::mitchell()),
        &Paint::default(),
    );
    Some(surface.image_snapshot())
}

#[cfg(test)]
mod tests {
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
}
