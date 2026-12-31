use super::*;

#[test]
fn a_dictionary_is_read_in_the_encoding_it_names() {
    let word = |aff: &[u8], dic: &[u8]| decoded(dic.to_vec(), &charset(aff)).unwrap();
    assert_eq!(
        word(b"SET ISO8859-1\nTRY e\n", b"1\nma\xf1ana"),
        "1\nmañana"
    );
    assert_eq!(word(b"# es\r\nSET ISO8859-2\r\n", b"\xb1"), "ą");
    assert_eq!(word(b"SET microsoft-cp1251\n", b"\xc4\xe0"), "Да");
    assert_eq!(word(b"SET UTF-8\n", "mañana".as_bytes()), "mañana");
    assert_eq!(word(b"TRY e\n", b"\xe9"), "é");
    assert!(decoded(vec![0xff], "NO-SUCH").is_err());
}
