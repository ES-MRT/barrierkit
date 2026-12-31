use std::io::Read;

use flate2::read::{DeflateDecoder, ZlibDecoder};

use crate::pdf::Error;
use crate::pdf::ccitt;
use crate::pdf::file::File;
use crate::pdf::limits::{MAX_DECODED, MAX_FILTERS};
use crate::pdf::object::{Dict, Object};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Codec {
    Jpeg,
    Jpx,
    Jbig2,
}

/// A stream's data through its `/Filter` chain; image codecs (`DCTDecode`, `JPXDecode`, `JBIG2Decode`) end the
/// chain and are returned undecoded with their codec.
pub(crate) fn decode_image(
    dict: &Dict,
    data: &[u8],
    file: Option<&File>,
) -> Result<(Vec<u8>, Option<Codec>), Error> {
    file.map_or(Ok(()), File::in_time)?;
    let resolve = |object: Option<&Object>| match (object, file) {
        (Some(object), Some(file)) => file.resolve(object),
        (Some(object), None) => object.clone(),
        (None, _) => Object::Null,
    };
    let filters = resolve(dict.get(&b"Filter"[..]));
    let parameters = resolve(dict.get(&b"DecodeParms"[..]));
    let filters: Vec<Object> = match &filters {
        Object::Array(items) => items.iter().map(|item| resolve(Some(item))).collect(),
        Object::Name(_) => vec![filters.clone()],
        _ => Vec::new(),
    };
    if filters.len() > MAX_FILTERS {
        return Err(Error::Damaged);
    }
    let mut current = Option::<Vec<u8>>::None;
    for (index, filter) in filters.iter().enumerate() {
        let parameter = match &parameters {
            Object::Array(items) => resolve(items.get(index)),
            Object::Dict(_) if index == 0 => parameters.clone(),
            _ => Object::Null,
        };
        let parameter = parameter.dict().cloned().unwrap_or_default();
        let input = current.as_deref().unwrap_or(data);
        current = Some(match filter.name().unwrap_or_default() {
            b"FlateDecode" | b"Fl" => predict(&inflate(input)?, &parameter)?,
            b"LZWDecode" | b"LZW" => {
                let early = int(&parameter, b"EarlyChange").unwrap_or(1) != 0;
                predict(&lzw(input, early)?, &parameter)?
            }
            b"ASCIIHexDecode" | b"AHx" => ascii_hex(input),
            b"ASCII85Decode" | b"A85" => ascii85(input)?,
            b"RunLengthDecode" | b"RL" => run_length(input)?,
            b"DCTDecode" | b"DCT" => return Ok((input.to_vec(), Some(Codec::Jpeg))),
            b"CCITTFaxDecode" | b"CCF" => {
                let number = |key: &[u8], default: i64| int(&parameter, key).unwrap_or(default);
                let flag = |key: &[u8]| parameter.get(key) == Some(&Object::Bool(true));
                ccitt::decode(
                    input,
                    number(b"K", 0),
                    usize::try_from(number(b"Columns", 1728)).unwrap_or(1728),
                    usize::try_from(number(b"Rows", 0)).unwrap_or(0),
                    flag(b"EncodedByteAlign"),
                    flag(b"BlackIs1"),
                )?
            }
            b"JPXDecode" => return Ok((input.to_vec(), Some(Codec::Jpx))),
            b"JBIG2Decode" => return Ok((input.to_vec(), Some(Codec::Jbig2))),
            b"Crypt" => input.to_vec(),
            _ => return Err(Error::Damaged),
        });
    }
    Ok((current.unwrap_or_else(|| data.to_vec()), None))
}

pub(crate) fn decode(dict: &Dict, data: &[u8], file: Option<&File>) -> Result<Vec<u8>, Error> {
    match decode_image(dict, data, file)? {
        (data, None) => Ok(data),
        _ => Err(Error::Damaged),
    }
}

fn int(dict: &Dict, key: &[u8]) -> Option<i64> {
    dict.get(key).and_then(Object::int)
}

fn limited(read: impl Read) -> Result<Vec<u8>, Error> {
    let mut output = Vec::new();
    // A damaged deflate stream keeps what it inflated before the damage, as viewers show it.
    let _ = read.take(MAX_DECODED as u64 + 1).read_to_end(&mut output);
    if output.len() > MAX_DECODED {
        return Err(Error::Limit("decoded stream"));
    }
    Ok(output)
}

fn inflate(data: &[u8]) -> Result<Vec<u8>, Error> {
    let zlib = limited(ZlibDecoder::new(data))?;
    if !zlib.is_empty() || data.is_empty() {
        return Ok(zlib);
    }
    limited(DeflateDecoder::new(data))
}

fn predict(data: &[u8], parameters: &Dict) -> Result<Vec<u8>, Error> {
    let predictor = int(parameters, b"Predictor").unwrap_or(1);
    if predictor < 2 || data.is_empty() {
        return Ok(data.to_vec());
    }
    let colors = int(parameters, b"Colors").unwrap_or(1).clamp(1, 32) as usize;
    let bits = int(parameters, b"BitsPerComponent")
        .unwrap_or(8)
        .clamp(1, 16) as usize;
    let columns = int(parameters, b"Columns").unwrap_or(1).clamp(1, 1 << 24) as usize;
    let pixel = (colors * bits).div_ceil(8);
    let row = (colors * bits * columns).div_ceil(8);
    if predictor == 2 {
        return Ok(tiff_predict(data, row, colors, bits));
    }
    if row > data.len() {
        return Err(Error::Limit("decoded stream"));
    }
    let mut output = Vec::with_capacity(data.len());
    let mut previous = vec![0u8; row];
    for chunk in data.chunks(row + 1) {
        let (kind, encoded) = chunk
            .split_first()
            .map_or((0, &[][..]), |(kind, rest)| (*kind, rest));
        let mut current = vec![0u8; row];
        current[..encoded.len()].copy_from_slice(encoded);
        for index in 0..row {
            let left = if index >= pixel {
                current[index - pixel]
            } else {
                0
            };
            let up = previous[index];
            let up_left = if index >= pixel {
                previous[index - pixel]
            } else {
                0
            };
            let value = current[index];
            current[index] = match kind {
                1 => value.wrapping_add(left),
                2 => value.wrapping_add(up),
                3 => value.wrapping_add(((u16::from(left) + u16::from(up)) / 2) as u8),
                4 => value.wrapping_add(paeth(left, up, up_left)),
                _ => value,
            };
        }
        output.extend_from_slice(&current);
        previous = current;
    }
    Ok(output)
}

