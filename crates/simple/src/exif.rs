//! The EXIF block of a JPEG, PNG or WebP, read as ImageIO reads it: the TIFF header, its IFDs and their tags
//! (<https://www.cipa.jp/std/documents/e/DC-008-2012_E.pdf>).

use crate::thumbnailing::png;

const ORIENTATION: u16 = 0x0112;
const THUMBNAIL_OFFSET: u16 = 0x0201;
const THUMBNAIL_LENGTH: u16 = 0x0202;

/// The TIFF block an EXIF segment holds, and its byte order.
pub struct Exif<'a> {
    tiff: &'a [u8],
    little: bool,
}

impl<'a> Exif<'a> {
    /// The EXIF of a JPEG's APP1 segment, a PNG's `eXIf` chunk or a WebP's `EXIF` chunk.
    pub fn find(bytes: &'a [u8]) -> Option<Self> {
        let tiff = match bytes {
            [0xff, 0xd8, ..] => jpeg_exif(bytes)?,
            [0x89, b'P', b'N', b'G', ..] => {
                png::chunks(bytes).find_map(|(kind, data, _)| (kind == b"eXIf").then_some(data))?
            }
            [
                b'R',
                b'I',
                b'F',
                b'F',
                _,
                _,
                _,
                _,
                b'W',
                b'E',
                b'B',
                b'P',
                ..,
            ] => webp_exif(bytes)?,
            _ => return None,
        };
        Self::new(tiff)
    }

    /// A TIFF block that starts with its byte order mark.
    pub fn new(tiff: &'a [u8]) -> Option<Self> {
        let little = match tiff.get(..4)? {
            b"II*\0" => true,
            b"MM\0*" => false,
            _ => return None,
        };
        Some(Self { tiff, little })
    }

    fn u16_at(&self, at: usize) -> Option<u16> {
        let pair = [*self.tiff.get(at)?, *self.tiff.get(at.checked_add(1)?)?];
        Some(match self.little {
            true => u16::from_le_bytes(pair),
            false => u16::from_be_bytes(pair),
        })
    }

    fn u32_at(&self, at: usize) -> Option<u32> {
        let quad = self.tiff.get(at..at.checked_add(4)?)?.try_into().ok()?;
        Some(match self.little {
            true => u32::from_le_bytes(quad),
            false => u32::from_be_bytes(quad),
        })
    }

    /// The first IFD, which describes the picture.
    pub fn first_ifd(&self) -> Option<usize> {
        Some(self.u32_at(4)? as usize)
    }

    /// The IFD after `ifd`; the second describes the embedded thumbnail.
    pub fn next_ifd(&self, ifd: usize) -> Option<usize> {
        let count = usize::from(self.u16_at(ifd)?);
        let next = self.u32_at(ifd + 2 + count * 12)? as usize;
        (next != 0).then_some(next)
    }

    // Where the value of `tag` in `ifd` lies: in the entry when it fits in four bytes, else at its offset.
    fn value_at(&self, ifd: usize, tag: u16) -> Option<(u16, u32, usize)> {
        let count = usize::from(self.u16_at(ifd)?);
        let entry = (0..count)
            .map(|index| ifd + 2 + index * 12)
            .find(|&entry| self.u16_at(entry) == Some(tag))?;
        let (kind, items) = (self.u16_at(entry + 2)?, self.u32_at(entry + 4)?);
        let size = match kind {
            1 | 2 | 6 | 7 => 1,
            3 | 8 => 2,
            4 | 9 | 11 => 4,
            5 | 10 | 12 => 8,
            _ => return None,
        };
        let at = match u64::from(items) * size <= 4 {
            true => entry + 8,
            false => self.u32_at(entry + 8)? as usize,
        };
        Some((kind, items, at))
    }

    /// The SHORT or LONG value of `tag` in `ifd`.
    pub fn number(&self, ifd: usize, tag: u16) -> Option<u32> {
        match self.value_at(ifd, tag)? {
            (3, _, at) => self.u16_at(at).map(u32::from),
            (4, _, at) => self.u32_at(at),
            _ => None,
        }
    }

    /// The RATIONAL value of `tag` in `ifd`, as numerator and denominator.
    pub fn fraction(&self, ifd: usize, tag: u16) -> Option<(u32, u32)> {
        let (5, _, at) = self.value_at(ifd, tag)? else {
            return None;
        };
        Some((self.u32_at(at)?, self.u32_at(at.checked_add(4)?)?))
    }

    /// The ASCII value of `tag` in `ifd`, cut at its first NUL and trimmed.
    pub fn text(&self, ifd: usize, tag: u16) -> Option<&'a str> {
        let (2, items, at) = self.value_at(ifd, tag)? else {
            return None;
        };
        let bytes = self.tiff.get(at..at.checked_add(items as usize)?)?;
        let bytes = bytes.split(|&byte| byte == 0).next()?;
        let text = std::str::from_utf8(bytes).ok()?.trim();
        (!text.is_empty()).then_some(text)
    }

    /// The Orientation tag, 1 to 8: how the stored pixels turn to stand upright.
    pub fn orientation(&self) -> Option<u16> {
        let orientation = self.number(self.first_ifd()?, ORIENTATION)?;
        (1..=8).contains(&orientation).then_some(orientation as u16)
    }

    /// The JPEG thumbnail the second IFD points to, stored as the picture is, before its orientation.
    pub fn thumbnail(&self) -> Option<&'a [u8]> {
        let ifd = self.next_ifd(self.first_ifd()?)?;
        let offset = self.number(ifd, THUMBNAIL_OFFSET)? as usize;
        let length = self.number(ifd, THUMBNAIL_LENGTH)? as usize;
        let jpeg = self.tiff.get(offset..offset.checked_add(length)?)?;
        jpeg.starts_with(&[0xff, 0xd8]).then_some(jpeg)
    }
}

// JPEG segments run marker by marker up to the scan; the EXIF is the APP1 that starts with `Exif\0\0`.
fn jpeg_exif(bytes: &[u8]) -> Option<&[u8]> {
    let mut at = 2;
    while bytes.get(at) == Some(&0xff) && bytes.get(at + 1).is_some_and(|&marker| marker != 0xda) {
        let length = usize::from(u16::from_be_bytes([
            *bytes.get(at + 2)?,
            *bytes.get(at + 3)?,
        ]));
        let segment = bytes.get(at + 4..at + 2 + length)?;
        if bytes[at + 1] == 0xe1
            && let Some(tiff) = segment.strip_prefix(b"Exif\0\0")
        {
            return Some(tiff);
        }
        at += 2 + length;
    }
    None
}

// RIFF chunks after the WebP header, each padded to an even size; some writers keep `Exif\0\0` in `EXIF`.
fn webp_exif(bytes: &[u8]) -> Option<&[u8]> {
    let mut at = 12;
    while let Some(header) = bytes.get(at..at + 8) {
        let size = u32::from_le_bytes(header[4..].try_into().ok()?) as usize;
        let data = bytes.get(at + 8..(at + 8).checked_add(size)?)?;
        if &header[..4] == b"EXIF" {
            return Some(data.strip_prefix(b"Exif\0\0").unwrap_or(data));
        }
        at += 8 + size + size % 2;
    }
    None
}

#[cfg(test)]
mod tests {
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
    fn the_tiff_gives_its_orientation_text_and_thumbnail() {
        let tiff = tiff();
        let exif = Exif::new(&tiff).unwrap();
        assert_eq!(exif.orientation(), Some(6));
        assert_eq!(exif.text(8, 0x0110), Some("Cam"));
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
}
