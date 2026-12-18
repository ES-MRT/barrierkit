//! `NSFontPanel` with the shared `NSFontManager`: AppKit keeps the collections, typefaces, sizes and preview,
//! and the kit only reads each change as its `FontChoice` (ADR 0118).

use std::cell::{Cell, RefCell};
use std::mem;

use freya_core::prelude::Callback;
use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{NSFont, NSFontManager, NSFontPanel, NSFontTraitMask};
use objc2_foundation::{NSObject, NSObjectProtocol, NSString};
use torin::prelude::Area;

use crate::rich_text::FontChoice;

thread_local! {
    // The manager keeps its target unretained; the first show leaks the one instance.
    static INSTALLED: Cell<bool> = const { Cell::new(false) };
    static CHANGES: RefCell<Option<Callback<FontChoice, ()>>> = const { RefCell::new(None) };
}

define_class!(
    // The font manager's action reaches the kit here; AppKit keeps the panel itself.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "BKFontPanelTarget"]
    struct FontPanelTarget;

    // SAFETY: FontPanelTarget is an NSObject subclass.
    unsafe impl NSObjectProtocol for FontPanelTarget {}

    impl FontPanelTarget {
        #[unsafe(method(changeFont:))]
        fn change_font(&self, sender: Option<&NSFontManager>) {
            let Some(manager) = sender else {
                return;
            };
            let Some(current) = manager.selectedFont() else {
                return;
            };
            let changed = manager.convertFont(&current);
            let mask = manager.traitsOfFont(&changed);
            let choice = FontChoice {
                family: changed.familyName().map_or_else(String::new, |name| name.to_string()),
                size: changed.pointSize() as f32,
                bold: mask.contains(NSFontTraitMask::BoldFontMask),
                italic: mask.contains(NSFontTraitMask::ItalicFontMask),
            };
            if let Some(on_change) = CHANGES.with_borrow(|changes| changes.clone()) {
                on_change.call(choice);
            }
        }
    }
);

pub(crate) fn show(_anchor: Area, initial: FontChoice, on_change: Callback<FontChoice, ()>) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let manager = NSFontManager::sharedFontManager(mtm);
    CHANGES.with_borrow_mut(|changes| *changes = Some(on_change));
    let mut traits = NSFontTraitMask::empty();
    if initial.bold {
        traits |= NSFontTraitMask::BoldFontMask;
    }
    if initial.italic {
        traits |= NSFontTraitMask::ItalicFontMask;
    }
    let family = NSString::from_str(&initial.family);
    let font = manager
        .fontWithFamily_traits_weight_size(&family, traits, 0, f64::from(initial.size))
        .unwrap_or_else(|| NSFont::systemFontOfSize(f64::from(initial.size)));
    manager.setSelectedFont_isMultiple(&font, false);
    install(mtm, &manager);
    NSFontPanel::sharedFontPanel(mtm).makeKeyAndOrderFront(None);
}

fn install(mtm: MainThreadMarker, manager: &NSFontManager) {
    if INSTALLED.with(Cell::get) {
        return;
    }
    INSTALLED.set(true);
    let target: Retained<FontPanelTarget> = {
        let this = FontPanelTarget::alloc(mtm).set_ivars(());
        // SAFETY: init is NSObject's initializer, called once on the allocated object.
        unsafe { msg_send![super(this), init] }
    };
    // SAFETY: the manager keeps its target only for the action it sends it.
    unsafe { manager.setTarget(Some(&target)) };
    // SAFETY: the target implements the selector the action names.
    unsafe { manager.setAction(sel!(changeFont:)) };
    // NSFontManager keeps its target unretained; this one lives as long as the process.
    mem::forget(target);
}