fn paeth(left: u8, up: u8, up_left: u8) -> u8 {
    let estimate = i16::from(left) + i16::from(up) - i16::from(up_left);
    let (to_left, to_up, to_up_left) = (
        (estimate - i16::from(left)).abs(),
        (estimate - i16::from(up)).abs(),
        (estimate - i16::from(up_left)).abs(),
    );
    if to_left <= to_up && to_left <= to_up_left {
        left
    } else if to_up <= to_up_left {
        up
    } else {
        up_left
    }
}

fn tiff_predict(data: &[u8], row: usize, colors: usize, bits: usize) -> Vec<u8> {
    let mut output = data.to_vec();
    if bits != 8 {
        return output;
    }
    for line in output.chunks_mut(row) {
        for index in colors..line.len() {
            line[index] = line[index].wrapping_add(line[index - colors]);
        }
    }
    output
}

fn lzw(data: &[u8], early_change: bool) -> Result<Vec<u8>, Error> {
    let mut table: Vec<Vec<u8>> = (0..=255u8).map(|byte| vec![byte]).collect();
    table.push(Vec::new());
    table.push(Vec::new());
    let (mut buffer, mut count, mut width) = (0u32, 0u32, 9u32);
    let mut output = Vec::new();
    let mut previous: Option<Vec<u8>> = None;
    for byte in data {
        buffer = buffer << 8 | u32::from(*byte);
        count += 8;
        while count >= width {
            let code = (buffer >> (count - width)) as usize & ((1 << width) - 1);
            count -= width;
            buffer &= (1 << count) - 1;
            if code == 256 {
                table.truncate(258);
                width = 9;
                previous = None;
                continue;
            }
            if code == 257 {
                return Ok(output);
            }
            let entry = match (table.get(code), &previous) {
                (Some(entry), _) => entry.clone(),
                (None, Some(previous)) if code == table.len() => {
                    let mut entry = previous.clone();
                    entry.push(previous[0]);
                    entry
                }
                _ => return Ok(output),
            };
            output.extend_from_slice(&entry);
            if output.len() > MAX_DECODED {
                return Err(Error::Limit("decoded stream"));
            }
            if let Some(mut grown) = previous.take()
                && table.len() < 4096
            {
                grown.push(entry[0]);
                table.push(grown);
            }
            let next = table.len() + usize::from(early_change);
            width = match next {
                0..512 => 9,
                512..1024 => 10,
                1024..2048 => 11,
                _ => 12,
            };
            previous = Some(entry);
        }
    }
    Ok(output)
}

fn ascii_hex(data: &[u8]) -> Vec<u8> {
    let digits: Vec<u8> = data
        .iter()
        .take_while(|byte| **byte != b'>')
        .filter_map(|byte| (*byte as char).to_digit(16).map(|digit| digit as u8))
        .collect();
    digits
        .chunks(2)
        .map(|pair| pair[0] << 4 | pair.get(1).copied().unwrap_or(0))
        .collect()
}

fn ascii85(data: &[u8]) -> Result<Vec<u8>, Error> {
    let mut output = Vec::with_capacity(data.len() * 4 / 5);
    let mut group = [0u8; 5];
    let mut filled = 0;
    let body = data.strip_prefix(b"<~").unwrap_or(data);
    for byte in body {
        match byte {
            b'~' => break,
            b'z' if filled == 0 => output.extend_from_slice(&[0; 4]),
            b'!'..=b'u' => {
                group[filled] = byte - b'!';
                filled += 1;
                if filled == 5 {
                    output.extend_from_slice(&base85(&group).to_be_bytes());
                    filled = 0;
                }
            }
            _ => {}
        }
        if output.len() > MAX_DECODED {
            return Err(Error::Limit("decoded stream"));
        }
    }
    if filled > 1 {
        group[filled..].fill(84);
        output.extend_from_slice(&base85(&group).to_be_bytes()[..filled - 1]);
    }
    Ok(output)
}

fn base85(group: &[u8; 5]) -> u32 {
    group.iter().fold(0u32, |value, digit| {
        value.wrapping_mul(85).wrapping_add(u32::from(*digit))
    })
}

fn run_length(data: &[u8]) -> Result<Vec<u8>, Error> {
    let mut output = Vec::new();
    let mut index = 0;
    while let Some(&length) = data.get(index) {
        match length {
            128 => break,
            0..=127 => {
                let end = (index + 2 + usize::from(length)).min(data.len());
                output.extend_from_slice(&data[(index + 1).min(end)..end]);
                index = end;
            }
            _ => {
                let Some(&byte) = data.get(index + 1) else {
                    break;
                };
                output.resize(output.len() + 257 - usize::from(length), byte);
                index += 2;
            }
        }
        if output.len() > MAX_DECODED {
            return Err(Error::Limit("decoded stream"));
        }
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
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
}
