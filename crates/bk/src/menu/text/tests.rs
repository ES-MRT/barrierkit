use super::*;

#[test]
fn a_long_text_keeps_its_start_and_end_beside_an_ellipsis_without_spaces_at_the_cut() {
    let chars = |text: &str| text.chars().count() as f32;
    assert_eq!(truncate_middle("abcdefghij", 7.0, chars), "abc…hij");
    assert_eq!(truncate_middle("ab cdefg hi", 7.0, chars), "ab…hi");
    assert_eq!(truncate_middle("ñandú", 5.0, chars), "ñandú");
    assert_eq!(truncate_middle("ñandú", 0.0, chars), "ñandú");
}
