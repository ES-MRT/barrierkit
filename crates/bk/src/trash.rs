//! The Trash: the freedesktop Trash spec 1.0 on Linux and `NSFileManager` on macOS
//! (docs/barrierkit/13-app.md#the-trash).

use std::ffi::OsStr;
use std::fs;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Component, Path, PathBuf};
use std::time::SystemTime;

use ctappearance::{file_path, local_time, xdg};

pub use crate::platform::trash::{trash_directory, trash_item};

pub(crate) const INFO: &str = ".trashinfo";

pub(crate) fn user() -> u32 {
    // SAFETY: getuid has no preconditions and cannot fail.
    unsafe { libc::getuid() }
}

/// `DeletionDate=` in local time, `YYYY-MM-DDThh:mm:ss`.
pub(crate) fn deletion_date(time: SystemTime) -> String {
    let Some(local) = local_time(time) else {
        return String::new();
    };
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
        local.tm_year + 1900,
        local.tm_mon + 1,
        local.tm_mday,
        local.tm_hour,
        local.tm_min,
        local.tm_sec
    )
}

// Dates of `deletion_date`'s fixed shape compare as text.
fn is_deletion_date(value: &str) -> bool {
    value.len() == 19
        && value.bytes().enumerate().all(|(at, byte)| match at {
            4 | 7 => byte == b'-',
            10 => byte == b'T',
            13 | 16 => byte == b':',
            _ => byte.is_ascii_digit(),
        })
}

// A relative `Path=` that climbs with `..` is refused, as the spec forbids it.
fn unescape(value: &str) -> Option<PathBuf> {
    let path = if value.starts_with('/') {
        file_path(&format!("file://{value}"))?
    } else {
        file_path(&format!("file:///{value}"))?
            .strip_prefix("/")
            .ok()?
            .to_path_buf()
    };
    (!path.components().any(|part| part == Component::ParentDir)).then_some(path)
}

fn info_value(contents: &str, key: &str) -> Option<String> {
    xdg::group(&xdg::key_file(contents), "Trash Info")?
        .get(key)
        .map(str::to_owned)
}

fn info_file(trashed: &Path) -> Option<PathBuf> {
    let files = trashed.parent()?;
    if files.file_name()? != "files" {
        return None;
    }
    let mut name = trashed.file_name()?.to_os_string();
    name.push(INFO);
    Some(files.parent()?.join("info").join(name))
}

// A regular file only: reading a FIFO planted as an info file would block the caller.
fn read_info(trashed: &Path) -> Option<String> {
    let info = info_file(trashed)?;
    fs::symlink_metadata(&info)
        .is_ok_and(|metadata| metadata.is_file())
        .then(|| fs::read_to_string(info).ok())
        .flatten()
}

/// Where an item of a trash's `files/` came from, read from its `.trashinfo`; a top directory's trash may only
/// name paths under it. None on macOS, which keeps no record.
pub fn original_path(trashed: &Path) -> Option<PathBuf> {
    let recorded = unescape(&info_value(&read_info(trashed)?, "Path")?)?;
    let trash = trashed.parent()?.parent()?;
    let base = trash.parent()?;
    let shared = base.file_name() == Some(OsStr::new(".Trash"));
    let own = trash
        .file_name()
        .is_some_and(|name| name.to_string_lossy().starts_with(".Trash-"));
    match (recorded.is_absolute(), shared) {
        (true, _) => (!shared && !own).then_some(recorded),
        (false, true) => Some(base.parent()?.join(recorded)),
        (false, false) => Some(base.join(recorded)),
    }
}

