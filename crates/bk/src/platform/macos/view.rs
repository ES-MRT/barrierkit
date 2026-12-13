use std::cell::{Cell, RefCell};
use std::path::PathBuf;

use dispatch2::{DispatchQueue, MainThreadBound};
use freya_core::integration::{FileEventName, KeyboardEventName, MouseEventName, PlatformEvent};
use freya_core::prelude::{CursorIcon, Modifiers};
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::runtime::{AnyObject, Bool};
use objc2::{
    AllocAnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel,
};
use objc2_app_kit::{
    NSAccessibility, NSApplicationPresentationOptions, NSBackingStoreType, NSClipView,
    NSDragOperation, NSDraggingContext, NSDraggingDestination, NSDraggingInfo, NSDraggingSession,
    NSDraggingSource, NSEvent, NSEventModifierFlags, NSGlassEffectContainerView, NSGlassEffectView,
    NSPanel, NSPasteboardTypeFileURL, NSResponder, NSScrollView, NSSplitView,
    NSSplitViewDividerStyle, NSTextInputClient, NSTrackingArea, NSTrackingAreaOptions, NSView,
    NSViewFrameDidChangeNotification, NSVisualEffectView, NSWindow, NSWindowButton,
    NSWindowDelegate, NSWindowDidMoveNotification, NSWindowStyleMask,
};
use objc2_foundation::{
    NSArray, NSAttributedString, NSAttributedStringKey, NSKeyValueObservingOptions, NSNotFound,
    NSNotification, NSNotificationCenter, NSObject, NSObjectNSKeyValueObserverRegistration,
    NSObjectProtocol, NSPoint, NSRange, NSRect, NSSize, NSString, NSUInteger, ns_string,
};
use objc2_quartz_core::{CADisplayLink, CALayer, CAMetalLayer};
use torin::prelude::CursorPoint;

use super::{input, with_runtime};
use crate::app::NEW_TAB;

fn content_layout_rect() -> &'static NSString {
    ns_string!("contentLayoutRect")
}

fn pump() {
    with_runtime(|runtime| {
        runtime.poll_all();
        runtime.redraw_all();
    });
}

pub(super) struct ViewIvars {
    id: u64,
    wheel_started: Cell<bool>,
    // The text an input method is composing, and the keys it took, whose release is not the app's.
    marked: RefCell<String>,
    routed: RefCell<Vec<u16>>,
    grab: Cell<Option<NSPoint>>,
    drag: RefCell<Option<crate::drag::StartDrag>>,
    // The drag under way: whether it is a reference (a sidebar row), and where and how AppKit says it ended.
    reference_drag: Cell<bool>,
    drag_end: Cell<Option<(NSPoint, NSDragOperation)>>,
}

