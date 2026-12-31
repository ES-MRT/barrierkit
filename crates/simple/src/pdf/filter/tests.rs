use std::io::Write;
use std::rc::Rc;

use flate2::{Compression, write::ZlibEncoder};

use super::*;

fn name(bytes: &[u8]) -> Object {
    Object::Name(Rc::from(bytes))
}

fn dict(entries: &[(&[u8], Object)]) -> Dict {
    entries
        .iter()
        .map(|(key, value)| (Box::from(*key), value.clone()))
        .collect()
}

fn zlib(data: &[u8]) -> Vec<u8> {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(data).unwrap();
    encoder.finish().unwrap()
}

#[test]
fn a_truncated_flate_stream_keeps_its_start() {
    let filter = dict(&[(b"Filter", name(b"FlateDecode"))]);
    let compressed = zlib(&[b'a'; 10_000]);
    let decoded = decode(&filter, &compressed[..compressed.len() / 2], None).unwrap();
    assert!(decoded.iter().all(|byte| *byte == b'a'));
}

#[test]
fn a_predictor_row_longer_than_the_data_hits_the_decoded_limit() {
    let parameters = dict(&[
        (b"Predictor", Object::Int(12)),
        (b"Colors", Object::Int(32)),
        (b"BitsPerComponent", Object::Int(16)),
        (b"Columns", Object::Int(1_000_000)),
    ]);
    assert!(matches!(predict(&[0], &parameters), Err(Error::Limit(_))));
}

#[test]
fn a_zip_bomb_hits_the_decoded_limit() {
    let filter = dict(&[(b"Filter", name(b"FlateDecode"))]);
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::best());
    let block = vec![0u8; 1 << 20];
    for _ in 0..(MAX_DECODED >> 20) + 2 {
        encoder.write_all(&block).unwrap();
    }
    let bomb = encoder.finish().unwrap();
    assert!(matches!(decode(&filter, &bomb, None), Err(Error::Limit(_))));
}

#[test]
fn png_up_and_sub_predictors_undo_their_rows() {
    let parameters = dict(&[
        (b"Predictor", Object::Int(12)),
        (b"Columns", Object::Int(3)),
    ]);
    let rows = [2, 1, 2, 3, 2, 1, 1, 1, 1, 1, 1, 1];
    let decoded = predict(&rows, &parameters).unwrap();
    assert_eq!(decoded, [1, 2, 3, 2, 3, 4, 1, 2, 3]);
}

#[test]
fn tiff_predictor_adds_the_left_sample() {
    let parameters = dict(&[(b"Predictor", Object::Int(2)), (b"Columns", Object::Int(3))]);
    assert_eq!(predict(&[1, 1, 1], &parameters).unwrap(), [1, 2, 3]);
}

#[test]
fn lzw_decodes_the_spec_example() {
    let encoded = [0x80, 0x0B, 0x60, 0x50, 0x22, 0x0C, 0x0C, 0x85, 0x01];
    assert_eq!(
        lzw(&encoded, true).unwrap(),
        [45, 45, 45, 45, 45, 65, 45, 45, 45, 66]
    );
}

#[test]
fn ascii_hex_ignores_white_space_and_pads() {
    assert_eq!(ascii_hex(b"48 65\n6C6c6>"), b"Hell`");
}

#[test]
fn ascii85_decodes_groups_and_z() {
    assert_eq!(ascii85(b"<~87cURD]i,\"Ebo80~>").unwrap(), b"Hello World!");
    assert_eq!(ascii85(b"z~>").unwrap(), [0, 0, 0, 0]);
}

#[test]
fn run_length_copies_and_repeats() {
    assert_eq!(
        run_length(&[1, b'a', b'b', 254, b'c', 128]).unwrap(),
        b"abccc"
    );
}

#[test]
fn chained_filters_run_in_order() {
    let filters = Object::Array(Rc::new(vec![name(b"ASCIIHexDecode"), name(b"FlateDecode")]));
    let hex: String = zlib(b"chain")
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let filter = dict(&[(b"Filter", filters)]);
    assert_eq!(decode(&filter, hex.as_bytes(), None).unwrap(), b"chain");
}

#[test]
fn image_codecs_stop_the_chain() {
    for (filter, codec) in [
        (&b"DCTDecode"[..], Codec::Jpeg),
        (b"JPXDecode", Codec::Jpx),
        (b"JBIG2Decode", Codec::Jbig2),
    ] {
        let filter = dict(&[(b"Filter", name(filter))]);
        assert_eq!(decode_image(&filter, b"x", None).unwrap().1, Some(codec));
    }
}

#[test]
fn garbage_in_any_filter_does_not_panic() {
    let garbage: Vec<u8> = (0..4096u32)
        .map(|index| (index * 7919 % 251) as u8)
        .collect();
    for filter in [
        &b"FlateDecode"[..],
        b"LZWDecode",
        b"ASCIIHexDecode",
        b"ASCII85Decode",
        b"RunLengthDecode",
    ] {
        let filter = dict(&[
            (b"Filter", name(filter)),
            (
                b"DecodeParms",
                Object::Dict(Rc::new(dict(&[
                    (b"Predictor", Object::Int(15)),
                    (b"Columns", Object::Int(7)),
                ]))),
            ),
        ]);
        let _ = decode(&filter, &garbage, None);
    }
}
