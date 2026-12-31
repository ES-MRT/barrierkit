use super::*;

#[test]
fn file_path_drops_a_local_host_rejects_another_and_decodes_only_two_hex_digits() {
    let path = |uri| file_path(uri).map(|path| path.into_os_string());
    assert_eq!(path("file://localhost/tmp/a%20b"), Some("/tmp/a b".into()));
    assert_eq!(path("file:///tmp/%+1"), Some("/tmp/%+1".into()));
    assert_eq!(path("file://example.org/tmp/a"), None);
}

#[test]
fn file_uri_escapes_what_glib_escapes() {
    let uri = file_uri(Path::new("/tmp/a b;c~d+e&f.png"));
    assert_eq!(uri, "file:///tmp/a%20b%3Bc~d+e&f.png");
}
