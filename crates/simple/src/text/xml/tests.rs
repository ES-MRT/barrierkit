use crate::text::zip::tests::archive;
use crate::text::{Format, extract};

#[test]
fn office_packages_give_their_text_in_order() {
    let docx = archive(&[(
        "word/document.xml",
        br#"<w:document xmlns:w="w"><w:body><w:p><w:r><w:t>Hola</w:t></w:r><w:r><w:t xml:space="preserve"> mundo &amp; m&#225;s</w:t></w:r></w:p><w:p><w:r><w:instrText>HIDDEN</w:instrText><w:t>Dos</w:t></w:r></w:p></w:body></w:document>"#,
    )]);
    assert_eq!(extract(Format::Docx, &docx), "Hola mundo & más\nDos\n");
    let xlsx = archive(&[(
        "xl/sharedStrings.xml",
        br#"<sst><si><t>Total</t></si><si><r><t>Ene</t></r><r><t>ro</t></r></si></sst>"#,
    )]);
    assert_eq!(extract(Format::Xlsx, &xlsx), "Total\nEnero\n");
    let pptx = archive(&[
        (
            "ppt/slides/slide10.xml",
            b"<p:sld><a:p><a:t>Ten</a:t></a:p></p:sld>",
        ),
        (
            "ppt/slides/slide2.xml",
            b"<p:sld><a:p><a:t>Two</a:t></a:p></p:sld>",
        ),
    ]);
    assert_eq!(extract(Format::Pptx, &pptx), "Two\nTen\n");
    let odt = archive(&[(
        "content.xml",
        br#"<office:document-content><office:automatic-styles><style:style style:name="P1"/></office:automatic-styles><office:body><office:text><text:h>Title</text:h><text:p>a<text:s/>b<text:tab/>c</text:p></office:text></office:body></office:document-content>"#,
    )]);
    assert_eq!(extract(Format::OpenDocument, &odt), "Title\na b c\n");
    let epub = archive(&[
        ("META-INF/container.xml", br#"<container><rootfiles><rootfile full-path="OPS/book.opf"/></rootfiles></container>"#),
        ("OPS/book.opf", br#"<package><manifest><item id="c2" href="two.xhtml"/><item id="c1" href="uno%20&amp;%C3%A1.xhtml"/></manifest><spine><itemref idref="c1"/><itemref idref="c2"/></spine></package>"#),
        ("OPS/uno &á.xhtml", b"<html><body><p>First</p></body></html>"),
        ("OPS/two.xhtml", b"<html><body><p>Second</p></body></html>"),
    ]);
    assert_eq!(extract(Format::Epub, &epub), "First\nSecond\n");
}

#[test]
fn malformed_or_deeply_nested_packages_stop_without_failing() {
    let deep = format!(
        "<w:document><w:body>{}<w:t>lost</w:t></w:body></w:document>",
        "<w:p>".repeat(100_000)
    );
    let docx = archive(&[("word/document.xml", deep.as_bytes())]);
    assert_eq!(extract(Format::Docx, &docx), "");
    let broken = archive(&[("word/document.xml", b"<w:p><w:t>kept</w:t></w:q><w:t>after")]);
    assert_eq!(extract(Format::Docx, &broken), "kept\n");
    assert_eq!(extract(Format::Epub, b"PK\x03\x04garbage"), "");
}
