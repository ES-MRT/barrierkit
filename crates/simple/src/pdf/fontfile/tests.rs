use super::*;

#[test]
fn overlapping_format_4_segments_stop_at_the_glyph_limit() {
    let segments = 0x7FFF;
    let mut data = vec![0, 4, 0, 0, 0, 0, 0xFF, 0xFE, 0, 0, 0, 0, 0, 0];
    data.extend([0xFF, 0xFE].repeat(segments));
    data.resize(data.len() + 2 + segments * 6, 0);
    assert_eq!(subtable(&data).unwrap().len(), 0xFFFF);
}

#[test]
fn a_format_4_cmap_maps_by_delta_and_by_range() {
    let mut data = vec![0, 4, 0, 32, 0, 0, 0, 4, 0, 4, 0, 1, 0, 0];
    data.extend_from_slice(&[0, 0x42, 0xFF, 0xFF]);
    data.extend_from_slice(&[0, 0]);
    data.extend_from_slice(&[0, 0x41, 0xFF, 0xFF]);
    data.extend_from_slice(&[0xFF, 0xC0, 0, 1]);
    data.extend_from_slice(&[0, 0, 0, 0]);
    let map = subtable(&data).unwrap();
    assert_eq!(map.get(&0x41), Some(&1));
    assert_eq!(map.get(&0x42), Some(&2));
}

#[test]
fn a_type1_builtin_encoding_is_read_from_its_clear_part() {
    let clear = b"/Encoding 256 array 0 1 255 {1 index exch /.notdef put} for dup 65 /Alpha put dup 66 /Beta put readonly def";
    let encoding = builtin_encoding(clear);
    assert_eq!(encoding.get(&65).map(String::as_str), Some("Alpha"));
    assert_eq!(encoding.len(), 2);
}

#[test]
fn eexec_round_trips_charstring_names() {
    let plain = b"abcd/CharStrings 2 dict dup begin /A 2 RD xy ND /.notdef 1 RD z ND end";
    let mut key: u16 = 55665;
    let cipher: Vec<u8> = plain
        .iter()
        .map(|plain| {
            let cipher = plain ^ (key >> 8) as u8;
            key = (u16::from(cipher).wrapping_add(key))
                .wrapping_mul(52845)
                .wrapping_add(22719);
            cipher
        })
        .collect();
    let font = type1(&[b"clear".as_slice(), &cipher].concat(), 5);
    assert_eq!(font.names.get(".notdef"), Some(&0));
    assert_eq!(font.names.get("A"), Some(&1));
}

#[test]
fn hostile_font_bytes_do_not_panic() {
    let garbage: Vec<u8> = (0..3000u32)
        .map(|index| (index * 131 % 256) as u8)
        .collect();
    let _ = cmaps(&garbage);
    let _ = cff(&garbage);
    let _ = type1(&garbage, 100);
    let _ = cff(&[1, 0, 4, 1, 0, 1, 1, 1]);
}

#[test]
fn overlapping_format_12_groups_stop_at_the_glyph_limit() {
    let mut data = vec![0, 12, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 3];
    for (start, end) in [(0u32, 59_999u32), (0, 59_999), (70_000, 70_000)] {
        data.extend([start, end, 1].iter().flat_map(|value| value.to_be_bytes()));
    }
    let map = subtable(&data).unwrap();
    assert_eq!(map.len(), 60_000);
}

#[test]
fn a_font_is_read_up_to_its_limit_of_subtables() {
    let font = |records: usize| {
        let offset = 4 + 8 * records as u32;
        let mut cmap = [0, records as u16].map(u16::to_be_bytes).concat();
        for record in 1..=records {
            cmap.extend([0, 3, 0, 1]);
            // Only the last one is there: the others start past the end of the file.
            cmap.extend(if record == records { offset } else { u32::MAX }.to_be_bytes());
        }
        cmap.extend([0, 12, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1]);
        cmap.extend([65u32, 65, 1].iter().flat_map(|value| value.to_be_bytes()));
        let mut font = vec![0, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0];
        font.extend(b"cmap\0\0\0\0");
        font.extend(
            [28, cmap.len() as u32]
                .iter()
                .flat_map(|value| value.to_be_bytes()),
        );
        font.extend(cmap);
        font
    };
    assert!(cmaps(&font(MAX_SUBTABLES)).unicode.is_some());
    assert!(cmaps(&font(MAX_SUBTABLES + 1)).unicode.is_none());
}
