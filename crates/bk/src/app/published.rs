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

/// `work(id)` on a thread of its own after `id` changes; while it runs only the latest new `id` waits, and a result
/// for an `id` that changed since is dropped.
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
    let pending: Arc<Pending<K>> = use_hook(|| Arc::new(Mutex::new((None, false))));
    if started.borrow().as_ref() != Some(&id) {
        *started.borrow_mut() = Some(id.clone());
        let idle = {
            let mut queued = lock(&pending);
            let idle = !queued.1;
            *queued = (Some(id), true);
            idle
        };
        if idle {
            let (sender, pending) = (publisher.borrow().clone(), pending.clone());
            std::thread::spawn(move || {
                run_latest(&pending, work, |result| {
                    if let Some(sender) = &sender {
                        sender.send(result);
                    }
                })
            });
        }
    }
    state
}

// The id waiting to run, and whether a thread is running ids.
type Pending<K> = Mutex<(Option<K>, bool)>;

// Taking the next id and going idle happen under one lock, so an id queued in between is never left unrun.
fn run_latest<K, T>(pending: &Pending<K>, work: impl Fn(K) -> T, send: impl Fn(T)) {
    loop {
        let id = {
            let mut queued = lock(pending);
            match queued.0.take() {
                Some(id) => id,
                None => {
                    queued.1 = false;
                    return;
                }
            }
        };
        let result = work(id);
        if lock(pending).0.is_none() {
            send(result);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_task_runs_only_the_latest_id_queued_while_it_worked() {
        let pending = Mutex::new((Some(1), true));
        let sent = RefCell::new(Vec::new());
        run_latest(
            &pending,
            |id: u32| {
                if id == 1 {
                    lock(&pending).0 = Some(2);
                    lock(&pending).0 = Some(3);
                }
                id * 10
            },
            |result| sent.borrow_mut().push(result),
        );
        assert_eq!(*sent.borrow(), [30]);
        assert_eq!(*lock(&pending), (None, false));
    }
}