define_class!(
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "BKContentView"]
    #[ivars = ViewIvars]
    pub(super) struct ContentView;

    impl ContentView {
        #[unsafe(method(makeBackingLayer))]
        fn make_backing_layer(&self) -> *mut CALayer {
            Retained::autorelease_return(Retained::into_super(CAMetalLayer::new()))
        }

        #[unsafe(method(wantsUpdateLayer))]
        fn wants_update_layer(&self) -> bool {
            true
        }

        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(acceptsFirstResponder))]
        fn accepts_first_responder(&self) -> bool {
            true
        }

        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _: Option<&NSEvent>) -> bool {
            true
        }

        #[unsafe(method(setFrameSize:))]
        fn set_frame_size(&self, size: NSSize) {
            // SAFETY: calls NSView's own implementation with the size it received.
            let _: () = unsafe { msg_send![super(self), setFrameSize: size] };
            with_runtime(|runtime| runtime.resized(self.ivars().id));
        }

        #[unsafe(method(viewDidChangeBackingProperties))]
        fn view_did_change_backing_properties(&self) {
            // SAFETY: calls NSView's own implementation, which takes no arguments.
            let _: () = unsafe { msg_send![super(self), viewDidChangeBackingProperties] };
            with_runtime(|runtime| runtime.resized(self.ivars().id));
        }

        #[unsafe(method(drawFrame:))]
        fn draw_frame(&self, _: &CADisplayLink) {
            with_runtime(|runtime| runtime.frame_due(self.ivars().id));
        }

        #[unsafe(method(updateTrackingAreas))]
        fn update_tracking_areas(&self) {
            // SAFETY: calls NSView's own implementation, which takes no arguments.
            let _: () = unsafe { msg_send![super(self), updateTrackingAreas] };
            for area in self.trackingAreas().iter() {
                self.removeTrackingArea(&area);
            }
            // AppKit's toolbar items light under the pointer in an inactive window too, as SwiftUI's.
            let options = NSTrackingAreaOptions::MouseMoved
                | NSTrackingAreaOptions::MouseEnteredAndExited
                | NSTrackingAreaOptions::ActiveAlways
                | NSTrackingAreaOptions::InVisibleRect;
            // SAFETY: a fresh NSTrackingArea, with valid options and this view as its owner.
            let area = unsafe {
                NSTrackingArea::initWithRect_options_owner_userInfo(
                    NSTrackingArea::alloc(),
                    NSRect::ZERO,
                    options,
                    Some(self),
                    None,
                )
            };
            self.addTrackingArea(&area);
        }

        #[unsafe(method(resetCursorRects))]
        fn reset_cursor_rects(&self) {
            let icon = with_runtime(|runtime| runtime.cursor()).unwrap_or(CursorIcon::Default);
            self.addCursorRect_cursor(self.bounds(), &input::cursor(icon));
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            self.mouse(event, MouseEventName::MouseDown);
        }

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, event: &NSEvent) {
            self.ivars().grab.set(None);
            self.ivars().drag.take();
            self.mouse(event, MouseEventName::MouseUp);
        }

        #[unsafe(method(rightMouseDown:))]
        fn right_mouse_down(&self, event: &NSEvent) {
            self.mouse(event, MouseEventName::MouseDown);
        }

        #[unsafe(method(rightMouseUp:))]
        fn right_mouse_up(&self, event: &NSEvent) {
            self.mouse(event, MouseEventName::MouseUp);
        }

        #[unsafe(method(otherMouseDown:))]
        fn other_mouse_down(&self, event: &NSEvent) {
            self.mouse(event, MouseEventName::MouseDown);
        }

        #[unsafe(method(otherMouseUp:))]
        fn other_mouse_up(&self, event: &NSEvent) {
            self.mouse(event, MouseEventName::MouseUp);
        }

        #[unsafe(method(mouseMoved:))]
        fn mouse_moved(&self, event: &NSEvent) {
            self.motion(event);
        }

        #[unsafe(method(mouseDragged:))]
        fn mouse_dragged(&self, event: &NSEvent) {
            if let Some(grab) = self.ivars().grab.get()
                && let Some(window) = self.window()
            {
                let at = NSEvent::mouseLocation();
                window.setFrameOrigin(NSPoint::new(at.x - grab.x, at.y - grab.y));
                return;
            }
            if let Some(drag) = self.ivars().drag.take() {
                self.start_drag(&drag, event);
            }
            self.motion(event);
        }

        #[unsafe(method(rightMouseDragged:))]
        fn right_mouse_dragged(&self, event: &NSEvent) {
            self.motion(event);
        }

        #[unsafe(method(otherMouseDragged:))]
        fn other_mouse_dragged(&self, event: &NSEvent) {
            self.motion(event);
        }

        #[unsafe(method(mouseExited:))]
        fn mouse_exited(&self, _: &NSEvent) {
            self.send(input::moved(CursorPoint::from((-1.0, -1.0))));
        }

        #[unsafe(method(scrollWheel:))]
        fn scroll_wheel(&self, event: &NSEvent) {
            let position = self.position(event);
            let mut started = self.ivars().wheel_started.get();
            let wheel = input::wheel(event, position, &mut started);
            self.ivars().wheel_started.set(started);
            self.send(wheel);
        }

        #[unsafe(method(magnifyWithEvent:))]
        fn magnify_with_event(&self, event: &NSEvent) {
            let id = self.ivars().id;
            let event = input::trackpad(event, crate::gesture::TrackpadKind::Magnify);
            with_runtime(|runtime| runtime.trackpad(id, event));
        }

        #[unsafe(method(rotateWithEvent:))]
        fn rotate_with_event(&self, event: &NSEvent) {
            let id = self.ivars().id;
            let event = input::trackpad(event, crate::gesture::TrackpadKind::Rotate);
            with_runtime(|runtime| runtime.trackpad(id, event));
        }

        #[unsafe(method(keyDown:))]
        fn key_down(&self, event: &NSEvent) {
            if self.for_input_method(event)
                && let Some(context) = self.inputContext()
                && context.handleEvent(event)
            {
                if !event.isARepeat() {
                    self.ivars().routed.borrow_mut().push(event.keyCode());
                }
                return;
            }
            self.send(input::key(event, KeyboardEventName::KeyDown));
        }

        // A key that edits text goes to the focused field, not to the menu bar's equivalent of the same chord.
        #[unsafe(method(performKeyEquivalent:))]
        fn perform_key_equivalent(&self, event: &NSEvent) -> Bool {
            let chord = input::edit_chord(event);
            let edits = chord.is_some()
                && with_runtime(|runtime| runtime.text_field_focused(self.ivars().id))
                    .unwrap_or(false);
            if let Some(chord) = chord.filter(|_| edits) {
                self.send(chord);
            }
            Bool::new(edits)
        }

        #[unsafe(method(keyUp:))]
        fn key_up(&self, event: &NSEvent) {
            let mut routed = self.ivars().routed.borrow_mut();
            if let Some(index) = routed.iter().position(|code| *code == event.keyCode()) {
                routed.remove(index);
                return;
            }
            drop(routed);
            self.send(input::key(event, KeyboardEventName::KeyUp));
        }

        #[unsafe(method(flagsChanged:))]
        fn flags_changed(&self, event: &NSEvent) {
            super::super::input::store_modifier_flags(input::modifiers(event.modifierFlags()));
            if let Some(key) = input::modifier_changed(event) {
                self.send(key);
            }
        }
    }

    // SAFETY: NSObjectProtocol has no methods to implement.
    unsafe impl NSObjectProtocol for ContentView {}

    // SAFETY: the method keeps the selector and signature of NSDraggingSource.
    unsafe impl NSDraggingSource for ContentView {
        #[unsafe(method(draggingSession:sourceOperationMaskForDraggingContext:))]
        fn source_operation_mask(&self, _: &NSDraggingSession, context: NSDraggingContext) -> NSDragOperation {
            source_operations(self.ivars().reference_drag.get(), context)
        }

        #[unsafe(method(draggingSession:endedAtPoint:operation:))]
        fn dragging_ended(&self, _: &NSDraggingSession, at: NSPoint, operation: NSDragOperation) {
            self.ivars().drag_end.set(Some((at, operation)));
        }
    }

    // SAFETY: each method keeps the selector and signature of NSDraggingDestination.
    unsafe impl NSDraggingDestination for ContentView {
        #[unsafe(method(draggingEntered:))]
        fn dragging_entered(&self, sender: &ProtocolObject<dyn NSDraggingInfo>) -> NSDragOperation {
            self.file_hover(sender)
        }

        #[unsafe(method(draggingUpdated:))]
        fn dragging_updated(&self, sender: &ProtocolObject<dyn NSDraggingInfo>) -> NSDragOperation {
            self.file_hover(sender)
        }

        #[unsafe(method(draggingExited:))]
        fn dragging_exited(&self, _: Option<&ProtocolObject<dyn NSDraggingInfo>>) {
            self.file(FileEventName::FileHoverCancelled, CursorPoint::default(), None);
            pump();
        }

        #[unsafe(method(performDragOperation:))]
        fn perform_drag_operation(&self, sender: &ProtocolObject<dyn NSDraggingInfo>) -> bool {
            store_drag_modifiers();
            let cursor = self.drag_position(sender);
            let files = crate::platform::pasteboard::files(&sender.draggingPasteboard());
            let dropped = !files.is_empty();
            for path in files {
                self.file(FileEventName::FileDrop, cursor, Some(path));
            }
            // AppKit sends no draggingExited: after a drop; Wayland's leave does follow one.
            self.file(FileEventName::FileHoverCancelled, cursor, None);
            pump();
            dropped
        }
    }

    // SAFETY: each method keeps the selector and signature of NSTextInputClient.
    unsafe impl NSTextInputClient for ContentView {
        #[unsafe(method(insertText:replacementRange:))]
        fn insert_text(&self, string: &AnyObject, _: NSRange) {
            self.ivars().marked.borrow_mut().clear();
            let text = text_of(string);
            with_runtime(|runtime| runtime.commit_text(self.ivars().id, text));
        }

        #[unsafe(method(setMarkedText:selectedRange:replacementRange:))]
        fn set_marked_text(&self, string: &AnyObject, _: NSRange, _: NSRange) {
            let text = text_of(string);
            self.ivars().marked.replace(text.clone());
            with_runtime(|runtime| runtime.set_preedit(self.ivars().id, text));
        }

        #[unsafe(method(unmarkText))]
        fn unmark_text(&self) {
            self.ivars().marked.borrow_mut().clear();
            with_runtime(|runtime| runtime.set_preedit(self.ivars().id, String::new()));
        }

        #[unsafe(method(selectedRange))]
        fn selected_range(&self) -> NSRange {
            NSRange::new(self.ivars().marked.borrow().encode_utf16().count(), 0)
        }

        #[unsafe(method(markedRange))]
        fn marked_range(&self) -> NSRange {
            match self.ivars().marked.borrow().encode_utf16().count() {
                0 => NSRange::new(NSNotFound as usize, 0),
                length => NSRange::new(0, length),
            }
        }

        #[unsafe(method(hasMarkedText))]
        fn has_marked_text(&self) -> bool {
            !self.ivars().marked.borrow().is_empty()
        }

        #[unsafe(method(attributedSubstringForProposedRange:actualRange:))]
        fn attributed_substring(
            &self,
            _: NSRange,
            _: *mut NSRange,
        ) -> *mut NSAttributedString {
            std::ptr::null_mut()
        }

        #[unsafe(method(validAttributesForMarkedText))]
        fn valid_attributes_for_marked_text(&self) -> *mut NSArray<NSAttributedStringKey> {
            Retained::autorelease_return(NSArray::new())
        }

        #[unsafe(method(firstRectForCharacterRange:actualRange:))]
        fn first_rect(&self, _: NSRange, _: *mut NSRange) -> NSRect {
            let (x, y, width, height) = with_runtime(|runtime| runtime.ime_area(self.ivars().id))
                .flatten()
                .unwrap_or((0, 0, 0, 0));
            let area = NSRect::new(
                NSPoint::new(f64::from(x), f64::from(y)),
                NSSize::new(f64::from(width.max(1)), f64::from(height.max(1))),
            );
            let in_window = self.convertRect_toView(area, None);
            self.window()
                .map_or(in_window, |window| window.convertRectToScreen(in_window))
        }

        #[unsafe(method(characterIndexForPoint:))]
        fn character_index_for_point(&self, _: NSPoint) -> NSUInteger {
            NSNotFound as NSUInteger
        }
    }
);

