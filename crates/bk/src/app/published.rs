use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex, PoisonError};

use freya_core::prelude::*;

use crate::lock;
use crate::platform::{Timers, WakeHandle};

pub struct Publisher<T> {
    latest: Arc<Mutex<T>>,
    wake: WakeHandle,
}

impl<T> Publisher<T> {
    pub fn send(&self, value: T) {
        *self.latest.lock().unwrap_or_else(PoisonError::into_inner) = value;
        self.wake.wake();
    }
}

pub fn use_published<T: Clone + PartialEq + Send + 'static>(
    initial: T,
    start: impl FnOnce(Publisher<T>) + 'static,
) -> State<T> {
    let state = use_state(|| initial.clone());
    use_hook(move || {
        let latest = Arc::new(Mutex::new(initial));
        let shared = latest.clone();
        let (wake, registration) = Timers::get().wakeup_until_dropped(move || {
            let mut state = state;
            state.set_if_modified(
                shared
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .clone(),
            );
        });
        start(Publisher { latest, wake });
        registration
    });
    state
}

pub fn use_wake(start: impl FnOnce(WakeHandle) + 'static) -> u64 {
    let ticks = use_state(|| 0u64);
    use_hook(move || {
        let (wake, registration) = Timers::get().wakeup_until_dropped(move || {
            let mut ticks = ticks;
            *ticks.write() += 1;
        });
        start(wake);
        registration
    });
    *ticks.read()
}

/// `work(id)` on a thread of its own each time `id` changes; a result for an `id` that changed since is dropped.
pub fn use_task<K, T>(id: K, initial: T, work: fn(K) -> T) -> State<T>
where
    K: Clone + PartialEq + Send + 'static,
    T: Clone + PartialEq + Send + 'static,
{
    let publisher = use_hook(|| Rc::new(RefCell::new(None::<Arc<Publisher<T>>>)));
    let slot = publisher.clone();
    let state = use_published(initial, move |sender| {
        *slot.borrow_mut() = Some(Arc::new(sender))
    });
    let started = use_hook(|| Rc::new(RefCell::new(None::<K>)));
    let latest = use_hook(|| Arc::new(Mutex::new(0u64)));
    if started.borrow().as_ref() != Some(&id) {
        *started.borrow_mut() = Some(id.clone());
        let ticket = {
            let mut latest = lock(&latest);
            *latest += 1;
            *latest
        };
        let (sender, latest) = (publisher.borrow().clone(), latest.clone());
        std::thread::spawn(move || {
            let result = work(id);
            // Checked and sent under the lock, so a result whose id changed meanwhile never lands after the new one.
            let current = lock(&latest);
            if let Some(sender) = sender.filter(|_| *current == ticket) {
                sender.send(result);
            }
        });
    }
    state
}
