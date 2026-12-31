use super::*;

fn magic_line(indent: &str, offset: usize, value: &[u8], tail: &[u8]) -> Vec<u8> {
    let mut line = format!("{indent}>{offset}=").into_bytes();
    line.extend((value.len() as u16).to_be_bytes());
    line.extend(value);
    line.extend(tail);
    line.push(b'\n');
    line
}

fn database() -> Database {
    let mut database = Database::default();
    database.add_globs2(
        "# comment\n50:text/x-csrc:*.c\n50:text/x-c++src:*.C:cs\n50:text/x-c++src:*.C\n50:application/x-core:core:cs\n50:application/x-core:core\n55:application/x-compressed-tar:*.tar.gz\n50:application/gzip:*.gz\n50:text/x-makefile:makefile\n50:text/x-makefile:*makefile*\n10:text/x-troff-man:*.[1-9]\n50:application/msword:*.doc\n50:text/x-doc:*.doc\n",
    );
    let mut magic = b"MIME-Magic\0\n[60:application/x-ole-storage]\n".to_vec();
    magic.extend(magic_line("", 0, b"\xd0\xcf\x11\xe0", b""));
    magic.extend(b"[50:image/png]\n");
    magic.extend(magic_line("", 0, b"\x89PNG", b"&\xff\xff\xff\xff"));
    magic.extend(b"[40:application/x-tagged]\n");
    magic.extend(magic_line("", 0, b"TAG", b"+4"));
    magic.extend(magic_line("1", 8, b"OK", b""));
    magic.extend(magic_line("", 0, b"ABC", b"!future"));
    magic.extend(b"[30:application/x-word]\n");
    magic.extend(magic_line("", 0, b"\x01\x02", b"~2"));
    database.add_magic(&magic);
    database.add_pairs(
        "application/msword application/x-ole-storage\n",
        ' ',
        Table::Parents,
    );
    database.add_pairs("application/x-gzip application/gzip\n", ' ', Table::Aliases);
    database
}

#[test]
fn globs_rank_literal_then_extension_then_weight_and_length_with_case_rules() {
    let database = database();
    assert_eq!(database.by_name("main.c"), ["text/x-csrc"]);
    assert_eq!(database.by_name("MAIN.C"), ["text/x-c++src"]);
    assert_eq!(
        database.by_name("a.tar.gz"),
        ["application/x-compressed-tar"]
    );
    assert_eq!(database.by_name("Makefile"), ["text/x-makefile"]);
    assert_eq!(database.by_name("ls.1"), ["text/x-troff-man"]);
    assert_eq!(
        database.by_name("notes.doc"),
        ["application/msword", "text/x-doc"]
    );
    assert!(database.by_name("README").is_empty());
    assert_eq!(database.by_name("core"), ["application/x-core"]);
    assert!(database.by_name("CORE").is_empty());
}

#[test]
fn globs_match_as_fnmatch_and_a_hostile_one_ends_at_once() {
    let matched = |pattern: &str, name: &str| {
        let chars = |text: &str| text.chars().collect::<Vec<_>>();
        glob_match(&chars(pattern), &chars(name))
    };
    assert!(matched("*", ""));
    assert!(matched("a*b*c", "a-b-b-c"));
    assert!(matched("[0-9]?.[!x]*", "7é.ab"));
    assert!(matched("*.anim[1-9j]", "a.anim2.animj"));
    assert!(!matched("a*b*c", "a-c-b"));
    assert!(!matched("[!x]", "x"));
    assert!(!matched("?", ""));
    assert!(!matched("a", "ab"));
    let started = std::time::Instant::now();
    assert!(!matched(&"*a".repeat(100), &"a".repeat(99)));
    assert!(!matched(&format!("{}b", "*a".repeat(40)), &"a".repeat(255)));
    assert!(started.elapsed() < std::time::Duration::from_secs(5));
}

#[test]
fn magic_looks_no_further_than_the_data() {
    let rule = Rule {
        indent: 0,
        offset: 0,
        range: usize::MAX,
        value: b"x".to_vec(),
        mask: None,
    };
    assert!(!matches(&rule, b"abc"));
    assert!(matches(&rule, b"abx"));
}

#[test]
fn noglobs_and_nomagic_drop_only_earlier_entries_of_their_type() {
    let mut database = database();
    database.add_globs2(
        "50:text/x-csrc:__NOGLOBS__\n50:text/x-doc:*.note\n50:text/x-csrc:*.cc\n0:text/x-doc:__NOGLOBS__\n",
    );
    let mut nomagic = b"MIME-Magic\0\n[0:application/x-tagged]\n".to_vec();
    nomagic.extend(magic_line("", 0, b"__NOMAGIC__", b""));
    database.add_magic(&nomagic);
    assert!(database.by_name("main.c").is_empty());
    assert_eq!(database.by_name("main.cc"), ["text/x-csrc"]);
    assert_eq!(database.by_name("a.note"), ["text/x-doc"]);
    assert_eq!(database.by_name("notes.doc"), ["application/msword"]);
    assert_eq!(database.by_data(b"..TAG...OK"), None);
    assert_eq!(database.by_data(b"\x89PNG"), Some("image/png"));
}

