use std::ffi::CString;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use ctappearance::xdg;
use objc2_foundation::{NSFileManager, NSString, NSURL};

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
