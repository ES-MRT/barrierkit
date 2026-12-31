use std::io;
use std::os::fd::AsFd;
use std::path::{Path, PathBuf};
use std::time::Duration;

use nix::poll::{PollFd, PollFlags, PollTimeout, poll};
use nix::sys::inotify::{AddWatchFlags, InitFlags, Inotify, InotifyEvent, WatchDescriptor};

use crate::config::create_private_dir;

const RETRY: Duration = Duration::from_secs(1);

pub(crate) struct Watcher {
    inotify: Inotify,
    folders: [(Option<WatchDescriptor>, PathBuf); 2],
}

impl Watcher {
    pub(crate) fn new(config_dir: &Path, data_dir: &Path) -> io::Result<Self> {
        let inotify = Inotify::init(InitFlags::IN_NONBLOCK | InitFlags::IN_CLOEXEC)?;
        let add = |dir: &Path| -> io::Result<(Option<WatchDescriptor>, PathBuf)> {
            create_private_dir(dir)?;
            Ok((Some(inotify.add_watch(dir, flags())?), dir.to_owned()))
        };
        let folders = [add(config_dir)?, add(data_dir)?];
        Ok(Self { inotify, folders })
    }

    /// Returns the domains whose file changed (none for `wallpaper.state` or once `timeout` passes), or `None` when
    /// every domain must be read again.
    pub(crate) fn wait(&mut self, timeout: Duration) -> io::Result<Option<Vec<String>>> {
        loop {
            if self.reattach() {
                return Ok(None);
            }
            let lost = self.folders.iter().any(|(watch, _)| watch.is_none());
            let wait = if lost { RETRY.min(timeout) } else { timeout };
            let wait = PollTimeout::try_from(wait).unwrap_or(PollTimeout::MAX);
            let mut descriptors = [PollFd::new(self.inotify.as_fd(), PollFlags::POLLIN)];
            let ready = match poll(&mut descriptors, wait) {
                Err(nix::Error::EINTR) => continue,
                ready => ready?,
            };
            if ready == 0 && !lost {
                return Ok(Some(Vec::new()));
            }
            let changed = self.drain()?;
            if changed.any {
                return Ok((!changed.all).then_some(changed.domains));
            }
        }
    }

    // inotify(7): a deleted folder loses its watch and a moved one keeps watching the old inode. The folder is not
    // made again: whoever replaces it (a symlink, a restore) is watched once it appears.
    fn reattach(&mut self) -> bool {
        let mut reattached = false;
        for (watch, dir) in &mut self.folders {
            if watch.is_none() {
                *watch = self.inotify.add_watch(&*dir, flags()).ok();
                reattached |= watch.is_some();
            }
        }
        reattached
    }

    fn drain(&mut self) -> io::Result<Changed> {
        let mut changed = Changed::default();
        loop {
            let batch = match self.inotify.read_events() {
                Ok(batch) if !batch.is_empty() => batch,
                Ok(_) | Err(nix::Error::EAGAIN) => return Ok(changed),
                Err(error) => return Err(error.into()),
            };
            for event in batch {
                // What a folder said as it went is not a change: its files are read once it is back.
                if self.forget_lost(&event) {
                    changed = Changed::default();
                }
                self.note(&event, &mut changed);
            }
        }
    }

    fn forget_lost(&mut self, event: &InotifyEvent) -> bool {
        if !event
            .mask
            .intersects(AddWatchFlags::IN_DELETE_SELF | AddWatchFlags::IN_MOVE_SELF)
        {
            return false;
        }
        let mut lost = false;
        for (watch, _) in &mut self.folders {
            if *watch == Some(event.wd) {
                let _ = self.inotify.rm_watch(event.wd);
                *watch = None;
                lost = true;
            }
        }
        lost
    }

    fn note(&self, event: &InotifyEvent, changed: &mut Changed) {
        let [(config, _), (data, _)] = &self.folders;
        let name = event.name.as_deref().and_then(|name| name.to_str());
        if event.mask.contains(AddWatchFlags::IN_Q_OVERFLOW) {
            changed.any = true;
            changed.all = true;
        } else if let Some(domain) = name
            .filter(|_| Some(event.wd) == *config)
            .and_then(|name| name.strip_suffix(".domain"))
        {
            changed.any = true;
            changed.domains.push(domain.to_owned());
        } else if Some(event.wd) == *data && name == Some("wallpaper.state") {
            changed.any = true;
        }
    }
}

#[derive(Default)]
struct Changed {
    any: bool,
    all: bool,
    domains: Vec<String>,
}

fn flags() -> AddWatchFlags {
    AddWatchFlags::IN_CLOSE_WRITE
        | AddWatchFlags::IN_MOVED_TO
        | AddWatchFlags::IN_MOVED_FROM
        | AddWatchFlags::IN_DELETE
        | AddWatchFlags::IN_DELETE_SELF
        | AddWatchFlags::IN_MOVE_SELF
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_changed_domain_is_named_and_a_replaced_folder_is_watched_again_without_being_made() {
        let root =
            std::env::temp_dir().join(format!("ctappearance-inotify-{}", std::process::id()));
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
}
