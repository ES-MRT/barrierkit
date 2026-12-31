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
mod tests;
