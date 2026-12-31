use super::*;
use crate::platform::calloop::ping::make_ping;

impl Timers {
    /// Timers whose queue a test runs by hand.
    pub(crate) fn for_tests() -> (Self, TimerQueue) {
        let (ping, source) = make_ping().expect("a ping for the test's timers");
        // The test runs the queue itself, so nothing reads the ping; its source must outlive the test's writes.
        std::mem::forget(source);
        let queue = TimerQueue::default();
        let wake = Wake {
            ping: ping.clone(),
            callbacks: WakeQueue::default(),
        };
        (
            Self {
                queue: queue.clone(),
                ping,
                wake,
            },
            queue,
        )
    }
}

#[test]
fn a_wake_runs_only_the_callback_of_its_handle_once() {
    let (ping, _source) = make_ping().unwrap();
    let wake = Wake {
        ping: ping.clone(),
        callbacks: WakeQueue::default(),
    };
    let timers = Timers {
        queue: TimerQueue::default(),
        ping: ping.clone(),
        wake: wake.clone(),
    };
    let runs = Rc::new(RefCell::new(Vec::new()));
    let register = |name: &'static str| {
        let runs = runs.clone();
        timers.wakeup(move || runs.borrow_mut().push(name))
    };
    let first = register("first");
    let _second = register("second");

    WakeHandle::from_ping(ping).wake();
    first.wake();
    first.wake();
    for _ in 0..2 {
        for callback in wake.woken_callbacks() {
            callback();
        }
    }

    assert_eq!(*runs.borrow(), ["first"]);
}

#[test]
fn an_owned_timer_skips_its_write_once_its_owner_unmounts() {
    use freya_core::prelude::*;
    thread_local! {
        static SHOWN: Cell<Option<State<bool>>> = const { Cell::new(None) };
    }
    #[derive(PartialEq)]
    struct Owner;
    impl Component for Owner {
        fn render(&self) -> impl IntoElement {
            let timers = use_owned_timers();
            let written = use_state(|| false);
            use_hook(move || {
                timers.after(Duration::from_millis(1), move || {
                    let mut written = written;
                    written.set(true);
                })
            });
            rect()
        }
    }
    fn window() -> impl IntoElement {
        let shown = use_state(|| true);
        SHOWN.set(Some(shown));
        rect().maybe_child(shown.read().then_some(Owner))
    }
    let (timers, queue) = Timers::for_tests();
    let (mut runner, _) = freya_testing::TestingRunner::new(
        window,
        torin::prelude::Size2D::new(100.0, 100.0),
        move |runner| {
            runner.provide_root_context(move || timers);
        },
        1.0,
    );
    runner.sync_and_update();
    let mut shown = SHOWN.get().expect("the owner's flag");
    runner.run_in(|| shown.set(false));
    runner.sync_and_update();
    let due: Vec<_> = queue.borrow_mut().drain(..).collect();
    assert_eq!(due.len(), 1);
    // Without the owner's check this write panics: «Writing to the State failed» (lab L59).
    for (_, callback) in due {
        runner.run_in(|| callback());
    }
}
