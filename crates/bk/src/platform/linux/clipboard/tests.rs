use std::os::fd::OwnedFd;

use super::*;

#[test]
fn a_reference_drag_drops_its_files_only_into_the_kit() {
    let offered = |mimes: &[&str]| {
        mimes
            .iter()
            .map(|mime| mime.to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        dropped_mime(&offered(&[URI_LIST, "text/plain"])),
        Some(URI_LIST)
    );
    assert_eq!(dropped_mime(&offered(&[REFERENCE])), Some(REFERENCE));
    assert_eq!(dropped_mime(&offered(&["text/plain"])), None);
    let payload = DragPayload::Files(vec![PathBuf::from("/tmp/a b")]);
    assert_eq!(payload.bytes(REFERENCE), payload.bytes(URI_LIST));
}

#[test]
fn a_peer_that_never_writes_times_out() {
    let (reader, _writer) = std::io::pipe().unwrap();
    assert_eq!(read_capped(ReadPipe::from(OwnedFd::from(reader))), None);
}
