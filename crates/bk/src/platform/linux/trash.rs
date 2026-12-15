use std::ffi::CString;
use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{self, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{DirBuilderExt, MetadataExt};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use ctappearance::{file_uri, xdg};

use crate::trash::{INFO, deletion_date, owned_dir, user};

const STICKY: u32 = 0o1000;

/// Moves `path` into its freedesktop trash and returns where it lies under `files/`.
pub fn trash_item(path: &Path) -> io::Result<PathBuf> {
    let data = xdg::data_home().ok_or(io::ErrorKind::NotFound)?;
    put(path, &data.join("Trash"))
}

pub fn trash_directory() -> Option<PathBuf> {
    Some(xdg::data_home()?.join("Trash/files"))
}

/// `rename(2)` that fails with `AlreadyExists` instead of replacing `to`.
pub(crate) fn rename_new(from: &Path, to: &Path) -> io::Result<()> {
    let from_c = CString::new(from.as_os_str().as_bytes())?;
    let to_c = CString::new(to.as_os_str().as_bytes())?;
    // SAFETY: both paths are NUL-terminated and outlive the call; AT_FDCWD resolves relative ones.
    let renamed = unsafe {
        libc::renameat2(
            libc::AT_FDCWD,
            from_c.as_ptr(),
            libc::AT_FDCWD,
            to_c.as_ptr(),
            libc::RENAME_NOREPLACE,
        )
    };
    match renamed {
        0 => Ok(()),
        _ => match io::Error::last_os_error() {
            // NFS and some FUSE file systems lack RENAME_NOREPLACE (rename(2), EINVAL).
            error
                if error.raw_os_error() == Some(libc::EINVAL) && to.symlink_metadata().is_err() =>
            {
                fs::rename(from, to)
            }
            error => Err(error),
        },
    }
}

// `Path=` of a `.trashinfo`: the path's bytes URL-escaped, `/` kept.
fn info(path: &Path, deleted: &str) -> String {
    let escaped = &file_uri(path)["file://".len()..];
    format!("[Trash Info]\nPath={escaped}\nDeletionDate={deleted}\n")
}

// Finder's numbering of a taken name, before the extension: "name 2.txt", "folder 2".
fn numbered(name: &str, is_dir: bool, n: u32) -> String {
    match name.rfind('.') {
        Some(dot) if !is_dir && dot > 0 && dot + 1 < name.len() && !name[dot..].contains(' ') => {
            format!("{} {n}{}", &name[..dot], &name[dot..])
        }
        _ => format!("{name} {n}"),
    }
}

// The trash must be a real directory of this user, not a symlink another user planted.
fn prepare(trash: &Path) -> io::Result<()> {
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(trash)?;
    if !owned_dir(trash) {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    ["files", "info"].iter().try_for_each(|dir| {
        match DirBuilder::new().mode(0o700).create(trash.join(dir)) {
            Err(error) if error.kind() != io::ErrorKind::AlreadyExists => Err(error),
            _ => Ok(()),
        }
    })
}

// `$top/.Trash/$uid` only when `.Trash` is a sticky directory, not a symlink, as the spec requires.
fn shared_trash(top: &Path) -> Option<PathBuf> {
    let shared = top.join(".Trash");
    fs::symlink_metadata(&shared)
        .is_ok_and(|metadata| metadata.is_dir() && metadata.mode() & STICKY != 0)
        .then(|| shared.join(user().to_string()))
}

fn own_trash(top: &Path) -> PathBuf {
    top.join(format!(".Trash-{}", user()))
}

fn volume_trash(top: &Path) -> io::Result<PathBuf> {
    if let Some(mine) = shared_trash(top)
        && prepare(&mine).is_ok()
    {
        return Ok(mine);
    }
    let own = own_trash(top);
    prepare(&own)?;
    Ok(own)
}

/// The `files/` of this user's trashes on the volume mounted at `top`, `$top/.Trash/$uid` then `$top/.Trash-$uid`.
pub(crate) fn volume_trashes(top: &Path) -> Vec<PathBuf> {
    shared_trash(top)
        .into_iter()
        .chain([own_trash(top)])
        .map(|trash| (trash.join("files"), trash))
        .filter(|(files, trash)| owned_dir(trash) && owned_dir(files))
        .map(|(files, _)| files)
        .collect()
}

// The home trash on the home device, which records absolute paths; else the volume's, which records them from its top.
fn trash_for(path: &Path, home_trash: &Path) -> io::Result<(PathBuf, PathBuf)> {
    let device = fs::symlink_metadata(path)?.dev();
    let home_device = home_trash
        .ancestors()
        .find_map(|dir| fs::metadata(dir).ok())
        .map(|metadata| metadata.dev());
    if home_device == Some(device) {
        prepare(home_trash)?;
        return Ok((home_trash.to_path_buf(), path.to_path_buf()));
    }
    let parent = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    let top = parent
        .ancestors()
        .take_while(|dir| fs::metadata(dir).is_ok_and(|metadata| metadata.dev() == device))
        .last()
        .ok_or(io::ErrorKind::InvalidInput)?;
    let recorded = path
        .strip_prefix(top)
        .map_err(|_| io::ErrorKind::InvalidInput)?
        .to_path_buf();
    Ok((volume_trash(top)?, recorded))
}

fn put(path: &Path, home_trash: &Path) -> io::Result<PathBuf> {
    let file_name = path.file_name().ok_or(io::ErrorKind::InvalidInput)?;
    let parent = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    let path = fs::canonicalize(parent)?.join(file_name);
    let is_dir = fs::symlink_metadata(&path)?.is_dir();
    let (trash, recorded) = trash_for(&path, home_trash)?;
    let entry = info(&recorded, &deletion_date(SystemTime::now()));
    let mut n = 1;
    loop {
        let name = match n {
            1 => file_name.to_os_string(),
            _ => numbered(&file_name.to_string_lossy(), is_dir, n).into(),
        };
        n += 1;
        let target = trash.join("files").join(&name);
        if fs::symlink_metadata(&target).is_ok() {
            continue;
        }
        let mut info_name = name;
        info_name.push(INFO);
        let info_file = trash.join("info").join(info_name);
        // The info file is claimed first with O_EXCL, so two trashers never pick the same name.
        let mut file = match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&info_file)
        {
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            file => file?,
        };
        let moved = file
            .write_all(entry.as_bytes())
            .and_then(|()| rename_new(&path, &target));
        return match moved {
            Ok(()) => Ok(target),
            Err(error) => {
                let _ = fs::remove_file(&info_file);
                Err(error)
            }
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trash::tests::scratch;
    use crate::trash::{original_path, put_back};

    #[test]
    fn info_escapes_the_path_and_keeps_its_slashes() {
        assert_eq!(
            info(
                Path::new("/home/ana/Mis notas/año 100%.txt"),
                "2026-11-27T10:00:00"
            ),
            "[Trash Info]\nPath=/home/ana/Mis%20notas/a%C3%B1o%20100%25.txt\nDeletionDate=2026-11-27T10:00:00\n"
        );
    }

    #[test]
    fn numbered_counts_before_the_extension_of_files_only() {
        assert_eq!(numbered("nota.txt", false, 2), "nota 2.txt");
        assert_eq!(numbered("mi.carpeta", true, 3), "mi.carpeta 3");
        assert_eq!(numbered(".oculto", false, 2), ".oculto 2");
        assert_eq!(numbered("a.b c", false, 2), "a.b c 2");
    }

    #[test]
    fn put_records_the_path_numbers_clashes_and_puts_back() {
        let dir = scratch("put");
        let trash = dir.join("data/Trash");
        fs::write(dir.join("nota.txt"), "one").unwrap();
        let first = put(&dir.join("nota.txt"), &trash).unwrap();
        fs::write(dir.join("nota.txt"), "two").unwrap();
        let second = put(&dir.join("nota.txt"), &trash).unwrap();
        assert_eq!(first, trash.join("files/nota.txt"));
        assert_eq!(second, trash.join("files/nota 2.txt"));
        assert!(!dir.join("nota.txt").exists());
        let original = original_path(&second).unwrap();
        assert_eq!(original, dir.join("nota.txt"));

        put_back(&second, &original).unwrap();
        assert_eq!(fs::read_to_string(&original).unwrap(), "two");
        assert!(!trash.join("info/nota 2.txt.trashinfo").exists());
        assert!(put_back(&first, &original).is_err());
        assert_eq!(fs::read_to_string(&original).unwrap(), "two");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn volume_trashes_take_dot_trash_only_when_sticky_then_dot_trash_uid() {
        use std::os::unix::fs::PermissionsExt;
        let (top, uid) = (scratch("volumes"), user());
        let (shared, own) = (top.join(format!(".Trash/{uid}")), own_trash(&top));
        fs::create_dir_all(shared.join("files")).unwrap();
        fs::create_dir_all(own.join("files")).unwrap();
        assert_eq!(volume_trashes(&top), [own.join("files")]);
        fs::set_permissions(top.join(".Trash"), fs::Permissions::from_mode(0o1777)).unwrap();
        assert_eq!(
            volume_trashes(&top),
            [shared.join("files"), own.join("files")]
        );
        assert!(volume_trashes(Path::new("/nowhere")).is_empty());
        fs::remove_dir_all(top).unwrap();
    }

    #[test]
    fn volume_trashes_skip_a_files_folder_that_links_elsewhere() {
        let top = scratch("planted");
        let victim = top.join("home");
        fs::create_dir_all(victim.join("Documents")).unwrap();
        let own = own_trash(&top);
        fs::create_dir(&own).unwrap();
        std::os::unix::fs::symlink(&victim, own.join("files")).unwrap();
        assert!(volume_trashes(&top).is_empty());
        fs::remove_file(own.join("files")).unwrap();
        fs::create_dir(own.join("files")).unwrap();
        assert_eq!(volume_trashes(&top), [own.join("files")]);
        fs::remove_dir_all(top).unwrap();
    }

    #[test]
    fn volume_trash_takes_dot_trash_only_when_sticky_and_not_a_link() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let uid = user();
        let top = scratch("volume");
        assert_eq!(
            volume_trash(&top).unwrap(),
            top.join(format!(".Trash-{uid}"))
        );
        let real = top.join("sticky");
        fs::create_dir(&real).unwrap();
        fs::set_permissions(&real, fs::Permissions::from_mode(0o1777)).unwrap();
        symlink(&real, top.join(".Trash")).unwrap();
        assert_eq!(
            volume_trash(&top).unwrap(),
            top.join(format!(".Trash-{uid}"))
        );
        fs::remove_file(top.join(".Trash")).unwrap();
        fs::create_dir(top.join(".Trash")).unwrap();
        assert_eq!(
            volume_trash(&top).unwrap(),
            top.join(format!(".Trash-{uid}"))
        );
        fs::set_permissions(top.join(".Trash"), fs::Permissions::from_mode(0o1777)).unwrap();
        let mine = volume_trash(&top).unwrap();
        assert_eq!(mine, top.join(format!(".Trash/{uid}")));
        assert!(mine.join("files").is_dir() && mine.join("info").is_dir());
        fs::remove_dir_all(top).unwrap();
    }
}
