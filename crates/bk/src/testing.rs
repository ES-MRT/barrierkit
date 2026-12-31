//! A whole window of an app in Freya's test runner (`freya_testing`), with what the kit's runtime gives a window.

use std::rc::Rc;
use std::time::{Duration, Instant};

use freya_testing::TestingRunner;
use torin::prelude::Size2D;

use crate::app::{Application, MenuActions};
use crate::platform::{Timers, WindowControls};

/// How often a `TestWindow` looks for what would wake its event loop.
const TEST_TURN: Duration = Duration::from_millis(5);

/// The first window of an [`Application`] in Freya's test runner; [`perform`](Self::perform) sends it menu actions.
pub struct TestWindow {
    pub runner: TestingRunner,
    actions: MenuActions,
    timers: Timers,
    due: Vec<(Instant, Rc<dyn Fn()>)>,
}

impl TestWindow {
    /// Opens `app`'s first window at `size` and lays it out once.
    pub fn new(app: Application, size: Size2D) -> Self {
        let (scenes, launch) = app.launch().expect("an Application declares its window");
        let (options, root) = scenes.window(launch, None);
        let actions = MenuActions::default();
        let provided = actions.clone();
        let (mut runner, timers) = TestingRunner::new(
            root,
            size,
            move |runner| {
                let (controls, timers) = WindowControls::detached(&options);
                runner.provide_root_context(move || controls);
                runner.provide_root_context(move || provided);
                runner.provide_root_context(move || timers)
            },
            1.0,
        );
        runner.sync_and_update();
        Self {
            runner,
            actions,
            timers,
            due: Vec::new(),
        }
    }

    /// Runs the window for `time` as its event loop does: what other threads woke it for, the timers as they fall due
    /// and the frames after them.
    pub fn run_for(&mut self, time: Duration) {
        let end = Instant::now() + time;
        loop {
            let now = Instant::now();
            for callback in self.timers.wake.woken_callbacks() {
                callback();
            }
            let asked = self.timers.queue.take();
            self.due
                .extend(asked.into_iter().map(|(delay, run)| (now + delay, run)));
            let due: Vec<_> = self.due.extract_if(.., |(at, _)| *at <= now).collect();
            for (_, callback) in due {
                callback();
            }
            self.runner.sync_and_update();
            if now >= end {
                return;
            }
            std::thread::sleep(TEST_TURN);
        }
    }

    /// Sends a menu action to every `use_menu_action` of the window, as its menu bar or shortcut would, then updates it.
    pub fn perform(&mut self, action: &str) {
        self.actions.dispatch(action);
        self.runner.sync_and_update();
    }
}

#[cfg(test)]
mod tests;
