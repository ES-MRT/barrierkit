use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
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
/// for an `id` that changed since is dropped. A new `id` or the view going away sets `task_cancelled()`.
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
    let cancelled = use_hook(|| Arc::new(AtomicBool::new(false)));
    use_drop({
        let (pending, cancelled) = (pending.clone(), cancelled.clone());
        move || {
            let mut queued = lock(&pending);
            queued.0 = None;
            cancelled.store(true, Ordering::Relaxed);
        }
    });
    if started.borrow().as_ref() != Some(&id) {
        *started.borrow_mut() = Some(id.clone());
        let idle = {
            let mut queued = lock(&pending);
            let idle = !queued.1;
            *queued = (Some(id), true);
            cancelled.store(true, Ordering::Relaxed);
            idle
        };
        if idle {
            let (sender, pending, cancelled) = (
                publisher.borrow().clone(),
                pending.clone(),
                cancelled.clone(),
            );
            std::thread::spawn(move || {
                CANCELLED.set(Some(cancelled.clone()));
                run_latest(&pending, &cancelled, work, |result| {
                    if let Some(sender) = &sender {
                        sender.send(result);
                    }
                })
            });
        }
    }
    state
}

/// The flag `use_task` sets once the work running on this thread is stale; off a task thread, a flag nobody sets.
pub fn task_cancelled() -> Arc<AtomicBool> {
    CANCELLED.with_borrow(|cancelled| cancelled.clone().unwrap_or_default())
}

thread_local! {
    static CANCELLED: RefCell<Option<Arc<AtomicBool>>> = const { RefCell::new(None) };
}

// The id waiting to run, and whether a thread is running ids.
type Pending<K> = Mutex<(Option<K>, bool)>;

// Taking the next id, clearing `cancelled` and going idle happen under the lock that queues an id and sets it, so an
// id queued in between is never left unrun and always cancels the work before it.
fn run_latest<K, T>(
    pending: &Pending<K>,
    cancelled: &AtomicBool,
    work: impl Fn(K) -> T,
    send: impl Fn(T),
) {
    loop {
        let id = {
            let mut queued = lock(pending);
            match queued.0.take() {
                Some(id) => {
                    cancelled.store(false, Ordering::Relaxed);
                    id
                }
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
            &AtomicBool::new(false),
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

    #[test]
    fn a_new_id_cancels_the_running_work_and_not_the_next() {
        let pending = Mutex::new((Some(1), true));
        let cancelled = AtomicBool::new(false);
        let seen = RefCell::new(Vec::new());
        run_latest(
            &pending,
            &cancelled,
            |id: u32| {
                if id == 1 {
                    lock(&pending).0 = Some(2);
                    cancelled.store(true, Ordering::Relaxed);
                }
                seen.borrow_mut()
                    .push((id, cancelled.load(Ordering::Relaxed)));
            },
            |_| {},
        );
        assert_eq!(*seen.borrow(), [(1, true), (2, false)]);
    }
}
