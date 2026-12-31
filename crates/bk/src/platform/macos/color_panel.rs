//! The shared `NSColorPanel`: AppKit keeps its mode toolbar, palettes, HSB sliders and eyedropper, and the kit
//! only reads the color of each change (ADR 0118).

use std::cell::Cell;
use std::mem;
use std::ptr::NonNull;

use block2::RcBlock;
use ctdesign::Rgba;
use objc2::MainThreadMarker;
use objc2_app_kit::{
    NSColor, NSColorPanel, NSColorPanelColorDidChangeNotification, NSColorSpace,
    NSWindowWillCloseNotification,
};
use objc2_foundation::{NSNotification, NSNotificationCenter};

use super::ns_color;
use crate::color_panel;

// The kit reads colors as sRGB, as `NSColorSampler`'s pick does.
fn srgb(color: &NSColor) -> Option<Rgba> {
    let color = color.colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())?;
    Some(Rgba {
        r: color.redComponent() as f32,
        g: color.greenComponent() as f32,
        b: color.blueComponent() as f32,
        a: color.alphaComponent() as f32,
    })
}

pub(crate) fn present(color: Rgba) -> bool {
    let Some(mtm) = MainThreadMarker::new() else {
        return true;
    };
    let panel = NSColorPanel::sharedColorPanel(mtm);
    // The wells commit an alpha, which the panel's opacity slider edits; AppKit hides it by default.
    panel.setShowsAlpha(true);
    panel.setColor(&ns_color(color));
    if !panel.isVisible() {
        panel.makeKeyAndOrderFront(None);
    }
    observe(&panel);
    true
}

// The panel is the app's one: the change and close notifications are watched once, and a well that holds the
// panel gets them through `color_panel`.
thread_local! {
    static OBSERVED: Cell<bool> = const { Cell::new(false) };
}

fn observe(panel: &NSColorPanel) {
    if OBSERVED.with(Cell::get) {
        return;
    }
    OBSERVED.set(true);
    // The panel is a process global, so its address identifies it in the notifications.
    let panel = std::ptr::from_ref::<NSColorPanel>(panel);
    let changes = RcBlock::new(move |note: NonNull<NSNotification>| {
        // SAFETY: the notification center passes a live notification for the length of the call.
        let note = unsafe { note.as_ref() };
        let Some(panel) = note
            .object()
            .and_then(|object| object.downcast::<NSColorPanel>().ok())
        else {
            return;
        };
        if let Some(color) = srgb(&panel.color()) {
            color_panel::set(color);
        }
    });
    // SAFETY: the name is AppKit's own constant, and the block lives as long as the process.
    let changed = unsafe {
        NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
            Some(NSColorPanelColorDidChangeNotification),
            None,
            None,
            &changes,
        )
    };
    let closes = RcBlock::new(move |note: NonNull<NSNotification>| {
        // SAFETY: the notification center passes a live notification for the length of the call.
        let note = unsafe { note.as_ref() };
        if note
            .object()
            .and_then(|object| object.downcast::<NSColorPanel>().ok())
            .is_some_and(|closed| std::ptr::eq(&*closed, panel))
        {
            color_panel::closed();
        }
    });
    // SAFETY: the name is AppKit's own constant, and the block lives as long as the process.
    let closed = unsafe {
        NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
            Some(NSWindowWillCloseNotification),
            None,
            None,
            &closes,
        )
    };
    mem::forget((changes, closed, changed, closes));
}

pub(crate) fn shown() -> bool {
    let Some(mtm) = MainThreadMarker::new() else {
        return false;
    };
    NSColorPanel::sharedColorPanelExists(mtm) && NSColorPanel::sharedColorPanel(mtm).isVisible()
}
