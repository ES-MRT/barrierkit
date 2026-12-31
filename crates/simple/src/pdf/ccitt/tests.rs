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