// A trash without info files, as macOS's, is left alone.
fn forget(trashed: &Path) -> io::Result<()> {
    match info_file(trashed).map(fs::remove_file) {
        Some(Err(error)) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Moves `trashed` back to `original`, making its folders; fails if `original` exists or lies on another volume.
pub fn put_back(trashed: &Path, original: &Path) -> io::Result<()> {
    if let Some(parent) = original.parent() {
        fs::create_dir_all(parent)?;
    }
    crate::platform::trash::rename_new(trashed, original)?;
    // The item is back; a stale `.trashinfo` without its file is skipped by readers.
    let _ = forget(trashed);
    Ok(())
}

// A disk mounted inside the trash is never emptied with it.
fn remove_item(path: &Path) -> io::Result<()> {
    let parent = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    remove_on_device(path, fs::metadata(parent)?.dev())
}

fn remove_on_device(path: &Path, device: u64) -> io::Result<()> {
    let item = fs::symlink_metadata(path)?;
    if !item.is_dir() {
        return fs::remove_file(path);
    }
    if item.dev() != device {
        return Err(io::ErrorKind::ResourceBusy.into());
    }
    let mut first_error = None;
    for entry in fs::read_dir(path)? {
        if let Err(error) = entry.and_then(|entry| remove_on_device(&entry.path(), device)) {
            first_error.get_or_insert(error);
        }
    }
    first_error.map_or_else(|| fs::remove_dir(path), Err)
}

/// Deletes every item of a trash folder it can, each before its `.trashinfo`, then the stale `directorysizes`;
/// the first error comes back once the rest are gone.
pub fn empty_trash(directory: &Path) -> io::Result<()> {
    let listed: Vec<PathBuf> = fs::read_dir(directory)?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<io::Result<_>>()?;
    let mut first_error = None;
    for path in listed {
        if let Err(error) = remove_item(&path).and_then(|()| forget(&path)) {
            first_error.get_or_insert(error);
        }
    }
    if let Some(trash) = directory
        .parent()
        .filter(|_| directory.file_name() == Some(OsStr::new("files")))
        && let Err(error) = fs::remove_file(trash.join("directorysizes"))
        && error.kind() != io::ErrorKind::NotFound
    {
        first_error.get_or_insert(error);
    }
    first_error.map_or(Ok(()), Err)
}

/// Deletes the items of a trash folder whose `DeletionDate=` is before `before`, as Finder's 30-day setting does;
/// an item without a readable date, or one that cannot be deleted, stays.
pub fn purge_trash(directory: &Path, before: SystemTime) {
    let cutoff = deletion_date(before);
    for trashed in fs::read_dir(directory)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
    {
        let expired = read_info(&trashed)
            .as_deref()
            .and_then(|contents| info_value(contents, "DeletionDate"))
            .is_some_and(|deleted| is_deletion_date(&deleted) && deleted < cutoff);
        if expired && remove_item(&trashed).is_ok() {
            let _ = forget(&trashed);
        }
    }
}

/// The home trash, then this user's trash on each volume mounted at `volumes` (`$topdir/.Trash/$uid` or
/// `$topdir/.Trash-$uid`): every folder Empty Trash empties.
pub fn trash_directories(volumes: &[PathBuf]) -> Vec<PathBuf> {
    let uid = user().to_string();
    let on_volumes = volumes.iter().flat_map(|top| {
        [
            top.join(".Trash").join(&uid).join("files"),
            top.join(format!(".Trash-{uid}")).join("files"),
        ]
    });
    trash_directory()
        .into_iter()
        .chain(on_volumes.filter(|files| files.is_dir()))
        .collect()
}

/// Whether a trash folder holds anything; Finder's own `.DS_Store` in `~/.Trash` does not count.
pub fn has_items(directory: &Path) -> bool {
    fs::read_dir(directory).is_ok_and(|mut entries| {
        entries.any(|entry| entry.is_ok_and(|entry| entry.file_name() != ".DS_Store"))
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("bk-trash-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir.canonicalize().unwrap()
    }

    fn trashed(trash: &Path, name: &str, path: &str, deleted: &str) -> PathBuf {
        fs::create_dir_all(trash.join("files")).unwrap();
        fs::create_dir_all(trash.join("info")).unwrap();
        fs::write(trash.join("files").join(name), "").unwrap();
        let info = format!("[Trash Info]\nPath={path}\nDeletionDate={deleted}\n");
        fs::write(trash.join("info").join(format!("{name}{INFO}")), info).unwrap();
        trash.join("files").join(name)
    }

    #[test]
    fn unescape_decodes_and_refuses_parent_dirs() {
        assert_eq!(
            unescape("/home/ana/Mis%20notas/a%C3%B1o%20100%25.txt").unwrap(),
            Path::new("/home/ana/Mis notas/año 100%.txt")
        );
        assert_eq!(
            unescape("photos/a%20b.png").unwrap(),
            Path::new("photos/a b.png")
        );
        assert_eq!(unescape("../etc/passwd"), None);
        assert_eq!(unescape("a/../../etc"), None);
    }

    #[test]
    fn info_values_come_only_from_the_trash_info_group() {
        let contents = "[Other]\nPath=/wrong\n[Trash Info]\nPath = /home/ana/a%20b\nDeletionDate=2004-08-31T22:32:08\n";
        assert_eq!(info_value(contents, "Path").unwrap(), "/home/ana/a%20b");
        assert_eq!(
            info_value(contents, "DeletionDate").unwrap(),
            "2004-08-31T22:32:08"
        );
        assert_eq!(info_value("[Trash Info]\nPathX=/a\n", "Path"), None);
    }

    #[test]
    fn deletion_date_has_the_spec_shape() {
        assert!(is_deletion_date(&deletion_date(SystemTime::UNIX_EPOCH)));
        assert!(!is_deletion_date("2004-08-31 22:32:08"));
    }

    #[test]
    fn original_path_resolves_relative_paths_from_the_top_directory() {
        let dir = scratch("top");
        let own = dir.join(".Trash-1000");
        let a = trashed(&own, "a", "docs/a", "");
        assert_eq!(original_path(&a).unwrap(), dir.join("docs/a"));
        let b = trashed(&dir.join(".Trash/1000"), "b", "b", "");
        assert_eq!(original_path(&b).unwrap(), dir.join("b"));
        let home = trashed(&dir.join("Trash"), "c", "/home/ana/c%20d", "");
        assert_eq!(original_path(&home).unwrap(), Path::new("/home/ana/c d"));
        trashed(&own, "a", "/etc/x", "");
        assert_eq!(original_path(&a), None);
        assert_eq!(original_path(&dir.join("plain")), None);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn put_back_refuses_a_taken_name_and_drops_the_info() {
        let dir = scratch("put-back");
        let item = trashed(&dir.join("Trash"), "nota.txt", "", "");
        let original = dir.join("docs/nota.txt");
        put_back(&item, &original).unwrap();
        assert!(original.exists());
        assert!(!dir.join("Trash/info/nota.txt.trashinfo").exists());
        let again = trashed(&dir.join("Trash"), "nota.txt", "", "");
        assert!(put_back(&again, &original).is_err());
        assert!(again.exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn trash_directories_finds_this_users_trash_on_each_volume() {
        let (a, b) = (scratch("volume-a"), scratch("volume-b"));
        let uid = user();
        fs::create_dir_all(a.join(format!(".Trash-{uid}/files"))).unwrap();
        fs::create_dir_all(b.join(format!(".Trash/{uid}/files"))).unwrap();
        let found = trash_directories(&[a.clone(), b.clone(), PathBuf::from("/nowhere")]);
        assert_eq!(
            found[found.len() - 2..],
            [
                a.join(format!(".Trash-{uid}/files")),
                b.join(format!(".Trash/{uid}/files"))
            ]
        );
        fs::remove_dir_all(a).unwrap();
        fs::remove_dir_all(b).unwrap();
    }

    #[test]
    fn empty_trash_removes_items_then_their_info_and_directorysizes() {
        let dir = scratch("empty");
        let trash = dir.join("Trash");
        trashed(&trash, "a", "/a", "");
        fs::create_dir_all(trash.join("files/folder/inner")).unwrap();
        fs::write(trash.join("info/folder.trashinfo"), "").unwrap();
        fs::write(trash.join("directorysizes"), "16384 15803468 folder\n").unwrap();
        assert!(has_items(&trash.join("files")));
        empty_trash(&trash.join("files")).unwrap();
        assert!(!has_items(&trash.join("files")));
        assert_eq!(fs::read_dir(trash.join("info")).unwrap().count(), 0);
        assert!(!trash.join("directorysizes").exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn removing_an_item_follows_no_symlink_and_keeps_a_folder_of_another_device() {
        let dir = scratch("remove");
        fs::create_dir_all(dir.join("outside")).unwrap();
        fs::write(dir.join("outside/kept"), "").unwrap();
        fs::create_dir_all(dir.join("item/inner")).unwrap();
        std::os::unix::fs::symlink(dir.join("outside"), dir.join("item/inner/link")).unwrap();
        let device = fs::metadata(&dir).unwrap().dev();
        let busy = remove_on_device(&dir.join("item"), device + 1).unwrap_err();
        assert_eq!(busy.kind(), io::ErrorKind::ResourceBusy);
        assert!(dir.join("item/inner/link").is_symlink());
        remove_item(&dir.join("item")).unwrap();
        assert!(!dir.join("item").exists());
        assert!(dir.join("outside/kept").exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn empty_trash_deletes_the_rest_when_one_item_cannot_go() {
        let dir = scratch("empty-stuck");
        let trash = dir.join("Trash");
        for name in ["a", "b", "c", "d"] {
            trashed(&trash, name, "/x", "");
        }
        // An info "file" that is a full folder cannot be removed, even by root.
        let info = trash.join("info/b.trashinfo");
        fs::remove_file(&info).unwrap();
        fs::create_dir_all(info.join("inner")).unwrap();
        assert!(empty_trash(&trash.join("files")).is_err());
        assert!(!has_items(&trash.join("files")));
        assert_eq!(fs::read_dir(trash.join("info")).unwrap().count(), 1);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn purge_trash_deletes_only_items_trashed_before_the_cutoff() {
        let dir = scratch("purge");
        let trash = dir.join("Trash");
        trashed(&trash, "old.txt", "/old.txt", "2026-09-01T10:00:00");
        trashed(&trash, "new.txt", "/new.txt", "2999-11-20T10:00:00");
        trashed(&trash, "odd.txt", "/odd.txt", "yesterday");
        fs::write(trash.join("files/bare.txt"), "").unwrap();
        let cutoff = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_800_000_000);
        purge_trash(&trash.join("files"), cutoff);
        let mut left: Vec<_> = fs::read_dir(trash.join("files"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        left.sort();
        assert_eq!(left, ["bare.txt", "new.txt", "odd.txt"]);
        assert!(!trash.join("info/old.txt.trashinfo").exists());
        fs::remove_dir_all(dir).unwrap();
    }
}
