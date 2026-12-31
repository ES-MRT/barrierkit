use super::*;

#[test]
fn actions_follow_the_actions_key_in_its_order_localized_and_skip_one_without_a_name() {
    let text = "[Desktop Entry]\nType=Application\nName=Term\nExec=term\nActions=new;bad;private;\n\
                [Desktop Action private]\nName=Private Window\nExec=term --private\n\
                [Desktop Action new]\nName=New Window\nName[es]=Nueva ventana\nExec=term --new\n\
                [Desktop Action bad]\nExec=term --bad\n";
    let entry =
        DesktopEntry::parse("t.desktop".into(), PathBuf::new(), text, &["es".into()]).unwrap();
    let actions: Vec<(&str, &str, &str)> = entry
        .actions
        .iter()
        .map(|action| {
            (
                action.id.as_str(),
                action.name.as_str(),
                action.exec.as_str(),
            )
        })
        .collect();
    assert_eq!(
        actions,
        [
            ("new", "Nueva ventana", "term --new"),
            ("private", "Private Window", "term --private")
        ]
    );
}

#[test]
fn a_downloaded_launcher_is_not_authorized() {
    let dirs = [
        PathBuf::from("/usr/share"),
        PathBuf::from("/home/a/.local/share"),
    ];
    let menu = Path::new("/home/a/.local/share/applications/x.desktop");
    let download = Path::new("/home/a/Descargas/factura.pdf.desktop");
    let escape = Path::new("/usr/share/applications/../../../home/a/Descargas/factura.pdf.desktop");
    assert!(is_authorized(menu, &dirs));
    assert!(!is_authorized(download, &dirs));
    assert!(!is_authorized(escape, &dirs));
}

#[test]
fn a_launcher_lists_each_id_once_from_its_highest_dir_without_hidden_or_nodisplay_ones_by_name() {
    let app = |id: &str, name: &str, hidden: bool, no_display: bool| DesktopEntry {
        id: id.into(),
        name: name.into(),
        hidden,
        no_display,
        ..DesktopEntry::default()
    };
    let entries = [
        app("zed.desktop", "zed", false, false),
        app("calc.desktop", "Calculator", false, false),
        app("old.desktop", "Old", true, false),
        app("helper.desktop", "Helper", false, true),
        app("calc.desktop", "System Calculator", false, false),
        app("old.desktop", "Old", false, false),
    ];
    let names: Vec<&str> = listed(&entries, &[])
        .iter()
        .map(|entry| entry.name.as_str())
        .collect();
    assert_eq!(names, ["Calculator", "zed"]);
}

#[test]
fn only_show_in_needs_a_current_desktop_and_not_show_in_hides_on_one() {
    let parsed = |keys: &str| {
        let file = format!("[Desktop Entry]\nType=Application\nExec=x\n{keys}");
        DesktopEntry::parse("a.desktop".into(), "/a".into(), &file, &[]).unwrap()
    };
    let only = parsed("OnlyShowIn=GNOME;KDE;\n");
    let not = parsed("NotShowIn=KDE;\n");
    assert_eq!(only.only_show_in, ["GNOME", "KDE"]);
    let desktops = |names: &str| xdg::list(names, ':');
    for (entry, current, shown) in [
        (&only, "", false),
        (&only, "KDE", true),
        (&only, "X-Malaysia:GNOME", true),
        (&only, "XFCE", false),
        (&not, "", true),
        (&not, "KDE", false),
        (&not, "X-Malaysia:KDE", false),
        (&not, "GNOME", true),
    ] {
        assert_eq!(shown_in(entry, &desktops(current)), shown, "{current}");
    }
}

#[test]
fn a_terminal_opens_at_a_folder_by_its_dir_argument_or_by_its_working_directory() {
    let terminal = |extra: &str| {
        let file = format!(
            "[Desktop Entry]\nType=Application\nName=Term\nExec=term --new %U\nCategories=System;TerminalEmulator;\n{extra}"
        );
        DesktopEntry::parse("term.desktop".into(), "term".into(), &file, &[]).unwrap()
    };
    let dir = Path::new("/home/me/a b");
    assert!(!terminal("").is_terminal());
    let joined = terminal("X-TerminalArgExec=-e\nX-TerminalArgDir=--working-directory=\n");
    assert!(joined.is_terminal());
    assert_eq!(
        joined.terminal_command(dir).unwrap(),
        ["term", "--new", "--working-directory=/home/me/a b"]
    );
    let separate = terminal("X-TerminalArgExec=\nX-TerminalArgDir=--dir\n");
    assert!(separate.is_terminal());
    assert_eq!(
        separate.terminal_command(dir).unwrap(),
        ["term", "--new", "--dir", "/home/me/a b"]
    );
    let plain = terminal("X-TerminalArgExec=-e\n");
    assert_eq!(plain.terminal_command(dir).unwrap(), ["term", "--new"]);
}

fn entry(exec: &str) -> DesktopEntry {
    let file = format!(
        "[Desktop Entry]\nType=Application\nName=Editor\nName[es]=Editor de texto\nGenericName=Editor\nComment[es]=Edita texto\nKeywords=text;\nKeywords[es]=texto;notas;\nIcon=accessories-text-editor\nMimeType=text/plain;text/x-csrc;\nExec={exec}\n[Desktop Action new]\nExec=other\n"
    );
    DesktopEntry::parse(
        "editor.desktop".into(),
        "/usr/share/applications/editor.desktop".into(),
        &file,
        &["es".into()],
    )
    .unwrap()
}

