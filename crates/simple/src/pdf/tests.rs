use std::io::Write;

use flate2::{Compression, write::ZlibEncoder};
use skia_safe::{AlphaType, ColorType, Data, Image, ImageInfo, image::CachingHint};

use crate::pdf::Document;
use crate::pdf::Error;
use crate::pdf::{CancelToken, tile_count};

const SHAPES: &[u8] = include_bytes!("../../fixtures/shapes.pdf");
const TEXT: &[u8] = include_bytes!("../../fixtures/text.pdf");
const INLINE: &[u8] = include_bytes!("../../fixtures/inline.pdf");
const INCREMENTAL: &[u8] = include_bytes!("../../fixtures/incremental.pdf");
const BROKEN: &[u8] = include_bytes!("../../fixtures/broken-xref.pdf");
const JPX: &[u8] = include_bytes!("../../fixtures/jpx.pdf");
const JBIG2: &[u8] = include_bytes!("../../fixtures/jbig2.pdf");
const ENCRYPTED: [(&str, &[u8], &[u8]); 5] = [
    (
        "R2",
        include_bytes!("../../fixtures/encrypted/r2-empty.pdf"),
        include_bytes!("../../fixtures/encrypted/r2-pw.pdf"),
    ),
    (
        "R3",
        include_bytes!("../../fixtures/encrypted/r3-empty.pdf"),
        include_bytes!("../../fixtures/encrypted/r3-pw.pdf"),
    ),
    (
        "R4",
        include_bytes!("../../fixtures/encrypted/r4-empty.pdf"),
        include_bytes!("../../fixtures/encrypted/r4-pw.pdf"),
    ),
    (
        "R5",
        include_bytes!("../../fixtures/encrypted/r5-empty.pdf"),
        include_bytes!("../../fixtures/encrypted/r5-pw.pdf"),
    ),
    (
        "R6",
        include_bytes!("../../fixtures/encrypted/r6-empty.pdf"),
        include_bytes!("../../fixtures/encrypted/r6-pw.pdf"),
    ),
];

struct Pixels {
    width: usize,
    height: usize,
    rgba: Vec<u8>,
}

impl Pixels {
    fn at(&self, x: usize, y: usize) -> [u8; 3] {
        let at = (y * self.width + x) * 4;
        [self.rgba[at], self.rgba[at + 1], self.rgba[at + 2]]
    }

    fn any(&self, area: (usize, usize, usize, usize), test: impl Fn([u8; 3]) -> bool) -> bool {
        (area.1..area.3).any(|y| (area.0..area.2).any(|x| test(self.at(x, y))))
    }
}

fn render(pdf: &[u8], size: u32) -> Pixels {
    let png = Document::new(pdf)
        .unwrap()
        .page(0)
        .unwrap()
        .thumbnail(size)
        .unwrap();
    let image = Image::from_encoded(Data::new_copy(&png)).unwrap();
    let (width, height) = (image.width() as usize, image.height() as usize);
    let info = ImageInfo::new(
        (width as i32, height as i32),
        ColorType::RGBA8888,
        AlphaType::Unpremul,
        None,
    );
    let mut rgba = vec![0; width * height * 4];
    assert!(image.read_pixels(&info, &mut rgba, width * 4, (0, 0), CachingHint::Disallow));
    Pixels {
        width,
        height,
        rgba,
    }
}

fn close(color: [u8; 3], expected: [u8; 3]) -> bool {
    color
        .iter()
        .zip(expected)
        .all(|(channel, expected)| channel.abs_diff(expected) <= 8)
}

fn zlib(data: &[u8]) -> Vec<u8> {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(data).unwrap();
    encoder.finish().unwrap()
}

/// A PDF without a cross-reference table, read by the recovery scan, with one page drawing `content`.
fn page(content: &[u8], resources: &str, extra: &str) -> Vec<u8> {
    format!(
        "%PDF-1.7\n1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n\
         2 0 obj << /Type /Pages /Kids [3 0 R] /Count 1 >> endobj\n\
         3 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R /Resources {resources} >> endobj\n\
         4 0 obj << /Length {} >> stream\n{}\nendstream endobj\n{extra}trailer << /Root 1 0 R >>\n",
        content.len(),
        String::from_utf8_lossy(content)
    )
    .into_bytes()
}

#[test]
fn shapes_fill_stroke_clip_and_transform() {
    let pixels = render(SHAPES, 200);
    assert_eq!((pixels.width, pixels.height), (200, 200));
    assert!(close(pixels.at(50, 150), [255, 0, 0]));
    assert!(close(pixels.at(150, 50), [0, 255, 0]));
    assert!(close(pixels.at(195, 5), [255, 255, 255]));
    assert!(close(pixels.at(50, 50), [128, 128, 128]));
    assert!(pixels.any((110, 110, 190, 190), |color| color[2] > 200
        && color[0] < 80));
}

