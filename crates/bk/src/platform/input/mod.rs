use std::sync::atomic::AtomicBool;

use freya_core::prelude::Modifiers;

pub(crate) static SCROLLED_WITH_A_MOUSE: AtomicBool = AtomicBool::new(false);

thread_local! {
    static MODIFIER_FLAGS: std::cell::Cell<Modifiers> =
        const { std::cell::Cell::new(Modifiers::empty()) };
}

pub(super) fn store_modifier_flags(flags: Modifiers) {
    MODIFIER_FLAGS.set(flags);
}

pub fn modifier_flags() -> Modifiers {
    MODIFIER_FLAGS.get()
}

pub fn inserts_text(modifiers: Modifiers) -> bool {
    !modifiers.intersects(Modifiers::CONTROL | Modifiers::ALT | Modifiers::META)
}
