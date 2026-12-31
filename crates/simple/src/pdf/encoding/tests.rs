use super::*;

#[test]
fn glyph_names_map_to_unicode() {
    assert_eq!(unicode(b"A"), Some('A'));
    assert_eq!(unicode(b"eacute"), Some('\u{e9}'));
    assert_eq!(unicode(b"Euro"), Some('\u{20ac}'));
    assert_eq!(unicode(b"uni0041"), Some('A'));
    assert_eq!(unicode(b"u1F600"), Some('\u{1f600}'));
    assert_eq!(unicode(b"fi.alt"), Some('ﬁ'));
    assert_eq!(unicode(b"ffi"), Some('ﬃ'));
    assert_eq!(unicode(b".notdef"), None);
    assert_eq!(unicode(b"nonsense"), None);
}

#[test]
fn the_glyph_table_is_sorted_for_binary_search() {
    assert!(GLYPHS.windows(2).all(|pair| pair[0].0 < pair[1].0));
}
