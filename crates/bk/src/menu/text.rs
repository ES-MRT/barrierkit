use super::*;

pub const MNEMONIC_MARK: char = '\u{2063}';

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
    fn a_long_text_keeps_its_start_and_end_beside_an_ellipsis_without_spaces_at_the_cut() {
        let chars = |text: &str| text.chars().count() as f32;
        assert_eq!(truncate_middle("abcdefghij", 7.0, chars), "abc…hij");
        assert_eq!(truncate_middle("ab cdefg hi", 7.0, chars), "ab…hi");
        assert_eq!(truncate_middle("ñandú", 5.0, chars), "ñandú");
        assert_eq!(truncate_middle("ñandú", 0.0, chars), "ñandú");
    }
}
