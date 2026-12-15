use std::collections::HashMap;
use std::sync::OnceLock;

use crate::pdf::Error;
use crate::pdf::limits::MAX_DECODED;

// The run-length codes of ITU-T T.4, tables 2 and 3: terminating, make-up and extended make-up codes.
const WHITE: [(&str, u16); 104] = [
    ("00110101", 0),
    ("000111", 1),
    ("0111", 2),
    ("1000", 3),
    ("1011", 4),
    ("1100", 5),
    ("1110", 6),
    ("1111", 7),
    ("10011", 8),
    ("10100", 9),
    ("00111", 10),
    ("01000", 11),
    ("001000", 12),
    ("000011", 13),
    ("110100", 14),
    ("110101", 15),
    ("101010", 16),
    ("101011", 17),
    ("0100111", 18),
    ("0001100", 19),
    ("0001000", 20),
    ("0010111", 21),
    ("0000011", 22),
    ("0000100", 23),
    ("0101000", 24),
    ("0101011", 25),
    ("0010011", 26),
    ("0100100", 27),
    ("0011000", 28),
    ("00000010", 29),
    ("00000011", 30),
    ("00011010", 31),
    ("00011011", 32),
    ("00010010", 33),
    ("00010011", 34),
    ("00010100", 35),
    ("00010101", 36),
    ("00010110", 37),
    ("00010111", 38),
    ("00101000", 39),
    ("00101001", 40),
    ("00101010", 41),
    ("00101011", 42),
    ("00101100", 43),
    ("00101101", 44),
    ("00000100", 45),
    ("00000101", 46),
    ("00001010", 47),
    ("00001011", 48),
    ("01010010", 49),
    ("01010011", 50),
    ("01010100", 51),
    ("01010101", 52),
    ("00100100", 53),
    ("00100101", 54),
    ("01011000", 55),
    ("01011001", 56),
    ("01011010", 57),
    ("01011011", 58),
    ("01001010", 59),
    ("01001011", 60),
    ("00110010", 61),
    ("00110011", 62),
    ("00110100", 63),
    ("11011", 64),
    ("10010", 128),
    ("010111", 192),
    ("0110111", 256),
    ("00110110", 320),
    ("00110111", 384),
    ("01100100", 448),
    ("01100101", 512),
    ("01101000", 576),
    ("01100111", 640),
    ("011001100", 704),
    ("011001101", 768),
    ("011010010", 832),
    ("011010011", 896),
    ("011010100", 960),
    ("011010101", 1024),
    ("011010110", 1088),
    ("011010111", 1152),
    ("011011000", 1216),
    ("011011001", 1280),
    ("011011010", 1344),
    ("011011011", 1408),
    ("010011000", 1472),
    ("010011001", 1536),
    ("010011010", 1600),
    ("011000", 1664),
    ("010011011", 1728),
    ("00000001000", 1792),
    ("00000001100", 1856),
    ("00000001101", 1920),
    ("000000010010", 1984),
    ("000000010011", 2048),
    ("000000010100", 2112),
    ("000000010101", 2176),
    ("000000010110", 2240),
    ("000000010111", 2304),
    ("000000011100", 2368),
    ("000000011101", 2432),
    ("000000011110", 2496),
    ("000000011111", 2560),
];
const BLACK: [(&str, u16); 104] = [
    ("0000110111", 0),
    ("010", 1),
    ("11", 2),
    ("10", 3),
    ("011", 4),
    ("0011", 5),
    ("0010", 6),
    ("00011", 7),
    ("000101", 8),
    ("000100", 9),
    ("0000100", 10),
    ("0000101", 11),
    ("0000111", 12),
    ("00000100", 13),
    ("00000111", 14),
    ("000011000", 15),
    ("0000010111", 16),
    ("0000011000", 17),
    ("0000001000", 18),
    ("00001100111", 19),
    ("00001101000", 20),
    ("00001101100", 21),
    ("00000110111", 22),
    ("00000101000", 23),
    ("00000010111", 24),
    ("00000011000", 25),
    ("000011001010", 26),
    ("000011001011", 27),
    ("000011001100", 28),
    ("000011001101", 29),
    ("000001101000", 30),
    ("000001101001", 31),
    ("000001101010", 32),
    ("000001101011", 33),
    ("000011010010", 34),
    ("000011010011", 35),
    ("000011010100", 36),
    ("000011010101", 37),
    ("000011010110", 38),
    ("000011010111", 39),
    ("000001101100", 40),
    ("000001101101", 41),
    ("000011011010", 42),
    ("000011011011", 43),
    ("000001010100", 44),
    ("000001010101", 45),
    ("000001010110", 46),
    ("000001010111", 47),
    ("000001100100", 48),
    ("000001100101", 49),
    ("000001010010", 50),
    ("000001010011", 51),
    ("000000100100", 52),
    ("000000110111", 53),
    ("000000111000", 54),
    ("000000100111", 55),
    ("000000101000", 56),
    ("000001011000", 57),
    ("000001011001", 58),
    ("000000101011", 59),
    ("000000101100", 60),
    ("000001011010", 61),
    ("000001100110", 62),
    ("000001100111", 63),
    ("0000001111", 64),
    ("000011001000", 128),
    ("000011001001", 192),
    ("000001011011", 256),
    ("000000110011", 320),
    ("000000110100", 384),
    ("000000110101", 448),
    ("0000001101100", 512),
    ("0000001101101", 576),
    ("0000001001010", 640),
    ("0000001001011", 704),
    ("0000001001100", 768),
    ("0000001001101", 832),
    ("0000001110010", 896),
    ("0000001110011", 960),
    ("0000001110100", 1024),
    ("0000001110101", 1088),
    ("0000001110110", 1152),
    ("0000001110111", 1216),
    ("0000001010010", 1280),
    ("0000001010011", 1344),
    ("0000001010100", 1408),
    ("0000001010101", 1472),
    ("0000001011010", 1536),
    ("0000001011011", 1600),
    ("0000001100100", 1664),
    ("0000001100101", 1728),
    ("00000001000", 1792),
    ("00000001100", 1856),
    ("00000001101", 1920),
    ("000000010010", 1984),
    ("000000010011", 2048),
    ("000000010100", 2112),
    ("000000010101", 2176),
    ("000000010110", 2240),
    ("000000010111", 2304),
    ("000000011100", 2368),
    ("000000011101", 2432),
    ("000000011110", 2496),
    ("000000011111", 2560),
];