#[test]
fn type3_glyphs_and_clipping_text_draw() {
    let pixels = render(TEXT, 200);
    assert!(close(pixels.at(145, 55), [0, 0, 0]));
    assert!(pixels.any((100, 100, 200, 200), |color| color[2] > 200
        && color[0] < 60));
    assert!(close(pixels.at(195, 195), [255, 255, 255]));
}

#[test]
fn inline_images_and_stencils_follow_the_page_rotation() {
    let pixels = render(INLINE, 200);
    assert!(close(pixels.at(175, 25), [255, 0, 0]));
    assert!(close(pixels.at(175, 75), [0, 255, 0]));
    assert!(close(pixels.at(125, 25), [0, 0, 255]));
    assert!(close(pixels.at(50, 125), [0, 128, 0]));
    assert!(close(pixels.at(50, 175), [255, 255, 255]));
}

#[test]
fn an_incremental_update_replaces_the_object() {
    assert!(close(render(INCREMENTAL, 64).at(32, 32), [0, 0, 255]));
}

#[test]
fn a_broken_cross_reference_is_recovered() {
    assert!(close(render(BROKEN, 64).at(32, 32), [255, 0, 0]));
}

#[test]
fn a_startxref_past_the_end_is_recovered() {
    let mut pdf = page(b"0 0 1 rg 0 0 100 100 re f", "<< >>", "");
    pdf.extend_from_slice(b"startxref\n99999999\n%%EOF\n");
    assert!(close(render(&pdf, 32).at(16, 16), [0, 0, 255]));
}

#[test]
fn xref_streams_and_object_streams_are_read() {
    let bodies = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 50 50] /Contents 5 0 R >>",
    ];
    let (second, third) = (bodies[0].len() + 1, bodies[0].len() + bodies[1].len() + 2);
    let header = format!("1 0 2 {second} 3 {third} ");
    let objects = format!("{header}{}", bodies.join(" "));
    let first = header.len();
    let compressed = zlib(objects.as_bytes());
    let mut pdf = b"%PDF-1.5\n".to_vec();
    let stream_at = pdf.len();
    pdf.extend_from_slice(format!("4 0 obj << /Type /ObjStm /N 3 /First {first} /Filter /FlateDecode /Length {} >> stream\n", compressed.len()).as_bytes());
    pdf.extend_from_slice(&compressed);
    pdf.extend_from_slice(b"\nendstream endobj\n");
    let content_at = pdf.len();
    pdf.extend_from_slice(
        b"5 0 obj << /Length 23 >> stream\n0 1 0 rg 0 0 50 50 re f\nendstream endobj\n",
    );
    let xref_at = pdf.len();
    let mut rows = vec![0u8, 0, 0, 0, 0];
    for (kind, second, third) in [
        (2, 4, 0),
        (2, 4, 1),
        (2, 4, 2),
        (1, stream_at, 0),
        (1, content_at, 0),
    ] {
        rows.extend_from_slice(&[
            kind as u8,
            (second >> 8) as u8,
            second as u8,
            0,
            third as u8,
        ]);
    }
    let rows = zlib(&rows);
    pdf.extend_from_slice(
        format!("6 0 obj << /Type /XRef /Size 6 /W [1 2 2] /Root 1 0 R /Filter /FlateDecode /Length {} >> stream\n", rows.len()).as_bytes(),
    );
    pdf.extend_from_slice(&rows);
    pdf.extend_from_slice(format!("\nendstream endobj\nstartxref\n{xref_at}\n%%EOF\n").as_bytes());
    assert!(close(render(&pdf, 32).at(16, 16), [0, 255, 0]));
}

#[test]
fn a_page_lays_out_its_text_where_it_draws_it() {
    let document = Document::new(TEXT).unwrap();
    let layout = document.page(0).unwrap().text_layout().unwrap();
    assert_eq!(layout.string(), document.text(usize::MAX));
    assert_eq!(layout.character_index(20.0, 40.0), Some(0));
    assert_eq!(layout.find("mm"), vec![3..5]);
    let [line] = layout.selection_bounds(3..5)[..] else {
        panic!("one line");
    };
    let area = (
        line.min_x as usize,
        line.min_y as usize,
        line.max_x as usize,
        line.max_y as usize,
    );
    assert!(render(TEXT, 200).any(area, |color| color[2] > 200 && color[0] < 60));
    let locked = ENCRYPTED[4].2;
    let unlocked = Document::with_password(locked, "pw").unwrap();
    assert_eq!(unlocked.page(0).unwrap().text_layout().unwrap(), layout);
}