fn text_of(string: &AnyObject) -> String {
    if let Some(attributed) = string.downcast_ref::<NSAttributedString>() {
        attributed.string().to_string()
    } else if let Some(plain) = string.downcast_ref::<NSString>() {
        plain.to_string()
    } else {
        String::new()
    }
}

impl ContentView {
    // AppKit starts a session only inside the mouse event that makes it, and the kit asks for one
    // after that event, so the next mouseDragged: starts it.
    pub(super) fn begin_drag(&self, drag: &crate::drag::StartDrag) {
        self.ivars().drag.replace(Some(drag.clone()));
    }

    // AppKit begins a beginDraggingSessionWithItems:event:source: session on a later run-loop turn,
    // which never came in this loop; the synchronous drag runs inside the event
    // (https://lists.apple.com/archives/cocoa-dev/2012/Mar/msg00403.html).
    #[allow(deprecated)]
    fn start_drag(&self, drag: &crate::drag::StartDrag, event: &NSEvent) {
        use crate::drag::DragPayload;
        use crate::platform::pasteboard::{DRAG_IMAGE, drag_board, drag_picture};
        let (payload, picture) = (&drag.payload, drag.picture.as_ref());
        self.ivars().reference_drag.set(drag.reference);
        self.ivars().drag_end.set(None);
        let (board, icon) = drag_board(payload);
        let at = self.convertPoint_fromView(event.locationInWindow(), None);
        let scale = self
            .window()
            .map_or(1.0, |window| window.backingScaleFactor());
        let pictured = match (payload, picture) {
            (DragPayload::Files(paths), Some(picture)) => drag_picture(paths, picture, scale),
            _ => None,
        };
        // The image's corner is its bottom left in the view's flipped points.
        let (image, corner) = match (pictured, icon) {
            (Some((image, (left, top, _, height))), _) => (
                image,
                NSPoint::new(at.x + f64::from(left), at.y + f64::from(top + height)),
            ),
            (None, Some(icon)) => (
                icon,
                NSPoint::new(at.x - DRAG_IMAGE / 2.0, at.y + DRAG_IMAGE / 2.0),
            ),
            (None, None) => return,
        };
        // SAFETY: the image, the event and the pasteboard outlive the call, and the view is the drag's source.
        unsafe {
            self.dragImage_at_offset_event_pasteboard_source_slideBack(
                &image,
                corner,
                NSSize::ZERO,
                event,
                &board,
                self,
                true,
            )
        };
        // The drag's loop takes the button's release, so the kit hears it here.
        self.mouse(event, MouseEventName::MouseUp);
        self.ivars().reference_drag.set(false);
        let ended = self.ivars().drag_end.take();
        if let (Some(on_end), Some((at, operation))) = (&drag.on_end, ended) {
            on_end(crate::drag::DragEnd {
                operation: drag_operation(operation),
                location: self.window().map(|window| {
                    let point = self.convertPoint_fromView(window.convertPointFromScreen(at), None);
                    (point.x, point.y)
                }),
            });
        }
    }

