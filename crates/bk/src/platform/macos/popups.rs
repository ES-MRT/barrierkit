use std::cell::Cell;
use std::ptr::NonNull;
use std::rc::Rc;

use block2::RcBlock;
use dispatch2::DispatchQueue;
use freya_core::integration::AppComponent;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSAnimatablePropertyContainer, NSAnimationContext, NSApplication, NSAutoresizingMaskOptions,
    NSColor, NSPopUpMenuWindowLevel, NSPopover, NSPopoverBehavior, NSPopoverDelegate, NSScreen,
    NSView, NSViewController, NSVisualEffectBlendingMode, NSVisualEffectMaterial,
    NSVisualEffectState, NSVisualEffectView, NSWindow, NSWindowButton, NSWindowOrderingMode,
};
use objc2_foundation::{
    NSNotification, NSObject, NSObjectProtocol, NSPoint, NSRect, NSRectEdge, NSSize,
};
use objc2_quartz_core::{CAMediaTimingFunction, CAShapeLayer, kCACornerCurveContinuous};

use super::place::{Rect, place};
use super::view::{ContentView, Panel, WindowDelegate};
use super::{Runtime, Window, configure_metal_layer, with_runtime};
use super::{arrow, blur, ns_color};
use crate::platform::ObjectId;
use crate::platform::app::{AppInstance, InstanceRole};
use crate::platform::popup::{
    PopoverStyle, PopupAnchor, PopupClose, PopupCommand, PopupFrame, PopupId, PopupSpec,
    PopupSurface, close_fade,
};
use crate::platform::window_style::PopoverShape;

pub(super) struct PopupState {
    pub(super) id: PopupId,
    parent: Option<PopupId>,
    pub(super) owner: u64,
    on_dismissed: Option<Rc<dyn Fn()>>,
    placed: Rc<Cell<(i32, i32)>>,
    grabbed: bool,
    arrowed: Option<Retained<NSVisualEffectView>>,
    arrow_metrics: Option<ctdesign::PopoverMetrics>,
    popover: Option<(Retained<NSPopover>, Retained<PopoverDelegate>)>,
    surface: PopupSurface,
}

pub(super) struct PopoverIvars {
    id: PopupId,
}

define_class!(
    // A transient popover closes itself on a click outside it and its child windows; the popup closes with it.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "BKPopoverDelegate"]
    #[ivars = PopoverIvars]
    pub(super) struct PopoverDelegate;

    // SAFETY: NSObjectProtocol has no methods to implement.
    unsafe impl NSObjectProtocol for PopoverDelegate {}

    // SAFETY: the method keeps the selector and signature of NSPopoverDelegate.
    unsafe impl NSPopoverDelegate for PopoverDelegate {
        #[unsafe(method(popoverDidClose:))]
        fn popover_did_close(&self, _: &NSNotification) {
            let id = self.ivars().id;
            DispatchQueue::main().exec_async(move || {
                with_runtime(|runtime| {
                    runtime.close_popup(id, PopupClose::Instant);
                    runtime.redraw_all();
                });
            });
        }
    }
);

impl PopoverDelegate {
    fn new(mtm: MainThreadMarker, id: PopupId) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(PopoverIvars { id });
        // SAFETY: init is NSObject's initializer, called once on the allocated object.
        unsafe { msg_send![super(this), init] }
    }
}

fn shape_effect(
    effect: &NSVisualEffectView,
    content: &NSView,
    anchor: (i32, i32, u32, u32),
    placed: Rect,
    metrics: ctdesign::PopoverMetrics,
) {
    let shape_of = arrow::metrics(metrics);
    let anchor = Rect {
        x: anchor.0,
        y: anchor.1,
        width: anchor.2 as i32,
        height: anchor.3 as i32,
    };
    let edge = arrow::facing_edge(anchor, placed);
    let tip = arrow::tip(anchor, placed, edge, &shape_of);
    let size = (f64::from(placed.width), f64::from(placed.height));
    let outline = arrow::outline(size, edge, tip, &shape_of);
    if let Some(layer) = effect.layer() {
        layer.setCornerRadius(0.0);
        layer.setMasksToBounds(false);
    }
    effect.setMaskImage(Some(&arrow::mask_image(
        arrow::path(&outline, Some(size.1)),
        NSSize::new(size.0, size.1),
    )));
    let mask = CAShapeLayer::new();
    mask.setFrame(content.bounds());
    mask.setPath(Some(&arrow::path(&outline, None)));
    if let Some(layer) = content.layer() {
        // SAFETY: a shape layer is a layer.
        unsafe { layer.setMask(Some(&mask)) };
    }
    if let Some(window) = effect.window() {
        window.invalidateShadow();
    }
}

