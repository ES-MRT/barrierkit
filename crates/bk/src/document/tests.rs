use freya_testing::TestingRunner;
use torin::prelude::Size2D;

use super::*;
use crate::platform::WindowOptions;

fn document(edited: bool) -> Registered {
    Registered {
        window: WindowControls::detached(&WindowOptions::new("", "")).0,
        edited: State::create_global(edited),
        closing: State::create_global(false),
    }
}

fn asked() -> Vec<bool> {
    DOCUMENTS.with_borrow(|all| all.iter().map(|one| *one.closing.peek()).collect())
}

fn answer(index: usize, closes: bool) {
    let mut document = DOCUMENTS.with_borrow(|all| all[index].clone());
    document.closing.set(false);
    document.edited.set(!closes);
    answered(closes);
}

#[test]
fn quit_asks_about_each_unsaved_document_and_a_cancel_ends_it() {
    DOCUMENTS.set(vec![document(false), document(true), document(true)]);
    let quits = Rc::new(Cell::new(0));
    let quit = || {
        let quits = quits.clone();
        review_unsaved(move || quits.set(quits.get() + 1))
    };
    assert!(quit());
    assert_eq!(asked(), [false, true, false]);
    answer(1, true);
    assert_eq!(asked(), [false, false, true]);
    answer(2, false);
    // The quit ended with that Cancel: closing the last document only closes it.
    answer(2, true);
    assert_eq!(quits.get(), 0);

    DOCUMENTS.set(vec![document(true)]);
    assert!(quit());
    answer(0, true);
    assert_eq!(quits.get(), 1);
    assert!(!quit());
}

#[test]
fn what_opens_before_any_window_waits_for_the_first() {
    thread_local!(static SEEN: RefCell<Vec<OpenedUrl>> = const { RefCell::new(Vec::new()) });
    deliver_open(OpenedUrl::File("/tmp/a".into()));
    let window = || {
        use_open_url(Callback::new(|url| {
            SEEN.with_borrow_mut(|seen| seen.push(url));
        }));
        rect()
    };
    let (mut window, ()) = TestingRunner::new(window, Size2D::new(10.0, 10.0), |_| {}, 1.0);
    window.sync_and_update();
    assert_eq!(SEEN.take(), [OpenedUrl::File("/tmp/a".into())]);
}
