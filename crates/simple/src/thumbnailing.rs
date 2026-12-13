//! Thumbnails as QuickLookThumbnailing makes them, the freedesktop way: a renderer per format (PDF first, written
//! from scratch), the Thumbnail Managing Standard's cache names and keys, and a `.thumbnailer` program
//! (docs/barrierkit/15-backdrops-and-media.md#thumbnails).

pub mod cache;
pub mod pdf;
mod png;
pub mod sandbox;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("not a PDF")]
    NotPdf,
    #[error("the PDF is encrypted")]
    Encrypted,
    #[error("the file is damaged")]
    Damaged,
    #[error("no such page")]
    NoPage,
    #[error("the file passes the {0} limit")]
    Limit(&'static str),
}

/// An opaque white PNG `width` × `height` pixels: a blank page of those proportions, for a thumbnail drawn on it.
pub fn blank_page(width: u32, height: u32) -> Vec<u8> {
    // Each scanline: filter type 0, then its RGB pixels.
    let row = [&[0u8][..], &vec![255; 3 * width as usize]].concat();
    png::encode(width, height, 2, &row.repeat(height as usize))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blank_page_has_its_size() {
        let png = blank_page(3, 4);
        assert_eq!(&png[12..16], b"IHDR");
        assert_eq!(
            (&png[16..20], &png[20..24]),
            (&[0, 0, 0, 3][..], &[0, 0, 0, 4][..])
        );
    }
}
