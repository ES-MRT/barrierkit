use super::*;
use ctdesign::Font;

pub const MNEMONIC_MARK: char = '\u{2063}';

// The text, its size and weight, and the family when it is measured in the optical face `style::text` draws.
type WidthKey = (String, u32, FontWeight, Option<&'static str>);

// shortcut: cleared whole when full; an icon view's wrapped names need some twenty widths a tile, raise it if big folders thrash.
const REMEMBERED_WIDTHS: usize = 16_384;

thread_local! {
    static WIDTHS: RefCell<HashMap<WidthKey, f32>> = RefCell::new(HashMap::new());
}

pub fn strip_mnemonic(label: &str) -> String {
    label.replace(MNEMONIC_MARK, "")
}

pub(super) fn item_label(text: &str, show_mnemonic: bool, size: f32, color: Rgba) -> Element {
    let split = text.split_once(MNEMONIC_MARK).and_then(|(before, rest)| {
        let letter = rest.chars().next()?;
        Some((before, letter, &rest[letter.len_utf8()..]))
    });
    match split {
        Some((before, letter, after)) if show_mnemonic => paragraph()
            .font_size(size)
            .color(theme::color(color))
            .max_lines(1)
            .span(Span::new(before.to_string()))
            .span(Span::new(letter.to_string()).text_decoration(TextDecoration::Underline))
            .span(Span::new(strip_mnemonic(after)))
            .into_element(),
        _ => label()
            .text(strip_mnemonic(text))
            .font_size(size)
            .color(theme::color(color))
            .max_lines(1)
            .into_element(),
    }
}

pub(super) fn font_families() -> Vec<Cow<'static, str>> {
    let mut families: Vec<Cow<'static, str>> = std::iter::once(crate::platform::SYSTEM_FONTS.0)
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
            let (family, spacing) =
                crate::fonts::optical(crate::fonts::system_family(face.family), size);
            let families: Vec<Cow<'static, str>> =
                std::iter::once(family).chain(default_fonts()).collect();
            shaped(text, size, weight, (&families, spacing), f32::MAX).max_intrinsic_width()
        })
    })
}

pub(crate) fn forget_widths() {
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

    let mut builder = ParagraphBuilder::new(&paragraph_style, crate::fonts::collection());
    builder.add_text(text);
    let mut paragraph = builder.build();
    paragraph.layout(width);
    paragraph
}

/// AppKit's middle truncation: `text` unchanged if it fits `max_width`, else its start and end, each in half the width left beside «…».
pub fn truncate_middle(text: &str, max_width: f32, measure: impl Fn(&str) -> f32) -> String {
    if max_width <= 0.0 || text.is_empty() || measure(text) <= max_width {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let side = (max_width - measure("…")) / 2.0;
    let longest = |piece: &dyn Fn(usize) -> String| {
        let (mut fits, mut overflows) = (0, chars.len());
        while overflows - fits > 1 {
            let kept = (fits + overflows) / 2;
            if measure(&piece(kept)) <= side {
                fits = kept;
            } else {
                overflows = kept;
            }
        }
        fits
    };
    let head = longest(&|kept| chars[..kept].iter().collect());
    let tail = longest(&|kept| chars[chars.len() - kept..].iter().collect());
    let head: String = chars[..head].iter().collect();
    let tail: String = chars[chars.len() - tail..].iter().collect();
    format!("{}…{}", head.trim_end(), tail.trim_start())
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

    #[test]
    fn a_long_text_keeps_its_start_and_end_beside_an_ellipsis_without_spaces_at_the_cut() {
        let chars = |text: &str| text.chars().count() as f32;
        assert_eq!(truncate_middle("abcdefghij", 7.0, chars), "abc…hij");
        assert_eq!(truncate_middle("ab cdefg hi", 7.0, chars), "ab…hi");
        assert_eq!(truncate_middle("ñandú", 5.0, chars), "ñandú");
        assert_eq!(truncate_middle("ñandú", 0.0, chars), "ñandú");
    }
}