#[test]
fn a_recorded_page_cuts_into_tiles_and_a_cancelled_one_stops() {
    let document = Document::new(SHAPES).unwrap();
    let page = document.page(0).unwrap();
    let recorded = page.record(CancelToken::default()).unwrap();
    assert_eq!(tile_count(page.size(), 2), (2, 2));
    let corner = recorded.tile(2, 1, 1).unwrap();
    assert_eq!((corner.width, corner.height), (194, 194));
    assert!(recorded.tile(2, 2, 0).is_none());
    let whole = recorded.tile(0, 0, 0).unwrap();
    let at = |x: usize, y: usize| {
        let start = (y * whole.width as usize + x) * 4;
        [
            whole.rgba[start],
            whole.rgba[start + 1],
            whole.rgba[start + 2],
        ]
    };
    assert!(close(at(50, 150), [255, 0, 0]));
    assert!(close(at(150, 50), [0, 255, 0]));
    let cancel = CancelToken::default();
    cancel.cancel();
    assert!(matches!(page.record(cancel), Err(Error::Cancelled)));
}

#[test]
fn page_count_and_missing_pages() {
    let document = Document::new(SHAPES).unwrap();
    assert_eq!(document.page_count(), 1);
    assert!(document.page(1).is_none());
}

#[test]
fn files_that_are_no_pdf_or_that_no_password_opens_fail() {
    assert!(matches!(Document::new(b"GIF89a"), Err(Error::NotPdf)));
    let encrypted = String::from_utf8_lossy(SHAPES).replace(
        "/Root 1 0 R",
        "/Root 1 0 R /Encrypt << /Filter /Adobe.PubSec /V 4 >>",
    );
    assert!(matches!(
        Document::new(encrypted.as_bytes()),
        Err(Error::Damaged)
    ));
}

#[test]
fn every_standard_revision_opens_with_the_user_or_owner_password() {
    let plain = Document::new(TEXT).unwrap();
    for (revision, empty, locked) in ENCRYPTED {
        for (bytes, password) in [(empty, ""), (locked, "pw"), (locked, "owner")] {
            let document = Document::with_password(bytes, password)
                .unwrap_or_else(|error| panic!("{revision} {password:?}: {error}"));
            assert_eq!(document.text(4096), plain.text(4096), "{revision}");
            assert_eq!(
                document.page(0).unwrap().thumbnail(64).unwrap(),
                plain.page(0).unwrap().thumbnail(64).unwrap(),
                "{revision}"
            );
        }
        assert!(matches!(Document::new(locked), Err(Error::Encrypted)));
        assert!(matches!(
            Document::with_password(locked, "wrong"),
            Err(Error::Encrypted)
        ));
    }
}

fn patched(pdf: &[u8], after: &[u8], bytes: &[u8]) -> Vec<u8> {
    let start = pdf
        .windows(after.len())
        .position(|window| window == after)
        .unwrap()
        + after.len();
    let mut pdf = pdf.to_vec();
    pdf[start..start + bytes.len()].copy_from_slice(bytes);
    pdf
}

#[test]
fn jpeg_2000_images_draw() {
    let pixels = render(JPX, 64);
    assert!(close(pixels.at(16, 32), [255, 0, 0]));
    assert!(close(pixels.at(48, 32), [0, 0, 255]));
}

#[test]
fn jbig2_images_draw_with_their_globals() {
    let pixels = render(JBIG2, 64);
    assert!(close(pixels.at(10, 10), [0, 0, 0]));
    assert!(close(pixels.at(42, 10), [0, 0, 0]));
    assert!(close(pixels.at(42, 42), [255, 255, 255]));
    assert!(close(pixels.at(24, 24), [255, 255, 255]));
}

#[test]
fn broken_or_huge_jpeg_2000_and_jbig2_images_draw_a_grey_box() {
    let huge_jpx = patched(
        JPX,
        b"\xFF\x51\x00\x2F\x00\x00",
        &[0x7F, 0xFF, 0xFF, 0xFF, 0x7F, 0xFF, 0xFF, 0xFF],
    );
    let broken_jpx = patched(JPX, b"\xFF\x51", &[0xFF; 32]);
    let broken_jbig2 = patched(JBIG2, b"/Length 74 >>\nstream\n", &[0xFF; 32]);
    for pdf in [huge_jpx, broken_jpx, broken_jbig2] {
        assert!(close(render(&pdf, 64).at(32, 32), [204, 204, 204]));
    }
    render(&patched(JBIG2, b"/Length 40 >>\nstream\n", &[0xFF; 32]), 64);
}