    pub(super) fn new(mtm: MainThreadMarker, id: u64, frame: NSRect) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(ViewIvars {
            id,
            wheel_started: Cell::new(false),
            marked: RefCell::new(String::new()),
            routed: RefCell::new(Vec::new()),
            grab: Cell::new(None),
            drag: RefCell::new(None),
            reference_drag: Cell::new(false),
            drag_end: Cell::new(None),
        });
        // SAFETY: initWithFrame: is NSView's designated initializer, called once on the allocated object.
        let this: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: frame] };
        this.setWantsLayer(true);
        // SAFETY: an AppKit constant string, valid for the life of the process.
        this.registerForDraggedTypes(&NSArray::from_slice(&[unsafe { NSPasteboardTypeFileURL }]));
        this
    }

    fn drag_position(&self, sender: &ProtocolObject<dyn NSDraggingInfo>) -> CursorPoint {
        let point = self.convertPoint_fromView(sender.draggingLocation(), None);
        let scale = self.scale();
        CursorPoint::from((point.x * scale, point.y * scale))
    }

    fn file(&self, name: FileEventName, cursor: CursorPoint, path: Option<PathBuf>) {
        self.send(PlatformEvent::File {
            name,
            cursor,
            file_paths: path.into_iter().collect(),
        });
    }

    fn file_hover(&self, sender: &ProtocolObject<dyn NSDraggingInfo>) -> NSDragOperation {
        // SAFETY: an AppKit constant string, valid for the life of the process.
        let file_urls = NSArray::from_slice(&[unsafe { NSPasteboardTypeFileURL }]);
        if sender
            .draggingPasteboard()
            .availableTypeFromArray(&file_urls)
            .is_none()
        {
            return NSDragOperation::None;
        }
        store_drag_modifiers();
        self.file(FileEventName::FileHover, self.drag_position(sender), None);
        pump();
        // Finder's keys: ⌥ copies, ⌘ moves, both make an alias; a drag of the app's own items moves.
        let held = input::modifiers(NSEvent::modifierFlags_class());
        match (
            held.contains(Modifiers::ALT),
            held.contains(Modifiers::META),
        ) {
            (true, true) => NSDragOperation::Link,
            (true, false) => NSDragOperation::Copy,
            (false, true) => NSDragOperation::Move,
            (false, false) if sender.draggingSource().is_some() => NSDragOperation::Move,
            (false, false) => NSDragOperation::Copy,
        }
    }

    // Keys that make text go to the input method: while it composes, and for the characters of a focused text field.
    fn for_input_method(&self, event: &NSEvent) -> bool {
        if !self.ivars().marked.borrow().is_empty() {
            return true;
        }
        let chord = event
            .modifierFlags()
            .intersects(NSEventModifierFlags::Command | NSEventModifierFlags::Control);
        !chord
            && !input::is_named(event.keyCode())
            && with_runtime(|runtime| runtime.text_field_focused(self.ivars().id)).unwrap_or(false)
    }

    fn scale(&self) -> f64 {
        self.window()
            .map_or(1.0, |window| window.backingScaleFactor())
    }

    fn position(&self, event: &NSEvent) -> CursorPoint {
        let point = self.convertPoint_fromView(event.locationInWindow(), None);
        let scale = self.scale();
        CursorPoint::from((point.x * scale, point.y * scale))
    }

    // `performWindowDragWithEvent` does not begin on macOS 27.2 ("Window move completed without beginning"); AppKit moves a titled one.
    pub(super) fn begin_move(&self) {
        let left_down = NSEvent::pressedMouseButtons() & 1 != 0;
        let titled = |window: &NSWindow| window.styleMask().contains(NSWindowStyleMask::Titled);
        if let Some(window) = self.window().filter(|window| left_down && !titled(window)) {
            let (at, origin) = (NSEvent::mouseLocation(), window.frame().origin);
            self.ivars()
                .grab
                .set(Some(NSPoint::new(at.x - origin.x, at.y - origin.y)));
        }
    }

    fn send(&self, event: PlatformEvent) {
        with_runtime(|runtime| runtime.push(self.ivars().id, event));
    }

    fn mouse(&self, event: &NSEvent, name: MouseEventName) {
        self.send(input::mouse(name, event, self.position(event)));
    }

    fn motion(&self, event: &NSEvent) {
        self.send(input::moved(self.position(event)));
    }
}

