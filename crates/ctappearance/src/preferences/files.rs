use std::collections::BTreeMap;
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::{
    config::{
        create_private_dir, local_time, parse_or_default, rename_over, replace_file, system_scheme,
        wallpaper_on_disk,
    },
    config_dir, data_dir,
    preferences::{Change, SystemAppearance, changed_keys},
};

#[cfg(target_os = "linux")]
use crate::preferences::inotify::Watcher;
#[cfg(target_os = "macos")]
use crate::preferences::poll::Watcher;

const EXTENSION: &str = ".domain";

/// `<dir>/<domain>.domain`; `None` when `domain` could name another folder or a hidden file.
pub fn path(dir: &Path, domain: &str) -> Option<PathBuf> {
    let valid = !domain.is_empty() && !domain.starts_with('.') && !domain.contains(['/', '\0']);
    valid.then(|| dir.join(format!("{domain}{EXTENSION}")))
}

/// The domain's TOML text; empty when the file is missing.
pub fn read(dir: &Path, domain: &str) -> io::Result<String> {
    let path = path(dir, domain).ok_or(io::ErrorKind::InvalidInput)?;
    match std::fs::read_to_string(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(String::new()),
        read => read,
    }
}

/// The domain's table; when its file does not parse, the last one a write saved (`<file>.bak`), else empty.
pub fn table(dir: &Path, domain: &str) -> io::Result<toml::Table> {
    let path = path(dir, domain).ok_or(io::ErrorKind::InvalidInput)?;
    match parsed(dir, domain) {
        Err(error) if error.kind() == io::ErrorKind::InvalidData => {
            tracing::warn!(domain, %error, "invalid settings; using the last saved ones");
            Ok(last_saved(&path).unwrap_or_default())
        }
        table => table,
    }
}

