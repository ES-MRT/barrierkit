use super::*;

#[test]
fn cid_widths_stop_at_their_limit_however_many_ranges_repeat() {
    let pdf = format!(
        "%PDF-1.4\n1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n\
         3 0 obj << /W [ 1 [ 500 ] 2 3 250 {} 9 [ 700 ] ] >> endobj\ntrailer << /Root 1 0 R >>",
        "100000 4000000000 1 ".repeat(100)
    );
    let file = File::open(pdf.as_bytes(), "").unwrap();
    let widths = cid_widths(&file, file.load(3).dict().unwrap());
    assert_eq!(widths.len(), MAX_CID_WIDTHS);
    assert_eq!((widths[&1], widths[&3]), (0.5, 0.25));
}

#[test]
fn base_font_names_lose_subset_tags_and_styles() {
    assert_eq!(family_name(b"ABCDEF+ArialMT"), "Arial");
    assert_eq!(family_name(b"TimesNewRomanPS-BoldMT"), "TimesNewRoman");
    assert_eq!(family_name(b"Calibri,Bold"), "Calibri");
}
