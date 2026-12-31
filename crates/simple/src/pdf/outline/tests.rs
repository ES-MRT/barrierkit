use super::*;

fn outline(outlines: &str, extra: &str) -> Vec<Outline> {
    let pdf = format!(
        "%PDF-1.7\n1 0 obj << /Type /Catalog /Pages 2 0 R /Outlines 10 0 R \
         /Names << /Dests << /Names [(intro) [4 0 R /Fit]] >> >> /Dests << /end << /D [5 0 R /Fit] >> >> >> endobj\n\
         2 0 obj << /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 >> endobj\n\
         3 0 obj << /Type /Page /Parent 2 0 R >> endobj\n\
         4 0 obj << /Type /Page /Parent 2 0 R >> endobj\n\
         5 0 obj << /Type /Page /Parent 2 0 R >> endobj\n\
         10 0 obj {outlines} endobj\n{extra}trailer << /Root 1 0 R >>\n"
    );
    Document::new(pdf.as_bytes()).unwrap().outline()
}

fn item(label: &str, page: Option<usize>, children: Vec<Outline>) -> Outline {
    Outline {
        label: label.into(),
        page,
        children,
    }
}

#[test]
fn entries_follow_direct_named_and_action_destinations() {
    let entries = outline(
        "<< /First 11 0 R >>",
        "11 0 obj << /Title (One \\200) /Dest [3 0 R /XYZ 0 0 0] /Next 12 0 R /First 13 0 R >> endobj\n\
         12 0 obj << /Title <FEFF00C9006C> /A << /S /GoTo /D /end >> >> endobj\n\
         13 0 obj << /Title (Intro) /Dest (intro) /Next 14 0 R >> endobj\n\
         14 0 obj << /Title (Web) /A << /S /URI /URI (x) >> >> endobj\n",
    );
    assert_eq!(
        entries,
        [
            item(
                "One •",
                Some(0),
                vec![item("Intro", Some(1), vec![]), item("Web", None, vec![])]
            ),
            item("Él", Some(2), vec![]),
        ]
    );
}

#[test]
fn a_looping_outline_stops_where_it_loops() {
    let looping = outline(
        "<< /First 11 0 R >>",
        "11 0 obj << /Title (A) /Next 12 0 R /First 11 0 R >> endobj\n\
         12 0 obj << /Title (B) /Next 11 0 R >> endobj\n",
    );
    assert_eq!(looping, [item("A", None, vec![]), item("B", None, vec![])]);
    assert!(outline("<< >>", "").is_empty());
}

#[test]
fn text_strings_decode_each_encoding() {
    assert_eq!(text_string(b"Caf\xe9 \x84 \x18"), "Café — ˘");
    assert_eq!(text_string(b"\xEF\xBB\xBFna\xC3\xAFve"), "naïve");
    assert_eq!(
        text_string(&[0xFE, 0xFF, 0xD8, 0x35, 0xDC, 0x00]),
        "\u{1D400}"
    );
}