// Finder's dark menu under Reduce Transparency has this rim, not the panel material's lighter one (reduce-transparency.md).
fn outline_plain_menu(
    mtm: MainThreadMarker,
    effect: &NSVisualEffectView,
    bounds: NSRect,
    radius: f64,
) {
    if let Some(layer) = effect.layer() {
        layer.setBorderWidth(1.0);
        layer.setBorderColor(Some(
            &ns_color(ctdesign::GLASS_MENU_REDUCED_OUTLINE_DARK).CGColor(),
        ));
    }
    let top = NSRect::new(
        NSPoint::new(radius, bounds.size.height - 2.0),
        NSSize::new((bounds.size.width - 2.0 * radius).max(0.0), 1.0),
    );
    let highlight = NSView::initWithFrame(NSView::alloc(mtm), top);
    highlight.setAutoresizingMask(
        NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewMinYMargin,
    );
    highlight.setWantsLayer(true);
    if let Some(layer) = highlight.layer() {
        layer.setBackgroundColor(Some(
            &ns_color(ctdesign::GLASS_MENU_REDUCED_HIGHLIGHT_DARK).CGColor(),
        ));
    }
    effect.addSubview(&highlight);
}

struct Closing(Retained<NSWindow>, Option<Retained<NSPopover>>);

// SAFETY: built on the main thread and consumed by a block that runs on the main queue.
unsafe impl Send for Closing {}

impl Closing {
    fn close(self) {
        match self.1 {
            Some(popover) => popover.close(),
            None => self.0.close(),
        }
    }
}

fn fade_out(window: &NSWindow, duration_ms: u32, [x1, y1, x2, y2]: [f32; 4], closing: Closing) {
    window.setIgnoresMouseEvents(true);
    let closing = Cell::new(Some(closing));
    let completion = RcBlock::new(move || {
        if let Some(closing) = closing.take() {
            closing.close();
        }
    });
    let changes = RcBlock::new(|context: NonNull<NSAnimationContext>| {
        // SAFETY: AppKit passes the current animation context, alive while the block runs.
        let context = unsafe { context.as_ref() };
        context.setDuration(f64::from(duration_ms) / 1000.0);
        let curve = CAMediaTimingFunction::functionWithControlPoints(x1, y1, x2, y2);
        context.setTimingFunction(Some(&curve));
        window.animator().setAlphaValue(0.0);
    });
    NSAnimationContext::runAnimationGroup_completionHandler(&changes, Some(&completion));
}

fn preferred_edge(anchor: PopupAnchor, flipped: bool) -> NSRectEdge {
    match (anchor, flipped) {
        (PopupAnchor::Left, _) => NSRectEdge::MinX,
        (PopupAnchor::Right, _) => NSRectEdge::MaxX,
        (PopupAnchor::Top, true) | (PopupAnchor::Bottom, false) => NSRectEdge::MinY,
        _ => NSRectEdge::MaxY,
    }
}

// AppKit draws the popover's glass body, arrow and shadow, and places it on the anchor's side of the flipped content view.
fn show_popover(popover: &NSPopover, parent: &NSView, spec: &PopupSpec, drop: f64) {
    let (x, y, width, height) = spec.anchor_rect;
    popover.setContentSize(NSSize::new(f64::from(spec.size.0), f64::from(spec.size.1)));
    let rect = NSRect::new(
        NSPoint::new(f64::from(x), f64::from(y) + drop),
        NSSize::new(f64::from(width), f64::from(height)),
    );
    // AppKit shows no popover from the part of the content view under the titlebar (a toolbar button's place): it
    // points from the titlebar's own view there, as an NSToolbarItem's popover does.
    let titlebar = parent
        .window()
        .filter(|window| rect.origin.y + rect.size.height <= titlebar_height(window))
        .and_then(|window| window.standardWindowButton(NSWindowButton::CloseButton))
        // SAFETY: the close button lives in the window's titlebar view, which AppKit keeps while the window does.
        .and_then(|close| unsafe { close.superview() });
    match titlebar {
        Some(bar) => {
            popover.showRelativeToRect_ofView_preferredEdge(
                bar.convertRect_fromView(rect, Some(parent)),
                &bar,
                preferred_edge(spec.anchor, bar.isFlipped()),
            );
        }
        None => popover.showRelativeToRect_ofView_preferredEdge(
            rect,
            parent,
            preferred_edge(spec.anchor, true),
        ),
    }
}

