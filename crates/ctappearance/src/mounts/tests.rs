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
