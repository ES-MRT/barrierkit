use super::*;

#[test]
fn the_system_says_which_file_was_not_saved_and_why() {
    let said = |kind| {
        let error = write_error(Path::new("/tmp/Notes.txt"), kind);
        error.localizedDescription().to_string()
    };
    let kinds = [
        ErrorKind::PermissionDenied,
        ErrorKind::StorageFull,
        ErrorKind::ReadOnlyFilesystem,
        ErrorKind::Other,
    ];
    let texts = kinds.map(said);
    assert!(
        texts.iter().all(|text| text.contains("Notes.txt")),
        "{texts:?}"
    );
    assert!((1..texts.len()).all(|end| !texts[..end].contains(&texts[end])));
}
