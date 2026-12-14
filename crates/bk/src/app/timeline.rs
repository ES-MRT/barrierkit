use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use freya_core::prelude::*;

use crate::platform::Timers;

pub fn use_timeline(active: bool, every: Duration) {
    let ticks = use_state(|| 0u64);
    let scheduled = use_hook(|| Rc::new(Cell::new(false)));
    let _ = *ticks.read();
    if active && !scheduled.replace(true) {
        Timers::get().after(every, move || {
            scheduled.set(false);
            let mut ticks = ticks;
            if let Some(mut ticks) = ticks.try_write() {
                *ticks += 1;
            }
        });
    }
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
