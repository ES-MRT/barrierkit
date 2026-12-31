use freya_testing::TestingRunner;
use torin::prelude::Size2D;

use super::*;

#[test]
fn an_older_domain_file_moves_to_the_new_folder_once() {
    let root = std::env::temp_dir().join(format!("bk-moved-{}", std::process::id()));
    let (shared, folder) = (root.join("malaysia"), root.join("notes"));
    std::fs::create_dir_all(&shared).unwrap();
    std::fs::write(shared.join("notes.domain"), "old").unwrap();

    let path = moved(&shared, &folder, "notes.domain");
    assert_eq!(path, folder.join("notes.domain"));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "old");
    assert!(!shared.join("notes.domain").exists());

    std::fs::write(shared.join("notes.domain"), "stale").unwrap();
    let again = moved(&shared, &folder, "notes.domain");
    assert_eq!(std::fs::read_to_string(again).unwrap(), "old");
    assert_eq!(
        moved(&shared, &shared, "notes.domain"),
        shared.join("notes.domain")
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_setting_of_another_type_leaves_the_others() {
    #[derive(serde::Deserialize, Default, Debug, PartialEq)]
    #[serde(default)]
    struct Settings {
        size: u32,
        name: String,
        shown: bool,
    }
    let keys = toml::from_str("size = 'big'\nname = 'a'\nshown = 3").unwrap();
    let settings: Settings = from_settings("notes", keys);
    assert_eq!(
        settings,
        Settings {
            name: "a".to_owned(),
            ..Settings::default()
        }
    );
}

#[test]
fn a_value_that_could_not_be_saved_waits_for_the_next_flush() {
    let (timers, queue) = Timers::for_tests();
    let (window, ()) = TestingRunner::new(
        rect,
        Size2D::new(10.0, 10.0),
        move |runner| {
            runner.provide_root_context(move || timers);
        },
        1.0,
    );
    window.run_in(|| write_later("notes", "count", &5));
    write_pending(|_, _, _| Err(io::ErrorKind::StorageFull.into()));
    assert!(pending("notes", "count"));
    window.run_in(|| write_later("notes", "name", &"a"));
    assert_eq!(queue.borrow().len(), 1);
    let saved = RefCell::new(Vec::new());
    write_pending(|_, key, value| {
        saved.borrow_mut().push((key.to_owned(), value));
        Ok(())
    });
    assert!(!pending("notes", "count"));
    assert!(saved.borrow().contains(&("count".to_owned(), 5.into())));
}

thread_local! {
    static STORED: Cell<Option<State<u32>>> = const { Cell::new(None) };
    static SEEN: Cell<u32> = const { Cell::new(0) };
}

fn writer() -> impl IntoElement {
    STORED.set(Some(use_app_storage("count", 0u32)));
    rect()
}

fn reader() -> impl IntoElement {
    SEEN.set(*use_app_storage("count", 0u32).read());
    rect()
}

#[test]
fn two_windows_share_one_stored_value() {
    let size = Size2D::new(10.0, 10.0);
    let (mut first, ()) = TestingRunner::new(writer, size, |_| {}, 1.0);
    let (mut second, ()) = TestingRunner::new(reader, size, |_| {}, 1.0);
    first.sync_and_update();
    second.sync_and_update();
    first.run_in(|| STORED.get().unwrap().set(5));
    first.sync_and_update();
    second.sync_and_update();
    assert_eq!(SEEN.get(), 5);
}