const MAX_CODE: usize = 13;

type Codes = HashMap<(usize, u16), u16>;

fn codes(table: &[(&str, u16)]) -> Codes {
    table
        .iter()
        .map(|(bits, run)| {
            (
                (
                    bits.len(),
                    u16::from_str_radix(bits, 2).expect("the tables hold binary digits"),
                ),
                *run,
            )
        })
        .collect()
}

fn white() -> &'static Codes {
    static CODES: OnceLock<Codes> = OnceLock::new();
    CODES.get_or_init(|| codes(&WHITE))
}

fn black() -> &'static Codes {
    static CODES: OnceLock<Codes> = OnceLock::new();
    CODES.get_or_init(|| codes(&BLACK))
}

struct Bits<'a> {
    data: &'a [u8],
    position: usize,
}

impl Bits<'_> {
    fn peek(&self, count: usize) -> Option<u16> {
        (self.position + count <= self.data.len() * 8).then(|| {
            (0..count).fold(0u16, |value, offset| {
                let at = self.position + offset;
                value << 1 | u16::from(self.data[at / 8] >> (7 - at % 8) & 1)
            })
        })
    }

    fn take(&mut self, count: usize) -> Option<u16> {
        let value = self.peek(count)?;
        self.position += count;
        Some(value)
    }

    fn align(&mut self) {
        self.position = self.position.div_ceil(8) * 8;
    }

    fn code(&mut self, codes: &Codes) -> Option<u16> {
        (1..=MAX_CODE).find_map(|length| {
            let run = *codes.get(&(length, self.peek(length)?))?;
            self.position += length;
            Some(run)
        })
    }

    fn run(&mut self, codes: &Codes) -> Option<usize> {
        let mut total = 0usize;
        loop {
            let run = usize::from(self.code(codes)?);
            total += run;
            if run < 64 {
                return Some(total);
            }
        }
    }

    fn end_of_line(&mut self) -> bool {
        let mut found = false;
        while self.peek(12) == Some(1) {
            self.position += 12;
            found = true;
        }
        found
    }
}

enum Mode {
    Pass,
    Horizontal,
    Vertical(isize),
}

fn mode(bits: &mut Bits) -> Option<Mode> {
    const MODES: [(usize, u16, Mode); 9] = [
        (1, 0b1, Mode::Vertical(0)),
        (3, 0b011, Mode::Vertical(1)),
        (3, 0b010, Mode::Vertical(-1)),
        (3, 0b001, Mode::Horizontal),
        (4, 0b0001, Mode::Pass),
        (6, 0b000011, Mode::Vertical(2)),
        (6, 0b000010, Mode::Vertical(-2)),
        (7, 0b0000011, Mode::Vertical(3)),
        (7, 0b0000010, Mode::Vertical(-3)),
    ];
    MODES.iter().find_map(|(length, code, mode)| {
        (bits.peek(*length)? == *code).then(|| {
            bits.position += length;
            match mode {
                Mode::Pass => Mode::Pass,
                Mode::Horizontal => Mode::Horizontal,
                Mode::Vertical(offset) => Mode::Vertical(*offset),
            }
        })
    })
}

/// The changing elements of a line coded in one dimension: alternating white and black runs.
fn line_1d(bits: &mut Bits, columns: usize) -> Option<Vec<usize>> {
    let mut changes = Vec::new();
    let mut position = 0;
    let mut is_white = true;
    while position < columns {
        position = (position + bits.run(if is_white { white() } else { black() })?).min(columns);
        changes.push(position);
        is_white = !is_white;
        if changes.len() > columns + 1 {
            return None;
        }
    }
    Some(changes)
}