fn titlebar_height(window: &NSWindow) -> f64 {
    window.frame().size.height - window.contentLayoutRect().size.height
}

// AppKit's origin is the bottom left of the primary screen; the kit's popups are placed from the top left.
fn primary_height(mtm: MainThreadMarker) -> f64 {
    NSScreen::screens(mtm)
        .firstObject()
        .map_or(0.0, |screen| screen.frame().size.height)
}

fn top_left(rect: NSRect, primary: f64) -> (f64, f64) {
    (rect.origin.x, primary - (rect.origin.y + rect.size.height))
}

struct Parent {
    window: Retained<NSWindow>,
    origin: (f64, f64),
    bounds: Rect,
    // How far AppKit has carried the title bar row down with the menu bar, and that row.
    bar_drop: f64,
    bar_row: (f32, f32),
}

impl Runtime {
    fn parent_of(&mut self, id: u64) -> Option<Parent> {
        let primary = primary_height(self.mtm);
        let parent = self.window(id)?;
        let (window, view) = (parent.window.clone(), parent.view.clone());
        let in_window = view.convertRect_toView(view.bounds(), None);
        let on_screen = window.convertRectToScreen(in_window);
        let origin = top_left(on_screen, primary);
        let revealed = parent.bar.as_ref().filter(|bar| bar.revealed);
        let bar_drop = revealed.map_or(0.0, |bar| {
            on_screen.origin.y + on_screen.size.height - bar.view.top()
        });
        let bar_row = revealed.map_or(crate::platform::macos::bar_row(false, true), |bar| bar.row);
        let visible = window
            .screen()
            .or_else(|| NSScreen::mainScreen(self.mtm))?
            .visibleFrame();
        let (x, y) = top_left(visible, primary);
        let bounds = Rect {
            x: (x - origin.0) as i32,
            y: (y - origin.1) as i32,
            width: visible.size.width as i32,
            height: visible.size.height as i32,
        };
        Some(Parent {
            window,
            origin,
            bounds,
            bar_drop,
            bar_row,
        })
    }

    pub(super) fn process_popup_commands(&mut self) {
        let commands = std::mem::take(&mut *self.popup_commands.borrow_mut());
        for command in commands {
            match command {
                PopupCommand::Open {
                    owner,
                    parent,
                    id,
                    spec,
                    content,
                    popover,
                    surface,
                    ..
                } => {
                    let on_dismissed = spec.on_dismissed.clone();
                    let opened =
                        self.open_popup(owner, parent, id, spec, content, popover, surface);
                    if !opened && let Some(on_dismissed) = on_dismissed {
                        on_dismissed();
                    }
                }
                PopupCommand::Reposition { id, spec } => self.reposition_popup(id, &spec),
                PopupCommand::Glass { .. } | PopupCommand::ContentShape { .. } => {}
                PopupCommand::Close { id, close } => self.close_popup(id, close),
            }
        }
    }

    fn drop_of(parent: &Parent, spec: &PopupSpec) -> f64 {
        let (_, anchor_top, _, anchor_height) = spec.anchor_rect;
        if crate::platform::macos::in_bar_row(
            anchor_top as f32,
            anchor_height as f32,
            parent.bar_row,
        ) {
            parent.bar_drop
        } else {
            0.0
        }
    }

    fn frame_of(parent: &Parent, spec: &PopupSpec, primary: f64) -> (NSRect, Rect) {
        let placed = place(spec, parent.bounds);
        let top = parent.origin.1 + Self::drop_of(parent, spec) + f64::from(placed.y);
        let frame = NSRect::new(
            NSPoint::new(
                parent.origin.0 + f64::from(placed.x),
                primary - (top + f64::from(placed.height)),
            ),
            NSSize::new(f64::from(placed.width), f64::from(placed.height)),
        );
        (frame, placed)
    }

