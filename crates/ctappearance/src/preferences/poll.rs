use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

const POLL: Duration = Duration::from_secs(1);

// shortcut: polls the two folders each second; FSEvents would wake only on a change.
pub(crate) struct Watcher {
    folders: [PathBuf; 2],
    seen: BTreeMap<PathBuf, SystemTime>,
}

impl Watcher {
    pub(crate) fn new(config_dir: &Path, data_dir: &Path) -> io::Result<Self> {
        let folders = [config_dir.to_owned(), data_dir.to_owned()];
        let seen = stamps(&folders);
        Ok(Self { folders, seen })
    }

    /// Returns the domains whose file changed (none for `wallpaper.state` or once `timeout` passes); `Some` always,
    /// as `inotify::Watcher::wait`'s `None` (read every domain) never arises here.
    pub(crate) fn wait(&mut self, timeout: Duration) -> io::Result<Option<Vec<String>>> {
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            std::thread::sleep(POLL);
            // A missing folder keeps the last values until one takes its place.
            if !self.folders[0].is_dir() {
                continue;
            }
            let now = stamps(&self.folders);
            if now != self.seen {
                let changed = changed_domains(&self.seen, &now);
                self.seen = now;
                return Ok(Some(changed));
            }
        }
        Ok(Some(Vec::new()))
    }
}

fn changed_domains(
    old: &BTreeMap<PathBuf, SystemTime>,
    new: &BTreeMap<PathBuf, SystemTime>,
) -> Vec<String> {
    let changed = new
        .iter()
        .filter(|(path, time)| old.get(*path) != Some(time));
    let removed = old.iter().filter(|(path, _)| !new.contains_key(*path));
    changed
        .chain(removed)
        .filter(|(path, _)| {
            path.extension()
                .is_some_and(|extension| extension == "domain")
        })
        .filter_map(|(path, _)| Some(path.file_stem()?.to_str()?.to_owned()))
        .collect()
}

fn stamps([config, data]: &[PathBuf; 2]) -> BTreeMap<PathBuf, SystemTime> {
    let domains = std::fs::read_dir(config)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "domain")
        });
    domains
        .chain(std::iter::once(data.join("wallpaper.state")))
        .filter_map(|path| Some((path.clone(), path.metadata().ok()?.modified().ok()?)))
        .collect()
}
