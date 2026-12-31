use super::*;

#[test]
fn user_dirs_read_home_relative_and_absolute_dirs_and_skip_disabled_ones() {
    let file = "# comment\nXDG_DESKTOP_DIR=\"$HOME/Desktop\"\nXDG_MUSIC_DIR=\"/srv/music\"\nXDG_TEMPLATES_DIR=\"$HOME/\"\nXDG_VIDEOS_DIR=relative\nXDG_PUBLICSHARE_DIR=\"$HOME/My \\\"Mix\\\" \\\\ \\$5\"\n";
    assert_eq!(
        parse_user_dirs(file, Path::new("/home/ana")),
        vec![
            ("DESKTOP".to_owned(), PathBuf::from("/home/ana/Desktop")),
            ("MUSIC".to_owned(), PathBuf::from("/srv/music")),
            (
                "PUBLICSHARE".to_owned(),
                PathBuf::from("/home/ana/My \"Mix\" \\ $5")
            ),
        ]
    );
}

#[test]
fn key_file_reads_groups_localized_values_and_escapes() {
    let file = "# c\nlost=1\n[Desktop Entry]\nName=Files\nName[es]=Archivos\nExec = a\\sb\\\\c\n\n[Other]\nName=X\n";
    let groups = key_file(file);
    let entry = group(&groups, "Desktop Entry").unwrap();
    assert_eq!(groups.len(), 2);
    assert_eq!(
        entry.localized("Name", &["es-MX".to_owned()]),
        Some("Archivos")
    );
    assert_eq!(entry.localized("Name", &["de".to_owned()]), Some("Files"));
    assert_eq!(unescape(entry.get("Exec").unwrap()), "a b\\c");
    assert_eq!(list("a;b;;c;", ';'), ["a", "b", "c"]);
    assert_eq!(list("a\\;b;c;", ';'), ["a;b", "c"]);
    assert_eq!(list("a\\\\;b", ';'), ["a\\", "b"]);
}

#[test]
fn a_locale_gives_its_modifier_and_country_forms_without_the_encoding() {
    assert_eq!(
        locales("sr_RS.UTF-8@latin"),
        ["sr_RS@latin", "sr_RS", "sr@latin", "sr"]
    );
    assert_eq!(locales("ca@valencia"), ["ca@valencia", "ca"]);
    assert_eq!(locales("es-MX"), ["es_MX", "es"]);
    assert_eq!(locales("ast-ES"), ["ast_ES", "ast"]);
}
