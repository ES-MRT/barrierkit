use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Mutex, OnceLock};

use ctappearance::preferences::{self, Change};
use freya_core::prelude::*;
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::{
    lock,
    platform::{SETTINGS_WRITE_DELAY, Timers, app_folders, calloop::channel},
};

#[derive(Clone, Copy)]
pub(crate) struct DefaultsRevision(pub(crate) State<u64>);

static WATCHED_DOMAINS: Mutex<Vec<String>> = Mutex::new(Vec::new());
static APP_ID: OnceLock<String> = OnceLock::new();

impl DefaultsRevision {
    pub(crate) fn concerns(change: &Change) -> bool {
        match change {
            Change::Appearance(_) => true,
            Change::Keys { domain, .. } => {
                domain == "window" || lock(&WATCHED_DOMAINS).contains(domain)
            }
        }
    }
}

/// The preferences' changes, delivered on the event loop the channel joins.
pub(crate) fn changes() -> channel::Channel<Change> {
    let (sender, changes) = channel::channel();
    let sender = Mutex::new(sender);
    preferences::subscribe(move |change| {
        let _ = lock(&sender).send(change.clone());
    });
    changes
}

pub(crate) fn record_app_id(app_id: &str) {
    APP_ID.get_or_init(|| migrated(app_id).to_owned());
}

pub(crate) fn app_id() -> &'static str {
    APP_ID.get().map_or("", String::as_str)
}

/// SwiftUI's `@AppStorage`: `key` of the app's `<app_id>.domain`, one value for every window, saved shortly after it
/// changes and read again when the file changes. Before the app runs (a test) it lives in memory only.
pub fn use_app_storage<T>(key: &'static str, default: T) -> State<T>
where
    T: Serialize + DeserializeOwned + Clone + PartialEq + 'static,
{
    let domain = use_hook(|| {
        let domain = APP_ID.get().map(String::as_str);
        if let Some(domain) = domain {
            watch(domain.to_owned());
        }
        domain
    });
    let revision =
        try_consume_root_context::<DefaultsRevision>().map(|DefaultsRevision(revision)| revision);
    let shared = use_hook(|| {
        let seen = revision.map_or(0, |revision| *revision.peek());
        shared_storage(domain, key, seen, default)
    });
    let value = shared.value;
    use_side_effect(move || {
        let current = value.read().clone();
        let revision = revision.map_or(0, |revision| *revision.read());
        shared.sync(domain, key, current, revision);
    });
    value
}

struct SharedStorage<T> {
    value: State<T>,
    saved: RefCell<T>,
    seen_revision: Cell<u64>,
}

thread_local! {
    static APP_STORAGE: RefCell<HashMap<&'static str, Rc<dyn Any>>> = RefCell::default();
    static PENDING_WRITES: RefCell<HashMap<&'static str, toml::Table>> = RefCell::default();
    static FLUSH_DUE: Cell<bool> = const { Cell::new(false) };
}

fn shared_storage<T: DeserializeOwned + Clone + 'static>(
    domain: Option<&str>,
    key: &'static str,
    seen_revision: u64,
    default: T,
) -> Rc<SharedStorage<T>> {
    APP_STORAGE.with_borrow_mut(|storage| {
        let entry = storage.entry(key).or_insert_with(|| {
            let value = domain
                .and_then(|domain| stored(domain, key))
                .unwrap_or(default);
            Rc::new(SharedStorage {
                value: State::create_global(value.clone()),
                saved: RefCell::new(value),
                seen_revision: Cell::new(seen_revision),
            })
        });
        entry
            .clone()
            .downcast()
            .expect("one key of app storage keeps one type")
    })
}

impl<T: Serialize + DeserializeOwned + Clone + PartialEq + 'static> SharedStorage<T> {
    // A value not yet written wins over the file, so a reload never undoes the user's last change.
    fn sync(&self, domain: Option<&'static str>, key: &'static str, current: T, revision: u64) {
        let Some(domain) = domain else { return };
        if *self.saved.borrow() != current {
            self.saved.replace(current.clone());
            write_later(domain, key, &current);
        }
        if self.seen_revision.replace(revision) == revision || pending(domain, key) {
            return;
        }
        if let Some(on_disk) = stored::<T>(domain, key)
            && *self.saved.borrow() != on_disk
        {
            self.saved.replace(on_disk.clone());
            let mut value = self.value;
            value.set(on_disk);
        }
    }
}

fn write_later<T: Serialize>(domain: &'static str, key: &str, value: &T) {
    let value = match toml::Value::try_from(value) {
        Ok(value) => value,
        Err(error) => {
            return tracing::warn!(domain, %error, key, "saving a setting");
        }
    };
    PENDING_WRITES.with_borrow_mut(|pending| {
        pending
            .entry(domain)
            .or_default()
            .insert(key.to_owned(), value);
    });
    if !FLUSH_DUE.replace(true) {
        Timers::get().after(SETTINGS_WRITE_DELAY, flush_app_storage);
    }
}

fn pending(domain: &str, key: &str) -> bool {
    PENDING_WRITES.with_borrow(|pending| {
        pending
            .get(domain)
            .is_some_and(|keys| keys.contains_key(key))
    })
}

/// Writes every `use_app_storage` change still waiting for its delay; the app calls it when it quits.
pub(crate) fn flush_app_storage() {
    FLUSH_DUE.set(false);
    write_pending(preferences::write);
}