#[test]
fn magic_reads_masks_ranges_children_word_size_and_priority() {
    let database = database();
    assert_eq!(database.by_data(b"\x89PNG\r\n"), Some("image/png"));
    assert_eq!(
        database.by_data(b"..TAG...OK"),
        Some("application/x-tagged")
    );
    assert_eq!(database.by_data(b"..TAG...NO"), None);
    assert_eq!(
        database.by_data(b"ABC"),
        None,
        "a line with an unknown character is ignored"
    );
    let word = if cfg!(target_endian = "little") {
        b"\x02\x01"
    } else {
        b"\x01\x02"
    };
    assert_eq!(database.by_data(word), Some("application/x-word"));
    assert_eq!(database.extent, 10);
}

#[test]
fn guess_follows_the_checking_order() {
    let database = database();
    assert_eq!(database.guess("photo.c", |_| unreachable!()), "text/x-csrc");
    assert_eq!(
        database.guess("notes.doc", |_| b"\xd0\xcf\x11\xe0".to_vec()),
        "application/msword"
    );
    assert_eq!(
        database.guess("notes.doc", |_| b"hello".to_vec()),
        "text/x-doc"
    );
    assert_eq!(
        database.guess("notes.doc", |_| b"\0\x01".to_vec()),
        "application/msword"
    );
    assert_eq!(
        database.guess("picture", |_| b"\x89PNG....".to_vec()),
        "image/png"
    );
    assert_eq!(
        database.guess("README", |_| b"hello\n".to_vec()),
        "text/plain"
    );
    assert_eq!(
        database.guess("blob", |_| b"\0\x01".to_vec()),
        "application/octet-stream"
    );
}

#[test]
fn lineage_walks_subclasses_then_text_and_stream_roots_and_icons_follow_the_spec() {
    let database = database();
    assert_eq!(
        database.lineage("text/x-csrc"),
        ["text/x-csrc", "text/plain", "application/octet-stream"]
    );
    assert_eq!(
        database.lineage("application/msword"),
        [
            "application/msword",
            "application/x-ole-storage",
            "application/octet-stream"
        ]
    );
    assert_eq!(database.lineage("inode/directory"), ["inode/directory"]);
    assert_eq!(database.unalias("application/x-gzip"), "application/gzip");
    assert_eq!(
        database.icon_names("text/x-csrc"),
        ["text-x-csrc", "text-x-generic"]
    );
}

fn fixture_dirs() -> [PathBuf; 2] {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/mime");
    [root.join("user"), root.join("system")]
}

#[test]
fn load_reads_every_file_of_each_dir_and_the_first_dir_wins() {
    let database = Database::load(&fixture_dirs());
    assert_eq!(database.by_name("a.txt"), ["text/plain"]);
    assert!(database.by_name("a.old").is_empty());
    assert_eq!(database.by_data(b"\x89PNG"), Some("image/png"));
    assert_eq!(
        database.lineage("text/x-csrc")[..2],
        ["text/x-csrc", "text/plain"]
    );
    assert_eq!(
        database.icon_names("text/x-alias"),
        ["user-text", "text-x-generic"]
    );
    assert_eq!(database.icon_names("text/x-csrc")[1], "text-x-script");
}

#[test]
fn of_path_reads_the_kind_then_the_name_then_the_content() {
    let database = Database::load(&fixture_dirs());
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures");
    assert_eq!(database.of_path(&fixtures), "inode/directory");
    assert_eq!(
        database.of_path(&fixtures.join("shapes.pdf")),
        "application/pdf"
    );
    assert_eq!(
        database.of_path(&fixtures.join("mime/system/magic")),
        "application/octet-stream"
    );
    assert_eq!(database.of_path(&fixtures.join("none.txt")), "text/plain");
}

#[test]
fn comment_picks_the_language_then_its_base_then_the_default() {
    let xml = r#"<?xml version="1.0"?><mime-type xmlns="http://www.freedesktop.org/standards/shared-mime-info" type="image/png"><comment>PNG image</comment><comment xml:lang="es">imagen PNG &amp; más</comment><glob pattern="*.png"/></mime-type>"#;
    assert_eq!(
        comment(xml, &["es-MX".to_owned()]).as_deref(),
        Some("imagen PNG & más")
    );
    assert_eq!(
        comment(xml, &["de".to_owned()]).as_deref(),
        Some("PNG image")
    );
    let xml = std::fs::read_to_string(fixture_dirs()[1].join("image/png.xml")).unwrap();
    assert_eq!(
        comment(&xml, &["es".to_owned()]).as_deref(),
        Some("imagen PNG & más")
    );
}