#[test]
fn parse_reads_application_keys_and_skips_links_and_entries_without_exec() {
    let editor = entry("editor %F");
    assert_eq!(editor.name, "Editor de texto");
    assert_eq!(editor.comment.as_deref(), Some("Edita texto"));
    assert_eq!(editor.keywords, ["texto", "notas"]);
    assert_eq!(editor.mime_types, ["text/plain", "text/x-csrc"]);
    assert_eq!(editor.icon.as_deref(), Some("accessories-text-editor"));
    let parse = |text: &str| DesktopEntry::parse("x.desktop".into(), "x".into(), text, &[]);
    assert!(parse("[Desktop Entry]\nType=Link\nURL=https://example.org\n").is_none());
    assert!(parse("[Desktop Entry]\nType=Application\nName=X\n").is_none());
    assert!(parse("[Desktop Entry]\nType=Application\nName=X\nDBusActivatable=true\n").is_some());
    assert!(
        parse("[Desktop Entry]\nType=Application\nHidden=true\n").is_some_and(|entry| entry.hidden)
    );
}

#[test]
fn split_undoes_quoting_and_keeps_reserved_characters_literal() {
    let exec = xdg::unescape(r#"sh -c "echo \\"hi\\" \\$HOME \\\\ \\`x\\`" --name="a b" "" end"#);
    assert_eq!(
        split(&exec).unwrap(),
        [
            "sh",
            "-c",
            r#"echo "hi" $HOME \ `x`"#,
            "--name=a b",
            "",
            "end"
        ]
    );
    assert_eq!(split("a \"open"), None);
    let wine = xdg::unescape(r"wine C:\\\\ProgramData\\\\Start\\ Menu\\\\Foo.lnk");
    assert_eq!(
        split(&wine).unwrap(),
        ["wine", r"C:\ProgramData\Start Menu\Foo.lnk"]
    );
}

#[test]
fn command_lines_expand_field_codes_without_reexpanding_file_names() {
    use std::os::unix::ffi::OsStringExt;
    let files = [PathBuf::from("/tmp/a %u b.txt"), PathBuf::from("/tmp/c;d")];
    assert_eq!(
        entry("editor %F").command_lines(&files),
        [["editor", "/tmp/a %u b.txt", "/tmp/c;d"]]
    );
    assert_eq!(
        entry("editor --file=%f").command_lines(&files),
        [
            ["editor", "--file=/tmp/a %u b.txt"],
            ["editor", "--file=/tmp/c;d"]
        ]
    );
    assert_eq!(
        entry("editor %U").command_lines(&files[..1]),
        [["editor", "file:///tmp/a%20%25u%20b.txt"]]
    );
    assert_eq!(
        entry("editor %i %c %k 100%% %d %u").command_lines(&[]),
        [[
            "editor",
            "--icon",
            "accessories-text-editor",
            "Editor de texto",
            "/usr/share/applications/editor.desktop",
            "100%"
        ]]
    );
    assert_eq!(entry("editor").command_lines(&files), [["editor"]]);
    assert_eq!(
        entry("editor --title \"\" %f").command_lines(&files[..1]),
        [["editor", "--title", "", "/tmp/a %u b.txt"]]
    );
    assert_eq!(
        entry("\"/opt/my app/run\" %f").program().as_deref(),
        Some("/opt/my app/run")
    );
    let latin1 = PathBuf::from(OsString::from_vec(b"/t/caf\xe9.txt".to_vec()));
    assert_eq!(
        entry("editor %f").command_lines(std::slice::from_ref(&latin1)),
        [vec![OsString::from("editor"), latin1.into_os_string()]]
    );
}

#[test]
fn command_lines_refuse_invalid_exec_and_never_return_an_empty_argv() {
    let files = [PathBuf::from("/a"), PathBuf::from("/b")];
    assert!(entry("app %x %F").command_lines(&files).is_empty());
    assert!(entry("app --files=%F").command_lines(&files).is_empty());
    assert!(entry("%f").command_lines(&[]).is_empty());
    let relative = entry("rm %f").command_lines(&[PathBuf::from("-rf")]);
    assert!(relative[0][1].to_string_lossy().ends_with("/-rf") && relative[0][1] != "-rf");
}

#[test]
fn a_quoted_field_code_still_gives_one_argument_per_file() {
    let files = [PathBuf::from("/home/a/My File.txt")];
    assert_eq!(
        entry("app \"%f\"").command_lines(&files),
        [["app", "/home/a/My File.txt"]]
    );
    assert_eq!(
        entry(r#""/opt/my app/run" --title "%c" %U"#).command_lines(&files),
        [[
            "/opt/my app/run",
            "--title",
            "Editor de texto",
            "file:///home/a/My%20File.txt"
        ]]
    );
}

#[test]
fn a_file_name_never_lands_inside_a_longer_quoted_argument() {
    let hostile = [PathBuf::from("/tmp/a$(touch x).txt")];
    for exec in [
        r#"sh -c "viewer %f""#,
        r#"sh -c "viewer %u""#,
        r#"sh -c "it\"s %f""#,
        r#"sh -c "viewer "%f"#,
    ] {
        assert!(entry(exec).command_lines(&hostile).is_empty(), "{exec}");
    }
    assert_eq!(
        entry(r#"sh -c "v \"$1\"" v %f"#).command_lines(&hostile),
        [["sh", "-c", "v \"$1\"", "v", "/tmp/a$(touch x).txt"]]
    );
}

#[test]
fn id_turns_subdirectories_into_dashes() {
    let id = id(
        Path::new("/usr/share/applications"),
        Path::new("/usr/share/applications/kde/foo.desktop"),
    );
    assert_eq!(id.as_deref(), Some("kde-foo.desktop"));
}
