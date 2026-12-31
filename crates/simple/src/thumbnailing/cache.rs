//! The freedesktop Thumbnail Managing Standard's cache: flavors, file names and the `Thumb::` keys
//! (<https://specifications.freedesktop.org/thumbnail-spec/latest/>).

use std::fs;
use std::io::{self, Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;

use ctappearance::file_path;
use md5::{Digest, Md5};

use crate::thumbnailing::png::{SIGNATURE, chunk, chunks, encode};
use crate::thumbnailing::sandbox::MAX_OUTPUT;

/// The dir under `thumbnails/fail/` where this crate records the files it could not thumbnail.
pub const FAIL_DIR: &str = concat!("bk-thumbnailer-", env!("CARGO_PKG_VERSION"));
const KEYS: [&str; 2] = ["Thumb::URI", "Thumb::MTime"];
const HEAD: u64 = 4096;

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
        let key = data.split(|byte| *byte == 0).next().unwrap_or_default();
        *kind != b"tEXt" || !KEYS.iter().any(|ours| ours.as_bytes() == key)
    });
    Some(
        [
            png[..header].to_vec(),
            chunk(b"tEXt", format!("{}\0{uri}", KEYS[0]).as_bytes()),
            chunk(b"tEXt", format!("{}\0{mtime}", KEYS[1]).as_bytes()),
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
    save(&file, &png)?;
    Ok(file)
}

// Renamed into place whole but not synced, as gnome-desktop does: a crash may lose a thumbnail, which is made again.
fn save(file: &Path, png: &[u8]) -> io::Result<()> {
    static SAVED: AtomicU64 = AtomicU64::new(0);
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(file.parent().ok_or(io::ErrorKind::InvalidInput)?)?;
    let saved = SAVED.fetch_add(1, Ordering::Relaxed);
    let temporary = file.with_extension(format!("{}-{saved}.tmp", std::process::id()));
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temporary)
        .and_then(|mut new| new.write_all(png))
        .and_then(|()| fs::rename(&temporary, file))
        .inspect_err(|_| {
            let _ = fs::remove_file(&temporary);
        })
}

/// Records that this crate failed to thumbnail `uri` as modified at `mtime`, so it is not tried again until it
/// changes.
pub fn write_failure(cache: &Path, uri: &str, mtime: &str) -> io::Result<()> {
    save(&failure_file(cache, uri), &failure(uri, mtime))
}

/// The current thumbnail of `uri` as modified at `mtime` that covers `pixels`, if the cache holds one.
pub fn current(cache: &Path, uri: &str, mtime: &str, pixels: u32) -> Option<PathBuf> {
    candidates(cache, uri, pixels)
        .into_iter()
        .find(|file| stands_for(file, uri, mtime))
}

// Whether the cached `file` is `uri`'s as modified at `mtime` and, when it says a size, of that size: a copy may keep
// the time of the file it replaces. The writers put the keys before the pixels, so those are read only without them.
fn stands_for(file: &Path, uri: &str, mtime: &str) -> bool {
    let keyed = |png: &Vec<u8>| KEYS.iter().all(|key| text(png, key).is_some());
    let Some(png) = read(file, HEAD)
        .filter(keyed)
        .or_else(|| read(file, MAX_OUTPUT))
    else {
        return false;
    };
    let same_size = || match text(&png, "Thumb::Size") {
        Some(size) => file_path(uri)
            .and_then(|file| file.metadata().ok())
            .is_none_or(|file| file.len().to_string() == size),
        None => true,
    };
    is_current(&png, uri, mtime) && same_size()
}

/// Whether this version of the crate recorded that it failed to thumbnail `uri` as modified at `mtime`. Another
/// program's record says nothing about this one, and a new version tries again.
pub fn failed(cache: &Path, uri: &str, mtime: &str) -> bool {
    stands_for(&failure_file(cache, uri), uri, mtime)
}

