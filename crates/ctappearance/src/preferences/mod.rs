#[cfg(target_os = "linux")]
mod bus;
pub mod files;
#[cfg(target_os = "linux")]
mod inotify;
#[cfg(target_os = "macos")]
mod poll;
mod setting;

use std::io;
use std::sync::{Mutex, Once, PoisonError, RwLock};

use ctdesign::Rgba;

use crate::{AppearanceConfig, Resolved, config_dir, resolve};

#[cfg(target_os = "linux")]
pub use bus::{BUS_NAME, METHOD_TIMEOUT, OBJECT_PATH, appearance_dict};
pub use setting::{Setting, ValueKind};

#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    Keys { domain: String, keys: Vec<String> },
    Appearance(SystemAppearance),
}

#[derive(Debug, Clone, PartialEq)]
pub struct SystemAppearance {
    pub config: AppearanceConfig,
    pub dominant: Option<Rgba>,
    pub bar_luma: Option<f32>,
    pub(crate) source: String,
}

impl SystemAppearance {
    pub fn resolved(&self, native_lights: bool) -> Resolved {
        resolve(&self.config, self.dominant, native_lights)
    }

    pub fn tint_neutral(&self) -> bool {
        self.resolved(false).wallpaper_tinting.is_none()
    }
}

type Subscriber = Box<dyn Fn(&Change) + Send + Sync>;

static CURRENT: RwLock<Option<SystemAppearance>> = RwLock::new(None);
// The read the app last got before the watcher ran, so a change since then is still published.
static HANDED: Mutex<Option<SystemAppearance>> = Mutex::new(None);
static SUBSCRIBERS: Mutex<Vec<Subscriber>> = Mutex::new(Vec::new());

/// The `<domain>.domain` table ([`files::table`]); empty when it cannot be read. Read from the file, which its one
/// writer replaces whole.
pub fn read(domain: &str) -> toml::Table {
    files::table(&config_dir(), domain).unwrap_or_else(|error| {
        tracing::warn!(domain, %error, "settings not read; using the defaults");
        toml::Table::new()
    })
}

pub fn write(domain: &str, key: &str, value: toml::Value) -> io::Result<()> {
    #[cfg(target_os = "linux")]
    if let Some(answer) =
        bus::Bus::get().and_then(|bus| bus::answered(bus.write(domain, key, &value)))
    {
        return answer;
    }
    files::write(&config_dir(), domain, key, value)
}

pub fn delete(domain: &str, key: &str) -> io::Result<()> {
    #[cfg(target_os = "linux")]
    if let Some(answer) = bus::Bus::get().and_then(|bus| bus::answered(bus.delete(domain, key))) {
        return answer;
    }
    files::delete(&config_dir(), domain, key)
}

pub fn domains() -> Vec<String> {
    files::domains(&config_dir())
}

/// The whole appearance at once: the watcher's last value while one runs, else read now.
pub fn appearance() -> SystemAppearance {
    let current = CURRENT
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    current.unwrap_or_else(|| {
        let read = files::appearance();
        *HANDED.lock().unwrap_or_else(PoisonError::into_inner) = Some(read.clone());
        read
    })
}

/// Calls `on_change` on the watcher's thread for the rest of the process; the first call starts the watcher.
pub fn subscribe(on_change: impl Fn(&Change) + Send + Sync + 'static) {
    SUBSCRIBERS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(Box::new(on_change));
    static STARTED: Once = Once::new();
    STARTED.call_once(start);
}

fn start() {
    let handed = HANDED.lock().unwrap_or_else(PoisonError::into_inner).take();
    *CURRENT.write().unwrap_or_else(PoisonError::into_inner) =
        Some(handed.unwrap_or_else(files::appearance));
    #[cfg(target_os = "linux")]
    if bus::Bus::get().is_some_and(|bus| bus.watch(publish, watch_files)) {
        return;
    }
    watch_files();
}

fn watch_files() {
    publish(Change::Appearance(files::appearance()));
    let baseline = |appearance| publish(Change::Appearance(appearance));
    if let Err(error) = files::watch_from(baseline, publish) {
        tracing::warn!(%error, "not watching the settings folder");
    }
}

fn publish(change: Change) {
    if let Change::Appearance(appearance) = &change {
        let mut current = CURRENT.write().unwrap_or_else(PoisonError::into_inner);
        if current.as_ref() == Some(appearance) {
            return;
        }
        *current = Some(appearance.clone());
    }
    for subscriber in SUBSCRIBERS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
    {
        subscriber(&change);
    }
}

/// The keys whose value differs between `old` and `new`, added and removed ones included.
pub fn changed_keys(old: &toml::Table, new: &toml::Table) -> Vec<String> {
    let changed = new
        .iter()
        .filter(|(key, value)| old.get(*key) != Some(value));
    let removed = old.iter().filter(|(key, _)| !new.contains_key(*key));
    changed.chain(removed).map(|(key, _)| key.clone()).collect()
}

/// A TOML value literal, as `toml::Value`'s `Display` writes it and the D-Bus `Write` carries it.
pub fn parse_value(literal: &str) -> Result<toml::Value, toml::de::Error> {
    let mut table = toml::from_str::<toml::Table>(&format!("value = {literal}"))?;
    match (table.remove("value"), table.is_empty()) {
        (Some(value), true) => Ok(value),
        _ => Err(serde::de::Error::custom("not one value")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changed_keys_lists_added_removed_and_different_values_only() {
        let old: toml::Table = toml::from_str("a = 1\nb = 2\nc = 3").unwrap();
        let new: toml::Table = toml::from_str("a = 1\nb = 5\nd = 4").unwrap();
        let mut keys = changed_keys(&old, &new);
        keys.sort();
        assert_eq!(keys, ["b", "c", "d"]);
        assert!(changed_keys(&old, &old).is_empty());
    }

    #[test]
    fn a_value_survives_its_literal() {
        let table: toml::Table = toml::from_str("v = { a = [1, 2], b = \"x\\\"y\" }").unwrap();
        let value = &table["v"];
        assert_eq!(&parse_value(&value.to_string()).unwrap(), value);
        assert!(parse_value("1\nother = 2").is_err());
    }
}
