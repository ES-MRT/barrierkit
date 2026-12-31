use crate::pdf::Document;

const TEXT: &[u8] = include_bytes!("../../../fixtures/text.pdf");

fn page(content: &str, fonts: &str, extra: &str) -> Vec<u8> {
    format!(
        "%PDF-1.7\n1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n\
         2 0 obj << /Type /Pages /Kids [3 0 R 9 0 R] /Count 2 >> endobj\n\
         3 0 obj << /Type /Page /Parent 2 0 R /Contents 4 0 R /Resources 10 0 R >> endobj\n\
         9 0 obj << /Type /Page /Parent 2 0 R /Contents 4 0 R /Resources 10 0 R >> endobj\n\
         10 0 obj << /Font << {fonts} >> /XObject << /X 7 0 R >> >> endobj\n\
         4 0 obj << /Length {} >> stream\n{content}\nendstream endobj\n{extra}trailer << /Root 1 0 R >>\n",
        content.len()
    )
    .into_bytes()
}

#[test]
fn text_follows_to_unicode_differences_kerning_and_lines_on_every_page() {
    let to_unicode = "1 begincodespacerange <0000> <FFFF> endcodespacerange \
        2 beginbfchar <0001> <0048> <0002> <00660069> endbfchar \
        1 beginbfrange <0003> <0004> [<0065> <D835DC00>] endbfrange";
    let pdf = page(
        "BT /F1 12 Tf 10 700 Td <00010003> Tj [<0002>] TJ 0 -14 Td <0004> Tj ET \
         BT /F2 12 Tf 10 600 Td [(a) -50 (b) -500 (c)] TJ (d) ' ET /X Do",
        "/F1 5 0 R /F2 6 0 R",
        &format!(
            "5 0 obj << /Type /Font /Subtype /Type0 /BaseFont /X /Encoding /Identity-H /ToUnicode 8 0 R >> endobj\n\
             6 0 obj << /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding << /BaseEncoding /WinAnsiEncoding /Differences [97 /eacute /Euro] >> >> endobj\n\
             7 0 obj << /Subtype /Form /Resources << /XObject << /X 7 0 R >> >> /Length 6 >> stream\n/X Do\nendstream endobj\n\
             8 0 obj << /Length {} >> stream\n{to_unicode}\nendstream endobj\n",
            to_unicode.len()
        ),
    );
    let document = Document::new(&pdf).unwrap();
    let page_text = "Hefi\n\u{1D400}\n\u{e9}\u{20ac} c\nd";
    assert_eq!(
        document.text(usize::MAX),
        format!("{page_text}\n{page_text}")
    );
    assert_eq!(document.text(7), "Hefi\n");
    assert_eq!(Document::new(TEXT).unwrap().text(usize::MAX), "Hi\nMM");
}

#[test]
fn truncated_and_garbled_files_give_an_error_or_some_text() {
    for length in (0..TEXT.len()).step_by(7) {
        if let Ok(document) = Document::new(&TEXT[..length]) {
            assert!(document.text(64).len() <= 64);
        }
    }
    let garbled = String::from_utf8_lossy(TEXT).replace(
        "(Hi) Tj",
        "(Hi) Tj [(x) 1e999 (y) <> -1e999] TJ /F9 Tf (z) Tj",
    );
    assert!(
        Document::new(garbled.as_bytes())
            .unwrap()
            .text(64)
            .starts_with("Hi")
    );
}
