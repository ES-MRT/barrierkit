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
mod tests;
