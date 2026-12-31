use super::*;

// A big-endian TIFF: IFD0 with Orientation 6 and Model "Cam", IFD1 pointing to a 4-byte JPEG.
pub(crate) fn tiff() -> Vec<u8> {
    let mut tiff = b"MM\0*\0\0\0\x08".to_vec();
    tiff.extend([0, 2]);
    tiff.extend([0x01, 0x12, 0, 3, 0, 0, 0, 1, 0, 6, 0, 0]);
    tiff.extend([0x01, 0x10, 0, 2, 0, 0, 0, 4, b'C', b'a', b'm', 0]);
    tiff.extend(38u32.to_be_bytes());
    tiff.extend([0, 2]);
    tiff.extend([0x02, 0x01, 0, 4, 0, 0, 0, 1, 0, 0, 0, 68]);
    tiff.extend([0x02, 0x02, 0, 4, 0, 0, 0, 1, 0, 0, 0, 4]);
    tiff.extend(0u32.to_be_bytes());
    tiff.extend([0xff, 0xd8, 0xff, 0xd9]);
    tiff
}

#[test]
fn the_tiff_gives_its_orientation_and_thumbnail() {
    let tiff = tiff();
    let exif = Exif::new(&tiff).unwrap();
    assert_eq!(exif.orientation(), Some(6));
    assert_eq!(exif.thumbnail(), Some(&[0xff, 0xd8, 0xff, 0xd9][..]));
    assert!(Exif::new(&tiff[..30]).unwrap().thumbnail().is_none());
    assert!(
        Exif::new(b"II*\0\xff\xff\xff\xff")
            .unwrap()
            .orientation()
            .is_none()
    );
}

#[test]
fn exif_is_found_in_jpeg_png_and_webp() {
    let tiff = tiff();
    let mut jpeg = vec![0xff, 0xd8, 0xff, 0xe0, 0, 2, 0xff, 0xe1];
    jpeg.extend(((tiff.len() + 8) as u16).to_be_bytes());
    jpeg.extend(b"Exif\0\0");
    jpeg.extend(&tiff);
    jpeg.extend([0xff, 0xd9]);
    let png = [
        png::SIGNATURE,
        &png::chunk(b"IHDR", &[0; 13]),
        &png::chunk(b"eXIf", &tiff),
    ]
    .concat();
    let mut webp = b"RIFF\0\0\0\0WEBPVP8X\x0a\0\0\0".to_vec();
    webp.extend([0; 10]);
    webp.extend(b"EXIF");
    webp.extend((tiff.len() as u32).to_le_bytes());
    webp.extend(&tiff);
    for file in [jpeg, png, webp] {
        assert_eq!(
            Exif::find(&file).and_then(|exif| exif.orientation()),
            Some(6)
        );
    }
    assert!(Exif::find(&[0xff, 0xd8, 0xff, 0xe1, 0, 0]).is_none());
    assert!(Exif::find(b"GIF89a").is_none());
}