pub(super) struct DelegateIvars {
    id: u64,
    observes_layout: bool,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "BKWindowDelegate"]
    #[ivars = DelegateIvars]
    pub(super) struct WindowDelegate;

    impl WindowDelegate {
        // AppKit moves its full-screen bar down with the menu bar; the title bar row rides in it while it is down.
        #[unsafe(method(barMoved:))]
        fn bar_moved(&self, note: &NSNotification) {
            if let Some(bar) = window_of(note) {
                self.follow_bar(&bar);
            }
        }

        // AppKit shows the tab bar's "+" while the window's responder chain answers this.
        #[unsafe(method(newWindowForTab:))]
        fn new_window_for_tab(&self, _: Option<&AnyObject>) {
            super::menu::fire(NEW_TAB.id, Some(self.ivars().id));
        }

        // The tab bar shows or hides without a resize; only `contentLayoutRect` (KVO compliant, NSWindow.h) tells.
        #[unsafe(method(observeValueForKeyPath:ofObject:change:context:))]
        fn observe_value(
            &self,
            _: Option<&NSString>,
            _: Option<&AnyObject>,
            _: Option<&AnyObject>,
            _: *mut std::ffi::c_void,
        ) {
            with_runtime(|runtime| runtime.tab_bar_changed(self.ivars().id));
        }
    }

    // SAFETY: WindowDelegate is an NSObject subclass.
    unsafe impl NSObjectProtocol for WindowDelegate {}

    // SAFETY: each method keeps the selector and signature of NSWindowDelegate.
    unsafe impl NSWindowDelegate for WindowDelegate {
        #[unsafe(method(windowDidResize:))]
        fn window_did_resize(&self, _: &NSNotification) {
            with_runtime(|runtime| runtime.place_chromes(self.ivars().id));
        }

        #[unsafe(method(windowDidBecomeKey:))]
        fn window_did_become_key(&self, _: &NSNotification) {
            with_runtime(|runtime| runtime.key_changed(self.ivars().id, true));
        }

        #[unsafe(method(windowDidResignKey:))]
        fn window_did_resign_key(&self, _: &NSNotification) {
            with_runtime(|runtime| runtime.key_changed(self.ivars().id, false));
        }

        #[unsafe(method(windowDidBecomeMain:))]
        fn window_did_become_main(&self, _: &NSNotification) {
            with_runtime(|runtime| runtime.main_changed(self.ivars().id));
        }

        #[unsafe(method(windowDidResignMain:))]
        fn window_did_resign_main(&self, _: &NSNotification) {
            with_runtime(|runtime| runtime.main_changed(self.ivars().id));
        }

        #[unsafe(method(windowDidEnterFullScreen:))]
        fn window_did_enter_full_screen(&self, note: &NSNotification) {
            let id = self.ivars().id;
            if let Some(window) = window_of(note) {
                set_titlebar_fill_alpha(&window, 0.0);
            }
            with_runtime(|runtime| runtime.fullscreen_changed(id));
            let bar = with_runtime(|runtime| runtime.bar_window(id)).flatten();
            if let Some(bar) = bar {
                self.follow_bar(&bar);
                // SAFETY: the delegate outlives the observation, which `windowDidExitFullScreen:` removes.
                unsafe {
                    NSNotificationCenter::defaultCenter().addObserver_selector_name_object(
                        self,
                        sel!(barMoved:),
                        Some(NSWindowDidMoveNotification),
                        Some(&bar),
                    )
                };
            }
        }

        #[unsafe(method(windowWillEnterFullScreen:))]
        fn window_will_enter_full_screen(&self, note: &NSNotification) {
            let id = self.ivars().id;
            // AppKit shows and hides the fill itself, so the kit only makes it clear.
            if let Some(window) = window_of(note) {
                set_titlebar_fill_alpha(&window, 0.0);
                // The full-screen bar's opaque fills come one run-loop turn later and would hide the kit's row for the whole transition.
                let window = MainThreadBound::new(window, self.mtm());
                DispatchQueue::main().exec_async(move || {
                    window.get_on_main(|window| set_titlebar_fill_alpha(window, 0.0));
                });
            }
            if let Some((window, accessory)) = with_runtime(|runtime| runtime.attach_bar(id)).flatten() {
                window.addTitlebarAccessoryViewController(&accessory);
            }
            // An expanded bar rides below AppKit's title strip, which an empty `.expanded` toolbar would make 12 taller.
            if with_runtime(|runtime| runtime.rides_beside_lights(id)) == Some(false) {
                self.show_toolbar(false);
            }
        }

        // The toolbar and the title bar's fill are back before AppKit animates the window out, so nothing in the bar moves after it lands.
        #[unsafe(method(windowWillExitFullScreen:))]
        fn window_will_exit_full_screen(&self, note: &NSNotification) {
            if let Some(window) = window_of(note) {
                set_titlebar_fill_alpha(&window, 1.0);
            }
            self.show_toolbar(true);
        }

        #[unsafe(method(windowDidExitFullScreen:))]
        fn window_did_exit_full_screen(&self, _: &NSNotification) {
            // SAFETY: removes only this delegate's observation of bar moves.
            unsafe {
                NSNotificationCenter::defaultCenter().removeObserver_name_object(
                    self,
                    Some(NSWindowDidMoveNotification),
                    None,
                )
            };
            let id = self.ivars().id;
            if let Some(accessory) = with_runtime(|runtime| runtime.detach_bar(id)).flatten() {
                accessory.removeFromParentViewController();
            }
            with_runtime(|runtime| runtime.fullscreen_changed(id));
        }

        // A borderless window gets AppKit's title strip at the top edge unless the menu bar stays hidden.
        #[unsafe(method(window:willUseFullScreenPresentationOptions:))]
        fn full_screen_presentation(
            &self,
            window: &NSWindow,
            proposed: NSApplicationPresentationOptions,
        ) -> NSApplicationPresentationOptions {
            if window.styleMask().contains(NSWindowStyleMask::Titled) {
                // SwiftUI's `.windowToolbarFullScreenVisibility(.onHover)` is AppKit's `.autoHideToolbar`.
                return match with_runtime(|runtime| runtime.toolbar_on_hover(self.ivars().id)) {
                    Some(true) => proposed | NSApplicationPresentationOptions::AutoHideToolbar,
                    _ => proposed,
                };
            }
            NSApplicationPresentationOptions::FullScreen
                | NSApplicationPresentationOptions::HideMenuBar
                | NSApplicationPresentationOptions::HideDock
        }

        #[unsafe(method(windowShouldClose:))]
        fn window_should_close(&self, _: &NSWindow) -> bool {
            with_runtime(|runtime| runtime.should_close(self.ivars().id)).unwrap_or(true)
        }

        #[unsafe(method(windowWillClose:))]
        fn window_will_close(&self, note: &NSNotification) {
            if let Some(window) = window_of(note).filter(|_| self.ivars().observes_layout) {
                // SAFETY: `observing` registered this delegate for this key path on this window.
                unsafe { window.removeObserver_forKeyPath(self, content_layout_rect()) };
            }
            with_runtime(|runtime| runtime.closed(self.ivars().id));
        }
    }
);

fn window_of(note: &NSNotification) -> Option<Retained<NSWindow>> {
    note.object()?.downcast::<NSWindow>().ok()
}

// AppKit fills a full-screen bar with an opaque view whose blur sees only the bar's own window; SwiftUI's bar is clear over the content.
// With a sidebar split view AppKit splits the fill in one view per column, and builds them only once the window is in full screen.
fn titlebar_fills(window: &NSWindow) -> Vec<Retained<NSView>> {
    let Some(container) = titlebar_container(window) else {
        return Vec::new();
    };
    container
        .subviews()
        .into_iter()
        .filter(|view| view.class().name() == c"NSTitlebarBackgroundView")
        .collect()
}

// The view that holds the title bar's fills, the lights' row and the accessories.
pub(super) fn titlebar_container(window: &NSWindow) -> Option<Retained<NSView>> {
    let button = window.standardWindowButton(NSWindowButton::CloseButton)?;
    // SAFETY: both views are alive; the container is kept only while the caller uses it.
    unsafe { button.superview().and_then(|bar| bar.superview()) }
}

fn set_titlebar_fill_alpha(window: &NSWindow, alpha: f64) {
    for fill in titlebar_fills(window) {
        fill.setAlphaValue(alpha);
    }
}

impl WindowDelegate {
    // How far the bar reaches into the screen sets the soft edge it leaves; it is revealed once it leaves the top.
    fn follow_bar(&self, bar: &NSWindow) {
        let Some(screen) = bar.screen().map(|screen| screen.frame()) else {
            return;
        };
        let (frame, top) = (bar.frame(), screen.origin.y + screen.size.height);
        let revealed = frame.origin.y + frame.size.height < top - 1.0;
        // At rest the clear bar lies over the kit's own row, which takes the pointer itself.
        bar.setIgnoresMouseEvents(!revealed);
        let depth = top - frame.origin.y;
        with_runtime(|runtime| runtime.reveal_bar(self.ivars().id, revealed, depth));
    }

    fn show_toolbar(&self, shown: bool) {
        let id = self.ivars().id;
        if let Some(toolbar) = with_runtime(|runtime| runtime.toolbar(id))
            .flatten()
            .filter(|toolbar| toolbar.isVisible() != shown)
        {
            toolbar.setVisible(shown);
        }
    }

    fn new(mtm: MainThreadMarker, id: u64, observes_layout: bool) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(DelegateIvars {
            id,
            observes_layout,
        });
        // SAFETY: init is NSObject's initializer, called once on the allocated object.
        unsafe { msg_send![super(this), init] }
    }

    pub(super) fn object(
        mtm: MainThreadMarker,
        id: u64,
    ) -> Retained<ProtocolObject<dyn NSWindowDelegate>> {
        ProtocolObject::from_retained(Self::new(mtm, id, false))
    }

    /// A scene window's delegate, which also follows the window's tab bar.
    pub(super) fn observing(
        mtm: MainThreadMarker,
        id: u64,
        window: &NSWindow,
    ) -> Retained<ProtocolObject<dyn NSWindowDelegate>> {
        let this = Self::new(mtm, id, true);
        // SAFETY: `Window` keeps the delegate alive with the window, and `windowWillClose:` removes the observer first.
        unsafe {
            window.addObserver_forKeyPath_options_context(
                &this,
                content_layout_rect(),
                NSKeyValueObservingOptions::empty(),
                std::ptr::null_mut(),
            )
        };
        ProtocolObject::from_retained(this)
    }
}

