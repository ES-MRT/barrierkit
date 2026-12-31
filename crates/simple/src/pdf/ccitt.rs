use hayro_ccitt::{DecodeSettings, Decoder, EncodingMode};

use crate::pdf::limits::MAX_IMAGE_PIXELS;
use crate::pdf::object::{Dict, Object};

struct Rows {
    columns: usize,
    black_is_1: bool,
    bits: Vec<u8>,
}

impl Decoder for Rows {
    fn push_row(&mut self, changes: &[u32]) {
        let start = self.bits.len();
        let white = if self.black_is_1 { 0 } else { 0xFF };
        self.bits.resize(start + self.columns.div_ceil(8), white);
        let row = &mut self.bits[start..];
        for black in changes.chunks(2) {
            let end = black.get(1).map_or(self.columns, |end| *end as usize);
            for x in black[0] as usize..end {
                row[x / 8] ^= 0x80 >> (x % 8);
            }
        }
    }
}

/// CCITT Group 3 and Group 4 fax data (`CCITTFaxDecode`, §7.4.6) as 1-bit rows, 1 white unless `BlackIs1`: the rows
/// before the damage of a damaged one, and no more than an image may have.
pub(crate) fn decode(data: &[u8], parameters: &Dict) -> Vec<u8> {
    let number = |key: &[u8]| parameters.get(key).and_then(Object::int);
    let flag = |key: &[u8]| match parameters.get(key) {
        Some(Object::Bool(flag)) => Some(*flag),
        _ => None,
    };
    let columns = number(b"Columns").unwrap_or(1728).clamp(1, 1 << 16) as u32;
    let most = (MAX_IMAGE_PIXELS / u64::from(columns)) as u32;
    let settings = DecodeSettings {
        columns,
        rows: number(b"Rows")
            .and_then(|rows| u32::try_from(rows).ok())
            .filter(|rows| (1..=most).contains(rows))
            .unwrap_or(most),
        end_of_block: flag(b"EndOfBlock").unwrap_or(true),
        end_of_line: flag(b"EndOfLine").unwrap_or(false),
        rows_are_byte_aligned: flag(b"EncodedByteAlign").unwrap_or(false),
        encoding: match number(b"K").unwrap_or(0) {
            ..0 => EncodingMode::Group4,
            0 => EncodingMode::Group3_1D,
            1.. => EncodingMode::Group3_2D,
        },
        strict: false,
        cancel: None,
    };
    let mut rows = Rows {
        columns: columns as usize,
        black_is_1: flag(b"BlackIs1").unwrap_or(false),
        bits: Vec::new(),
    };
    let _ = hayro_ccitt::decode(data, &mut rows, &settings);
    rows.bits
}

#[cfg(test)]
mod tests {
    use super::*;

    const EOL: &str = "000000000001";

    fn pack(bits: &str) -> Vec<u8> {
        let digits: Vec<u8> = bits
            .bytes()
            .filter(|byte| *byte != b' ')
            .map(|byte| byte - b'0')
            .collect();
        digits
            .chunks(8)
            .map(|chunk| {
                chunk
                    .iter()
                    .enumerate()
                    .fold(0, |byte, (index, bit)| byte | bit << (7 - index))
            })
            .collect()
    }

    fn parameters(k: i64, columns: i64, rows: i64) -> Dict {
        [("K", k), ("Columns", columns), ("Rows", rows)]
            .into_iter()
            .map(|(key, value)| (Box::from(key.as_bytes()), Object::Int(value)))
            .collect()
    }

    #[test]
    fn a_one_dimensional_line_alternates_white_and_black_runs() {
        // 3 white (1000), 2 black (11), 3 white (1000): 8 columns.
        let line = pack("1000 11 1000");
        let mut parameters = parameters(0, 8, 1);
        assert_eq!(decode(&line, &parameters), [0b1110_0111]);
        parameters.insert(Box::from(*b"BlackIs1"), Object::Bool(true));
        assert_eq!(decode(&line, &parameters), [0b0001_1000]);
    }

    #[test]
    fn group_4_codes_lines_against_the_one_above() {
        // Line 1: horizontal mode (001), 3 white (1000), 2 black (11), then V0 for b1 = 8.
        // Line 2: V0, V0, V0: the same changes as line 1.
        let rows = decode(&pack("001 1000 11 1 1 1 1"), &parameters(-1, 8, 2));
        assert_eq!(rows, [0b1110_0111, 0b1110_0111]);
    }

    #[test]
    fn a_damaged_line_ends_at_the_next_end_of_line_which_fill_bits_may_precede() {
        let line = "1000 11 1000";
        let damaged = "1000 0000 0001";
        let data = pack(&[EOL, line, "0000", EOL, damaged, EOL, line].join(" "));
        let rows = decode(&data, &parameters(0, 8, 3));
        assert_eq!(
            (rows.len(), rows[0], rows[2]),
            (3, 0b1110_0111, 0b1110_0111)
        );
    }

    #[test]
    fn a_stream_without_an_end_stops_at_the_pixels_of_an_image() {
        // Each 1 is a whole white line.
        let rows = decode(&[0xFF; 4096], &parameters(-1, 1 << 16, 0));
        assert_eq!(rows.len() as u64, MAX_IMAGE_PIXELS / 8);
        let garbage: Vec<u8> = (0..500u32).map(|index| (index * 97 % 256) as u8).collect();
        for k in [-1, 0, 4] {
            decode(&garbage, &parameters(k, 1728, 0));
        }
    }
}
