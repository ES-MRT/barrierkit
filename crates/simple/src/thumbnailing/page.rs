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
mod tests;