#[test]
fn a_huge_image_draws_a_grey_box_and_the_rest_of_the_page() {
    let pdf = page(
        b"0 0 50 100 re f q 50 0 0 100 50 0 cm /I Do Q",
        "<< /XObject << /I 5 0 R >> >>",
        "5 0 obj << /Subtype /Image /Width 100000 /Height 100000 /BitsPerComponent 8 /ColorSpace /DeviceGray /Length 0 >> stream\n\nendstream endobj\n",
    );
    let drawn = render(&pdf, 32);
    assert!(close(drawn.at(8, 16), [0, 0, 0]));
    assert!(close(drawn.at(24, 16), [204, 204, 204]));
}

#[test]
fn states_saved_without_end_hit_their_limit() {
    let pdf = page(&b"q ".repeat((1 << 16) + 1), "<< >>", "");
    let result = Document::new(&pdf).unwrap().page(0).unwrap().thumbnail(32);
    assert!(matches!(result, Err(Error::Limit(_))));
}

#[test]
fn a_page_box_without_a_finite_side_is_not_used() {
    let endless = format!("/MediaBox [-{0} 0 {0} 100]", "3".repeat(39));
    let pdf = String::from_utf8(page(b"", "<< >>", "")).unwrap();
    let pdf = pdf.replace("/MediaBox [0 0 100 100]", &endless);
    let document = Document::new(pdf.as_bytes()).unwrap();
    assert_eq!(document.page(0).unwrap().size(), (612.0, 792.0));
}

#[test]
fn a_form_that_draws_itself_stops_at_the_depth_limit() {
    let pdf = page(
        b"/X Do",
        "<< /XObject << /X 5 0 R >> >>",
        "5 0 obj << /Subtype /Form /BBox [0 0 100 100] /Resources << /XObject << /X 5 0 R >> >> /Length 26 >> stream\n0 0 10 10 re f 0.9 0 0 0.9 1 1 cm /X Do\nendstream endobj\n",
    );
    assert!(
        Document::new(&pdf)
            .unwrap()
            .page(0)
            .unwrap()
            .thumbnail(32)
            .is_ok()
    );
}

#[test]
fn an_inverted_function_domain_still_draws() {
    let pdf = page(
        b"/CS0 cs 0.5 sc 0 0 100 100 re f",
        "<< /ColorSpace << /CS0 [/Separation /X /DeviceGray << /FunctionType 2 /Domain [1 0] /N 1 >>] >> >>",
        "",
    );
    assert!(close(render(&pdf, 32).at(16, 16), [128, 128, 128]));
}

#[test]
fn an_image_that_is_its_own_mask_does_not_recurse() {
    let pdf = page(
        b"100 0 0 100 0 0 cm /I Do",
        "<< /XObject << /I 5 0 R >> >>",
        "5 0 obj << /Subtype /Image /Width 1 /Height 1 /BitsPerComponent 8 /ColorSpace /DeviceGray /Mask 5 0 R /SMask 5 0 R /Length 1 >> stream\n0\nendstream endobj\n",
    );
    render(&pdf, 32);
}

#[test]
fn optional_content_that_names_itself_does_not_recurse() {
    let pdf = page(
        b"/OC /P BDC 0 0 100 100 re f EMC",
        "<< /Properties << /P 5 0 R >> >>",
        "5 0 obj << /Type /OCMD /OCGs [5 0 R] >> endobj\n",
    );
    assert!(close(render(&pdf, 32).at(16, 16), [0, 0, 0]));
}

#[test]
fn a_page_tree_cycle_does_not_loop() {
    let pdf = b"%PDF-1.4\n1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n2 0 obj << /Type /Pages /Kids [2 0 R 3 0 R] >> endobj\n\
        3 0 obj << /Type /Page /Parent 2 0 R >> endobj\ntrailer << /Root 1 0 R >>";
    assert_eq!(Document::new(pdf).unwrap().page_count(), 1);
}

#[test]
fn truncated_and_garbled_files_never_panic() {
    for fixture in [SHAPES, TEXT, INLINE, INCREMENTAL, BROKEN] {
        for length in (0..fixture.len()).step_by(11) {
            if let Ok(document) = Document::new(&fixture[..length]) {
                let _ = document.page(0).map(|page| page.thumbnail(16));
            }
        }
        let mut seed = 0x2545_f491_u32;
        for _ in 0..60 {
            let mut garbled = fixture.to_vec();
            for _ in 0..8 {
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                let at = seed as usize % garbled.len();
                garbled[at] = (seed >> 24) as u8;
            }
            if let Ok(document) = Document::new(&garbled) {
                let _ = document.page(0).map(|page| page.thumbnail(16));
            }
        }
    }
}
