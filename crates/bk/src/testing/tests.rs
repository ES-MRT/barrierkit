use std::cell::RefCell;

use super::*;
use crate::app::use_menu_action;
use crate::prelude::*;

thread_local! {
    static PERFORMED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

fn window() -> impl IntoElement {
    use_menu_action(|id| PERFORMED.with(|performed| performed.borrow_mut().push(id.to_owned())));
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
