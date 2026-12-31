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
mod tests;
