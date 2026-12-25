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
mod tests {
    use std::path::Path;

    use super::*;

    const MOUNTINFO: &str = "22 1 0:21 / /proc rw,nosuid shared:5 - proc proc rw\n\
        30 1 8:2 / / rw,relatime shared:1 - ext4 /dev/sda2 rw\n\
        90 30 8:17 / /run/media/ana/My\\040Stick rw,nosuid shared:50 - vfat /dev/sdb1 rw,uid=1000\n\
        91 30 8:18 / /run/media/bob/Theirs rw shared:51 - ext4 /dev/sdb2 rw\n\
        92 30 0:50 / /home/ana/remote rw - fuse.sshfs ana@host:/srv rw\n\
        93 30 0:51 / /run/user/1000/gvfs rw - fuse.gvfsd-fuse gvfsd-fuse rw\n\
        94 30 8:2 /srv /home/ana/bind rw - ext4 /dev/sda2 rw\n\
        95 30 8:19 / /media/disk rw - ext4 /dev/sdc1 rw\n\
        96 30 0:52 / /home/ana/.cache/doc rw - fuse.portal portal rw\n\
        97 30 0:53 / /home/ana/.hidden/mnt rw - ext4 /dev/sdd1 rw\n";

    #[test]
    fn mountinfo_reads_paths_types_and_sources_with_octal_escapes() {
        let mounts = mountinfo(MOUNTINFO.as_bytes());
        assert_eq!(mounts.len(), 10);
        assert_eq!(mounts[2].path, Path::new("/run/media/ana/My Stick"));
        assert_eq!(
            (mounts[2].fs_type.as_str(), mounts[2].source.as_str()),
            ("vfat", "/dev/sdb1")
        );
        assert_eq!(mounts[6].root, Path::new("/srv"));
        // A Latin-1 label keeps its bytes: «Música» as 0xFA.
        let latin = mountinfo(b"40 30 8:17 / /media/M\xfasica rw shared:9 - vfat /dev/sdb1 rw\n");
        assert_eq!(
            latin[0].path.as_os_str().as_encoded_bytes(),
            b"/media/M\xfasica"
        );
    }
}
