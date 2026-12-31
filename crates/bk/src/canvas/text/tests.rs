use super::*;

#[test]
fn a_text_wraps_and_is_as_tall_as_its_lines() {
    let font = SystemFont::new(15.0);
    let text = "Morning! Did the tent dry out?";
    let wide = font.resolve(text, 1000.0);
    let narrow = font.resolve(text, 120.0);
    assert_eq!(wide.height, 19.0);
    assert!(narrow.height >= 38.0 && narrow.width <= 121.0);
    // Exactly as wide as it needs: still one line.
    assert_eq!(font.resolve(text, wide.width).height, 19.0);
    let bytes: Vec<usize> = wide.glyphs().map(|glyph| glyph.byte).collect();
    assert_eq!(bytes, (0..text.len()).collect::<Vec<_>>());
    let last = narrow.glyphs().last().unwrap();
    assert!(last.at.y > 19.0 && last.byte == text.len() - 1);
}

#[test]
fn lines_are_as_wide_as_core_text_makes_them() {
    if SYSTEM_FONTS.0 == "sans-serif" {
        return;
    }
    let serif = |size| SystemFont::new(size).design(FontDesign::Serif);
    for (text, font, width) in [
        (
            "The City Keeps Its Own Moons",
            serif(76.0).axis("wght", 810.0),
            1118.703,
        ),
        ("office fish floor affluent stiff", serif(15.5), 202.810),
        (
            "Nobody decided what colour the night should be. It was added up, one lamp at a time.",
            serif(22.0).italic(),
            779.468,
        ),
        (
            "it works on",
            SystemFont::new(15.0)
                .weight(700)
                .design(FontDesign::Rounded),
            78.354,
        ),
        (
            "38 lines in 0.04 ms",
            SystemFont::new(13.0).monospaced_digit(),
            115.21,
        ),
    ] {
        let line = font.resolve(text, f32::INFINITY);
        assert!((line.width - width).abs() < 0.1, "{text}: {}", line.width);
    }
}
