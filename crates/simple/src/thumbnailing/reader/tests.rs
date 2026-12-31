use std::io::Cursor;

use super::*;

const SHAPES: &[u8] = include_bytes!("../../../fixtures/shapes.pdf");
const TEXT: &[u8] = include_bytes!("../../../fixtures/text.pdf");

fn served(pdf: &[u8], requests: &str) -> (Vec<(f32, f32)>, Vec<Response>) {
    let document = Document::new(pdf).unwrap();
    let mut output = Vec::new();
    serve(&document, Cursor::new(requests.to_owned()), &mut output).unwrap();
    let mut input = Cursor::new(output);
    let Some(Pages::Sizes(pages)) = read_pages(&mut input) else {
        panic!("no page sizes");
    };
    let responses = std::iter::from_fn(|| read_response(&mut input, pages.len())).collect();
    (pages, responses)
}

#[test]
fn requests_get_tiles_text_or_a_failure() {
    let (pages, responses) = served(SHAPES, "tile 0 0 0 0\ntile 0 0 5 5\nnonsense\n");
    assert_eq!(pages, [(200.0, 200.0)]);
    let expected = Document::new(SHAPES)
        .unwrap()
        .page(0)
        .unwrap()
        .record(CancelToken::default())
        .unwrap()
        .tile(0, 0, 0)
        .unwrap();
    let key = TileKey {
        page: 0,
        level: 0,
        column: 0,
        row: 0,
    };
    assert_eq!(
        responses,
        [Response::Tile(key, expected), Response::Failed(0)]
    );
    let (_, responses) = served(TEXT, "text 0\n");
    let layout = Document::new(TEXT)
        .unwrap()
        .page(0)
        .unwrap()
        .text_layout()
        .unwrap();
    assert_eq!(responses, [Response::Text(0, layout)]);
}

#[test]
fn a_cancel_drops_the_requests_for_its_page_before_it() {
    let tile = |page| {
        Request::Tile(TileKey {
            page,
            level: 0,
            column: 0,
            row: 0,
        })
    };
    let mut queue = VecDeque::from([
        tile(0),
        Request::Text(1),
        Request::Text(0),
        Request::Cancel(0),
        tile(0),
        Request::Cancel(1),
    ]);
    drop_cancelled(&mut queue);
    assert_eq!(queue, [tile(0)]);
}

#[test]
fn a_response_past_the_limits_ends_the_stream() {
    let mut huge = b"T".to_vec();
    for value in [0u32, 0, 0, 0, TILE_SIDE + 1, 1] {
        huge.extend_from_slice(&value.to_le_bytes());
    }
    assert!(read_response(&mut Cursor::new(huge), 1).is_none());
    let other_page = [b"F".as_slice(), &7u32.to_le_bytes()].concat();
    assert!(read_response(&mut Cursor::new(other_page), 1).is_none());
    let mut text = b"X".to_vec();
    text.extend_from_slice(&0u32.to_le_bytes());
    text.extend_from_slice(&2u32.to_le_bytes());
    text.extend_from_slice(b"ab");
    assert!(read_response(&mut Cursor::new(text), 1).is_none());
    let pages = [(MAX_PAGES as u32 + 1).to_le_bytes()].concat();
    assert!(read_pages(&mut Cursor::new(pages)).is_none());
}

#[test]
fn the_end_of_the_sandbox_is_told_once_after_what_it_sent() {
    let mut sent = Cursor::new([b"F".as_slice(), &0u32.to_le_bytes(), b"T"].concat());
    let (sender, responses) = mpsc::channel();
    let woken = std::cell::Cell::new(0);
    forward(&mut sent, 1, &sender, &|| woken.set(woken.get() + 1));
    drop(sender);
    let responses: Vec<_> = responses.iter().collect();
    assert_eq!(responses, [Response::Failed(0), Response::Closed]);
    assert_eq!(woken.get(), 2);
}

#[test]
fn a_locked_file_asks_until_the_password_opens_it() {
    let locked = include_bytes!("../../../fixtures/encrypted/r6-pw.pdf");
    let mut output = Vec::new();
    let document = unlocked(locked, &mut Cursor::new("wrong\npw\n"), &mut output);
    assert_eq!(document.map(|document| document.page_count()), Some(1));
    let mut asked = Cursor::new(output);
    assert_eq!(read_pages(&mut asked), Some(Pages::Locked));
    assert_eq!(read_pages(&mut asked), Some(Pages::Locked));
    assert_eq!(read_pages(&mut asked), None);
    let mut output = Vec::new();
    assert!(unlocked(locked, &mut Cursor::new("wrong\n"), &mut output).is_none());
}
