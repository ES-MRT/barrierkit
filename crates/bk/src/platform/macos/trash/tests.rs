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
