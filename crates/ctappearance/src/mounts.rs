//! The mounted file systems of `/proc/self/mountinfo` (proc_pid_mountinfo(5)).

use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub struct Mount {
    /// The root of the mount inside its file system: not `/` for bind mounts and btrfs subvolumes.
    pub root: PathBuf,
    pub path: PathBuf,
    pub fs_type: String,
    pub source: String,
}

/// The mounts of a mountinfo file: `id parent major:minor root path options [optional...] - type source super`.
/// Paths keep their bytes, which need not be UTF-8 (a stick labelled in Latin-1).
pub fn mountinfo(contents: &[u8]) -> Vec<Mount> {
    let path = |field: &[u8]| PathBuf::from(OsString::from_vec(unescape(field)));
    let text = |field: &[u8]| String::from_utf8_lossy(&unescape(field)).into_owned();
    contents
        .split(|&byte| byte == b'\n')
        .filter_map(|line| {
            let fields: Vec<&[u8]> = line.split(|&byte| byte == b' ').collect();
            // The kernel escapes spaces, so the lone `-` after the optional fields is the separator.
            let dash = 6 + fields.get(6..)?.iter().position(|field| *field == b"-")?;
            Some(Mount {
                root: path(fields.get(3)?),
                path: path(fields.get(4)?),
                fs_type: text(fields.get(dash + 1)?),
                source: text(fields.get(dash + 2)?),
            })
        })
        .collect()
}

/// Undoes the kernel's `\040`-style octal escapes of space, tab, newline and backslash.
pub fn unescape(bytes: &[u8]) -> Vec<u8> {
    let mut text = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let octal = bytes
            .get(index + 1..index + 4)
            .filter(|digits| {
                bytes[index] == b'\\' && digits.iter().all(|digit| (b'0'..=b'7').contains(digit))
            })
            .and_then(|digits| u8::from_str_radix(std::str::from_utf8(digits).ok()?, 8).ok());
        match octal {
            Some(byte) => {
                text.push(byte);
                index += 4;
            }
            None => {
                text.push(bytes[index]);
                index += 1;
            }
        }
    }
    text
}

#[cfg(test)]
mod tests;