define_class!(
    // A native effect above the content lets every event through to it.
    #[unsafe(super(NSVisualEffectView))]
    #[thread_kind = MainThreadOnly]
    #[name = "BKEffectView"]
    pub(super) struct Effect;

    impl Effect {
        #[unsafe(method(hitTest:))]
        fn hit_test(&self, _: NSPoint) -> *mut NSView {
            std::ptr::null_mut()
        }
    }
);

impl Effect {
    pub(super) fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(());
        // SAFETY: NSVisualEffectView's designated initializer.
        unsafe { msg_send![super(this), init] }
    }
}

define_class!(
    // Liquid Glass takes the events over it, so that its interactive glass answers a press, and hands them on to the kit's view.
    #[unsafe(super(NSGlassEffectView))]
    #[thread_kind = MainThreadOnly]
    #[name = "BKGlassView"]
    pub(super) struct Glass;

    impl Glass {
        #[unsafe(method(nextResponder))]
        fn next_responder(&self) -> *mut NSResponder {
            match kit_view(self) {
                Some(view) => {
                    Retained::autorelease_return(Retained::into_super(Retained::into_super(view)))
                }
                // SAFETY: NSView's own responder, for a glass riding outside the kit's window.
                None => unsafe { msg_send![super(self), nextResponder] },
            }
        }
    }
);

fn kit_view(view: &NSView) -> Option<Retained<ContentView>> {
    find_kit_view(view.window()?.contentView()?)
}

fn find_kit_view(view: Retained<NSView>) -> Option<Retained<ContentView>> {
    match view.downcast::<ContentView>() {
        Ok(kit) => Some(kit),
        Err(view) => view.subviews().into_iter().find_map(find_kit_view),
    }
}

impl Glass {
    pub(super) fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(());
        // SAFETY: NSGlassEffectView's designated initializer.
        unsafe { msg_send![super(this), init] }
    }
}

define_class!(
    // Glass views inside it merge when they are near; only a glass takes an event, never the group around them.
    #[unsafe(super(NSGlassEffectContainerView))]
    #[thread_kind = MainThreadOnly]
    #[name = "BKGlassGroup"]
    pub(super) struct GlassGroup;

    impl GlassGroup {
        #[unsafe(method(hitTest:))]
        fn hit_test(&self, point: NSPoint) -> *mut NSView {
            // SAFETY: NSView's own hit test of this group and its subviews.
            let hit: Option<Retained<NSView>> = unsafe { msg_send![super(self), hitTest: point] };
            let holder = self.contentView();
            let me: &NSView = self;
            hit.filter(|view| {
                !std::ptr::eq(&**view, me)
                    && holder.as_deref().is_none_or(|holder| !std::ptr::eq(&**view, holder))
            })
            .map_or(std::ptr::null_mut(), Retained::autorelease_return)
        }
    }
);

impl GlassGroup {
    pub(super) fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(());
        // SAFETY: NSGlassEffectContainerView's designated initializer.
        unsafe { msg_send![super(this), init] }
    }
}

define_class!(
    // A pane's split view lies above the kit's view, which takes every event over it.
    #[unsafe(super(NSSplitView))]
    #[thread_kind = MainThreadOnly]
    #[name = "BKPaneSplit"]
    pub(super) struct PaneSplit;

    impl PaneSplit {
        #[unsafe(method(hitTest:))]
        fn hit_test(&self, _: NSPoint) -> *mut NSView {
            std::ptr::null_mut()
        }
    }
);

impl PaneSplit {
    pub(super) fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(());
        // SAFETY: NSView's designated initializer, inherited by NSSplitView.
        let split: Retained<Self> = unsafe { msg_send![super(this), init] };
        // As NSSplitViewController's own split view: NSSplitView's defaults stack the panes and resize the window.
        split.setVertical(true);
        split.setDividerStyle(NSSplitViewDividerStyle::Thin);
        split.setArrangesAllSubviews(false);
        split.setTranslatesAutoresizingMaskIntoConstraints(false);
        split
    }
}

define_class!(
    // The split that hosts the kit's view gives every event over it to that view, as the container did, and none to AppKit's accessories and divider strips.
    #[unsafe(super(NSSplitView))]
    #[thread_kind = MainThreadOnly]
    #[name = "BKHostSplit"]
    pub(super) struct HostSplit;

    impl HostSplit {
        #[unsafe(method(hitTest:))]
        fn hit_test(&self, point: NSPoint) -> *mut NSView {
            // SAFETY: NSView's own hit test of this split and its subviews.
            let hit: Option<Retained<NSView>> = unsafe { msg_send![super(self), hitTest: point] };
            let (Some(hit), Some(kit)) = (hit, kit_view(self)) else {
                return std::ptr::null_mut();
            };
            if hit.isDescendantOf(&kit) {
                Retained::autorelease_return(hit)
            } else {
                Retained::autorelease_return(Retained::into_super(kit))
            }
        }
    }
);

impl HostSplit {
    pub(super) fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(());
        // SAFETY: NSView's designated initializer, inherited by NSSplitView.
        let split: Retained<Self> = unsafe { msg_send![super(this), init] };
        split.setVertical(true);
        split.setDividerStyle(NSSplitViewDividerStyle::Thin);
        split.setAccessibilityElement(false);
        split
    }
}

