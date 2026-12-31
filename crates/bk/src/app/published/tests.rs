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
