//! The freedesktop Thumbnail Managing Standard's cache: flavors, file names and the `Thumb::` keys
//! (<https://specifications.freedesktop.org/thumbnail-spec/latest/>).

use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use ctappearance::{file_path, replace_file};
use md5::{Digest, Md5};

use crate::thumbnailing::png::{SIGNATURE, chunk, encode};
use crate::thumbnailing::sandbox::MAX_OUTPUT;

/// The dir under `thumbnails/fail/` where this crate records the files it could not thumbnail.
pub const FAIL_DIR: &str = concat!("bk-thumbnailer-", env!("CARGO_PKG_VERSION"));
const KEYS: [&[u8]; 2] = [b"Thumb::URI\0", b"Thumb::MTime\0"];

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

// Each chunk after the signature, whole, with its kind and data; it stops at the first broken one.
fn chunks(png: &[u8]) -> impl Iterator<Item = (&[u8], &[u8], &[u8])> {
    let mut rest = png.strip_prefix(SIGNATURE).unwrap_or_default();
    std::iter::from_fn(move || {
        let length = u32::from_be_bytes(rest.get(..4)?.try_into().ok()?) as usize;
        let whole = rest.get(..length.checked_add(12)?)?;
        rest = &rest[whole.len()..];
        Some((&whole[4..8], &whole[8..8 + length], whole))
    })
}

// The text of the PNG `tEXt` chunk `key`, where the spec keeps `Thumb::URI` and `Thumb::MTime`.
fn text<'a>(png: &'a [u8], key: &str) -> Option<&'a str> {
    chunks(png).find_map(|(kind, data, _)| {
        let value = data.strip_prefix(key.as_bytes())?.strip_prefix(b"\0")?;
        (kind == b"tEXt").then(|| std::str::from_utf8(value).ok())?
    })
}

/// `png` with `Thumb::URI` and `Thumb::MTime` as `tEXt` chunks right after its header, in place of the ones it
/// had; None if it is no PNG.
pub fn with_keys(png: &[u8], uri: &str, mtime: &str) -> Option<Vec<u8>> {
    // The signature and the IHDR chunk, which must come first (PNG spec, 5.6).
    let header = SIGNATURE.len() + 25;
    if png.get(12..16) != Some(b"IHDR") || !png.starts_with(SIGNATURE) || png.len() < header {
        return None;
    }
    let others = chunks(png).skip(1).filter(|(kind, data, _)| {
        *kind != b"tEXt" || !KEYS.iter().any(|key| data.starts_with(key))
    });
    Some(
        [
            png[..header].to_vec(),
            chunk(b"tEXt", &[KEYS[0], uri.as_bytes()].concat()),
            chunk(b"tEXt", &[KEYS[1], mtime.as_bytes()].concat()),
        ]
        .into_iter()
        .chain(others.map(|(_, _, whole)| whole.to_vec()))
        .collect::<Vec<_>>()
        .concat(),
    )
}

/// The spec's failure record for `uri`: a 1×1 transparent PNG with its keys, kept under `fail/<app>-<version>/`.
pub fn failure(uri: &str, mtime: &str) -> Vec<u8> {
    let png = encode(1, 1, 6, &[0; 5]);
    with_keys(&png, uri, mtime).unwrap_or(png)
}

/// `path`'s modification time in whole seconds since the epoch, as `Thumb::MTime` holds it.
pub fn mtime(path: &Path) -> Option<String> {
    let modified = fs::metadata(path).ok()?.modified().ok()?;
    let seconds = modified
        .duration_since(SystemTime::UNIX_EPOCH)
        .ok()?
        .as_secs();
    Some(seconds.to_string())
}

/// Writes `png` as `uri`'s thumbnail in the flavor that covers `pixels`, with its keys: dirs 0700, the file 0600,
/// renamed into place whole. Its path; `InvalidData` if it is no PNG.
pub fn write(cache: &Path, uri: &str, mtime: &str, pixels: u32, png: &[u8]) -> io::Result<PathBuf> {
    let file = thumbnails(cache).join(flavor(pixels).0).join(name(uri));
    let png = with_keys(png, uri, mtime).ok_or(io::ErrorKind::InvalidData)?;
    replace_file(&file, &png, 0o600)?;
    Ok(file)
}

/// Records that this crate failed to thumbnail `uri` as modified at `mtime`, so it is not tried again until it
/// changes.
pub fn write_failure(cache: &Path, uri: &str, mtime: &str) -> io::Result<()> {
    let file = thumbnails(cache)
        .join("fail")
        .join(FAIL_DIR)
        .join(name(uri));
    replace_file(&file, &failure(uri, mtime), 0o600)
}

/// The current thumbnail of `uri` as modified at `mtime` that covers `pixels`, if the cache holds one.
pub fn current(cache: &Path, uri: &str, mtime: &str, pixels: u32) -> Option<PathBuf> {
    candidates(cache, uri, pixels)
        .into_iter()
        .find(|file| read(file).is_some_and(|png| is_current(&png, uri, mtime)))
}

/// Whether any app's failure record stands for `uri` as modified at `mtime`.
pub fn failed(cache: &Path, uri: &str, mtime: &str) -> bool {
    let name = name(uri);
    fail_dirs(cache)
        .iter()
        .any(|dir| read(&dir.join(&name)).is_some_and(|png| is_current(&png, uri, mtime)))
}