fn parsed(dir: &Path, domain: &str) -> io::Result<toml::Table> {
    read(dir, domain)?
        .parse()
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

/// Saves `value` at `key`, a TOML key path (`apps."org.gnome.Nautilus".sound`), creating the tables on the way.
pub fn write(dir: &Path, domain: &str, key: &str, value: toml::Value) -> io::Result<()> {
    let path = key_path(key)?;
    update(dir, domain, |table| {
        let (leaf, parents) = path.split_last().expect("a key path has a leaf");
        let parent = parents.iter().fold(table, |table, name| {
            let entry = table
                .entry(name.as_str())
                .or_insert_with(|| toml::Table::new().into());
            if !entry.is_table() {
                *entry = toml::Table::new().into();
            }
            entry
                .as_table_mut()
                .expect("the entry was just made a table")
        });
        parent.insert(leaf.clone(), value);
    })
}

/// Removes `key`, a TOML key path; a missing table on the way removes nothing.
pub fn delete(dir: &Path, domain: &str, key: &str) -> io::Result<()> {
    let path = key_path(key)?;
    update(dir, domain, |table| {
        let (leaf, parents) = path.split_last().expect("a key path has a leaf");
        let parent = parents.iter().try_fold(table, |table, name| {
            table.get_mut(name.as_str())?.as_table_mut()
        });
        if let Some(parent) = parent {
            parent.remove(leaf);
        }
    })
}

// A key that does not parse as one TOML key path is one literal key, so a plain key never changes meaning.
fn key_path(key: &str) -> io::Result<Vec<String>> {
    let mut path = Vec::new();
    let mut table = format!("{key} = 0").parse::<toml::Table>().ok();
    while let Some(single) = table.take().filter(|table| table.len() == 1) {
        let (name, value) = single.into_iter().next().expect("one entry");
        path.push(name);
        table = value.try_into().ok();
    }
    if path.is_empty() {
        path.push(key.to_owned());
    }
    match path.iter().any(String::is_empty) {
        true => Err(io::ErrorKind::InvalidInput.into()),
        false => Ok(path),
    }
}

pub fn domains(dir: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut domains: Vec<String> = entries
        .flatten()
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter_map(|name| Some(name.strip_suffix(EXTENSION)?.to_owned()))
        .filter(|domain| path(dir, domain).is_some())
        .collect();
    domains.sort();
    domains
}

// The folder's flock keeps two writers from each reading a file and saving over the other's change, and leaves
// no lock file behind. A file that does not parse is copied to `<file>.broken` before the write starts again from
// the last table that parsed, or from an empty one, so the user's save wins and their text survives in `.broken`.
fn update(dir: &Path, domain: &str, change: impl FnOnce(&mut toml::Table)) -> io::Result<()> {
    let path = path(dir, domain).ok_or(io::ErrorKind::InvalidInput)?;
    create_private_dir(dir)?;
    let lock = File::open(dir)?;
    lock.lock()?;
    remove_temporaries(dir, &path);
    let mut table = match parsed(dir, domain) {
        Err(error) if error.kind() == io::ErrorKind::InvalidData => {
            tracing::warn!(domain, %error, "invalid settings kept in .broken; saving over them");
            std::fs::copy(&path, beside(&path, ".broken"))?;
            last_saved(&path).unwrap_or_default()
        }
        table => table?,
    };
    let before = table.clone();
    change(&mut table);
    if table == before {
        return Ok(());
    }
    let text = toml::to_string(&table).map_err(io::Error::other)?;
    replace_file(&path, text.as_bytes(), 0o644)?;
    // Read only when the file above, which is on the disk by now, does not parse.
    if let Err(error) = rename_over(&beside(&path, ".bak"), text.as_bytes(), 0o600, false) {
        tracing::warn!(domain, %error, "the last saved settings were not kept");
    }
    Ok(())
}

fn last_saved(path: &Path) -> Option<toml::Table> {
    std::fs::read_to_string(beside(path, ".bak"))
        .ok()?
        .parse()
        .ok()
}

// The watcher keeps each change that parses, hand edits included, as the last saved copy; under the folder's lock
// it never puts an older text over a newer write's.
fn keep_saved(dir: &Path, domain: &str) -> io::Result<()> {
    let path = path(dir, domain).ok_or(io::ErrorKind::InvalidInput)?;
    let lock = File::open(dir)?;
    lock.lock()?;
    let text = read(dir, domain)?;
    let saved = beside(&path, ".bak");
    let kept = std::fs::read_to_string(&saved).is_ok_and(|kept| kept == text);
    match text.parse::<toml::Table>() {
        Ok(table) if !table.is_empty() && !kept => {
            rename_over(&saved, text.as_bytes(), 0o600, false)
        }
        _ => Ok(()),
    }
}

fn beside(path: &Path, suffix: &str) -> PathBuf {
    let mut beside = path.as_os_str().to_owned();
    beside.push(suffix);
    beside.into()
}

// A writer killed between its temporary file and the rename leaves `<file>.<pid>.<n>.tmp`; under the folder's lock
// no other writer of this domain is mid-write.
fn remove_temporaries(dir: &Path, path: &Path) {
    let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
        return;
    };
    let prefix = format!("{name}.");
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let file = entry.file_name();
        if file
            .to_str()
            .is_some_and(|file| file.starts_with(&prefix) && file.ends_with(".tmp"))
        {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

// A text that does not parse gives way to the last saved one, so an app that starts then keeps the user's look; without
// a saved one it goes on as it is, and an app already open keeps its last values.
fn appearance_text(dir: &Path) -> io::Result<String> {
    let text = read(dir, "appearance");
    match &text {
        Ok(valid) if valid.parse::<toml::Table>().is_ok() => text,
        _ => std::fs::read_to_string(dir.join("appearance.domain.bak")).or(text),
    }
}

pub(crate) fn appearance() -> SystemAppearance {
    let source = appearance_text(&config_dir()).unwrap_or_else(|error| {
        tracing::warn!(%error, "appearance not read; using the defaults");
        String::new()
    });
    let (dominant, bar_luma) = wallpaper_on_disk();
    SystemAppearance {
        config: parse_or_default(&source).following_system(system_scheme()),
        dominant,
        bar_luma,
        source,
    }
}

/// Starts the thread that watches `config_dir` and `wallpaper.state` and sends `on_change` what changed: the
/// appearance first, whole, then the keys of each domain. It also wakes when the automatic scheme's hour turns.
pub fn watch(on_change: impl FnMut(Change) + Send + 'static) -> io::Result<()> {
    watch_from(|_| {}, on_change)
}

/// As [`watch`], giving `baseline` the appearance the watcher compares later changes with.
pub(crate) fn watch_from(
    baseline: impl FnOnce(SystemAppearance),
    mut on_change: impl FnMut(Change) + Send + 'static,
) -> io::Result<()> {
    let config = config_dir();
    let mut watcher = Watcher::new(&config, &data_dir())?;
    let mut seen = Seen::default();
    let now = appearance();
    baseline(now.clone());
    seen.refresh(&config, None, now);
    std::thread::Builder::new()
        .name("preferences".into())
        .spawn(move || {
            loop {
                let changed = match watcher.wait(until_next_hour()) {
                    Ok(changed) => changed,
                    Err(error) => {
                        return tracing::warn!(%error, "stopped watching the settings folder");
                    }
                };
                seen.refresh(&config, changed, appearance())
                    .into_iter()
                    .for_each(&mut on_change);
            }
        })?;
    Ok(())
}

fn until_next_hour() -> Duration {
    let seconds = local_time(SystemTime::now())
        .map_or(0, |time| time.tm_min * 60 + time.tm_sec)
        .clamp(0, 3599);
    Duration::from_secs(3600 - seconds as u64)
}

#[derive(Default)]
struct Seen {
    tables: BTreeMap<String, toml::Table>,
    appearance: Option<SystemAppearance>,
}

impl Seen {
    /// Reads the `changed` domains again, or every one with `None`, and returns what changed, `now` first.
    fn refresh(
        &mut self,
        dir: &Path,
        changed: Option<Vec<String>>,
        now: SystemAppearance,
    ) -> Vec<Change> {
        let mut domains = changed.unwrap_or_else(|| {
            domains(dir)
                .into_iter()
                .chain(self.tables.keys().cloned())
                .collect()
        });
        domains.sort();
        domains.dedup();
        let appearance =
            (self.appearance.as_ref() != Some(&now)).then(|| Change::Appearance(now.clone()));
        self.appearance = Some(now);
        let keys: Vec<Change> = domains
            .into_iter()
            .filter_map(|domain| self.reread(dir, domain))
            .collect();
        appearance.into_iter().chain(keys).collect()
    }

    // A file that does not parse keeps its last table, so a hand edit in progress removes no key.
    fn reread(&mut self, dir: &Path, domain: String) -> Option<Change> {
        let table = read(dir, &domain).ok()?.parse::<toml::Table>().ok()?;
        let old = match table.is_empty() {
            true => self.tables.remove(&domain),
            false => self.tables.insert(domain.clone(), table.clone()),
        };
        let keys = changed_keys(&old.unwrap_or_default(), &table);
        if keys.is_empty() {
            return None;
        }
        if let Err(error) = keep_saved(dir, &domain) {
            tracing::warn!(domain, %error, "the last saved settings were not kept");
        }
        Some(Change::Keys { domain, keys })
    }
}

#[cfg(test)]
mod tests {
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
}
