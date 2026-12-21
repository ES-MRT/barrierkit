//! A text file's thumbnail as Quick Look draws one: its first lines in small monospace type on a white page
//! (docs/barrierkit/15-backdrops-and-media.md#thumbnails).

use skia_safe::{Color, EncodedImageFormat, Font, Paint, surfaces};

use crate::pdf::font::monospace;
use crate::text::decode;
use crate::thumbnailing::thumbnailer::page_text;

// Fushi's text page: 21 lines of 36 columns on a 3:4 page, the type 2.6 % of the page's height.
const LINES: usize = 21;
const COLUMNS: usize = 36;
const TEXT_SIZE: f32 = 0.026;
const MARGIN: f32 = 0.06;
const LEADING: f32 = 1.3;

/// A PNG of a 3:4 white page, `pixels` high, with the first lines of the text in `bytes`; None for a binary file.
pub fn text_page(bytes: &[u8], pixels: u32) -> Option<Vec<u8>> {
    let text = decode(bytes);
    if text.is_empty() && !bytes.is_empty() {
        return None;
    }
    let height = pixels.max(4) as f32;
    let width = (height * 3.0 / 4.0).round();
    let mut surface = surfaces::raster_n32_premul((width as i32, height as i32))?;
    let canvas = surface.canvas();
    canvas.clear(Color::WHITE);
    let font = Font::from_typeface(monospace()?, height * TEXT_SIZE);
    let mut ink = Paint::default();
    ink.set_anti_alias(true);
    let [r, g, b, a] = ctdesign::THUMBNAIL_PAGE.ink.to_rgba8();
    ink.set_color(Color::from_argb(a, r, g, b));
    let margin = width * MARGIN;
    let line_height = font.size() * LEADING;
    for (index, line) in page_text(&text, LINES, COLUMNS, (0, 0))
        .lines()
        .take(LINES)
        .enumerate()
    {
        let baseline = margin + font.size() + index as f32 * line_height;
        canvas.draw_str(line, (margin, baseline), &font, &ink);
    }
    let png = surface
        .image_snapshot()
        .encode(None, EncodedImageFormat::PNG, None)?;
    Some(png.as_bytes().to_vec())
}

#[cfg(test)]
mod tests {
    use skia_safe::image::CachingHint;
    use skia_safe::{AlphaType, ColorType, Data, Image, ImageInfo};

    use super::*;

    #[test]
    fn a_text_page_is_three_by_four_with_ink_at_its_top_left_and_a_binary_file_has_none() {
        let png = text_page(b"fn main() {\n    println!(\"hola\");\n}\n", 512).unwrap();
        let page = Image::from_encoded(Data::new_copy(&png)).unwrap();
        assert_eq!((page.width(), page.height()), (384, 512));
        let info = ImageInfo::new((384, 512), ColorType::RGBA8888, AlphaType::Premul, None);
        let mut rgba = vec![0u8; 384 * 512 * 4];
        assert!(page.read_pixels(&info, &mut rgba, 384 * 4, (0, 0), CachingHint::Disallow));
        let dark = |x: usize, y: usize| rgba[(y * 384 + x) * 4] < 128;
        assert!((0..192).any(|x| (0..64).any(|y| dark(x, y))));
        assert!(!(0..384).any(|x| (400..512).any(|y| dark(x, y))));
        assert!(text_page(b"\x7fELF\x02\x01\x00\x00", 128).is_none());
    }
}
