use std::collections::BTreeMap;
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::{
    config::{
        create_private_dir, local_time, parse_or_default, replace_file, system_scheme,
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
// no lock file behind; a file that exists but does not parse is kept, with a backup, rather than replaced.
fn update(dir: &Path, domain: &str, change: impl FnOnce(&mut toml::Table)) -> io::Result<()> {
    let path = path(dir, domain).ok_or(io::ErrorKind::InvalidInput)?;
    create_private_dir(dir)?;
    let lock = File::open(dir)?;
    lock.lock()?;
    let mut table: toml::Table = toml::from_str(&read(dir, domain)?).map_err(|error| {
        back_up(&path);
        io::Error::new(io::ErrorKind::InvalidData, error)
    })?;
    let before = table.clone();
    change(&mut table);
    if table == before {
        return Ok(());
    }
    let text = toml::to_string(&table).map_err(io::Error::other)?;
    replace_file(&path, text.as_bytes(), 0o644)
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

pub(crate) fn appearance() -> SystemAppearance {
    let source = read(&config_dir(), "appearance").unwrap_or_else(|error| {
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
pub fn watch(mut on_change: impl FnMut(Change) + Send + 'static) -> io::Result<()> {
    let config = config_dir();
    let mut watcher = Watcher::new(&config, &data_dir())?;
    let mut seen = Seen::scan(&config, &Seen::default());
    std::thread::Builder::new()
        .name("preferences".into())
        .spawn(move || {
            loop {
                if let Err(error) = watcher.wait(until_next_hour()) {
                    return tracing::warn!(%error, "stopped watching the settings folder");
                }
                let now = Seen::scan(&config, &seen);
                seen.changes(&now).into_iter().for_each(&mut on_change);
                seen = now;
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
    // A file that does not parse keeps its last table, so a hand edit in progress removes no key.
    fn scan(dir: &Path, last: &Seen) -> Seen {
        let tables = domains(dir)
            .into_iter()
            .filter_map(|domain| {
                let parsed = read(dir, &domain).ok()?.parse::<toml::Table>();
                let table = parsed.ok().or_else(|| last.tables.get(&domain).cloned())?;
                Some((domain, table))
            })
            .collect();
        Seen {
            tables,
            appearance: Some(appearance()),
        }
    }

    fn changes(&self, now: &Seen) -> Vec<Change> {
        let empty = toml::Table::new();
        let appearance = now
            .appearance
            .clone()
            .filter(|appearance| self.appearance.as_ref() != Some(appearance))
            .map(Change::Appearance);
        let domains = self.tables.keys().chain(
            now.tables
                .keys()
                .filter(|domain| !self.tables.contains_key(*domain)),
        );
        let keys = domains.filter_map(|domain| {
            let keys = changed_keys(
                self.tables.get(domain).unwrap_or(&empty),
                now.tables.get(domain).unwrap_or(&empty),
            );
            (!keys.is_empty()).then(|| Change::Keys {
                domain: domain.clone(),
                keys,
            })
        });
        appearance.into_iter().chain(keys).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        delete(&dir, "n", "apps.other.badge").unwrap();
        delete(&dir, "n", "missing.parent.key").unwrap();
        delete(&dir, "nosuch", "key").unwrap();
        for bad in ["", "a.\"\".b"] {
            let error = write(&dir, "n", bad, 3.into()).unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::InvalidInput, "{bad:?}");
        }
        assert_eq!(domains(&dir), ["n"]);
        assert!(
            std::fs::read_dir(&dir).unwrap().count() == 1,
            "no lock or temporary file is left"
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
    fn writing_into_an_unparsable_file_keeps_it_and_its_first_backup() {
        let dir = folder("invalid");
        let file = dir.join("hello.domain");
        std::fs::write(&file, "first = [").unwrap();
        assert!(write(&dir, "hello", "bold", true.into()).is_err());
        std::fs::write(&file, "second = [").unwrap();
        assert!(delete(&dir, "hello", "bold").is_err());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "second = [");
        assert_eq!(
            std::fs::read_to_string(dir.join("hello.domain.bak")).unwrap(),
            "first = ["
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_scan_reports_changed_keys_per_domain_and_an_unparsable_file_keeps_its_keys() {
        let dir = folder("scan");
        std::fs::write(dir.join("dock.domain"), "size = 1\nleft = true").unwrap();
        let first = Seen::scan(&dir, &Seen::default());
        std::fs::write(dir.join("dock.domain"), "size = 2\nleft = true").unwrap();
        std::fs::write(dir.join("new.domain"), "a = 1").unwrap();
        std::fs::write(dir.join("dock.domain.lock"), "").unwrap();
        let second = Seen::scan(&dir, &first);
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
            keys(first.changes(&second)),
            [
                ("dock".into(), vec!["size".into()]),
                ("new".into(), vec!["a".into()])
            ]
        );
        std::fs::write(dir.join("dock.domain"), "size = [").unwrap();
        assert!(keys(second.changes(&Seen::scan(&dir, &second))).is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
