use std::io;
use std::os::fd::AsFd;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use nix::poll::{PollFd, PollFlags, PollTimeout, poll};
use nix::sys::inotify::{AddWatchFlags, InitFlags, Inotify, InotifyEvent, WatchDescriptor};

use crate::config::create_private_dir;

pub(crate) struct Watcher {
    inotify: Inotify,
    folders: [(WatchDescriptor, PathBuf); 2],
}

impl Watcher {
    pub(crate) fn new(config_dir: &Path, data_dir: &Path) -> io::Result<Self> {
        let inotify = Inotify::init(InitFlags::IN_NONBLOCK | InitFlags::IN_CLOEXEC)?;
        let mut add = |dir: &Path| -> io::Result<(WatchDescriptor, PathBuf)> {
            create_private_dir(dir)?;
            Ok((inotify.add_watch(dir, flags())?, dir.to_owned()))
        };
        let folders = [add(config_dir)?, add(data_dir)?];
        Ok(Self { inotify, folders })
    }

    /// Returns when a settings file or `wallpaper.state` changed, or once `timeout` passes.
    pub(crate) fn wait(&mut self, timeout: Duration) -> io::Result<()> {
        let timeout = PollTimeout::try_from(timeout).unwrap_or(PollTimeout::MAX);
        loop {
            let ready = poll(
                &mut [PollFd::new(self.inotify.as_fd(), PollFlags::POLLIN)],
                timeout,
            )?;
            if ready == 0 || self.drain()? {
                return Ok(());
            }
        }
    }

    fn drain(&mut self) -> io::Result<bool> {
        let mut relevant = false;
        loop {
            let batch = match self.inotify.read_events() {
                Ok(batch) if !batch.is_empty() => batch,
                Ok(_) | Err(nix::Error::EAGAIN) => return Ok(relevant),
                Err(error) => return Err(error.into()),
            };
            for event in batch {
                if event
                    .mask
                    .intersects(AddWatchFlags::IN_DELETE_SELF | AddWatchFlags::IN_MOVE_SELF)
                {
                    self.rewatch(event.wd)?;
                }
                relevant |= self.relevant(&event);
            }
        }
    }

    // inotify(7): a deleted directory loses its watch and a moved one keeps watching the old inode.
    fn rewatch(&mut self, lost: WatchDescriptor) -> io::Result<()> {
        for (watch, dir) in &mut self.folders {
            if *watch == lost {
                let _ = self.inotify.rm_watch(lost);
                create_private_dir(dir)?;
                *watch = self.inotify.add_watch(&*dir, flags())?;
            }
        }
        Ok(())
    }

    fn relevant(&self, event: &InotifyEvent) -> bool {
        let lost = AddWatchFlags::IN_Q_OVERFLOW
            | AddWatchFlags::IN_DELETE_SELF
            | AddWatchFlags::IN_MOVE_SELF;
        let name = event.name.as_deref().map(|name| name.as_bytes());
        let [(config, _), (data, _)] = &self.folders;
        event.mask.intersects(lost)
            || match name {
                Some(name) if event.wd == *config => name.ends_with(b".domain"),
                Some(name) if event.wd == *data => name == b"wallpaper.state",
                _ => false,
            }
    }
}

fn flags() -> AddWatchFlags {
    AddWatchFlags::IN_CLOSE_WRITE
        | AddWatchFlags::IN_MOVED_TO
        | AddWatchFlags::IN_MOVED_FROM
        | AddWatchFlags::IN_DELETE
        | AddWatchFlags::IN_DELETE_SELF
        | AddWatchFlags::IN_MOVE_SELF
}
