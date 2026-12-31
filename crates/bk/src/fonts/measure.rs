use std::{borrow::Cow, cell::RefCell, collections::HashMap};

use ctdesign::{Font, SANS_FAMILIES};
use freya_core::{integration::default_fonts, prelude::FontWeight};
use freya_engine::prelude::{
    FontStyle, Paragraph, ParagraphBuilder, ParagraphStyle, Slant, TextStyle, Width,
};

use crate::fonts::{collection, optical, system_family};
use crate::platform::SYSTEM_FONTS;

// The text, its size and weight, and the family when it is measured in the optical face `style::text` draws.
type WidthKey = (String, u32, FontWeight, Option<&'static str>);

// shortcut: cleared whole when full; an icon view's wrapped names need some twenty widths a tile, raise it if big folders thrash.
const REMEMBERED_WIDTHS: usize = 16_384;

thread_local! {
    static WIDTHS: RefCell<HashMap<WidthKey, f32>> = RefCell::new(HashMap::new());
}

fn font_families() -> Vec<Cow<'static, str>> {
    let mut families: Vec<Cow<'static, str>> = std::iter::once(SYSTEM_FONTS.0)
        .chain(SANS_FAMILIES)
        .map(Cow::Borrowed)
        .collect();
    families.extend(default_fonts());
    families
}

pub fn measure_text(text: &str, size: f32) -> f32 {
    measure_text_weight(text, size, FontWeight::NORMAL)
}

pub fn measure_text_weight(text: &str, size: f32, weight: FontWeight) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    WIDTHS.with(|widths| {
        let key = (text.to_owned(), size.to_bits(), weight, None);
        remembered(&mut widths.borrow_mut(), key, || {
            laid_out(text, size, weight, f32::MAX).max_intrinsic_width()
        })
    })
}

/// The width of `text` as `style::text` draws it in `face`: its optical face and tracking included.
pub(crate) fn measure_face(text: &str, face: Font) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    let (size, weight) = (face.size as f32, FontWeight::from(i32::from(face.weight)));
    WIDTHS.with(|widths| {
        let key = (text.to_owned(), size.to_bits(), weight, Some(face.family));
        remembered(&mut widths.borrow_mut(), key, || {
            let (family, spacing) = optical(system_family(face.family), size);
            let families: Vec<Cow<'static, str>> =
                std::iter::once(family).chain(default_fonts()).collect();
            shaped(text, size, weight, (&families, spacing), f32::MAX).max_intrinsic_width()
        })
    })
}

pub(super) fn forget_widths() {
    WIDTHS.with(|widths| widths.borrow_mut().clear());
}

fn remembered(
    widths: &mut HashMap<WidthKey, f32>,
    key: WidthKey,
    measure: impl FnOnce() -> f32,
) -> f32 {
    if widths.len() >= REMEMBERED_WIDTHS && !widths.contains_key(&key) {
        widths.clear();
    }
    *widths.entry(key).or_insert_with(measure)
}

pub fn measure_wrapped(text: &str, size: f32, weight: FontWeight, width: f32) -> (f32, usize) {
    let paragraph = laid_out(text, size, weight, width);
    (paragraph.longest_line(), paragraph.line_number())
}

fn laid_out(text: &str, size: f32, weight: FontWeight, width: f32) -> Paragraph {
    shaped(text, size, weight, (&font_families(), None), width)
}

fn shaped(
    text: &str,
    size: f32,
    weight: FontWeight,
    (families, spacing): (&[Cow<'static, str>], Option<f32>),
    width: f32,
) -> Paragraph {
    let mut paragraph_style = ParagraphStyle::default();
    let mut text_style = TextStyle::default();
    text_style.set_font_size(size);
    text_style.set_font_style(FontStyle::new(weight.into(), Width::NORMAL, Slant::Upright));
    text_style.set_font_families(families);
    if let Some(spacing) = spacing {
        text_style.set_letter_spacing(spacing);
    }
    paragraph_style.set_text_style(&text_style);

    let mut builder = ParagraphBuilder::new(&paragraph_style, collection());
    builder.add_text(text);
    let mut paragraph = builder.build();
    paragraph.layout(width);
    paragraph
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remembered_widths_measure_each_text_once_and_stay_bounded() {
        let key = |text: usize| (text.to_string(), 13f32.to_bits(), FontWeight::NORMAL, None);
        let mut widths = HashMap::new();
        for text in 0..REMEMBERED_WIDTHS {
            remembered(&mut widths, key(text), || 1.0);
        }
        assert_eq!(remembered(&mut widths, key(0), || 2.0), 1.0);
        assert_eq!(remembered(&mut widths, key(REMEMBERED_WIDTHS), || 3.0), 3.0);
        assert_eq!(widths.len(), 1);
    }
}
