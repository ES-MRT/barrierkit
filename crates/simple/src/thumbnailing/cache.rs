//! The freedesktop Thumbnail Managing Standard's cache: flavors, file names and the `Thumb::` keys
//! (<https://specifications.freedesktop.org/thumbnail-spec/latest/>).

use std::path::{Path, PathBuf};

use md5::{Digest, Md5};

use crate::thumbnailing::png::{SIGNATURE, chunk, encode};

const FLAVORS: [(&str, u32); 4] = [
    ("normal", 128),
    ("large", 256),
    ("x-large", 512),
    ("xx-large", 1024),
];

/// The flavor dir and its pixels for a request of `pixels`: the smallest that covers it, else the largest.
pub fn flavor(pixels: u32) -> (&'static str, u32) {
    FLAVORS
        .into_iter()
        .find(|(_, size)| *size >= pixels)
        .unwrap_or(FLAVORS[FLAVORS.len() - 1])
}

/// The file name the spec gives `uri`'s thumbnail in every flavor and in `fail/`: the MD5 of the URI.
pub fn name(uri: &str) -> String {
    let hex: String = Md5::digest(uri.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    format!("{hex}.png")
}

/// The files that may hold `uri`'s thumbnail under the cache dir, from the flavor that covers `pixels` up.
pub fn candidates(cache: &Path, uri: &str, pixels: u32) -> Vec<PathBuf> {
    let name = name(uri);
    let first = flavor(pixels).1;
    FLAVORS
        .iter()
        .filter(|(_, size)| *size >= first)
        .map(|(flavor, _)| cache.join("thumbnails").join(flavor).join(&name))
        .collect()
}

/// Whether a cached thumbnail, or a failure record, stands for `uri` as last modified at `mtime` (seconds since
/// the epoch): the spec's `Thumb::URI` and `Thumb::MTime` must both match, else it is stale.
pub fn is_current(png: &[u8], uri: &str, mtime: &str) -> bool {
    text(png, "Thumb::URI") == Some(uri) && text(png, "Thumb::MTime") == Some(mtime)
}

// The text of the PNG `tEXt` chunk `key`, where the spec keeps `Thumb::URI` and `Thumb::MTime`.
fn text<'a>(png: &'a [u8], key: &str) -> Option<&'a str> {
    let mut rest = png.strip_prefix(SIGNATURE)?;
    while rest.len() >= 12 {
        let length = u32::from_be_bytes(rest[..4].try_into().ok()?) as usize;
        let data = rest.get(8..8 + length)?;
        if &rest[4..8] == b"tEXt"
            && let Some(value) = data
                .strip_prefix(key.as_bytes())
                .and_then(|after| after.strip_prefix(b"\0"))
        {
            return std::str::from_utf8(value).ok();
        }
        rest = rest.get(12 + length..)?;
    }
    None
}

/// `png` with `Thumb::URI` and `Thumb::MTime` as `tEXt` chunks right after its header; None if it is no PNG.
pub fn with_keys(png: &[u8], uri: &str, mtime: &str) -> Option<Vec<u8>> {
    // The signature and the IHDR chunk, which must come first (PNG spec, 5.6).
    let header = SIGNATURE.len() + 25;
    if png.get(12..16) != Some(b"IHDR") || !png.starts_with(SIGNATURE) || png.len() < header {
        return None;
    }
    Some(
        [
            &png[..header],
            &chunk(b"tEXt", &[b"Thumb::URI\0", uri.as_bytes()].concat()),
            &chunk(b"tEXt", &[b"Thumb::MTime\0", mtime.as_bytes()].concat()),
            &png[header..],
        ]
        .concat(),
    )
}

/// The spec's failure record for `uri`: a 1×1 transparent PNG with its keys, kept under `fail/<app>-<version>/`.
pub fn failure(uri: &str, mtime: &str) -> Vec<u8> {
    let png = encode(1, 1, 6, &[0; 5]);
    with_keys(&png, uri, mtime).unwrap_or(png)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_the_md5_of_the_uri_as_the_spec_shows() {
        // The spec's own example, "Thumbnail Saving".
        assert_eq!(
            name("file:///home/jens/photos/me.png"),
            "c6ee772d9e49320e97ec29a7eb5b1697.png"
        );
    }

    #[test]
    fn candidates_start_at_the_flavor_that_covers_the_pixels() {
        let files = candidates(Path::new("/c"), "file:///home/a/b.png", 200);
        let name = name("file:///home/a/b.png");
        assert_eq!(files.len(), 3);
        assert_eq!(files[0], Path::new("/c/thumbnails/large").join(&name));
        assert_eq!(files[2], Path::new("/c/thumbnails/xx-large").join(&name));
        assert_eq!(candidates(Path::new("/c"), "x", 4096).len(), 1);
        assert_eq!(flavor(1), ("normal", 128));
        assert_eq!(flavor(129), ("large", 256));
        assert_eq!(flavor(5000), ("xx-large", 1024));
    }

    #[test]
    fn text_reads_a_text_chunk_and_skips_the_others() {
        let png = [
            SIGNATURE,
            &chunk(b"IHDR", &[0; 13]),
            &chunk(b"tEXt", b"Thumb::URI\0file:///a"),
            &chunk(b"tEXt", b"Thumb::MTime\x001700000000"),
            &chunk(b"IEND", &[]),
        ]
        .concat();
        assert_eq!(text(&png, "Thumb::MTime"), Some("1700000000"));
        assert_eq!(text(&png, "Thumb::URI"), Some("file:///a"));
        assert_eq!(text(&png, "Thumb::Size"), None);
        assert_eq!(text(b"not a png", "Thumb::URI"), None);
    }

    #[test]
    fn the_cache_is_current_only_for_the_same_uri_and_mtime() {
        let png = [SIGNATURE, &chunk(b"IHDR", &[0; 13]), &chunk(b"IEND", &[])].concat();
        let keyed = with_keys(&png, "file:///a", "17").unwrap();
        assert_eq!(&keyed[12..16], b"IHDR");
        assert!(is_current(&keyed, "file:///a", "17"));
        assert!(!is_current(&keyed, "file:///a", "18"));
        assert!(!is_current(&keyed, "file:///b", "17"));
        assert!(!is_current(&png, "file:///a", "17"));
        assert_eq!(with_keys(b"not a png", "file:///a", "17"), None);
        let failed = failure("file:///a", "17");
        assert_eq!(&failed[12..16], b"IHDR");
        assert!(is_current(&failed, "file:///a", "17"));
    }
}
