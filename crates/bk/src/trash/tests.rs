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