define_class!(
    // AppKit keeps a split item's accessory from the kit's view's tracking area, so the bar over it tracks the pointer and hands it on.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "BKPocketBar"]
    pub(super) struct PocketBar;

    impl PocketBar {
        #[unsafe(method(updateTrackingAreas))]
        fn update_tracking_areas(&self) {
            // SAFETY: calls NSView's own implementation, which takes no arguments.
            let _: () = unsafe { msg_send![super(self), updateTrackingAreas] };
            for area in self.trackingAreas().iter() {
                self.removeTrackingArea(&area);
            }
            let options = NSTrackingAreaOptions::MouseMoved
                | NSTrackingAreaOptions::MouseEnteredAndExited
                | NSTrackingAreaOptions::ActiveAlways
                | NSTrackingAreaOptions::InVisibleRect;
            // SAFETY: a fresh NSTrackingArea, with valid options and this view as its owner.
            let area = unsafe {
                NSTrackingArea::initWithRect_options_owner_userInfo(
                    NSTrackingArea::alloc(),
                    NSRect::ZERO,
                    options,
                    Some(self),
                    None,
                )
            };
            self.addTrackingArea(&area);
        }

        #[unsafe(method(mouseMoved:))]
        fn mouse_moved(&self, event: &NSEvent) {
            if let Some(kit) = kit_view(self) {
                kit.mouseMoved(event);
            }
        }

        #[unsafe(method(mouseExited:))]
        fn mouse_exited(&self, event: &NSEvent) {
            if let Some(kit) = kit_view(self) {
                kit.mouseExited(event);
            }
        }
    }
);

impl PocketBar {
    pub(super) fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(());
        // SAFETY: NSView's designated initializer.
        unsafe { msg_send![super(this), init] }
    }
}

define_class!(
    // The kit scrolls its own content, so the scroll view that hosts it never takes a wheel event.
    #[unsafe(super(NSScrollView))]
    #[thread_kind = MainThreadOnly]
    #[name = "BKHostScroll"]
    pub(super) struct HostScroll;

    impl HostScroll {
        #[unsafe(method(scrollWheel:))]
        fn scroll_wheel(&self, _: &NSEvent) {}
    }
);

impl HostScroll {
    pub(super) fn new(mtm: MainThreadMarker, frame: NSRect) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(());
        // SAFETY: NSScrollView's designated initializer.
        let scroll: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: frame] };
        let clip = PinnedClip::new(mtm);
        clip.setAccessibilityElement(false);
        scroll.setContentView(&clip);
        scroll.setDrawsBackground(false);
        scroll.setAutomaticallyAdjustsContentInsets(false);
        scroll.setAccessibilityElement(false);
        scroll
    }
}

define_class!(
    // The kit's view fills the clip and never moves, so AppKit sees its content under the bars' insets and draws the scroll pockets there.
    #[unsafe(super(NSClipView))]
    #[thread_kind = MainThreadOnly]
    #[name = "BKPinnedClip"]
    pub(super) struct PinnedClip;

    impl PinnedClip {
        #[unsafe(method(constrainBoundsRect:))]
        fn constrain_bounds_rect(&self, proposed: NSRect) -> NSRect {
            NSRect::new(NSPoint::ZERO, proposed.size)
        }
    }
);

impl PinnedClip {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(());
        // SAFETY: NSView's designated initializer, inherited by NSClipView.
        unsafe { msg_send![super(this), init] }
    }
}

define_class!(
    // The chrome of a declared glass: a Metal layer above the effect, which never takes an event.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "BKChromeView"]
    pub(super) struct ChromeView;

    impl ChromeView {
        #[unsafe(method(makeBackingLayer))]
        fn make_backing_layer(&self) -> *mut CALayer {
            Retained::autorelease_return(Retained::into_super(CAMetalLayer::new()))
        }

        #[unsafe(method(wantsUpdateLayer))]
        fn wants_update_layer(&self) -> bool {
            true
        }

        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(hitTest:))]
        fn hit_test(&self, _: NSPoint) -> *mut NSView {
            std::ptr::null_mut()
        }
    }
);

pub(super) struct BarIvars {
    id: u64,
    container_height: Cell<f64>,
    row_top: f64,
    row_height: f64,
    below_strip: bool,
    windowed: bool,
}

define_class!(
    // The title bar row while the menu bar is revealed in full screen: it holds the row's chromes and sends its pointer events to the content.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "BKBarView"]
    #[ivars = BarIvars]
    pub(super) struct BarView;

    impl BarView {
        // Over a window's own title bar the row's glass takes its press, and every other event goes to the kit's view, as it does without the bar.
        #[unsafe(method(hitTest:))]
        fn hit_test(&self, point: NSPoint) -> *mut NSView {
            // SAFETY: NSView's own hit test, on a live view.
            let hit: *mut NSView = unsafe { msg_send![super(self), hitTest: point] };
            if !self.ivars().windowed || hit.is_null() {
                return hit;
            }
            if !std::ptr::eq(hit, std::ptr::from_ref::<NSView>(self).cast_mut()) {
                return hit;
            }
            match kit_view(self) {
                Some(view) => Retained::autorelease_return(Retained::into_super(view)),
                None => hit,
            }
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            self.send(input::mouse(MouseEventName::MouseDown, event, self.position(event)));
        }

        // An opaque title bar keeps the content view's tracking area from seeing the pointer over the row, so the row tracks it itself.
        #[unsafe(method(updateTrackingAreas))]
        fn update_tracking_areas(&self) {
            // SAFETY: calls NSView's own implementation, which takes no arguments.
            let _: () = unsafe { msg_send![super(self), updateTrackingAreas] };
            for area in self.trackingAreas().iter() {
                self.removeTrackingArea(&area);
            }
            if !self.ivars().windowed {
                return;
            }
            let options = NSTrackingAreaOptions::MouseMoved
                | NSTrackingAreaOptions::ActiveAlways
                | NSTrackingAreaOptions::InVisibleRect;
            // SAFETY: a fresh NSTrackingArea, with valid options and this view as its owner.
            let area = unsafe {
                NSTrackingArea::initWithRect_options_owner_userInfo(
                    NSTrackingArea::alloc(),
                    NSRect::ZERO,
                    options,
                    Some(self),
                    None,
                )
            };
            self.addTrackingArea(&area);
        }

        #[unsafe(method(mouseMoved:))]
        fn mouse_moved(&self, event: &NSEvent) {
            self.send(input::moved(self.position(event)));
        }

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, event: &NSEvent) {
            self.send(input::mouse(MouseEventName::MouseUp, event, self.position(event)));
        }

        // AppKit slides the accessory container right of the lights in its own steps, apart from the bar window's moves.
        #[unsafe(method(viewDidMoveToSuperview))]
        fn view_did_move_to_superview(&self) {
            let center = NSNotificationCenter::defaultCenter();
            // SAFETY: only this view's own frame observations are removed and added; AppKit drops them when the view is freed.
            unsafe {
                center.removeObserver_name_object(self, Some(NSViewFrameDidChangeNotification), None);
                if let Some(superview) = self.superview() {
                    center.addObserver_selector_name_object(
                        self,
                        sel!(superviewMoved:),
                        Some(NSViewFrameDidChangeNotification),
                        Some(&superview),
                    );
                }
            }
        }

        #[unsafe(method(superviewMoved:))]
        fn superview_moved(&self, _: &NSNotification) {
            self.align(self.ivars().container_height.get());
        }

        // AppKit sizes the accessory after it is added, so its bounds follow its height.
        #[unsafe(method(setFrameSize:))]
        fn set_frame_size(&self, size: NSSize) {
            // SAFETY: NSView's own setter, on a live view.
            let _: () = unsafe { msg_send![super(self), setFrameSize: size] };
            self.align(self.ivars().container_height.get());
        }
    }
);

