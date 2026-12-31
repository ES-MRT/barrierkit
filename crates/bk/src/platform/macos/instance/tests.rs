use super::*;

#[test]
fn a_second_run_hands_its_uris_to_the_first() {
    let dir = std::env::temp_dir().join(format!("bk-instance-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (sender, received) = std::sync::mpsc::channel();
    assert!(
        claim_in(&dir, "com.example.notes", &[], move |uris| {
            let _ = sender.send(uris);
        })
        .unwrap()
    );
    let uris = [
        "file:///tmp/a%20b".to_owned(),
        "https://example.org".to_owned(),
    ];
    assert!(!claim_in(&dir, "com.example.notes", &uris, |_| {}).unwrap());
    assert!(!claim_in(&dir, "com.example.notes", &[], |_| {}).unwrap());
    let wait = Duration::from_secs(5);
    assert_eq!(received.recv_timeout(wait).unwrap(), uris);
    assert!(received.recv_timeout(wait).unwrap().is_empty());
    std::fs::remove_dir_all(dir).unwrap();
}
