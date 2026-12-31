use std::cell::RefCell;

use freya_testing::TestingRunner;
use torin::prelude::Size2D;

use super::*;
use crate::app::Application;
use crate::testing::TestWindow;

thread_local!(static QUEUE: RefCell<Option<ToastQueue>> = const { RefCell::new(None) });

#[derive(PartialEq)]
struct Page;

impl Component for Page {
    fn render(&self) -> impl IntoElement {
        QUEUE.set(Some(use_toasts()));
        rect()
    }
}

fn settle(window: &mut TestingRunner) {
    window.poll_n(Duration::ZERO, 5);
}

fn titles(window: &TestingRunner) -> Vec<String> {
    window.run_in(|| {
        let queue = QUEUE.with_borrow(|queue| queue.expect("the page has a queue"));
        let toasts = queue.toasts.peek();
        toasts.iter().map(|toast| toast.title.to_string()).collect()
    })
}

#[test]
fn a_reader_hears_the_message_of_a_toast_or_a_banner_once() {
    let page = || {
        let banner = crate::views::banner::Banner::new("offline").button("Retry", |()| {});
        Toasts::new(rect().child(banner).child(Page))
    };
    let app = Application::new("com.example.toasts").window("Toasts", page);
    let mut window = TestWindow::new(app, Size2D::new(600.0, 400.0)).runner;
    window.run_in(|| {
        let queue = QUEUE.with_borrow(|queue| queue.expect("the page has a queue"));
        queue.show(Toast::new("moved").button("Undo", |()| {}));
    });
    settle(&mut window);
    let spoken = window.find_many(|_, element| {
        let live = element.accessibility().builder.live() == Some(Live::Polite);
        live.then(|| Label::try_downcast(element).map(|label| label.text.to_string()))
    });
    assert_eq!(
        spoken,
        [Some("offline".to_owned()), Some("moved".to_owned())]
    );
}

#[test]
fn an_urgent_toast_goes_first_and_escape_dismisses_only_the_one_on_screen() {
    let app = Application::new("com.example.toasts").window("Toasts", || Toasts::new(Page));
    let mut window = TestWindow::new(app, Size2D::new(600.0, 400.0)).runner;
    window.run_in(|| {
        let queue = QUEUE.with_borrow(|queue| queue.expect("the page has a queue"));
        let first = Toast::new("first");
        let id = first.id();
        queue.show(first);
        queue.show("second");
        queue.interrupt("urgent");
        queue.show(Toast::new("first again").with_id(id));
    });
    settle(&mut window);
    assert_eq!(titles(&window), ["urgent", "first again", "second"]);
    window.press_key(Key::Named(NamedKey::Escape));
    settle(&mut window);
    assert_eq!(titles(&window), ["first again", "second"]);
}
