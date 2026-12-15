use std::ffi::CString;
use std::fs;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use ctappearance::xdg;
use objc2_foundation::{NSFileManager, NSString, NSURL};

use crate::trash::{owned_dir, user};

/// Moves `path` to the Trash as Finder does and returns where it lies there.
pub fn trash_item(path: &Path) -> io::Result<PathBuf> {
    let url = NSURL::fileURLWithPath(&NSString::from_str(
        path.to_str().ok_or(io::ErrorKind::InvalidInput)?,
    ));
    let mut resulting = None;
    NSFileManager::defaultManager()
        .trashItemAtURL_resultingItemURL_error(&url, Some(&mut resulting))
        .map_err(|error| io::Error::other(error.localizedDescription().to_string()))?;
    resulting
        .and_then(|url| url.path())
        .map(|trashed| PathBuf::from(trashed.to_string()))
        .ok_or_else(|| io::ErrorKind::NotFound.into())
}

pub fn trash_directory() -> Option<PathBuf> {
    Some(xdg::home()?.join(".Trash"))
}

/// This user's trash on the volume mounted at `top`, `$top/.Trashes/$uid`, where `NSFileManager` puts its items.
pub(crate) fn volume_trashes(top: &Path) -> Vec<PathBuf> {
    let trashes = top.join(".Trashes");
    let mine = trashes.join(user().to_string());
    let real = fs::symlink_metadata(&trashes).is_ok_and(|metadata| metadata.is_dir());
    (real && owned_dir(&mine))
        .then_some(mine)
        .into_iter()
        .collect()
}

/// `rename(2)` that fails with `AlreadyExists` instead of replacing `to` (`renamex_np`, `RENAME_EXCL`).
pub(crate) fn rename_new(from: &Path, to: &Path) -> io::Result<()> {
    let from_c = CString::new(from.as_os_str().as_bytes())?;
    let to_c = CString::new(to.as_os_str().as_bytes())?;
    // SAFETY: both paths are NUL-terminated and outlive the call.
    match unsafe { libc::renamex_np(from_c.as_ptr(), to_c.as_ptr(), libc::RENAME_EXCL) } {
        0 => Ok(()),
        _ => Err(io::Error::last_os_error()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trash::tests::scratch;

    #[test]
    fn a_volumes_trash_is_its_trashes_folder_for_this_user() {
        let top = scratch("trashes");
        assert!(volume_trashes(&top).is_empty());
        let mine = top.join(format!(".Trashes/{}", user()));
        fs::create_dir_all(&mine).unwrap();
        assert_eq!(volume_trashes(&top), [mine]);
        fs::remove_dir_all(top).unwrap();
    }
}