// A value that could not be written stays pending: a reload keeps it, and the next flush tries it again.
fn write_pending(write: impl Fn(&str, &str, toml::Value) -> io::Result<()>) {
    for (domain, keys) in PENDING_WRITES.take() {
        for (key, value) in keys {
            if let Err(error) = write(domain, &key, value.clone()) {
                tracing::warn!(domain, key, %error, "saving settings");
                PENDING_WRITES.with_borrow_mut(|pending| {
                    pending
                        .entry(domain)
                        .or_default()
                        .entry(key)
                        .or_insert(value);
                });
            }
        }
    }
}

fn stored<T: DeserializeOwned>(domain: &str, key: &str) -> Option<T> {
    preferences::read(domain).remove(key)?.try_into().ok()
}

pub fn use_defaults<T>(app_id: &'static str) -> Memo<T>
where
    T: DeserializeOwned + Default + PartialEq + Clone + 'static,
{
    use_hook(|| watch(migrated(app_id).to_owned()));
    reload_on_revision(move || load_defaults(app_id))
}

/// `load()` again whenever one of `files`, each a `<domain>.domain` settings file, changes.
pub fn use_watched<T: PartialEq + Clone + 'static>(
    files: impl FnOnce() -> Vec<PathBuf>,
    load: impl Fn() -> T + 'static,
) -> Memo<T> {
    use_hook(|| {
        files()
            .iter()
            .filter(|file| {
                file.extension()
                    .is_some_and(|extension| extension == "domain")
            })
            .filter_map(|file| Some(file.file_stem()?.to_str()?.to_owned()))
            .for_each(watch);
    });
    reload_on_revision(load)
}

fn watch(domain: String) {
    let mut watched = lock(&WATCHED_DOMAINS);
    if !watched.contains(&domain) {
        watched.push(domain);
    }
}

fn reload_on_revision<T: PartialEq + Clone + 'static>(load: impl Fn() -> T + 'static) -> Memo<T> {
    let revision = try_consume_root_context::<DefaultsRevision>();
    use_memo(move || {
        if let Some(DefaultsRevision(revision)) = revision {
            revision.read();
        }
        load()
    })
}

/// `app_id`, the app's domain, once an older `<app_id>.domain` in the app's own folder joins the system's domains.
pub(crate) fn migrated(app_id: &str) -> &str {
    let (settings, _) = app_folders(app_id);
    moved(
        &settings,
        &ctappearance::config_dir(),
        &format!("{app_id}.domain"),
    );
    app_id
}

pub(crate) fn restoration_file(app_id: &str, name: &str) -> PathBuf {
    let (_, state) = app_folders(app_id);
    moved(&ctappearance::data_dir(), &state, &format!("{name}.state"))
}

fn moved(shared: &Path, folder: &Path, name: &str) -> PathBuf {
    let (old, new) = (shared.join(name), folder.join(name));
    if old == new || new.exists() || !old.exists() {
        return new;
    }
    match ctappearance::create_private_dir(folder).and_then(|()| std::fs::rename(&old, &new)) {
        Ok(()) => new,
        Err(error) => {
            tracing::warn!(path = %old.display(), %error, "moving settings to the app's folder");
            old
        }
    }
}

pub fn read_toml<T: DeserializeOwned + Default>(path: &Path) -> T {
    try_read_toml(path).unwrap_or_else(|error| {
        tracing::warn!(path = %path.display(), %error, "unreadable file, using defaults");
        T::default()
    })
}

// A missing file is the defaults; a file that exists but cannot be read or parsed is an error, so a save never
// replaces it.
fn try_read_toml<T: DeserializeOwned + Default>(path: &Path) -> io::Result<T> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(T::default()),
        Err(error) => return Err(error),
    };
    toml::from_str(&text).map_err(|error| {
        back_up(path);
        io::Error::new(io::ErrorKind::InvalidData, error)
    })
}

fn back_up(path: &Path) {
    let mut backup = path.as_os_str().to_owned();
    backup.push(".bak");
    if Path::new(&backup).exists() {
        return;
    }
    if let Err(error) = std::fs::copy(path, &backup) {
        tracing::warn!(path = %path.display(), %error, "backing up invalid TOML");
    }
}

pub fn write_toml<T: Serialize>(path: &Path, value: &T) -> io::Result<()> {
    let text = toml::to_string(value).map_err(io::Error::other)?;
    ctappearance::replace_file(path, text.as_bytes(), 0o644)
}

pub fn load_defaults<T: DeserializeOwned + Default>(app_id: &str) -> T {
    from_settings(app_id, preferences::read(migrated(app_id)))
}

// A key of another type takes its default and leaves the rest, as `UserDefaults` reads each key by itself.
fn from_settings<T: DeserializeOwned + Default>(app_id: &str, mut keys: toml::Table) -> T {
    let read = |keys: toml::Table| toml::Value::Table(keys).try_into::<T>();
    if let Ok(settings) = read(keys.clone()) {
        return settings;
    }
    keys.retain(|key, value| {
        read(toml::Table::from_iter([(key.to_owned(), value.clone())]))
            .inspect_err(|error| tracing::warn!(app_id, key, %error, "unreadable setting"))
            .is_ok()
    });
    read(keys).unwrap_or_default()
}

/// `UserDefaults.set(_:forKey:)`: saves `key` of the app's `<app_id>.domain`, keeping its other keys.
pub fn set_default<T: Serialize>(app_id: &str, key: &str, value: &T) -> io::Result<()> {
    let value = toml::Value::try_from(value).map_err(io::Error::other)?;
    preferences::write(migrated(app_id), key, value)
}

#[cfg(test)]
mod tests {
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
}
