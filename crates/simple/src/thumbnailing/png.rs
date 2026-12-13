use std::io::Write;

pub(crate) const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

pub(crate) fn chunk(kind: &[u8], data: &[u8]) -> Vec<u8> {
    let mut crc = crc32fast::Hasher::new();
    crc.update(kind);
    crc.update(data);
    [
        &(data.len() as u32).to_be_bytes()[..],
        kind,
        data,
        &crc.finalize().to_be_bytes(),
    ]
    .concat()
}

/// A PNG of `rows` scanlines of colour type `color` (2 RGB, 6 RGBA) at 8 bits, each row already holding its
/// filter byte.
pub(crate) fn encode(width: u32, height: u32, color: u8, rows: &[u8]) -> Vec<u8> {
    let mut pixels = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    let _ = pixels.write_all(rows);
    let header = [
        &width.to_be_bytes()[..],
        &height.to_be_bytes(),
        &[8, color, 0, 0, 0],
    ]
    .concat();
    [
        SIGNATURE,
        &chunk(b"IHDR", &header),
        &chunk(b"IDAT", &pixels.finish().unwrap_or_default()),
        &chunk(b"IEND", &[]),
    ]
    .concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chunk_ends_with_the_crc_of_its_kind_and_data() {
        // The IEND chunk is the same in every PNG (PNG spec, 11.2.5).
        assert_eq!(chunk(b"IEND", &[]), b"\0\0\0\0IEND\xae\x42\x60\x82");
    }
}
