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

    /// Returns when a settings file or `wallpaper.state` changed, or once `timeout` passes.
    pub(crate) fn wait(&mut self, timeout: Duration) -> io::Result<()> {
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            std::thread::sleep(POLL);
            let now = stamps(&self.folders);
            if now != self.seen {
                self.seen = now;
                return Ok(());
            }
        }
        Ok(())
    }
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