/// The changing elements of a line coded against `reference` (T.4 §4.2, T.6).
fn line_2d(bits: &mut Bits, reference: &[usize], columns: usize) -> Option<Vec<usize>> {
    let mut changes = Vec::new();
    let mut a0: isize = -1;
    let mut is_white = true;
    while a0 < columns as isize {
        // A scan from the start for each code is quadratic in the columns; the changes ascend, so a search finds b1.
        let after = reference.partition_point(|change| *change as isize <= a0);
        let start = after + usize::from((after % 2 == 0) != is_white);
        let b1 = reference.get(start).copied().unwrap_or(columns);
        let b2 = reference.get(start + 1).copied().unwrap_or(columns);
        match mode(bits)? {
            Mode::Pass => a0 = b2 as isize,
            Mode::Horizontal => {
                let from = a0.max(0) as usize;
                let first = bits.run(if is_white { white() } else { black() })?;
                let second = bits.run(if is_white { black() } else { white() })?;
                let a1 = (from + first).min(columns);
                let a2 = (a1 + second).min(columns);
                changes.extend([a1, a2]);
                a0 = a2 as isize;
            }
            Mode::Vertical(offset) => {
                let a1 = (b1 as isize + offset).clamp(0, columns as isize);
                changes.push(a1 as usize);
                a0 = a1;
                is_white = !is_white;
            }
        }
        if changes.len() > 2 * columns + 2 {
            return None;
        }
    }
    Some(changes)
}

fn paint(changes: &[usize], columns: usize, black_is_1: bool) -> Vec<u8> {
    let mut row = vec![if black_is_1 { 0 } else { 0xFF }; columns.div_ceil(8)];
    let mut start = 0;
    for (index, end) in changes.iter().enumerate() {
        if index % 2 == 1 {
            for x in start..(*end).min(columns) {
                row[x / 8] ^= 0x80 >> (x % 8);
            }
        }
        start = *end;
    }
    row
}

/// CCITT Group 3 and Group 4 fax data (`CCITTFaxDecode`, §7.4.6) as 1-bit rows, 1 white unless `BlackIs1`.
pub(crate) fn decode(
    data: &[u8],
    k: i64,
    columns: usize,
    rows: usize,
    byte_align: bool,
    black_is_1: bool,
) -> Result<Vec<u8>, Error> {
    let columns = columns.clamp(1, 1 << 16);
    let mut bits = Bits { data, position: 0 };
    let mut output = Vec::new();
    let mut reference: Vec<usize> = Vec::new();
    let mut made = 0usize;
    while rows == 0 || made < rows {
        if byte_align && k < 0 {
            bits.align();
        }
        let eol = bits.end_of_line();
        if k < 0 && eol && bits.peek(12) == Some(1) {
            break;
        }
        let two_d = match k {
            ..0 => true,
            0 => false,
            _ => bits.take(1) == Some(0),
        };
        let line = if two_d {
            line_2d(&mut bits, &reference, columns)
        } else {
            line_1d(&mut bits, columns)
        };
        let Some(line) = line else {
            break;
        };
        output.extend(paint(&line, columns, black_is_1));
        if output.len() > MAX_DECODED {
            return Err(Error::Limit("decoded stream"));
        }
        reference = line;
        made += 1;
        if byte_align && k >= 0 {
            bits.align();
        }
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn a_one_dimensional_line_alternates_white_and_black_runs() {
        // 3 white (1000), 2 black (11), 3 white (1000): 8 columns.
        let row = decode(&pack("1000 11 1000"), 0, 8, 1, false, false).unwrap();
        assert_eq!(row, [0b1110_0111]);
    }

    #[test]
    fn group_4_codes_lines_against_the_one_above() {
        // Line 1: horizontal mode (001), 3 white (1000), 2 black (11), then V0 for b1 = 8.
        // Line 2: V0, V0, V0: the same changes as line 1.
        let rows = decode(&pack("001 1000 11 1 1 1 1"), -1, 8, 2, false, false).unwrap();
        assert_eq!(rows, [0b1110_0111, 0b1110_0111]);
    }

    #[test]
    fn black_is_1_inverts_the_rows() {
        assert_eq!(
            decode(&pack("1000 11 1000"), 0, 8, 1, false, true).unwrap(),
            [0b0001_1000]
        );
    }

    #[test]
    fn a_line_of_empty_runs_stops_at_the_column_count() {
        let data = pack(&"00110101 0000110111".repeat(100));
        let mut bits = Bits {
            data: &data,
            position: 0,
        };
        assert_eq!(line_1d(&mut bits, 8), None);
        assert!(bits.position < 200);
        let data = pack(&"001 00110101 0000110111".repeat(100));
        let mut bits = Bits {
            data: &data,
            position: 0,
        };
        assert_eq!(line_2d(&mut bits, &[], 8), None);
        assert!(bits.position < 400);
    }

    #[test]
    fn garbage_stops_without_panicking() {
        let garbage: Vec<u8> = (0..500u32).map(|index| (index * 97 % 256) as u8).collect();
        for k in [-1, 0, 4] {
            let _ = decode(&garbage, k, 1728, 0, false, false);
        }
    }
}
