use super::*;

#[test]
fn a_changed_domain_is_named_and_a_replaced_folder_is_watched_again_without_being_made() {
    let root = std::env::temp_dir().join(format!("ctappearance-inotify-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (config, data) = (root.join("config"), root.join("data"));
    let mut watcher = Watcher::new(&config, &data).unwrap();
    std::fs::write(config.join("dock.domain"), "a = 1").unwrap();
    let changed = watcher.wait(Duration::from_secs(5)).unwrap();
    assert_eq!(changed, Some(vec!["dock".to_owned()]));

    std::fs::rename(&config, root.join("moved")).unwrap();
    let replacement = config.clone();
    let restore = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        assert!(!replacement.exists(), "the watcher made the folder again");
        std::fs::create_dir(&replacement).unwrap();
    });
    assert_eq!(watcher.wait(Duration::from_secs(5)).unwrap(), None);
    restore.join().unwrap();

    std::fs::write(config.join("dock.domain"), "a = 1").unwrap();
    watcher.wait(Duration::from_secs(5)).unwrap();
    std::fs::remove_dir_all(&data).unwrap();
    std::fs::write(config.join("dock.domain"), "a = 2").unwrap();
    let changed = watcher.wait(Duration::from_secs(5)).unwrap();
    assert_eq!(changed, Some(vec!["dock".to_owned()]));
    std::fs::remove_dir_all(root).unwrap();
}
