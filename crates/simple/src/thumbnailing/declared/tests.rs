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
