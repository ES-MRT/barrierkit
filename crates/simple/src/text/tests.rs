use super::*;

#[test]
fn plain_text_detects_utf8_utf16_with_a_bom_and_latin1_and_skips_binary() {
    assert_eq!(decode("Ñandú".as_bytes()), "Ñandú");
    assert_eq!(decode(b"\xef\xbb\xbfbom"), "bom");
    assert_eq!(decode(b"\xff\xfeh\x00\xe9\x00"), "hé");
    assert_eq!(decode(b"\xfe\xff\x00h\x00\xe9"), "hé");
    assert_eq!(decode(b"caf\xe9 cr\xe8me"), "café crème");
    assert_eq!(decode(b"cut \xc3"), "cut ");
    assert_eq!(decode(b"\x7fELF\x02\x01\x00\x00"), "");
    let long = "é".repeat(MAX_TEXT);
    let text = extract(Format::Text, long.as_bytes());
    assert_eq!(text.len(), MAX_TEXT);
}