fn failure_file(cache: &Path, uri: &str) -> PathBuf {
    thumbnails(cache)
        .join("fail")
        .join(FAIL_DIR)
        .join(name(uri))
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
        // Asked before the read below, which moves it under `relatime`.
        let accessed = entry.metadata().and_then(|metadata| metadata.accessed());
        let png = read(&path, MAX_OUTPUT).unwrap_or_default();
        let uri = text(&png, "Thumb::URI");
        let under_base = |uri: &str| {
            base_uris.is_empty() || base_uris.iter().any(|base| uri.starts_with(base.as_str()))
        };
        let gone =
            |uri: &str| file_path(uri).is_some_and(|file| fs::symlink_metadata(file).is_err());
        let unused = unused_since
            .zip(accessed.ok())
            .is_some_and(|(since, read)| read < since);
        let stale = match uri {
            None => true,
            Some(uri) => under_base(uri) && (gone(uri) || unused),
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

// The first `limit` bytes. Any app writes the cache: a file past MAX_OUTPUT is no thumbnail, and a symlink or FIFO is
// not followed.
fn read(file: &Path, limit: u64) -> Option<Vec<u8>> {
    fs::symlink_metadata(file)
        .ok()
        .filter(|metadata| metadata.is_file() && metadata.len() <= MAX_OUTPUT)?;
    let mut bytes = Vec::new();
    fs::File::open(file)
        .ok()?
        .take(limit)
        .read_to_end(&mut bytes)
        .ok()?;
    Some(bytes)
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
    fn a_thumbnail_of_another_size_and_the_failure_of_another_program_do_not_count() {
        let cache = std::env::temp_dir().join(format!("bk-cache-size-{}", std::process::id()));
        fs::create_dir_all(&cache).unwrap();
        let picture = cache.join("picture");
        fs::write(&picture, b"four").unwrap();
        let uri = ctappearance::file_uri(&picture);
        let sized = |size: &str| {
            let header = SIGNATURE.len() + 25;
            let png = encode(1, 1, 6, &[0; 5]);
            let key = chunk(b"tEXt", format!("Thumb::Size\0{size}").as_bytes());
            [&png[..header], &key, &png[header..]].concat()
        };
        write(&cache, &uri, "1", 128, &sized("4")).unwrap();
        assert!(current(&cache, &uri, "1", 128).is_some());
        write(&cache, &uri, "1", 128, &sized("5")).unwrap();
        assert!(current(&cache, &uri, "1", 128).is_none());
        let other = cache.join("thumbnails/fail/other-1.0").join(name(&uri));
        save(&other, &failure(&uri, "1")).unwrap();
        assert!(!failed(&cache, &uri, "1"));
        write_failure(&cache, &uri, "1").unwrap();
        assert!(failed(&cache, &uri, "1"));
        fs::remove_dir_all(cache).unwrap();
    }

    #[test]
    fn keys_after_the_pixels_are_found_too() {
        let cache = std::env::temp_dir().join(format!("bk-cache-keys-{}", std::process::id()));
        let keyed = failure("file:///a", "1");
        let header = SIGNATURE.len() + 25;
        let whole = chunks(&keyed)
            .map(|(_, _, whole)| whole.len())
            .collect::<Vec<_>>();
        let keys = header..header + whole[1] + whole[2];
        let pixels = chunk(b"IDAT", &[0; 2 * HEAD as usize]);
        let png = [
            &keyed[..header],
            &pixels,
            &keyed[keys],
            &chunk(b"IEND", &[]),
        ]
        .concat();
        save(&candidates(&cache, "file:///a", 128)[0], &png).unwrap();
        assert!(current(&cache, "file:///a", "1", 128).is_some());
        fs::remove_dir_all(cache).unwrap();
    }

    #[test]
    fn cleanup_deletes_what_is_gone_or_unused() {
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
        cleanup(&cache, &["file:///nowhere/".to_owned()], None);
        assert!(current(&cache, gone, "1", 300).is_none());
        assert!(current(&cache, &kept, "1", 100).is_some());
        let hours_ago = |hours| SystemTime::now() - std::time::Duration::from_hours(hours);
        let file = candidates(&cache, &kept, 100).remove(0);
        fs::File::open(&file)
            .and_then(|file| file.set_times(fs::FileTimes::new().set_accessed(hours_ago(48))))
            .unwrap();
        cleanup(&cache, &[], Some(hours_ago(72)));
        assert!(file.exists());
        fs::File::open(&file)
            .and_then(|file| file.set_times(fs::FileTimes::new().set_accessed(hours_ago(48))))
            .unwrap();
        cleanup(&cache, &[], Some(hours_ago(24)));
        assert!(!file.exists());
        fs::remove_dir_all(cache).unwrap();
    }
}
