use std::{collections::HashMap, ffi::OsString, rc::Rc, time::SystemTime};

use freya_core::prelude::State;

use crate::{
    app::DefaultsRevision,
    platform::{FILE_POLL, timer::TimerQueue},
};

// shortcut: polls the settings folders each second; FSEvents would wake only on a change.
pub(super) fn watch(timers: TimerQueue, revision: State<u64>, seen: HashMap<OsString, SystemTime>) {
    let queue = timers.clone();
    let poll = move || {
        let now = stamps();
        let changed = now
            .iter()
            .filter(|(name, time)| seen.get(*name) != Some(time))
            .map(|(name, _)| name)
            .chain(seen.keys().filter(|name| !now.contains_key(*name)))
            .any(|name| DefaultsRevision::concerns(name));
        if changed {
            let mut revision = revision;
            *revision.write() += 1;
        }
        watch(queue.clone(), revision, now);
    };
    timers.borrow_mut().push((FILE_POLL, Rc::new(poll)));
}

pub(super) fn stamps() -> HashMap<OsString, SystemTime> {
    std::iter::once(ctappearance::config_dir())
        .chain(crate::app::watched_folders())
        .filter_map(|folder| std::fs::read_dir(folder).ok())
        .flatten()
        .flatten()
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "domain"))
        .filter_map(|entry| Some((entry.file_name(), entry.metadata().ok()?.modified().ok()?)))
        .collect()
}
