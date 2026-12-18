//! The pixel count a picture's header declares, read before decoding.

/// The pixel count a PNG, JPEG, GIF, BMP or WebP header declares, read before decoding; None for another format or
/// a broken header.
pub fn declared_pixels(bytes: &[u8]) -> Option<u64> {
    let (width, height) = declared_size(bytes)?;
    Some(width * height)
}

/// The width and height a PNG, JPEG, GIF, BMP or WebP header declares, as [`declared_pixels`] reads them.
pub fn declared_size(bytes: &[u8]) -> Option<(u64, u64)> {
    let be = |at: usize, len: usize| {
        let field = bytes.get(at..at + len)?;
        Some(
            field
                .iter()
                .fold(0u64, |sum, byte| sum << 8 | u64::from(*byte)),
        )
    };
    let le = |at: usize, len: usize| {
        let field = bytes.get(at..at + len)?;
        Some(
            field
                .iter()
                .rev()
                .fold(0u64, |sum, byte| sum << 8 | u64::from(*byte)),
        )
    };
    let webp = bytes.get(..4) == Some(b"RIFF") && bytes.get(8..12) == Some(b"WEBP");
    let (width, height) = match bytes {
        [0x89, b'P', b'N', b'G', ..] => (be(16, 4)?, be(20, 4)?),
        [b'G', b'I', b'F', b'8', ..] => (le(6, 2)?, le(8, 2)?),
        // A bottom-up BMP stores its height negative.
        [b'B', b'M', ..] => (
            le(18, 4)?,
            u64::from((le(22, 4)? as u32 as i32).unsigned_abs()),
        ),
        [0xff, 0xd8, ..] => jpeg_size(bytes)?,
        _ if webp => match bytes.get(12..16)? {
            b"VP8 " => (le(26, 2)? & 0x3fff, le(28, 2)? & 0x3fff),
            b"VP8L" => ((le(21, 4)? & 0x3fff) + 1, (le(21, 4)? >> 14 & 0x3fff) + 1),
            b"VP8X" => (le(24, 3)? + 1, le(27, 3)? + 1),
            _ => return None,
        },
        _ => return None,
    };
    Some((width, height))
}

// JPEG segments run marker by marker up to the frame header (SOFn), which holds the height, then the width.
fn jpeg_size(bytes: &[u8]) -> Option<(u64, u64)> {
    let field = |at: usize| {
        Some(u64::from(u16::from_be_bytes([
            *bytes.get(at)?,
            *bytes.get(at + 1)?,
        ])))
    };
    let mut at = 2;
    loop {
        match *bytes.get(at..at + 2)? {
            [0xff, 0xff] => at += 1,
            [0xff, 0xc0..=0xcf] if ![0xc4, 0xc8, 0xcc].contains(&bytes[at + 1]) => {
                return Some((field(at + 7)?, field(at + 5)?));
            }
            [0xff, _] => at += 2 + field(at + 2)? as usize,
            _ => return None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_declares_its_pixels_in_its_header() {
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        png.extend(40_000u32.to_be_bytes());
        png.extend(40_000u32.to_be_bytes());
        assert_eq!(declared_pixels(&png), Some(1_600_000_000));
        let jpeg = [
            0xff, 0xd8, 0xff, 0xe0, 0, 4, 0, 0, 0xff, 0xc2, 0, 17, 8, 0, 16, 0, 32,
        ];
        assert_eq!(declared_pixels(&jpeg), Some(16 * 32));
        assert_eq!(declared_pixels(b"GIF89a\x0a\0\x05\0"), Some(50));
        let mut bmp = vec![0; 26];
        bmp[..2].copy_from_slice(b"BM");
        bmp[18..22].copy_from_slice(&4i32.to_le_bytes());
        bmp[22..26].copy_from_slice(&(-3i32).to_le_bytes());
        assert_eq!(declared_pixels(&bmp), Some(12));
        let webp = b"RIFF\0\0\0\0WEBPVP8X\0\0\0\0\0\0\0\0\x09\0\0\x04\0\0";
        assert_eq!(declared_pixels(webp), Some(50));
        assert_eq!(declared_pixels(b"<svg"), None);
    }
}
