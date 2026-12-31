mod window;

use std::cell::Cell;

use ctdesign::Rgba;
use freya_core::prelude::*;

use crate::platform::color_panel as system;

// Kept apart from the panel's own state, so the wells of every window do not re-render on each move.
#[derive(Clone)]
pub(crate) struct Target {
    pub(crate) id: u64,
    pub(crate) on_change: Callback<Rgba, ()>,
}

impl PartialEq for Target {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

thread_local! {
    static TARGET: State<Option<Target>> = State::create_global(None);
    static NEXT_TARGET: Cell<u64> = const { Cell::new(1) };
}

pub(crate) fn target_state() -> State<Option<Target>> {
    TARGET.with(|target| *target)
}

pub(crate) fn next_target_id() -> u64 {
    NEXT_TARGET.with(|next| next.replace(next.get() + 1))
}

/// Whether the panel has rendered: a click on the active well before that repeats the first one, not AppKit's toggle.
pub(crate) fn panel_shown() -> bool {
    system::shown() || window::shown()
}

/// Shows the panel with `color`; `target` gets every change until another well takes the panel.
pub(crate) fn present(color: Rgba, target: Option<Target>) {
    *target_state().write() = target;
    if !system::present(color) {
        window::present(color);
    }
}

// Every change of the panel reaches the target here, whatever picked it.
pub(crate) fn set(color: Rgba) {
    let target = target_state().peek().clone();
    if let Some(target) = target {
        target.on_change.call(color);
    }
}

// The panel closed itself: no well holds it anymore.
pub(crate) fn closed() {
    *target_state().write() = None;
}
