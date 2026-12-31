use super::*;

#[test]
fn a_chunk_ends_with_the_crc_of_its_kind_and_data() {
    // The IEND chunk is the same in every PNG (PNG spec, 11.2.5).
    assert_eq!(chunk(b"IEND", &[]), b"\0\0\0\0IEND\xae\x42\x60\x82");
}
