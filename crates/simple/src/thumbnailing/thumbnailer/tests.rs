use super::*;

#[test]
fn a_page_keeps_its_lines_at_the_top_left() {
    let page = page_text("año\tuno\ndos dos dos\n", 3, 6, (1, 2));
    assert_eq!(
        page,
        "año \ndos do\n\n\u{2007}\u{2007}\u{2007}\u{2007}\u{2007}\u{2007}"
    );
}

#[test]
fn only_a_plain_extension_of_the_file_reaches_the_command() {
    let input = |file: &str| sandbox_input(Path::new(file));
    assert_eq!(input("/home/a/Foto.JPG"), Path::new("/tmp/input.JPG"));
    assert_eq!(input("/home/a/notes"), Path::new("/tmp/input"));
    assert_eq!(input("/home/a/x.$(touch x)"), Path::new("/tmp/input"));
    assert_eq!(input("/home/a/x.png;id"), Path::new("/tmp/input"));
}

#[test]
fn a_thumbnailer_entry_fills_its_field_codes() {
    let entry = Thumbnailer::parse(
        "[Thumbnailer Entry]\nTryExec=gdk-pixbuf-thumbnailer\n\
         Exec=gdk-pixbuf-thumbnailer -s %s --input=%i \"%u\" %o 100%%\nMimeType=image/png;image/jpeg;\n",
    )
    .unwrap();
    assert_eq!(entry.try_exec.as_deref(), Some("gdk-pixbuf-thumbnailer"));
    assert_eq!(entry.mime_types, ["image/png", "image/jpeg"]);
    let arguments = entry.arguments(
        256,
        "file:///a%20b.png",
        Path::new("/a b.png"),
        Path::new("/t/o.png"),
    );
    assert_eq!(
        arguments,
        [
            "gdk-pixbuf-thumbnailer",
            "-s",
            "256",
            "--input=/a b.png",
            "file:///a%20b.png",
            "/t/o.png",
            "100%"
        ]
    );
    assert!(Thumbnailer::parse("[Desktop Entry]\nExec=x %o\n").is_none());
    assert!(Thumbnailer::parse("[Thumbnailer Entry]\nExec=\n").is_none());
}

#[test]
fn find_takes_the_type_then_its_nearest_parent_by_its_unaliased_name() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/mime");
    let database = Database::load(&[root.join("user"), root.join("system")]);
    let entry = |mime: &str| {
        Thumbnailer::parse(&format!(
            "[Thumbnailer Entry]\nExec={mime}\nMimeType={mime};\n"
        ))
        .unwrap()
    };
    let entries = [entry("text/x-alias"), entry("text/x-csrc")];
    let program = |mime: &str| find(&entries, &database, mime).map(|entry| entry.exec[0].as_str());
    assert_eq!(program("text/x-csrc"), Some("text/x-csrc"));
    assert_eq!(program("text/plain"), Some("text/x-alias"));
    assert_eq!(program("text/x-other"), Some("text/x-alias"));
    assert_eq!(program("image/png"), None);
}