impl BarView {
    pub(super) fn new(
        mtm: MainThreadMarker,
        id: u64,
        width: f64,
        (row_top, row_height): (f32, f32),
        below_strip: bool,
        windowed: bool,
    ) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(BarIvars {
            id,
            container_height: Cell::new(0.0),
            row_top: f64::from(row_top),
            row_height: f64::from(row_height),
            below_strip,
            windowed,
        });
        let frame = NSRect::new(
            NSPoint::new(0.0, 0.0),
            NSSize::new(width, f64::from(row_height)),
        );
        // SAFETY: NSView's designated initializer.
        unsafe { msg_send![super(this), initWithFrame: frame] }
    }

    // Its bounds are the window container's coordinates, so the chromes it holds keep their frames.
    pub(super) fn align(&self, container_height: f64) {
        self.ivars().container_height.set(container_height);
        let left = self.convertRect_toView(self.bounds(), None).origin.x;
        self.setBoundsOrigin(NSPoint::new(
            left,
            container_height - self.shown_top() - self.frame().size.height,
        ));
    }

    // Below AppKit's strip the accessory is 36 high, and SwiftUI centers the 40 px toolbar row in it.
    fn shown_top(&self) -> f64 {
        let ivars = self.ivars();
        let spare = ivars.row_height - self.frame().size.height;
        ivars.row_top
            + if ivars.below_strip {
                (spare / 2.0).max(0.0)
            } else {
                0.0
            }
    }

    // Where the container's top would be on screen if it rode with this row.
    pub(super) fn top(&self) -> f64 {
        let frame = self.convertRect_toView(self.bounds(), None);
        self.window().map_or(0.0, |window| {
            let frame = window.convertRectToScreen(frame);
            frame.origin.y + frame.size.height + self.shown_top()
        })
    }

    fn position(&self, event: &NSEvent) -> CursorPoint {
        let point = self.convertPoint_fromView(event.locationInWindow(), None);
        let scale = self
            .window()
            .map_or(1.0, |window| window.backingScaleFactor());
        let y = self.ivars().container_height.get() - point.y;
        CursorPoint::from((point.x * scale, y * scale))
    }

    fn send(&self, event: PlatformEvent) {
        with_runtime(|runtime| runtime.push(self.ivars().id, event));
    }
}

impl ChromeView {
    pub(super) fn new(mtm: MainThreadMarker, frame: NSRect) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(());
        // SAFETY: NSView's designated initializer.
        let this: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: frame] };
        this.setWantsLayer(true);
        this
    }
}

define_class!(
    // A borderless window refuses the keyboard unless it says otherwise.
    #[unsafe(super(NSWindow))]
    #[thread_kind = MainThreadOnly]
    #[name = "BKToplevel"]
    pub(super) struct Toplevel;

    impl Toplevel {
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key_window(&self) -> bool {
            true
        }

        #[unsafe(method(canBecomeMainWindow))]
        fn can_become_main_window(&self) -> bool {
            true
        }
    }
);

impl Toplevel {
    pub(super) fn new(
        mtm: MainThreadMarker,
        frame: NSRect,
        style: NSWindowStyleMask,
    ) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(());
        // SAFETY: NSWindow's designated initializer.
        unsafe {
            msg_send![
                super(this),
                initWithContentRect: frame,
                styleMask: style,
                backing: NSBackingStoreType::Buffered,
                defer: false
            ]
        }
    }
}

define_class!(
    // A popup that grabs takes the keyboard, so it must be able to become key; it never becomes main.
    #[unsafe(super(NSPanel))]
    #[thread_kind = MainThreadOnly]
    #[name = "BKPanel"]
    pub(super) struct Panel;

    impl Panel {
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key_window(&self) -> bool {
            true
        }

        #[unsafe(method(canBecomeMainWindow))]
        fn can_become_main_window(&self) -> bool {
            false
        }
    }
);

impl Panel {
    pub(super) fn new(mtm: MainThreadMarker, frame: NSRect) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(());
        let style = NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel;
        // SAFETY: NSWindow's designated initializer, with a borderless style.
        let this: Retained<Self> = unsafe {
            msg_send![
                super(this),
                initWithContentRect: frame,
                styleMask: style,
                backing: NSBackingStoreType::Buffered,
                defer: false
            ]
        };
        // SAFETY: the window is owned by a Retained, so AppKit must not release it when it closes.
        unsafe { this.setReleasedWhenClosed(false) };
        this
    }
}

// AppKit sends no flagsChanged: while a drag runs, so a drop reads the keys held from NSEvent.
fn store_drag_modifiers() {
    super::super::input::store_modifier_flags(input::modifiers(NSEvent::modifierFlags_class()));
}

// What a drag offers: anything inside the app, and nothing outside it for a reference (a sidebar row), as Finder's.
fn source_operations(reference: bool, context: NSDraggingContext) -> NSDragOperation {
    match (reference, context) {
        (true, NSDraggingContext::OutsideApplication) => NSDragOperation::None,
        // As Finder's: the place a drop lands on chooses to move, copy or link.
        _ => {
            NSDragOperation::Copy
                | NSDragOperation::Move
                | NSDragOperation::Link
                | NSDragOperation::Generic
        }
    }
}

fn drag_operation(operation: NSDragOperation) -> crate::drag::DragOperation {
    crate::drag::operation_of(
        operation.intersects(NSDragOperation::Copy | NSDragOperation::Generic),
        operation.contains(NSDragOperation::Move),
        operation.contains(NSDragOperation::Link),
    )
}

#[cfg(test)]
mod drag_tests {
    use super::*;

    #[test]
    fn a_sidebar_row_drag_offers_nothing_outside_the_app() {
        assert_eq!(
            source_operations(true, NSDraggingContext::OutsideApplication),
            NSDragOperation::None
        );
        assert!(
            source_operations(true, NSDraggingContext::WithinApplication)
                .contains(NSDragOperation::Move)
        );
        assert!(
            source_operations(false, NSDraggingContext::OutsideApplication)
                .contains(NSDragOperation::Copy)
        );
    }
}
