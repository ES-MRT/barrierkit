use super::*;

#[test]
fn helvetica_and_times_have_adobes_widths() {
    let helvetica = standard(b"Helvetica").unwrap();
    assert_eq!(helvetica.width(Some("A"), b'A'), Some(667.0));
    assert_eq!(helvetica.width(Some("space"), b' '), Some(278.0));
    let times = standard(b"ABCDEF+TimesNewRomanPS-BoldMT").unwrap();
    assert!(times.bold && times.family == Family::Serif);
    assert_eq!(
        standard(b"Times-Roman").unwrap().width(Some("a"), b'a'),
        Some(444.0)
    );
    assert_eq!(
        standard(b"Courier-Oblique").unwrap().width(Some("W"), b'W'),
        Some(600.0)
    );
    assert!(standard(b"Calibri").is_none());
}
