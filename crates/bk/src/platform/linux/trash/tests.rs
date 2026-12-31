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
