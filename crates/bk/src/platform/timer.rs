use super::calloop::ping::Ping;
use freya_core::prelude::{State, use_state};
use futures_util::task::ArcWake;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

pub(crate) type TimerQueue = Rc<RefCell<Vec<(Duration, Rc<dyn Fn()>)>>>;
pub(crate) type WakeQueue = Rc<RefCell<Vec<(WakeHandle, Rc<dyn Fn()>)>>>;

#[derive(Clone, Debug)]
pub struct WakeHandle {
    ping: Ping,
    invalidated: Arc<AtomicBool>,
    woken: Arc<AtomicBool>,
}

impl WakeHandle {
    /// Runs the `wakeup` callback this handle came from on the UI thread, once for the wakes that arrive before it runs.
    pub fn wake(&self) {
        self.woken.store(true, Ordering::Release);
        self.ping.ping();
    }

    /// Unregisters the `wakeup` callback this handle came from; the next wake drops it.
    pub fn invalidate(&self) {
        self.invalidated.store(true, Ordering::Relaxed);
        self.ping.ping();
    }

    pub(crate) fn is_live(&self) -> bool {
        !self.invalidated.load(Ordering::Relaxed)
    }

    pub(crate) fn is(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.invalidated, &other.invalidated)
    }

    pub(crate) fn from_ping(ping: Ping) -> Self {
        Self {
            ping,
            invalidated: Arc::default(),
            woken: Arc::default(),
        }
    }
}

pub(crate) struct WakeRegistration(WakeHandle);

impl Drop for WakeRegistration {
    // The ping lets the loop hand on a request its window was woken for and did not live to take.
    fn drop(&mut self) {
        self.0.invalidate();
    }
}

#[derive(Clone, Default)]
pub struct Timer(Rc<Cell<bool>>);

impl Timer {
    pub fn invalidate(&self) {
        self.0.set(true);
    }
}

#[derive(Clone)]
pub(crate) struct Wake {
    pub(crate) ping: Ping,
    pub(crate) callbacks: WakeQueue,
}

impl Wake {
    // The flag clears before its callback runs, so a wake during the callback runs it again.
    pub(crate) fn woken_callbacks(&self) -> Vec<Rc<dyn Fn()>> {
        let mut callbacks = self.callbacks.borrow_mut();
        callbacks.retain(|(handle, _)| handle.is_live());
        callbacks
            .iter()
            .filter(|(handle, _)| handle.woken.swap(false, Ordering::AcqRel))
            .map(|(_, callback)| callback.clone())
            .collect()
    }
}

pub(crate) const SETTINGS_WRITE_DELAY: Duration = Duration::from_millis(300);

/// How long a spelling check may hold the window before it leaves the rest for its next turn, and the pause until then.
pub(crate) const SPELLING_TURN: Duration = Duration::from_millis(4);
pub(crate) const SPELLING_PAUSE: Duration = Duration::from_millis(8);

/// How often a `TestWindow` looks for what would wake its event loop.
#[cfg(feature = "testing")]
pub(crate) const TEST_TURN: Duration = Duration::from_millis(5);

#[derive(Clone)]
pub struct Timers {
    pub(crate) queue: TimerQueue,
    pub(crate) ping: Ping,
    pub(crate) wake: Wake,
}

impl Timers {
    /// Timers whose queue a test runs by hand.
    #[cfg(test)]
    pub(crate) fn for_tests() -> (Self, TimerQueue) {
        let (ping, source) =
            super::calloop::ping::make_ping().expect("a ping for the test's timers");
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

    pub fn get() -> Self {
        freya_core::prelude::consume_root_context()
    }

    pub fn after(&self, delay: Duration, callback: impl Fn() + 'static) {
        self.queue.borrow_mut().push((delay, Rc::new(callback)));
        self.ping.ping();
    }

    pub fn every(&self, interval: Duration, callback: impl Fn() + 'static) -> Timer {
        let timer = Timer::default();
        self.repeat(Rc::new(move || interval), Rc::new(callback), timer.clone());
        timer
    }

    fn repeat(&self, delay: Rc<dyn Fn() -> Duration>, callback: Rc<dyn Fn()>, timer: Timer) {
        let timers = self.clone();
        let next_delay = delay.clone();
        self.after(delay(), move || {
            if timer.0.get() {
                return;
            }
            callback();
            timers.repeat(next_delay.clone(), callback.clone(), timer.clone());
        });
    }

    pub fn wakeup(&self, callback: impl Fn() + 'static) -> WakeHandle {
        let handle = WakeHandle::from_ping(self.wake.ping.clone());
        self.wake
            .callbacks
            .borrow_mut()
            .push((handle.clone(), Rc::new(callback)));
        handle
    }

    pub(crate) fn wakeup_until_dropped(
        &self,
        callback: impl Fn() + 'static,
    ) -> (WakeHandle, Rc<WakeRegistration>) {
        let handle = self.wakeup(callback);
        (handle.clone(), Rc::new(WakeRegistration(handle)))
    }
}

/// Timers owned by the component that called [`use_owned_timers`]: what they run is skipped once it unmounts, so a
/// delayed write never reaches the State of a view that is gone (lab L34, L59). Its own State dies with the component.
#[derive(Clone, Copy)]
pub(crate) struct OwnedTimers(State<()>);

pub(crate) fn use_owned_timers() -> OwnedTimers {
    OwnedTimers(use_state(|| ()))
}

impl OwnedTimers {
    fn alive(self) -> bool {
        self.0.try_peek().is_some()
    }

    pub(crate) fn after(self, delay: Duration, callback: impl Fn() + 'static) {
        Timers::get().after(delay, move || {
            if self.alive() {
                callback();
            }
        });
    }

    /// A repeat that stops for good once its owner unmounts, or sooner through the returned [`Timer`].
    pub(crate) fn every(self, interval: Duration, callback: impl Fn() + 'static) -> Timer {
        self.every_after(interval, interval, callback)
    }

    /// [`every`](Self::every) with a first wait of its own, as the repeat of a held key.
    pub(crate) fn every_after(
        self,
        first: Duration,
        interval: Duration,
        callback: impl Fn() + 'static,
    ) -> Timer {
        let timer = Timer::default();
        let stop = timer.clone();
        let next = Cell::new(first);
        Timers::get().repeat(
            Rc::new(move || next.replace(interval)),
            Rc::new(move || match self.alive() {
                true => callback(),
                false => stop.invalidate(),
            }),
            timer.clone(),
        );
        timer
    }
}

pub(crate) struct PingWake(pub(crate) Ping);

impl ArcWake for PingWake {
    fn wake_by_ref(arc_self: &Arc<Self>) {
        arc_self.0.ping();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::calloop::ping::make_ping;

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
}
