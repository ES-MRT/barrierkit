//! A whole window of an app in Freya's test runner (`freya_testing`), with what the kit's runtime gives a window.

use std::rc::Rc;
use std::time::{Duration, Instant};

use freya_testing::TestingRunner;
use torin::prelude::Size2D;

use crate::app::{Application, MenuActions};
use crate::platform::timer::TEST_TURN;
use crate::platform::{Timers, WindowControls};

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
mod tests {
    use std::cell::RefCell;

    use super::*;
    use crate::app::use_menu_action;
    use crate::prelude::*;

    thread_local! {
        static PERFORMED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }

    fn window() -> impl IntoElement {
        use_menu_action(|id| {
            PERFORMED.with(|performed| performed.borrow_mut().push(id.to_owned()))
        });
        Text::new("Window")
    }

    #[test]
    fn a_performed_action_reaches_the_windows_menu_handlers() {
        let app = Application::new("com.example.testing").window("Window", window);
        let mut window = TestWindow::new(app, Size2D::new(300.0, 200.0));
        window.perform("back");
        assert!(PERFORMED.with(|performed| performed.borrow().contains(&"back".to_owned())));
    }

    #[test]
    fn a_window_hears_another_thread_and_its_timers_while_it_runs() {
        let app = Application::new("com.example.testing").window("Window", || {
            let heard = use_state(Vec::new);
            let hear = move |name| {
                let mut heard = heard;
                heard.write().push(name);
            };
            use_hook(move || {
                let timers = Timers::get();
                timers.after(Duration::from_millis(20), move || hear("timer"));
                let woken = timers.wakeup(move || hear("thread"));
                std::thread::spawn(move || woken.wake()).join().unwrap();
            });
            Text::new(heard.read().join(", "))
        });
        let mut window = TestWindow::new(app, Size2D::new(300.0, 200.0));
        window.run_for(Duration::from_millis(40));
        let shown = window.runner.find_many(|_, element| {
            freya_core::prelude::Label::try_downcast(element).map(|label| label.text.to_string())
        });
        assert!(shown.contains(&"thread, timer".to_owned()), "{shown:?}");
    }
}
