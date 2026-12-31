use super::*;

// The real appearance file is the developer's, and reading it races the tests of its last good values.
fn plain() -> SystemAppearance {
    SystemAppearance {
        config: crate::AppearanceConfig::default(),
        dominant: None,
        bar_luma: None,
        source: String::new(),
    }
}

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ctappearance-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_domain_name_never_leaves_the_folder() {
    let dir = Path::new("/prefs");
    assert_eq!(
        path(dir, "org.malaysia.Fushi"),
        Some(dir.join("org.malaysia.Fushi.domain"))
    );
    for bad in ["", ".hidden", "..", "../x", "a/b", "a\0b"] {
        assert_eq!(path(dir, bad), None, "{bad:?}");
    }
}

#[test]
fn a_broken_file_without_a_saved_copy_saves_the_new_key_and_a_watched_hand_edit_becomes_the_saved_copy()
 {
    let dir = folder("handmade");
    let file = dir.join("look.domain");
    std::fs::write(&file, "scheme = \"dark\"\noops = [").unwrap();
    write(&dir, "look", "reduce", true.into()).unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "reduce = true\n");
    let broken = std::fs::read_to_string(dir.join("look.domain.broken")).unwrap();
    assert_eq!(broken, "scheme = \"dark\"\noops = [");

    std::fs::write(&file, "scheme = \"dark\"").unwrap();
    Seen::default().refresh(&dir, None, plain());
    std::fs::write(&file, "scheme = \"dark\"\noops = [").unwrap();
    write(&dir, "look", "reduce", true.into()).unwrap();
    let table = table(&dir, "look").unwrap();
    assert_eq!(table["scheme"].as_str(), Some("dark"));
    assert_eq!(table["reduce"].as_bool(), Some(true));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_watcher_leaves_a_saved_copy_that_already_holds_the_text() {
    use std::os::unix::fs::MetadataExt;
    let dir = folder("kept");
    let saved = dir.join("look.domain.bak");
    write(&dir, "look", "reduce", true.into()).unwrap();
    let written = std::fs::metadata(&saved).unwrap().ino();
    Seen::default().refresh(&dir, None, plain());
    assert_eq!(std::fs::metadata(&saved).unwrap().ino(), written);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_key_path_reaches_into_tables_and_a_plain_or_odd_key_stays_literal() {
    let dir = folder("paths");
    write(&dir, "n", r#"apps."org.gnome.Nautilus".sound"#, true.into()).unwrap();
    write(&dir, "n", "apps.other.badge", false.into()).unwrap();
    write(&dir, "n", "plain", 1.into()).unwrap();
    write(&dir, "n", "a b", 2.into()).unwrap();
    let table: toml::Table = read(&dir, "n").unwrap().parse().unwrap();
    assert_eq!(
        table["apps"]["org.gnome.Nautilus"]["sound"].as_bool(),
        Some(true)
    );
    assert_eq!(table["apps"]["other"]["badge"].as_bool(), Some(false));
    assert_eq!(table["a b"].as_integer(), Some(2));
    std::fs::write(dir.join("n.domain.4242.0.tmp"), "half").unwrap();
    delete(&dir, "n", "apps.other.badge").unwrap();
    delete(&dir, "n", "missing.parent.key").unwrap();
    delete(&dir, "nosuch", "key").unwrap();
    for bad in ["", "a.\"\".b"] {
        let error = write(&dir, "n", bad, 3.into()).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidInput, "{bad:?}");
    }
    assert_eq!(domains(&dir), ["n"]);
    assert!(
        std::fs::read_dir(&dir).unwrap().count() == 2,
        "only the domain and its last saved copy are left"
    );
    let table: toml::Table = read(&dir, "n").unwrap().parse().unwrap();
    assert!(table["apps"]["other"].as_table().unwrap().is_empty());
    assert_eq!(table["plain"].as_integer(), Some(1));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn two_writers_at_once_keep_both_keys() {
    let dir = folder("writers");
    let writers: Vec<_> = (0..8)
        .map(|writer| {
            let dir = dir.clone();
            std::thread::spawn(move || {
                for round in 0..20 {
                    let key = format!("w{writer}");
                    write(&dir, "shared", &key, toml::Value::Integer(round)).unwrap();
                }
            })
        })
        .collect();
    writers
        .into_iter()
        .for_each(|writer| writer.join().unwrap());
    let table: toml::Table = read(&dir, "shared").unwrap().parse().unwrap();
    assert_eq!(table.len(), 8);
    assert!(table.values().all(|value| value.as_integer() == Some(19)));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_broken_file_reads_and_saves_from_the_last_saved_table_and_keeps_its_text() {
    let dir = folder("broken");
    let file = dir.join("hello.domain");
    write(&dir, "hello", "a", 1.into()).unwrap();
    write(&dir, "hello", "b", 2.into()).unwrap();
    std::fs::write(&file, "first = [").unwrap();
    let saved: toml::Table = "a = 1\nb = 2".parse().unwrap();
    assert_eq!(table(&dir, "hello").unwrap(), saved);
    write(&dir, "hello", "c", 3.into()).unwrap();
    let table = table(&dir, "hello").unwrap();
    assert_eq!(table.keys().collect::<Vec<_>>(), ["a", "b", "c"]);
    assert_eq!(
        std::fs::read_to_string(dir.join("hello.domain.broken")).unwrap(),
        "first = ["
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_broken_appearance_file_gives_a_new_app_the_last_saved_text() {
    let dir = folder("look");
    write(&dir, "appearance", "color_scheme", "dark".into()).unwrap();
    let saved = appearance_text(&dir).unwrap();
    for broken in [&b"color_scheme = \"light"[..], b"name = \"Im\xe1genes\""] {
        std::fs::write(dir.join("appearance.domain"), broken).unwrap();
        assert_eq!(appearance_text(&dir).unwrap(), saved);
    }
    std::fs::remove_file(dir.join("appearance.domain.bak")).unwrap();
    std::fs::write(dir.join("appearance.domain"), "oops = [").unwrap();
    assert_eq!(appearance_text(&dir).unwrap(), "oops = [");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_file_that_is_not_utf8_reads_and_saves_from_the_last_saved_table_and_keeps_its_bytes() {
    let dir = folder("latin1");
    let file = dir.join("wallpaper.domain");
    write(&dir, "wallpaper", "fit", "fill".into()).unwrap();
    let latin1 = b"picture = \"/home/u/Im\xe1genes/a.png\"\n";
    std::fs::write(&file, latin1).unwrap();
    let saved: toml::Table = "fit = \"fill\"".parse().unwrap();
    assert_eq!(table(&dir, "wallpaper").unwrap(), saved);
    write(&dir, "wallpaper", "blur", true.into()).unwrap();
    let table = table(&dir, "wallpaper").unwrap();
    assert_eq!(table.keys().collect::<Vec<_>>(), ["blur", "fit"]);
    assert_eq!(
        std::fs::read(dir.join("wallpaper.domain.broken")).unwrap(),
        latin1
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_refresh_reports_changed_keys_per_domain_and_an_unparsable_file_keeps_its_keys() {
    let dir = folder("scan");
    std::fs::write(dir.join("dock.domain"), "size = 1\nleft = true").unwrap();
    let mut seen = Seen::default();
    seen.refresh(&dir, None, plain());
    std::fs::write(dir.join("dock.domain"), "size = 2\nleft = true").unwrap();
    std::fs::write(dir.join("new.domain"), "a = 1").unwrap();
    std::fs::write(dir.join("dock.domain.lock"), "").unwrap();
    let keys = |changes: Vec<Change>| -> Vec<(String, Vec<String>)> {
        changes
            .into_iter()
            .filter_map(|change| match change {
                Change::Keys { domain, keys } => Some((domain, keys)),
                Change::Appearance(_) => None,
            })
            .collect()
    };
    assert_eq!(
        keys(seen.refresh(&dir, None, plain())),
        [
            ("dock".into(), vec!["size".into()]),
            ("new".into(), vec!["a".into()])
        ]
    );
    std::fs::write(dir.join("dock.domain"), "size = [").unwrap();
    std::fs::remove_file(dir.join("new.domain")).unwrap();
    assert_eq!(
        keys(seen.refresh(&dir, Some(vec!["dock".into(), "new".into()]), plain())),
        [("new".into(), vec!["a".into()])]
    );
    std::fs::remove_dir_all(dir).unwrap();
}
