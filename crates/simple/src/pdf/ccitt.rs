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
mod tests;
