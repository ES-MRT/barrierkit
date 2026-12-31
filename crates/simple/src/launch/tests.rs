use super::*;

#[test]
fn a_program_gets_the_token_or_none_and_a_bad_exec_is_refused() {
    let out = std::env::temp_dir().join(format!("bk-launch-{}", std::process::id()));
    let entry = DesktopEntry {
        id: "org.example.App.desktop".into(),
        exec: format!(
            "sh -c \"echo \\$XDG_ACTIVATION_TOKEN >'{}'\"",
            out.display()
        ),
        ..DesktopEntry::default()
    };
    for (token, written) in [(Some("abc"), "abc\n"), (None, "\n")] {
        for mut child in launch(&entry, None, &[], token).unwrap() {
            child.wait().unwrap();
        }
        assert_eq!(std::fs::read_to_string(&out).unwrap(), written);
    }
    let _ = std::fs::remove_file(&out);
    let bad = DesktopEntry {
        exec: "viewer \"%f and more\"".into(),
        ..entry
    };
    let refused = launch(&bad, None, &[], None).unwrap_err();
    assert_eq!(refused.kind(), io::ErrorKind::InvalidData);
}
