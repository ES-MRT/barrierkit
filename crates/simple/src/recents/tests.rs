use super::*;

#[test]
fn forgetting_folders_keeps_files_and_the_folders_other_apps_used() {
    let mut bookmarks = Vec::new();
    let fushi = ("Fushi", "fushi %u");
    for (href, mime, app) in [
        ("file:///a", FOLDER, fushi),
        ("file:///b", FOLDER, ("Code", "code %u")),
        ("file:///b", FOLDER, fushi),
        ("file:///c.txt", "text/plain", fushi),
    ] {
        add(&mut bookmarks, href, mime, app, "2026-12-23T00:00:00Z");
    }
    forget_folders(&mut bookmarks, "Fushi");
    let left: Vec<&str> = bookmarks.iter().map(|b| b.href.as_str()).collect();
    assert_eq!(left, ["file:///b", "file:///c.txt"]);
    let users: Vec<&str> = bookmarks[0].applications.iter().map(|a| &*a.name).collect();
    assert_eq!(users, ["Code"]);
}

const GTK_FILE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<xbel version="1.0" xmlns:bookmark="http://www.freedesktop.org/standards/desktop-bookmarks" xmlns:mime="http://www.freedesktop.org/standards/shared-mime-info">
  <bookmark href="file:///home/ana/a%20b.txt" added="2026-11-01T09:00:00.123456Z" modified="2026-11-20T09:00:00Z" visited="2026-11-01T09:00:00Z">
    <title>Notes &#233;t&#xE9;</title>
    <desc/>
    <info><metadata owner="http://freedesktop.org">
      <mime:mime-type type="text/plain"/>
      <bookmark:icon href="file:///i.png" type="image/png"/>
      <bookmark:groups><bookmark:group>Tom &amp; Jerry</bookmark:group></bookmark:groups>
      <bookmark:applications><bookmark:application name="Text Editor" exec="&apos;gnome-text-editor %u&apos;" modified="2026-11-20T09:00:00Z" count="2"/></bookmark:applications>
      <bookmark:private/>
    </metadata></info>
  </bookmark>
  <bookmark href="file:///old.png" timestamp="0" modified="1970-01-01T00:00:00Z">
    <info><metadata owner="http://freedesktop.org"><mime:mime-type type="image/png"/>
      <bookmark:applications><bookmark:application name="Viewer" exec="viewer %u" timestamp="0" count="1"/></bookmark:applications>
    </metadata></info>
  </bookmark>
  <bookmark href="file:///no-app" added="2026-11-25T00:00:00Z" modified="2026-11-25T00:00:00Z" visited="2026-11-25T00:00:00Z"/>
</xbel>"#;

#[test]
fn parse_reads_gtk_files_including_legacy_timestamps() {
    let bookmarks = parse(GTK_FILE).unwrap();
    assert_eq!(bookmarks.len(), 3);
    let first = &bookmarks[0];
    assert_eq!(first.href, "file:///home/ana/a%20b.txt");
    assert_eq!(
        (first.title.as_deref(), first.description.as_deref()),
        (Some("Notes été"), Some(""))
    );
    assert_eq!(first.mime, "text/plain");
    assert_eq!(
        first.icon,
        Some(("file:///i.png".to_owned(), "image/png".to_owned()))
    );
    assert_eq!(first.groups, ["Tom & Jerry"]);
    assert!(first.private);
    assert_eq!(
        (
            first.applications[0].exec.as_str(),
            first.applications[0].count
        ),
        ("'gnome-text-editor %u'", 2)
    );
    assert_eq!(
        (bookmarks[1].added.as_str(), bookmarks[1].visited.as_str()),
        ("", "")
    );
    assert_eq!(
        bookmarks[1].applications[0].modified,
        "1970-01-01T00:00:00Z"
    );
    assert_eq!(bookmarks[2].mime, "application/octet-stream");
    assert_eq!(parse("<xbel><bookmark href='a'></xbel>"), None);
}

#[test]
fn write_then_parse_round_trips_skips_empty_dates_and_add_quotes_and_counts() {
    let mut bookmarks = parse(GTK_FILE).unwrap();
    assert!(!write(&bookmarks).contains("=\"\""));
    add(
        &mut bookmarks,
        "file:///home/ana/a%20b.txt",
        "text/plain",
        ("Fushi", "fushi %u"),
        "2026-11-27T10:00:00Z",
    );
    add(
        &mut bookmarks,
        "file:///new%20%26.md",
        "text/markdown",
        ("Fushi", "it's %u"),
        "2026-11-27T11:00:00Z",
    );
    add(
        &mut bookmarks,
        "file:///new%20%26.md",
        "text/markdown",
        ("Fushi", "it's %u"),
        "2026-11-27T12:00:00Z",
    );
    let again = parse(&write(&bookmarks)).unwrap();
    assert_eq!(again, bookmarks);
    assert!(!again[0].private);
    assert_eq!(again[0].applications[1].exec, "'fushi %u'");
    let new = &again[3];
    assert_eq!(
        (new.added.as_str(), new.applications[0].count),
        ("2026-11-27T11:00:00Z", 2)
    );
    assert_eq!(new.applications[0].exec, r"'it'\''s %u'");
}

#[test]
fn listed_keeps_used_items_of_the_last_whole_30_days_newest_first_and_add_caps_the_list() {
    let mut bookmarks = parse(GTK_FILE).unwrap();
    let now = 1_795_780_800;
    assert_eq!(iso8601(now), "2026-11-27T12:00:00Z");
    assert_eq!(seconds("2026-11-27T14:00:00.5+02:00"), Some(now));
    assert_eq!(seconds("1969-12-31T23:59:59Z"), Some(-1));
    add(
        &mut bookmarks,
        "file:///b",
        "text/plain",
        ("Fushi", "fushi %u"),
        "2026-11-26T00:00:00.9Z",
    );
    add(
        &mut bookmarks,
        "file:///c",
        "text/plain",
        ("Fushi", "fushi %u"),
        "2026-10-28T00:00:00Z",
    );
    add(
        &mut bookmarks,
        "file:///d",
        "text/plain",
        ("Fushi", "fushi %u"),
        "2026-10-27T00:00:00Z",
    );
    let hrefs = |listed: Vec<&Bookmark>| {
        listed
            .iter()
            .map(|bookmark| bookmark.href.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        hrefs(listed(&bookmarks, now, "Fushi")),
        ["file:///b", "file:///c"]
    );
    assert_eq!(
        hrefs(listed(&bookmarks, now, "Text Editor")),
        ["file:///b", "file:///home/ana/a%20b.txt", "file:///c"]
    );
    for index in 0..MAX_ITEMS {
        add(
            &mut bookmarks,
            &format!("file:///{index}"),
            "text/plain",
            ("Fushi", "fushi %u"),
            "2026-11-27T00:00:00Z",
        );
    }
    assert_eq!(bookmarks.len(), MAX_ITEMS);
    assert_eq!(bookmarks[0].href, "file:///0");
}

#[test]
fn a_list_cut_short_is_not_read_and_an_empty_file_is_an_empty_list() {
    let whole = write(&[Bookmark::default(), Bookmark::default()]);
    let cut = whole.rfind("<bookmark").unwrap();
    assert_eq!(parse(&whole).map(|bookmarks| bookmarks.len()), Some(2));
    assert_eq!(parse(&whole[..cut]), None);
    assert_eq!(parse(""), Some(Vec::new()));
}