/// Cache1's `Copy`: `from`'s thumbnails in every flavor become `to`'s, their `Thumb::URI` rewritten.
pub fn copy(cache: &Path, from: &str, to: &str) {
    for dir in flavor_dirs(cache) {
        let Some(png) = read(&dir.join(name(from))) else {
            continue;
        };
        if let Some(png) = text(&png, "Thumb::MTime").and_then(|mtime| with_keys(&png, to, mtime)) {
            let _ = replace_file(&dir.join(name(to)), &png, 0o600);
        }
    }
}

/// Cache1's `Move`: [`copy`], then [`delete`] of `from`.
pub fn rename(cache: &Path, from: &str, to: &str) {
    copy(cache, from, to);
    delete(cache, from);
}

/// Cache1's `Delete`: `uri`'s thumbnails in every flavor and its failure records.
pub fn delete(cache: &Path, uri: &str) {
    let name = name(uri);
    for dir in flavor_dirs(cache).into_iter().chain(fail_dirs(cache)) {
        let _ = fs::remove_file(dir.join(&name));
    }
}

/// Cache1's `Cleanup`: of the thumbnails and failure records under `base_uris` (all when empty), deletes those
/// with no `Thumb::URI`, those whose local file is gone and, given `unused_since`, those not read since then.
pub fn cleanup(cache: &Path, base_uris: &[String], unused_since: Option<SystemTime>) {
    let files = flavor_dirs(cache)
        .into_iter()
        .chain(fail_dirs(cache))
        .filter_map(|dir| fs::read_dir(dir).ok())
        .flatten()
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()));
    for entry in files {
        let path = entry.path();
        let png = read(&path).unwrap_or_default();
        let uri = text(&png, "Thumb::URI");
        let under_base = |uri: &str| {
            base_uris.is_empty() || base_uris.iter().any(|base| uri.starts_with(base.as_str()))
        };
        let gone =
            |uri: &str| file_path(uri).is_some_and(|file| fs::symlink_metadata(file).is_err());
        let unused = || {
            let read = entry.metadata().and_then(|metadata| metadata.accessed());
            unused_since.is_some_and(|since| read.is_ok_and(|read| read < since))
        };
        let stale = match uri {
            None => true,
            Some(uri) => under_base(uri) && (gone(uri) || unused()),
        };
        if stale {
            let _ = fs::remove_file(path);
        }
    }
}

fn thumbnails(cache: &Path) -> PathBuf {
    cache.join("thumbnails")
}

fn flavor_dirs(cache: &Path) -> Vec<PathBuf> {
    FLAVORS
        .iter()
        .map(|(flavor, _)| thumbnails(cache).join(flavor))
        .collect()
}

fn fail_dirs(cache: &Path) -> Vec<PathBuf> {
    fs::read_dir(thumbnails(cache).join("fail"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|app| app.path())
        .collect()
}

// Any app writes the cache: a file past MAX_OUTPUT is no thumbnail, and a symlink or FIFO is not followed.
fn read(file: &Path) -> Option<Vec<u8>> {
    if !fs::symlink_metadata(file).ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    fs::File::open(file)
        .ok()?
        .take(MAX_OUTPUT + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    (bytes.len() as u64 <= MAX_OUTPUT).then_some(bytes)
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
        let moved = with_keys(&keyed, "file:///b", "17").unwrap();
        assert!(is_current(&moved, "file:///b", "17"));
        assert_eq!(moved.len(), keyed.len());
    }

    #[test]
    fn copy_move_delete_and_cleanup_keep_the_keys_and_the_files_right() {
        let cache = std::env::temp_dir().join(format!("bk-cache-{}", std::process::id()));
        let png = [SIGNATURE, &chunk(b"IHDR", &[0; 13]), &chunk(b"IEND", &[])].concat();
        let here = cache.join("here");
        fs::create_dir_all(&here).unwrap();
        let (kept, gone) = (ctappearance::file_uri(&here), "file:///nowhere/gone.png");
        write(&cache, &kept, "1", 100, &png).unwrap();
        write(&cache, gone, "1", 300, &png).unwrap();
        write_failure(&cache, "file:///a", "1").unwrap();
        assert!(current(&cache, &kept, "1", 100).is_some());
        assert!(current(&cache, &kept, "2", 100).is_none());
        assert!(current(&cache, &kept, "1", 200).is_none());
        assert!(failed(&cache, "file:///a", "1"));
        copy(&cache, &kept, "file:///copy");
        assert!(current(&cache, "file:///copy", "1", 100).is_some());
        rename(&cache, "file:///copy", "file:///moved");
        assert!(current(&cache, "file:///copy", "1", 100).is_none());
        assert!(current(&cache, "file:///moved", "1", 100).is_some());
        delete(&cache, "file:///a");
        assert!(!failed(&cache, "file:///a", "1"));
        cleanup(&cache, &["file:///nowhere/".to_owned()], None);
        assert!(current(&cache, gone, "1", 300).is_none());
        assert!(current(&cache, "file:///moved", "1", 100).is_some());
        cleanup(
            &cache,
            &[],
            Some(SystemTime::now() + std::time::Duration::from_secs(60)),
        );
        assert!(current(&cache, &kept, "1", 100).is_none());
        fs::remove_dir_all(cache).unwrap();
    }
}