    /// False when the popup did not open, so its opener hears that it is closed.
    #[allow(clippy::too_many_arguments)]
    fn open_popup(
        &mut self,
        owner: ObjectId,
        parent: Option<PopupId>,
        id: PopupId,
        spec: PopupSpec,
        content: AppComponent,
        popover: Option<PopoverStyle>,
        surface: PopupSurface,
    ) -> bool {
        let Some(parent_window) = self.parent_of(owner.raw()) else {
            return false;
        };
        let primary = primary_height(self.mtm);
        let (frame, placed) = Self::frame_of(&parent_window, &spec, primary);
        let drop = Self::drop_of(&parent_window, &spec);
        let window_id = self.next_window;
        self.next_window += 1;

        let bounds = NSRect::new(NSPoint::new(0.0, 0.0), frame.size);
        let view = ContentView::new(self.mtm, window_id, bounds);
        view.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );
        let layer = configure_metal_layer(&self.gpu.device, &view);
        layer.setOpaque(false);

        let scale = parent_window.window.backingScaleFactor();
        let physical = (
            (frame.size.width * scale) as u32,
            (frame.size.height * scale) as u32,
        );
        let placed_cell = Rc::new(Cell::new((placed.x, placed.y + drop as i32)));
        let mut app = AppInstance::new(
            &self.host(),
            ObjectId::from_raw(window_id),
            content,
            scale,
            physical,
            InstanceRole::Popup {
                id,
                placed: placed_cell.clone(),
                frame: PopupFrame::new(true, surface),
                speaks: surface.speaks(),
            },
            |_| {},
        );
        if surface.speaks() {
            // Before the view joins a window, which observes it: accesskit_macos then refuses it.
            app.attach_accessibility(&view, window_id);
        }
        let (native, arrowed, shown) = if popover
            .is_some_and(|popover| popover.shape == PopoverShape::Popover)
        {
            let Some(owner_view) = self.window(owner.raw()).map(|window| window.view.clone())
            else {
                return false;
            };
            let controller = NSViewController::new(self.mtm);
            controller.setView(&view);
            let shown = NSPopover::new(self.mtm);
            let delegate = PopoverDelegate::new(self.mtm, id);
            shown.setBehavior(NSPopoverBehavior::Transient);
            shown.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
            shown.setContentViewController(Some(&controller));
            show_popover(&shown, &owner_view, &spec, drop);
            let Some(window) = view.window() else {
                shown.close();
                return false;
            };
            (window, None, Some((shown, delegate)))
        } else {
            let panel = Panel::new(self.mtm, frame);
            panel.setOpaque(false);
            panel.setBackgroundColor(Some(&NSColor::clearColor()));
            panel.setHasShadow(true);
            panel.setLevel(NSPopUpMenuWindowLevel);
            let (material, corner) = match surface {
                // Finder's Customize Toolbar sheet blurs what lies behind it; the sheet material does not.
                PopupSurface::Sheet => (NSVisualEffectMaterial::Popover, ctdesign::CORNER_SHEET),
                PopupSurface::Alert => (NSVisualEffectMaterial::Popover, ctdesign::CORNER_ALERT),
                PopupSurface::Tooltip => {
                    (NSVisualEffectMaterial::ToolTip, ctdesign::CORNER_TOOLTIP)
                }
                PopupSurface::SearchSuggestions => (
                    NSVisualEffectMaterial::Popover,
                    ctdesign::CORNER_SEARCH_SUGGESTIONS,
                ),
                PopupSurface::Popover
                | PopupSurface::Menu
                | PopupSurface::PointingMenu(_)
                | PopupSurface::Label(_) => (NSVisualEffectMaterial::Menu, ctdesign::CORNER_MENU),
                PopupSurface::ControlCenter => (
                    NSVisualEffectMaterial::Menu,
                    ctdesign::CORNER_CONTROL_CENTER,
                ),
                PopupSurface::MenuBarExtra => (
                    NSVisualEffectMaterial::Menu,
                    ctdesign::CORNER_MENU_BAR_EXTRA,
                ),
                PopupSurface::Capsule => (
                    NSVisualEffectMaterial::Menu,
                    ctdesign::CornerShape {
                        radius: spec.size.0.min(spec.size.1) as f32 / 2.0,
                        ..ctdesign::CORNER_MENU
                    },
                ),
            };
            let effect = NSVisualEffectView::new(self.mtm);
            effect.setFrame(bounds);
            effect.setMaterial(material);
            effect.setBlendingMode(NSVisualEffectBlendingMode::BehindWindow);
            effect.setState(NSVisualEffectState::Active);
            effect.setWantsLayer(true);
            if let Some(layer) = effect.layer() {
                layer.setCornerRadius(f64::from(corner.radius));
                if corner.smoothing > 0.0 {
                    // SAFETY: AppKit's own constant.
                    layer.setCornerCurve(unsafe { kCACornerCurveContinuous });
                }
                layer.setMasksToBounds(true);
            }
            let resolved = *self.resolved.peek();
            let dark_menu = surface == PopupSurface::Menu && resolved.scheme.is_dark();
            let plain_menu = dark_menu && popover.is_none() && resolved.reduce_transparency;
            let on_glass = surface == PopupSurface::Menu
                && popover.is_none()
                && !resolved.reduce_transparency
                && blur::glass_available();
            // A panel's dark menu material is darker than a real NSMenu's; AppKit's system veil lifts it to Finder's (37 to 45 over a dark window).
            if dark_menu && !plain_menu && !on_glass {
                let veil = NSView::initWithFrame(NSView::alloc(self.mtm), bounds);
                veil.setAutoresizingMask(
                    NSAutoresizingMaskOptions::ViewWidthSizable
                        | NSAutoresizingMaskOptions::ViewHeightSizable,
                );
                veil.setWantsLayer(true);
                if let Some(layer) = veil.layer() {
                    layer.setBackgroundColor(Some(
                        &ns_color(ctdesign::TITLEBAR_SYSTEM_VEIL).CGColor(),
                    ));
                }
                effect.addSubview(&veil);
            }
            if on_glass {
                let glass = blur::menu_glass(self.mtm, bounds, corner.radius, dark_menu);
                glass.addSubview(&view);
                panel.setContentView(Some(&glass));
            } else {
                effect.addSubview(&view);
                panel.setContentView(Some(&effect));
            }
            if plain_menu {
                outline_plain_menu(self.mtm, &effect, bounds, f64::from(corner.radius));
            }
            let arrowed = popover.map(|popover| {
                shape_effect(&effect, &view, spec.anchor_rect, placed, popover.metrics);
                effect.clone()
            });
            let native: Retained<NSWindow> = Retained::into_super(Retained::into_super(panel));
            (native, arrowed, None)
        };
        self.follow_scheme(&native);
        let delegate = WindowDelegate::object(self.mtm, window_id);
        native.setDelegate(Some(&delegate));
        let grabbed = spec.grab;
        let in_popover = shown.is_some();
        self.windows.push(Window {
            id: window_id,
            window: native.clone(),
            link: super::frame_link(&native, &view),
            view,
            layer,
            _delegate: delegate,
            app,
            controls: None,
            container: None,
            host: None,
            sidebar: None,
            inspector: None,
            behind_window: None,
            chromes: Vec::new(),
            bar: None,
            ime_area: None,
            popup: Some(PopupState {
                id,
                parent,
                owner: owner.raw(),
                on_dismissed: spec.on_dismissed,
                placed: placed_cell,
                grabbed,
                arrowed,
                arrow_metrics: popover.map(|popover| popover.metrics),
                popover: shown,
                surface,
            }),
            main: false,
            needs_redraw: true,
        });
        if !in_popover {
            // SAFETY: both are live windows the runner owns; the child is removed before it closes.
            unsafe {
                parent_window
                    .window
                    .addChildWindow_ordered(&native, NSWindowOrderingMode::Above)
            };
        }
        if grabbed {
            native.makeKeyAndOrderFront(None);
        } else {
            native.orderFront(None);
        }
        self.popups_key_changed();
        self.resized(window_id);
        true
    }

    // The runner misses the key changes its own calls cause, so each popup's is read from its window.
    pub(super) fn popups_key_changed(&mut self) {
        for window in &mut self.windows {
            if window.popup.is_some() {
                window.app.set_focused(window.window.isKeyWindow());
            }
        }
    }

    fn reposition_popup(&mut self, id: PopupId, spec: &PopupSpec) {
        let Some((window_id, owner)) = self.windows.iter().find_map(|window| {
            let popup = window.popup.as_ref().filter(|popup| popup.id == id)?;
            Some((window.id, popup.owner))
        }) else {
            return;
        };
        let Some(parent) = self.parent_of(owner) else {
            return;
        };
        let primary = primary_height(self.mtm);
        let (frame, placed) = Self::frame_of(&parent, spec, primary);
        let drop = Self::drop_of(&parent, spec);
        let owner_view = self.window(owner).map(|window| window.view.clone());
        if let Some(window) = self.window(window_id) {
            if let Some(popup) = &window.popup {
                popup.placed.set((placed.x, placed.y + drop as i32));
            }
            if let (Some(shown), Some(owner_view)) = (
                window
                    .popup
                    .as_ref()
                    .and_then(|popup| popup.popover.as_ref().map(|(shown, _)| shown)),
                &owner_view,
            ) {
                show_popover(shown, owner_view, spec, drop);
                return;
            }
            window.window.setFrame_display(frame, true);
            if let (Some(effect), Some(metrics)) = (
                window
                    .popup
                    .as_ref()
                    .and_then(|popup| popup.arrowed.as_ref()),
                window.popup.as_ref().and_then(|popup| popup.arrow_metrics),
            ) {
                shape_effect(effect, &window.view, spec.anchor_rect, placed, metrics);
            }
        }
        // A popup that changes size needs a drawable of that size, as a resized window does.
        self.resized(window_id);
    }

    pub(super) fn close_popup(&mut self, id: PopupId, close: PopupClose) {
        let children: Vec<PopupId> = self
            .windows
            .iter()
            .filter_map(|window| window.popup.as_ref())
            .filter(|popup| popup.parent == Some(id))
            .map(|popup| popup.id)
            .collect();
        for child in children {
            self.close_popup(child, close);
        }
        let Some(index) = self
            .windows
            .iter()
            .position(|window| window.popup.as_ref().is_some_and(|popup| popup.id == id))
        else {
            return;
        };
        let mut window = self.windows.remove(index);
        let popup = window.popup.take();
        let shown = popup
            .as_ref()
            .and_then(|popup| popup.popover.as_ref().map(|(shown, _)| shown.clone()));
        let fade = popup
            .as_ref()
            .and_then(|popup| close_fade(popup.surface, close))
            .filter(|_| shown.is_none());
        if let Some(popup) = popup {
            if let Some(callback) = &popup.on_dismissed {
                callback();
            }
            let parent_popup = popup.parent.and_then(|parent| {
                self.windows.iter().find(|w| {
                    w.popup
                        .as_ref()
                        .is_some_and(|p| p.id == parent && p.grabbed)
                })
            });
            if popup.grabbed
                && let Some(parent_popup) = parent_popup
            {
                parent_popup.window.makeKeyWindow();
            }
            self.popups_key_changed();
        }
        if shown.is_none()
            && let Some(parent) = window.window.parentWindow()
        {
            parent.removeChildWindow(&window.window);
        }
        let closing = Closing(window.window.clone(), shown);
        match fade {
            Some((duration_ms, curve)) => fade_out(&window.window, duration_ms, curve, closing),
            None => DispatchQueue::main().exec_async(move || closing.close()),
        }
    }

    pub(super) fn dismiss_grab_without_keyboard(&mut self) {
        let key = NSApplication::sharedApplication(self.mtm).keyWindow();
        let in_popups = key.is_some_and(|key| {
            self.windows.iter().any(|window| {
                window.popup.is_some() && Retained::as_ptr(&window.window) == Retained::as_ptr(&key)
            })
        });
        if in_popups || crate::platform::popup::blinking() {
            return;
        }
        let roots: Vec<PopupId> = self
            .windows
            .iter()
            .filter_map(|window| window.popup.as_ref())
            .filter(|popup| popup.grabbed && popup.parent.is_none())
            .map(|popup| popup.id)
            .collect();
        for root in roots {
            self.close_popup(root, PopupClose::Dismissed);
        }
        self.redraw_all();
    }
}
