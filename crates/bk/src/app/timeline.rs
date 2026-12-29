use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use freya_core::prelude::*;

use crate::platform::Timers;

/// Renders the component again at each multiple of `every` since its first render while `active`.
pub fn use_timeline(active: bool, every: Duration) {
    let ticks = use_state(|| 0u64);
    let scheduled = use_hook(|| Rc::new(Cell::new(false)));
    let started = use_hook(Instant::now);
    let _ = *ticks.read();
    if active && !scheduled.replace(true) {
        Timers::get().after(until_next(started.elapsed(), every), move || {
            scheduled.set(false);
            let mut ticks = ticks;
            if let Some(mut ticks) = ticks.try_write() {
                *ticks += 1;
            }
        });
    }
}

fn until_next(elapsed: Duration, every: Duration) -> Duration {
    let every = every.as_nanos().max(1);
    Duration::from_nanos((every - elapsed.as_nanos() % every) as u64)
}

/// Renders the component once per frame the display shows while `active`, and never otherwise.
pub fn use_animation_timeline(active: bool) {
    let frames = use_state(|| 0u64);
    let scheduled = use_hook(|| Rc::new(Cell::new(false)));
    let _ = *frames.read();
    if active && !scheduled.replace(true) {
        let ticker = RenderingTicker::get();
        Platform::get()
            .current_window()
            .send(UserEvent::RequestRedraw);
        spawn(async move {
            ticker.tick().await;
            scheduled.set(false);
            let mut frames = frames;
            if let Some(mut frames) = frames.try_write() {
                *frames += 1;
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_late_tick_shortens_the_next_wait() {
        let every = Duration::from_millis(30);
        assert_eq!(until_next(Duration::ZERO, every), every);
        assert_eq!(
            until_next(Duration::from_millis(41), every),
            Duration::from_millis(19)
        );
    }
}
