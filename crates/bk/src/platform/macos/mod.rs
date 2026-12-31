use ctdesign::Rgba8;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::os::fd::AsRawFd;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use calloop::{EventLoop, ping::make_ping};
use ctappearance::material::Material;
use ctappearance::{Resolved, preferences::Change};
use dispatch2::{DispatchQueue, DispatchTime};
use freya_core::integration::{
    AppComponent, GlobalContexts, NodeId, Platform, PlatformEvent, UserEvent,
};
use freya_core::prelude::{
    AccessibilityFocusStrategy, CursorIcon, GlobalTasks, Modifiers, State, WritableUtils,
};
use freya_engine::prelude::{
    ColorType, DirectContext, Surface, SurfaceOrigin, backend_render_targets, direct_contexts, mtl,
    wrap_backend_render_target,
};
use objc2::rc::Retained;
use objc2::runtime::{ProtocolObject, Sel};
use objc2::{MainThreadMarker, MainThreadOnly, sel};
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization, NSAppearanceNameAqua, NSAppearanceNameDarkAqua,
    NSApplication, NSApplicationActivationPolicy, NSAutoresizingMaskOptions, NSBackingStoreType,
    NSColor, NSEvent, NSEventModifierFlags, NSEventType, NSLayoutAttribute, NSPanel, NSScreen,
    NSSplitViewController, NSSplitViewItemAccessoryViewController,
    NSTitlebarAccessoryViewController, NSTitlebarSeparatorStyle, NSToolbar, NSToolbarDisplayMode,
    NSView, NSWindow, NSWindowButton, NSWindowCollectionBehavior, NSWindowDelegate, NSWindowLevel,
    NSWindowOcclusionState, NSWindowOrderingMode, NSWindowStyleMask, NSWindowTabbingMode,
    NSWindowTitleVisibility, NSWindowToolbarStyle,
};
use objc2_core_foundation::{
    CFFileDescriptor, CFFileDescriptorContext, CFRunLoop, CGSize, kCFRunLoopCommonModes,
};
use objc2_core_graphics::{CGColorSpace, CGWindowLevelForKey, CGWindowLevelKey, kCGColorSpaceSRGB};
use objc2_foundation::{
    NSEdgeInsets, NSLocale, NSPoint, NSRect, NSRunLoop, NSRunLoopCommonModes, NSSize, NSString,
};
use objc2_metal::{
    MTLCommandBuffer, MTLCommandQueue, MTLCreateSystemDefaultDevice, MTLDevice, MTLDrawable,
    MTLPixelFormat,
};
use objc2_quartz_core::{
    CADisplayLink, CAFrameRateRange, CAFrameRateRangeDefault, CAMetalDrawable, CAMetalLayer,
    kCACornerCurveContinuous,
};

use super::app::{AppInstance, Host, InstanceRole};
use super::backdrop::{Effect as Declared, Pass, Placement, Requests, render_pass, render_passes};
use super::popup::{PopupCommand, closing};
use super::timer::{PingWake, Wake, WakeQueue};
use super::window::{
    OpenUtility, PanelBehavior, WindowCommand, WindowControls, WindowFactory, WindowLevel,
    WindowOptions, WindowStyle, below_bar,
};
use super::window_style::{Bar as TitlebarBar, Edge, ScrollEdgeEffectStyle};
use super::{
    EditShortcut, GPU_CACHE_LIMIT, GlassPanels, IDLE_RESOURCE_RELEASE, PanelMaterial, RunError,
    Sent, calloop::ping::Ping,
};
use crate::platform::macos::blur::PlacedGlass;
use crate::platform::macos::clipboard::Clipboard;
use crate::titlebar::WindowToolbarStyle;

// The system delivers the momentum of a trackpad fling as scroll events.
pub(crate) const SYSTEM_MOMENTUM: bool = true;
pub(crate) const NATIVE_LIGHTS: bool = true;
pub(crate) const COMPOSITOR_DRAWS_REDUCED: bool = false;
pub(crate) const SYSTEM_GLASS_RIM: bool = true;
pub(crate) const NATIVE_PANES: bool = true;

pub(crate) fn menu_changed(_path: &str) {}

// WindowServer tints the windows with the wallpaper; the kit has no dominant colour to resolve.
pub(super) fn ns_color(color: ctdesign::Rgba) -> Retained<NSColor> {
    NSColor::colorWithSRGBRed_green_blue_alpha(
        color.r.into(),
        color.g.into(),
        color.b.into(),
        color.a.into(),
    )
}

pub(crate) fn dominant() -> Option<ctdesign::Rgba> {
    None
}

// (top, height) of the row that rides in AppKit's bar: down with the menu bar in full screen, or over its title bar in the window.
pub(crate) fn bar_row(expanded: bool, windowed: bool) -> (f32, f32) {
    if expanded {
        (
            if windowed {
                ctdesign::TITLEBAR_EXPANDED_TITLE_HEIGHT
            } else {
                crate::titlebar::fullscreen_title_height()
            },
            ctdesign::TITLEBAR_CLIENT_HEIGHT as f32,
        )
    } else {
        (0.0, ctdesign::SETTINGS.toolbar_height as f32)
    }
}

pub(crate) fn in_bar_row(top: f32, height: f32, (row_top, row_height): (f32, f32)) -> bool {
    top >= row_top && top + height <= row_top + row_height
}

pub(crate) fn app_folders(app_id: &str) -> (PathBuf, PathBuf) {
    let folder = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default()
        .join("Library/Application Support")
        .join(app_id);
    (folder.clone(), folder)
}

pub(crate) fn preferred_languages() -> Vec<String> {
    NSLocale::preferredLanguages()
        .iter()
        .map(|tag| tag.to_string())
        .collect()
}
// CoreText sets each face's optical size and `trak` tracking from the point size.
pub(crate) const OPTICAL_SIZING: bool = true;
// The system's own faces, which every native app uses: SF and SF Mono.
pub(crate) const SYSTEM_FONTS: (&str, &str) =
    (".AppleSystemUIFont", ".AppleSystemUIFontMonospaced");
// Control is ⌘ and Super is ⌃ (`input::modifiers`), in the Mac order ⌃⌥⇧⌘.
const MODIFIER_GLYPHS: [(Modifiers, &str); 4] = [
    (Modifiers::META, "⌃"),
    (Modifiers::ALT, "⌥"),
    (Modifiers::SHIFT, "⇧"),
    (Modifiers::CONTROL, "⌘"),
];

pub(crate) fn full_keyboard_access() -> bool {
    true
}

pub(crate) fn text_replacements() -> BTreeMap<String, String> {
    BTreeMap::new()
}

pub(crate) fn key_labels() -> crate::menu::KeyLabels {
    (&MODIFIER_GLYPHS, &[])
}
pub(crate) const MOST_CHROMES: usize = 8;

pub(super) use accessibility::Bridge;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ObjectId(u64);

impl ObjectId {
    pub fn null() -> Self {
        Self(0)
    }

    fn from_raw(id: u64) -> Self {
        Self(id)
    }

    fn raw(&self) -> u64 {
        self.0
    }
}

pub(super) mod accessibility;
mod arrow;
mod blur;
pub(crate) mod clipboard;
#[cfg(feature = "color-picker")]
pub(crate) mod color_panel;
mod delegate;
pub(crate) mod font_panel;
mod frame;
mod input;
pub(crate) mod instance;
pub(crate) mod keychain;
mod menu;
pub(crate) mod notifications;
pub(crate) mod panels;
pub(crate) mod pasteboard;
mod place;
mod popups;
pub(crate) mod search;
mod secure_input;
pub(crate) mod spelling;
mod status;
mod symbol;
mod system;
pub(crate) mod trash;
mod view;

pub(crate) use symbol::system_symbol;
pub(crate) use system::appearance;

use blur::Pocket;
use popups::PopupState;
use view::{BarView, ChromeView, ContentView, Glass, HostScroll, Toplevel, WindowDelegate};

// The bottom pocket's depth and the tinted surface it shows, if any.
type BottomPocket = (u32, Option<Rgba8>);

thread_local! {
    static RUNTIME: RefCell<Option<Runtime>> = const { RefCell::new(None) };
    static LOOP: RefCell<Option<EventLoop<'static, ()>>> = const { RefCell::new(None) };
    static REOPEN: RefCell<Option<WindowFactory>> = const { RefCell::new(None) };
}

// Freya's thread-locals are destroyed before this one at exit, and dropping the runner then panics inside a
// destructor, which aborts (https://doc.rust-lang.org/std/thread/struct.LocalKey.html#platform-specific-behavior).
pub(super) fn drop_runtime() {
    RUNTIME.with(|cell| {
        cell.try_borrow_mut()
            .ok()
            .and_then(|mut runtime| runtime.take())
    });
}

// Callbacks of AppKit reach the runner through this cell. One made while it is borrowed (a window the runner is closing
// tells its delegate) finds it busy and is lost, which only the log tells.
#[track_caller]
pub(super) fn with_runtime<R>(f: impl FnOnce(&mut Runtime) -> R) -> Option<R> {
    let caller = std::panic::Location::caller();
    RUNTIME.with(|cell| match cell.try_borrow_mut() {
        Ok(mut runtime) => runtime.as_mut().map(f),
        Err(_) => {
            tracing::debug!(%caller, "BarrierKit: the runner was busy and missed this call");
            None
        }
    })
}

struct Gpu {
    device: Retained<ProtocolObject<dyn MTLDevice>>,
    queue: Retained<ProtocolObject<dyn MTLCommandQueue>>,
    context: DirectContext,
}

struct ChromeLayer {
    wanted: Wanted,
    view: Retained<ChromeView>,
    layer: Retained<CAMetalLayer>,
    effects: Vec<Retained<NSView>>,
    // Owns the items behind a hard edge's split view, which is one of `effects`.
    _edge: Option<Retained<NSSplitViewController>>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Backing {
    Visual(Material),
    Glass,
}

#[derive(Clone, Debug, PartialEq)]
struct Wanted {
    placement: Placement,
    requests: Requests,
    native: Option<Backing>,
    glasses: Vec<PlacedGlass>,
    titlebar: bool,
}

struct Bar {
    accessory: Retained<NSTitlebarAccessoryViewController>,
    view: Retained<BarView>,
    windowed: bool,
    revealed: bool,
    row: (f32, f32),
    // How far down the bar reaches, and the soft edge it leaves over the sidebar there, as SwiftUI's scroll pocket.
    depth: f64,
    pocket: Option<Pocket>,
    // Finder's window color under the revealed full-screen bar over the detail, below the toolbar's glass.
    band: Option<Retained<objc2_app_kit::NSBox>>,
}

// From macOS 26.1 the content view is the fixed document of a scroll view in a split item, so AppKit draws the scroll pockets
// of the bars over it as over Finder's: the title bar's under a top bar, the item's bottom accessory's under a bottom one (chapter 15).
struct ScrollHost {
    split: Retained<NSSplitViewController>,
    scroll: Retained<HostScroll>,
    bottom: Option<(
        Retained<NSSplitViewItemAccessoryViewController>,
        BottomPocket,
    )>,
}

impl ScrollHost {
    // AppKit draws the pockets in the item's safe area, so an inspector's glass keeps them to the content column, as Finder's pane does.
    fn set_trailing_inset(&self, right: f64) {
        let Some(item) = self.split.splitViewItems().firstObject() else {
            return;
        };
        let view = item.viewController(self.split.mtm()).view();
        let insets = view.additionalSafeAreaInsets();
        if insets.right != right {
            view.setAdditionalSafeAreaInsets(NSEdgeInsets { right, ..insets });
        }
    }
}

fn place_pane(
    mtm: MainThreadMarker,
    container: &NSView,
    content: &NSView,
    slot: &mut Option<Retained<NSSplitViewController>>,
    rect: Option<(i32, i32, i32, i32)>,
    inspector: bool,
    above: bool,
) {
    let Some(rect) = rect else {
        if let Some(old) = slot.take() {
            old.view().removeFromSuperview();
        }
        return;
    };
    let height = container.bounds().size.height;
    let split = slot.get_or_insert_with(|| {
        let split = blur::pane(mtm, inspector);
        let order = if above {
            NSWindowOrderingMode::Above
        } else {
            NSWindowOrderingMode::Below
        };
        container.addSubview_positioned_relativeTo(&split.view(), order, Some(content));
        split
    });
    blur::place_pane(split, blur::frame(rect, height));
    let trailing = if inspector {
        NSAutoresizingMaskOptions::ViewMinXMargin
    } else {
        NSAutoresizingMaskOptions::empty()
    };
    split
        .view()
        .setAutoresizingMask(blur::autoresizing(rect, height) | trailing);
}

struct Window {
    id: u64,
    window: Retained<NSWindow>,
    view: Retained<ContentView>,
    container: Option<Retained<NSView>>,
    host: Option<ScrollHost>,
    bar: Option<Bar>,
    sidebar: Option<Retained<NSSplitViewController>>,
    inspector: Option<Retained<NSSplitViewController>>,
    behind_window: Option<Retained<NSView>>,
    chromes: Vec<ChromeLayer>,
    layer: Retained<CAMetalLayer>,
    link: Retained<CADisplayLink>,
    _delegate: Retained<ProtocolObject<dyn NSWindowDelegate>>,
    app: AppInstance,
    controls: Option<WindowControls>,
    popup: Option<PopupState>,
    parent: Option<u64>,
    main: bool,
    needs_redraw: bool,
}

impl ChromeLayer {
    fn in_bar_row(&self, row: (f32, f32)) -> bool {
        let (_, top) = self.wanted.placement.origin;
        let (_, strip) = self.wanted.placement.size;
        in_bar_row(top as f32, strip as f32, row)
    }

    fn views(&self) -> impl Iterator<Item = &NSView> {
        self.effects
            .iter()
            .map(|effect| &**effect)
            .chain([&**self.view])
    }

    fn remove(self) {
        self.view.removeFromSuperview();
        for effect in self.effects {
            effect.removeFromSuperview();
        }
    }

    fn only_moves_to(&self, wanted: &Wanted) -> bool {
        let placement = Placement {
            origin: wanted.placement.origin,
            ..self.wanted.placement
        };
        Wanted {
            placement,
            ..self.wanted.clone()
        } == *wanted
    }

    // Inside AppKit's layout pass the frames still hold the old window height, so the slide places from the new one.
    fn slide(&mut self, (x, y): (i32, i32), height: f64) {
        let strip = self.wanted.placement.size.1 as i32;
        let dx = f64::from(x - self.wanted.placement.origin.0);
        let dy = blur::frame((x, y, 0, strip), height).origin.y - self.view.frame().origin.y;
        for view in self.views() {
            let origin = view.frame().origin;
            view.setFrameOrigin(NSPoint::new(origin.x + dx, origin.y + dy));
        }
        self.wanted.placement.origin = (x, y);
    }

    // A pane's chrome resizes every frame while it slides; with no native view under it, its Metal layer just takes the new frame.
    fn only_resizes_to(&self, wanted: &Wanted) -> bool {
        self.effects.is_empty()
            && Wanted {
                placement: wanted.placement,
                ..self.wanted.clone()
            } == *wanted
    }

    // A toolbar morph changes only glass rects each frame; anything else about the chrome rebuilds it.
    fn only_reshapes_glass_to(&self, wanted: &Wanted) -> bool {
        let old = &self.wanted;
        let grouped =
            |chrome: &Wanted| chrome.glasses.len() > 1 && chrome.requests.glass_spacing > 0;
        let look = old
            .glasses
            .first()
            .map(|&(_, _, clear, tint)| (clear, tint));
        old.native == Some(Backing::Glass)
            && wanted.native == old.native
            && wanted.titlebar == old.titlebar
            && wanted.requests.scroll_edge == old.requests.scroll_edge
            && (old.requests.scroll_edge.is_none() || wanted.placement == old.placement)
            && wanted.requests.glass_spacing == old.requests.glass_spacing
            && wanted.requests.backdrop.material == old.requests.backdrop.material
            && grouped(wanted) == grouped(old)
            && wanted
                .glasses
                .iter()
                .chain(&old.glasses)
                .all(|&(_, _, clear, tint)| Some((clear, tint)) == look)
    }

    fn reshape(
        &mut self,
        mtm: MainThreadMarker,
        container: &NSView,
        wanted: &Wanted,
        height: f64,
        scale: f64,
    ) {
        if wanted.placement != self.wanted.placement {
            self.resize(wanted.placement, height, scale);
        }
        let (x, y) = wanted.placement.origin;
        let (width, strip) = wanted.placement.size;
        blur::reshape_glasses(
            mtm,
            container,
            &self.view,
            &mut self.effects,
            &wanted.glasses,
            (x, y),
            blur::frame((x, y, width as i32, strip as i32), height),
            height,
        );
        self.wanted = wanted.clone();
    }

    fn resize(&mut self, placement: Placement, height: f64, scale: f64) {
        let (x, y) = placement.origin;
        let (width, strip) = placement.size;
        self.view
            .setFrame(blur::frame((x, y, width as i32, strip as i32), height));
        self.layer.setDrawableSize(CGSize::new(
            f64::from(width) * scale,
            f64::from(strip) * scale,
        ));
        self.wanted.placement = placement;
    }
}

impl Window {
    fn content_root(&self) -> Retained<NSView> {
        self.host.as_ref().map_or_else(
            || Retained::into_super(self.view.clone()),
            |host| host.split.view(),
        )
    }

    // The title bar's pocket covers the title bar, so only a top bar of its height and at the window's top takes it; in full screen the title bar is another window's.
    fn takes_pocket(&self, edge: Edge, (x, y, width, depth): (i32, i32, u32, u32)) -> bool {
        let Some(container) = self.container.as_ref().filter(|_| self.host.is_some()) else {
            return false;
        };
        let height = container.bounds().size.height;
        match edge {
            Edge::Top => {
                let titlebar = height - self.window.contentLayoutRect().size.height;
                // Under a tab bar the title bar's pocket spans the bar and the tab bar, as Finder's.
                let fits = (f64::from(depth) - titlebar).abs() < 1.0
                    || (self.tab_bar_shown() && f64::from(depth) < titlebar);
                y == 0
                    && fits
                    && !self
                        .window
                        .styleMask()
                        .contains(NSWindowStyleMask::FullScreen)
            }
            // The item's bottom accessory spans the window, so a bar that stops at an inspector draws its own edge, as Finder's path and status bars at its preview pane.
            Edge::Bottom => {
                (f64::from(y) + f64::from(depth) - height).abs() < 1.0
                    && x <= 0
                    && (f64::from(x) + f64::from(width) - container.bounds().size.width).abs() < 1.0
            }
        }
    }

    fn tab_bar_shown(&self) -> bool {
        self.window
            .tabGroup()
            .is_some_and(|group| group.isTabBarVisible())
    }

    fn set_pockets(&mut self, mtm: MainThreadMarker, top: u32, bottom: Option<BottomPocket>) {
        let Some(host) = &mut self.host else {
            return;
        };
        host.scroll.setContentInsets(NSEdgeInsets {
            top: f64::from(top),
            left: 0.0,
            bottom: f64::from(bottom.map_or(0, |(depth, _)| depth)),
            right: 0.0,
        });
        if host.bottom.as_ref().map(|(_, pocket)| *pocket) == bottom {
            return;
        }
        if let Some((old, _)) = host.bottom.take() {
            old.removeFromParentViewController();
        }
        host.bottom = bottom
            .and_then(|(depth, fill)| {
                Some((blur::hard_accessory(mtm, depth, fill)?, (depth, fill)))
            })
            .inspect(|(accessory, _)| {
                if let Some(item) = host.split.splitViewItems().firstObject() {
                    item.addBottomAlignedAccessoryViewController(accessory);
                }
            });
    }

    fn new_bar(&self, mtm: MainThreadMarker, windowed: bool) -> Option<Bar> {
        self.window.toolbar()?;
        // Beside the lights an `.expanded` window gives an accessory only 32 high, so its toolbar row rides as a row of its own below AppKit's strip.
        let expanded = self.window.toolbarStyle() == NSWindowToolbarStyle::Expanded;
        let preference = self.window.toolbarStyle() == NSWindowToolbarStyle::Preference;
        let row = if preference {
            (
                ctdesign::TITLEBAR.thickness as f32,
                ctdesign::TITLEBAR_PREFERENCE_TOOLBAR_HEIGHT,
            )
        } else {
            bar_row(expanded, windowed)
        };
        let width = self.window.screen()?.frame().size.width;
        let view = BarView::new(mtm, self.id, width, row, expanded, windowed);
        let accessory = NSTitlebarAccessoryViewController::new(mtm);
        // AppKit would size a bottom accessory 36 high; the `.preference` row is Finder's 56 under the title. It holds only if set before the view.
        accessory.setAutomaticallyAdjustsSize(!preference);
        accessory.setView(&view);
        accessory.setLayoutAttribute(if expanded || preference {
            NSLayoutAttribute::Bottom
        } else {
            NSLayoutAttribute::Left
        });
        Some(Bar {
            accessory,
            view,
            windowed,
            revealed: windowed,
            row,
            depth: 0.0,
            pocket: None,
            band: None,
        })
    }

    // Over content that does not scroll under the bar AppKit draws its title bar, and the kit's row rides above it in an accessory.
    fn show_system_bar(&mut self, mtm: MainThreadMarker, shown: bool) {
        let windowed = self.bar.as_ref().map(|bar| bar.windowed);
        let full_screen = self
            .window
            .styleMask()
            .contains(NSWindowStyleMask::FullScreen);
        if shown && windowed.is_none() && !full_screen {
            let Some(bar) = self.new_bar(mtm, true) else {
                return;
            };
            self.window
                .addTitlebarAccessoryViewController(&bar.accessory);
            self.window.setTitlebarAppearsTransparent(false);
            self.window
                .setTitlebarSeparatorStyle(NSTitlebarSeparatorStyle::Line);
            self.bar = Some(bar);
            self.show_system_title(true);
        } else if !shown && windowed == Some(true) {
            self.hide_system_bar();
        }
    }

    fn hide_system_bar(&mut self) {
        if let Some(bar) = self.bar.take_if(|bar| bar.windowed) {
            bar.accessory.removeFromParentViewController();
            self.window.setTitlebarAppearsTransparent(true);
            self.window
                .setTitlebarSeparatorStyle(NSTitlebarSeparatorStyle::None);
            self.show_system_title(false);
        }
    }

    // Over AppKit's title bar an expanded or preference bar's title row is AppKit's strip, as SwiftUI's and Finder's: its title shown, the empty toolbar hidden, as the kit's row rides below it.
    fn show_system_title(&self, shown: bool) {
        let style = self.window.toolbarStyle();
        if style != NSWindowToolbarStyle::Expanded && style != NSWindowToolbarStyle::Preference {
            return;
        }
        if let Some(toolbar) = self.window.toolbar() {
            toolbar.setVisible(!shown);
        }
        self.window.setTitleVisibility(if shown {
            NSWindowTitleVisibility::Visible
        } else {
            NSWindowTitleVisibility::Hidden
        });
    }

    fn place_bar(&self) {
        let (Some(bar), Some(container)) = (&self.bar, &self.container) else {
            return;
        };
        bar.view.align(container.bounds().size.height);
        for chrome in &self.chromes {
            let riding = bar.revealed && chrome.in_bar_row(bar.row);
            let parent: &NSView = if riding { &bar.view } else { container };
            for view in chrome.views() {
                // SAFETY: the view is alive; its parent is only compared, never kept.
                let current = unsafe { view.superview() };
                if current.is_none_or(|current| !std::ptr::eq(&*current, parent)) {
                    parent.addSubview(view);
                }
            }
        }
    }

    // A held knob is a clear glass lens over the content, as SwiftUI's; the kit leaves the knob unpainted beneath it.
    fn place_knob(&mut self, mtm: MainThreadMarker) {
        let Some(knobs) = self.app.knobs.take() else {
            return;
        };
        let lens = self
            .view
            .subviews()
            .into_iter()
            .find_map(|view| view.downcast::<Glass>().ok());
        let Some(&(x, y, width, height)) = knobs.rects.first() else {
            if let Some(lens) = lens {
                lens.removeFromSuperview();
            }
            return;
        };
        let lens = lens.unwrap_or_else(|| {
            let lens = blur::glass(mtm, 0.0, true, None);
            self.view.addSubview(&lens);
            lens
        });
        let scale = self.window.backingScaleFactor();
        let [x, y, width, height] = [x, y, width, height].map(|value| f64::from(value) / scale);
        lens.setFrame(NSRect::new(NSPoint::new(x, y), NSSize::new(width, height)));
        lens.setCornerRadius(width.min(height) / 2.0);
        lens.setAlphaValue(f64::from(knobs.opacity));
    }

    // AppKit's full-screen bar is clear over the kit's window; revealed over the detail, Finder's is the window color.
    fn place_band(&mut self, revealed: bool) {
        let on_hover = self
            .controls
            .as_ref()
            .is_some_and(|controls| controls.toolbar_on_hover);
        let span = self
            .controls
            .as_ref()
            .map(|controls| *controls.sidebar_span.peek());
        let container = view::titlebar_container(&self.window);
        let Some(bar) = self.bar.as_mut() else {
            return;
        };
        let (Some(container), Some((left, width)), true, false) =
            (container, span, revealed, on_hover)
        else {
            if let Some(band) = bar.band.take() {
                band.removeFromSuperview();
            }
            return;
        };
        let band = bar.band.get_or_insert_with(|| {
            let band = objc2_app_kit::NSBox::new(container.mtm());
            band.setBoxType(objc2_app_kit::NSBoxType::Custom);
            band.setTitlePosition(objc2_app_kit::NSTitlePosition::NoTitle);
            band.setBorderWidth(0.0);
            band.setFillColor(&NSColor::windowBackgroundColor());
            band
        });
        // SAFETY: the views are alive; parents are only walked and compared, never kept past this call.
        let placed =
            unsafe { band.superview() }.is_some_and(|parent| std::ptr::eq(&*parent, &*container));
        if !placed {
            // Just below the view that holds the kit's row, so over AppKit's own pocket in the bar and under the toolbar's glass.
            // SAFETY: as above.
            let row = std::iter::successors(
                Some(Retained::into_super(bar.view.clone())),
                |view| unsafe { view.superview() },
            )
            .find(|view| {
                unsafe { view.superview() }
                    .is_some_and(|parent| std::ptr::eq(&*parent, &*container))
            });
            container.addSubview_positioned_relativeTo(
                band,
                NSWindowOrderingMode::Below,
                row.as_deref(),
            );
            // The window's own appearance, as the bar's vibrant one lightens the window color.
            band.setAppearance(Some(&self.window.effectiveAppearance()));
        }
        let x = f64::from(left + width);
        let size = container.bounds().size;
        band.setFrame(NSRect::new(
            NSPoint::new(x, 0.0),
            NSSize::new((size.width - x).max(0.0), size.height),
        ));
    }

    fn place_pocket(&mut self) {
        let root = self.content_root();
        let (Some(bar), Some(container), Some(controls)) =
            (self.bar.as_mut(), &self.container, &self.controls)
        else {
            return;
        };
        // Under `OnHover` the bar slides over all the content, so its soft edge spans the window, as SwiftUI's.
        let (left, width) = if controls.toolbar_on_hover {
            (0.0, container.bounds().size.width as f32)
        } else {
            *controls.sidebar_span.peek()
        };
        // Under Reduce Transparency Finder's band is solid over the sidebar too, which the kit draws.
        let reduced = objc2_app_kit::NSWorkspace::sharedWorkspace()
            .accessibilityDisplayShouldReduceTransparency();
        if width <= 0.0 || bar.depth <= 0.0 || reduced {
            if let Some(pocket) = bar.pocket.take() {
                pocket.remove();
            }
            return;
        }
        if bar.pocket.is_none() {
            bar.pocket = Pocket::new(container.mtm(), &format!("bk-pocket-{}", self.id));
        }
        let Some(pocket) = &bar.pocket else {
            return;
        };
        // SAFETY: the view is alive; its parent is only checked, never kept.
        if unsafe { pocket.capture.superview() }.is_none() {
            let split = self.sidebar.as_ref().map(|split| split.view());
            let floor: &NSView = split.as_deref().unwrap_or(&root);
            container.addSubview_positioned_relativeTo(
                &pocket.capture,
                NSWindowOrderingMode::Above,
                Some(floor),
            );
        }
        // The sidebar's panes and rows lie above the content, so the pocket goes over them and under the title bar row left in the container.
        let pocket_view: &NSView = &pocket.view;
        let row: Vec<&NSView> = self
            .chromes
            .iter()
            .filter(|chrome| chrome.in_bar_row(bar.row))
            .flat_map(ChromeLayer::views)
            .filter(|view| {
                // SAFETY: the view is alive; its parent is only compared, never kept.
                unsafe { view.superview() }
                    .is_some_and(|parent| std::ptr::eq(&*parent, &**container))
            })
            .collect();
        let in_row = |view: &NSView| row.iter().any(|kept| std::ptr::eq(*kept, view));
        let subviews = container.subviews();
        let ordered = subviews
            .iter()
            .position(|view| std::ptr::eq(&*view, pocket_view))
            .is_some_and(|at| {
                subviews.len() - at - 1 == row.len()
                    && subviews.iter().skip(at + 1).all(|view| in_row(&view))
            });
        if !ordered {
            container.addSubview(pocket_view);
            row.iter().for_each(|view| container.addSubview(view));
        }
        let frame = NSRect::new(
            NSPoint::new(f64::from(left), container.bounds().size.height - bar.depth),
            NSSize::new(f64::from(width), bar.depth),
        );
        if pocket.view.frame() != frame {
            pocket.set_frame(frame);
        }
        let (sidebar_left, sidebar_width) = *controls.sidebar_span.peek();
        pocket.set_tint(controls.toolbar_on_hover.then(|| {
            let window = crate::theme::surface_background(&crate::theme::resolved());
            (f64::from(sidebar_left + sidebar_width - left), window)
        }));
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        self.link.invalidate();
    }
}

pub(super) struct Runtime {
    mtm: MainThreadMarker,
    gpu: Gpu,
    windows: Vec<Window>,
    statuses: Vec<(u64, status::StatusBar)>,
    next_window: u64,
    queue: Rc<RefCell<Vec<(ObjectId, Sent)>>>,
    ping: Ping,
    wake: Wake,
    timers: super::timer::TimerQueue,
    scheduled: HashMap<u64, Rc<dyn Fn()>>,
    next_timer: u64,
    popup_commands: Rc<RefCell<Vec<PopupCommand>>>,
    popup_next_id: Rc<Cell<u64>>,
    last_input_serial: Rc<Cell<u32>>,
    resolved: State<Resolved>,
    defaults_revision: State<u64>,
    pointer_window: Option<u64>,
    cursor: CursorIcon,
    password_window: Option<u64>,
}

enum Native {
    Close,
    Minimize,
    Zoom,
    FullScreen,
    Front,
    Present,
    Title(String),
    Subtitle(String),
    Size(u32, u32, bool),
    Grow(i32),
    MinWidth(u32),
    Toolbar(TitlebarBar, Option<WindowToolbarStyle>),
    Movable(bool),
    Send(Sel),
}

fn native(id: u64, command: Native) {
    let Some(window) = with_runtime(|runtime| runtime.window_of(id)).flatten() else {
        return;
    };
    match command {
        Native::Close if with_runtime(|runtime| runtime.should_close(id)) == Some(false) => {}
        Native::Close => {
            if let Some(parent) = window.sheetParent() {
                parent.endSheet(&window);
            }
            window.close();
        }
        Native::Minimize => window.miniaturize(None),
        Native::Zoom => window.zoom(None),
        Native::FullScreen => {
            // AppKit centres a fixed window in full screen at its size; a window fitted to its content takes the screen there,
            // and its next fit, once it leaves, fixes it again.
            let entering = !window.styleMask().contains(NSWindowStyleMask::FullScreen);
            if entering && window.contentMinSize() == window.contentMaxSize() {
                window.setStyleMask(window.styleMask() | NSWindowStyleMask::Resizable);
                window.setContentMinSize(NSSize::new(0.0, 0.0));
                window.setContentMaxSize(NSSize::new(f64::from(f32::MAX), f64::from(f32::MAX)));
            }
            window.toggleFullScreen(None);
        }
        Native::Front => window.makeKeyAndOrderFront(None),
        Native::Present => {
            window.makeKeyAndOrderFront(None);
            if let Some(mtm) = MainThreadMarker::new() {
                // `activate()` leaves the app that is in front still in front (checked on macOS 27); this does not.
                #[allow(deprecated)]
                NSApplication::sharedApplication(mtm).activateIgnoringOtherApps(true);
            }
        }
        Native::Title(title) => window.setTitle(&NSString::from_str(&title)),
        Native::Movable(movable) => window.setMovable(movable),
        Native::Send(action) => {
            let app = NSApplication::sharedApplication(window.mtm());
            // SAFETY: NSWindow answers each tab action, whose only argument is its sender.
            unsafe { app.sendAction_to_from(action, Some(&window), None) };
        }
        Native::Subtitle(subtitle) => window.setSubtitle(&NSString::from_str(&subtitle)),
        Native::Toolbar(bar, toolbar_style) => {
            let style = match (bar, toolbar_style) {
                (_, Some(WindowToolbarStyle::Preference)) => NSWindowToolbarStyle::Preference,
                (TitlebarBar::Unified, _) => NSWindowToolbarStyle::Unified,
                (TitlebarBar::UnifiedCompact, _) => NSWindowToolbarStyle::UnifiedCompact,
                (TitlebarBar::Titlebar, _) => NSWindowToolbarStyle::Expanded,
                _ => return,
            };
            // A HiddenTitleBar window gets its empty toolbar with the kit's bar, so with none its lights sit at (8, 8) as under SwiftUI's `.hiddenTitleBar`.
            if window.toolbar().is_none() && window.titlebarAppearsTransparent() {
                let toolbar = NSToolbar::new(window.mtm());
                // SwiftUI's toolbar shows icons only; the default leaves room for labels and makes the full-screen bar 66 high, not 52.
                toolbar.setDisplayMode(NSToolbarDisplayMode::IconOnly);
                window.setToolbar(Some(&toolbar));
                window.setToolbarStyle(style);
                with_runtime(|runtime| runtime.show_system_bar(id));
            }
            if let Some(toolbar) = window.toolbar() {
                window.setToolbarStyle(style);
                // Back from a titled or expanded bar, whose system title hid the toolbar, the lights return to the toolbar row.
                if style != NSWindowToolbarStyle::Expanded
                    && style != NSWindowToolbarStyle::Preference
                {
                    toolbar.setVisible(true);
                    window.setTitleVisibility(NSWindowTitleVisibility::Hidden);
                }
            }
            // A `.preference` bar is a settings window's, where only close works, as in Finder's and SwiftUI's `Settings`.
            if style == NSWindowToolbarStyle::Preference {
                window.setStyleMask(
                    window.styleMask()
                        & !(NSWindowStyleMask::Miniaturizable | NSWindowStyleMask::Resizable),
                );
            }
        }
        Native::MinWidth(width) => {
            let mut min = window.contentMinSize();
            // A fitted window's maximum moves with its content; a minimum past it is invalid.
            min.width = f64::from(width).min(window.contentMaxSize().width);
            window.setContentMinSize(min);
            // A pane shown in a window too narrow for it widens the window, as Finder's preview does.
            let content = window.contentRectForFrameRect(window.frame());
            if content.size.width < min.width
                && !window.styleMask().contains(NSWindowStyleMask::FullScreen)
            {
                let mut frame = window.frame();
                frame.size.width += min.width - content.size.width;
                window.setFrame_display(frame, true);
            }
        }
        Native::Grow(height) => {
            let mut frame = window.frame();
            frame.size.height += f64::from(height);
            frame.origin.y -= f64::from(height);
            window.setFrame_display(frame, true);
        }
        // The screen sizes a window in full screen, from the start of AppKit's transition.
        Native::Size(..) if window.styleMask().contains(NSWindowStyleMask::FullScreen) => {}
        Native::Size(width, height, fixed) => {
            let size = NSSize::new(f64::from(width), f64::from(height));
            let refit = window.contentMinSize() == window.contentMaxSize();
            if fixed {
                window.setStyleMask(window.styleMask() - NSWindowStyleMask::Resizable);
                window.setContentMinSize(size);
                window.setContentMaxSize(size);
            }
            // `setContentSize:` keeps the bottom edge; a window that fits its content keeps its top and animates a refit, as a preferences window does.
            let old = window.frame();
            let mut frame = window.frameRectForContentRect(NSRect::new(old.origin, size));
            frame.origin.y = old.origin.y + old.size.height - frame.size.height;
            window.setFrame_display_animate(frame, true, refit && window.isVisible());
        }
    }
}

fn frame_link(window: &NSWindow, view: &ContentView) -> Retained<CADisplayLink> {
    // SAFETY: `drawFrame:` is ContentView's method and takes the display link.
    let link = unsafe { window.displayLinkWithTarget_selector(view.as_ref(), sel!(drawFrame:)) };
    link.setPaused(true);
    // SAFETY: the main run loop outlives the link, which `Window` invalidates when it drops.
    unsafe { link.addToRunLoop_forMode(&NSRunLoop::mainRunLoop(), NSRunLoopCommonModes) };
    link
}

fn configure_metal_layer(
    device: &Retained<ProtocolObject<dyn MTLDevice>>,
    view: &NSView,
) -> Retained<CAMetalLayer> {
    let layer = view.layer().expect("the view is layer-backed");
    // SAFETY: the content and chrome views return a CAMetalLayer from `makeBackingLayer`.
    let layer: Retained<CAMetalLayer> = unsafe { Retained::cast_unchecked::<CAMetalLayer>(layer) };
    layer.setDevice(Some(device));
    layer.setPixelFormat(MTLPixelFormat::BGRA8Unorm);
    // Skia's blend modes need a texture it may read.
    layer.setFramebufferOnly(false);
    layer.setPresentsWithTransaction(false);
    // SAFETY: reading a CoreGraphics constant that is set when the framework loads.
    let srgb = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB }));
    layer.setColorspace(srgb.as_deref());
    layer
}

fn target(
    gpu: &mut Gpu,
    layer: &CAMetalLayer,
) -> Option<(Retained<ProtocolObject<dyn CAMetalDrawable>>, Surface)> {
    let drawable = layer.nextDrawable()?;
    let size = layer.drawableSize();
    // SAFETY: the texture is the drawable's own and lives through this frame; Skia retains it.
    let info =
        unsafe { mtl::TextureInfo::new(Retained::as_ptr(&drawable.texture()) as mtl::Handle) };
    let target = backend_render_targets::make_mtl((size.width as i32, size.height as i32), &info);
    let surface = wrap_backend_render_target(
        &mut gpu.context,
        &target,
        SurfaceOrigin::TopLeft,
        ColorType::BGRA8888,
        None,
        None,
    )?;
    Some((drawable, surface))
}

fn round_corners(layer: &CAMetalLayer) {
    layer.setOpaque(false);
    layer.setCornerRadius(f64::from(ctdesign::CORNER_WINDOW.fitted));
    // SAFETY: AppKit's own constant.
    layer.setCornerCurve(unsafe { kCACornerCurveContinuous });
    layer.setMasksToBounds(true);
}

fn later(id: u64, command: Native) {
    DispatchQueue::main().exec_async(move || native(id, command));
}

impl Runtime {
    fn new(mtm: MainThreadMarker, ping: Ping, wake: Wake) -> Result<Self, RunError> {
        let device = MTLCreateSystemDefaultDevice().ok_or(RunError::Skia)?;
        let queue = device.newCommandQueue().ok_or(RunError::Skia)?;
        // SAFETY: the pointers are the live device and queue; Skia retains both.
        let backend = unsafe {
            mtl::BackendContext::new(
                Retained::as_ptr(&device) as mtl::Handle,
                Retained::as_ptr(&queue) as mtl::Handle,
            )
        };
        let mut context = direct_contexts::make_metal(&backend, None).ok_or(RunError::Skia)?;
        context.set_resource_cache_limit(GPU_CACHE_LIMIT);
        let contexts = GlobalContexts::register();
        contexts.insert_context(Platform::new(|event| {
            tracing::debug!(?event, "BarrierKit: Freya's global event has no handler");
        }));
        contexts.insert_context(GlobalTasks::new(futures_util::task::waker(Arc::new(
            PingWake(wake.ping.clone()),
        ))));
        let clipboard = Clipboard::system();
        contexts.insert_context(freya_clipboard::prelude::Clipboard::create(Some(
            clipboard.provider(),
        )));
        Ok(Self {
            mtm,
            gpu: Gpu {
                device,
                queue,
                context,
            },
            windows: Vec::new(),
            statuses: Vec::new(),
            next_window: 1,
            queue: Rc::new(RefCell::new(Vec::new())),
            ping,
            wake,
            timers: Rc::new(RefCell::new(Vec::new())),
            scheduled: HashMap::new(),
            next_timer: 0,
            popup_commands: Rc::new(RefCell::new(Vec::new())),
            popup_next_id: Rc::new(Cell::new(1)),
            last_input_serial: Rc::new(Cell::new(0)),
            resolved: State::create_global(crate::theme::apply_appearance()),
            defaults_revision: State::create_global(0),
            pointer_window: None,
            cursor: CursorIcon::Default,
            password_window: None,
        })
    }

    fn preferences_changed(&mut self, change: &Change) {
        if crate::app::DefaultsRevision::concerns(change) {
            *self.defaults_revision.write() += 1;
        }
        if let Change::Appearance(_) = change {
            self.refresh_appearance();
        }
    }

    fn refresh_appearance(&mut self) {
        let resolved = crate::theme::apply_appearance();
        let mut own = self.resolved;
        own.set_if_modified(resolved);
        for window in &mut self.windows {
            let mut state = window.app.resolved;
            window.needs_redraw |= *state.peek() != resolved;
            state.set_if_modified(resolved);
        }
        for window in &self.windows {
            self.follow_scheme(&window.window);
        }
    }

    fn host(&self) -> Host {
        Host {
            resolved: self.resolved,
            ping: self.ping.clone(),
            queue: self.queue.clone(),
            popup_commands: self.popup_commands.clone(),
            popup_next_id: self.popup_next_id.clone(),
            last_input_serial: self.last_input_serial.clone(),
            timers: self.timers.clone(),
            wake: self.wake.clone(),
            font_collection: crate::fonts::collection(),
            font_manager: crate::fonts::manager(),
            defaults_revision: self.defaults_revision,
            glass: false,
            backdrop: true,
            native_glass: blur::glass_available(),
            native_sheets: true,
            native_popovers: true,
            popup_frames: true,
            popup_materials: true,
            window_background: false,
            knobs: blur::glass_available(),
        }
    }

    fn window(&mut self, id: u64) -> Option<&mut Window> {
        self.windows.iter_mut().find(|window| window.id == id)
    }

    fn create_window(
        &mut self,
        app: AppComponent,
        options: WindowOptions,
        parent: Option<u64>,
        tab_of: Option<u64>,
    ) {
        let parent_id = parent;
        let parent = parent.and_then(|id| self.window_of(id));
        let tab_of = tab_of.and_then(|id| self.window_of(id));
        let sheet = parent.is_some() && options.modal;
        let utility = parent.is_some();
        // A scene's own panel: AppKit's floating utility NSPanel, outside any parent; a HUD is one, as only an NSPanel takes `.hudWindow`.
        let panel = options
            .panel
            .or(options.hud.then_some(PanelBehavior::UTILITY))
            .filter(|_| !utility);
        let id = self.next_window;
        self.next_window += 1;
        let window_style = if utility {
            WindowStyle::TitleBar
        } else {
            options.window_style
        };
        let (mut style, decoration) = frame::frame(window_style, !options.fixed());
        if sheet {
            style = NSWindowStyleMask::Titled;
        }
        if panel.or(options.panel).is_some() {
            style -= NSWindowStyleMask::Miniaturizable;
        }
        if panel.is_some_and(|behavior| behavior.utility_bar) {
            style |= NSWindowStyleMask::UtilityWindow;
        }
        if panel.is_some() && options.hud {
            style |= NSWindowStyleMask::HUDWindow;
        }
        let (width, height) = options.size;
        // SwiftUI's `defaultSize` is the window's frame: under AppKit's title bar the content is shorter by the bar.
        let frame = NSWindow::contentRectForFrameRect_styleMask(
            NSRect::new(
                NSPoint::new(0.0, 0.0),
                NSSize::new(f64::from(width), f64::from(height)),
            ),
            style,
            self.mtm,
        );
        let window = if window_style == WindowStyle::Borderless {
            // SAFETY: NSWindow's designated initializer; a plain borderless NSWindow refuses key and main, as SwiftUI's `.plain`.
            unsafe {
                NSWindow::initWithContentRect_styleMask_backing_defer(
                    NSWindow::alloc(self.mtm),
                    frame,
                    style,
                    NSBackingStoreType::Buffered,
                    false,
                )
            }
        } else if let Some(behavior) = panel {
            let panel = NSPanel::initWithContentRect_styleMask_backing_defer(
                NSPanel::alloc(self.mtm),
                frame,
                style,
                NSBackingStoreType::Buffered,
                false,
            );
            panel.setFloatingPanel(behavior.floating);
            panel.setBecomesKeyOnlyIfNeeded(behavior.key_only_if_needed);
            panel.setHidesOnDeactivate(behavior.hides_on_deactivate);
            // A panel shows only its close button, as Finder's View Options.
            for button in [
                NSWindowButton::MiniaturizeButton,
                NSWindowButton::ZoomButton,
            ] {
                if let Some(button) = panel.standardWindowButton(button) {
                    button.setHidden(true);
                }
            }
            Retained::into_super(panel)
        } else {
            Retained::into_super(Toplevel::new(self.mtm, frame, style))
        };
        // SAFETY: the runner owns the window; `setReleasedWhenClosed(false)` keeps it valid after close.
        unsafe { window.setReleasedWhenClosed(false) };
        window.setTitle(&NSString::from_str(&options.title));
        if options.standard_window_buttons_hidden {
            for button in [
                NSWindowButton::CloseButton,
                NSWindowButton::MiniaturizeButton,
                NSWindowButton::ZoomButton,
            ] {
                if let Some(button) = window.standardWindowButton(button) {
                    button.setHidden(true);
                }
            }
        }
        match window_style {
            WindowStyle::TitleBar => {}
            WindowStyle::HiddenTitleBar => {
                window.setTitlebarAppearsTransparent(true);
                window.setTitleVisibility(NSWindowTitleVisibility::Hidden);
                window.setTitlebarSeparatorStyle(NSTitlebarSeparatorStyle::None);
            }
            WindowStyle::Plain => {
                window.setOpaque(false);
                window.setBackgroundColor(Some(&NSColor::clearColor()));
                window.setHasShadow(true);
                window.setCollectionBehavior(NSWindowCollectionBehavior::FullScreenPrimary);
            }
            WindowStyle::Borderless => {
                window.setOpaque(false);
                window.setBackgroundColor(Some(&NSColor::clearColor()));
                window.setHasShadow(false);
                window.setCollectionBehavior(
                    NSWindowCollectionBehavior::Primary
                        | NSWindowCollectionBehavior::FullScreenNone,
                );
            }
        }
        let bar = window_style.inner_bar_height(true);
        if let Some((w, h)) = below_bar(options.min_size, bar) {
            window.setContentMinSize(NSSize::new(f64::from(w), f64::from(h)));
        }
        if let Some((w, h)) = below_bar(options.max_size, bar).filter(|(w, h)| *w > 0 && *h > 0) {
            window.setContentMaxSize(NSSize::new(f64::from(w), f64::from(h)));
        }
        let delegate = WindowDelegate::observing(self.mtm, id, &window);
        window.setDelegate(Some(&delegate));
        let view = ContentView::new(self.mtm, id, frame);
        let layer = configure_metal_layer(&self.gpu.device, &view);
        if window_style == WindowStyle::Plain {
            round_corners(&layer);
        }
        // A titled window's frame holds AppKit's background material, which shows where the kit paints none.
        let titled = style.contains(NSWindowStyleMask::Titled);
        layer.setOpaque(!titled && window_style != WindowStyle::Borderless);
        let container = NSView::initWithFrame(NSView::alloc(self.mtm), frame);
        view.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );
        let scroll_host =
            titled
                .then(|| blur::host(self.mtm, &view))
                .flatten()
                .map(|(split, scroll)| ScrollHost {
                    split,
                    scroll,
                    bottom: None,
                });
        match &scroll_host {
            Some(host) => container.addSubview(&host.split.view()),
            None => container.addSubview(&view),
        }
        window.setContentView(Some(&container));
        self.follow_scheme(&window);
        // The kit's Window menu lists its windows itself; AppKit would list each one twice.
        window.setExcludedFromWindowsMenu(true);
        match options.tabbing_identifier {
            Some(identifier) => window.setTabbingIdentifier(&NSString::from_str(identifier)),
            None => window.setTabbingMode(NSWindowTabbingMode::Disallowed),
        }
        // A new window steps down from the front one, as AppKit cascades Finder's (+29, +29); the first is centered.
        match NSApplication::sharedApplication(self.mtm)
            .mainWindow()
            .filter(|_| !utility && tab_of.is_none())
        {
            Some(front) => {
                window.cascadeTopLeftFromPoint(front.cascadeTopLeftFromPoint(NSPoint::ZERO));
            }
            None => window.center(),
        }
        if options.level == WindowLevel::DesktopIcon {
            window.setLevel(
                CGWindowLevelForKey(CGWindowLevelKey::DesktopIconWindowLevelKey) as NSWindowLevel,
            );
            window.setCollectionBehavior(
                NSWindowCollectionBehavior::Stationary
                    | NSWindowCollectionBehavior::CanJoinAllSpaces,
            );
            if let Some(screen) = NSScreen::mainScreen(self.mtm) {
                window.setFrame_display(screen.frame(), true);
            }
        }

        let controls = WindowControls::new(
            &options,
            decoration,
            utility || panel.is_some_and(|behavior| behavior.utility_bar),
            ObjectId::from_raw(id),
            self.ping.clone(),
        );
        let menu = options.menu.clone().map(|menu| {
            crate::main_menu::MenuHandle::new(
                menu,
                Some(crate::platform::WakeHandle::from_ping(
                    self.wake.ping.clone(),
                )),
            )
        });
        let scale = window.backingScaleFactor();
        let physical = (
            (frame.size.width * scale) as u32,
            (frame.size.height * scale) as u32,
        );
        let host = Host {
            glass: true,
            window_background: titled,
            ..self.host()
        };
        let mut instance = AppInstance::new(
            &host,
            ObjectId::from_raw(id),
            app,
            scale,
            physical,
            InstanceRole::Window {
                controls: Box::new(controls.clone()),
                menu: menu.clone(),
                theme: options.theme.clone(),
                resolved: State::create_global(*self.resolved.peek()),
            },
            |_| {},
        );
        instance.attach_accessibility(&view, id);
        self.windows.push(Window {
            id,
            window: window.clone(),
            link: frame_link(&window, &view),
            view,
            container: Some(container),
            host: scroll_host,
            sidebar: None,
            inspector: None,
            behind_window: None,
            chromes: Vec::new(),
            bar: None,
            layer,
            _delegate: delegate,
            app: instance,
            controls: Some(controls),
            popup: None,
            parent: parent_id,
            main: !utility && panel.is_none() && options.level == WindowLevel::Normal,
            needs_redraw: true,
        });
        if let Some(item) = &options.status_item {
            self.statuses
                .push((id, status::StatusBar::new(self.mtm, id, item)));
        }
        if let Some(menu) = menu {
            menu::register(
                id,
                menu,
                !panel.is_some_and(|behavior| behavior.key_only_if_needed),
            );
        }
        match &parent {
            Some(parent) if sheet => {
                parent.beginSheet_completionHandler(&window, None);
            }
            Some(parent) => {
                // SAFETY: both are live windows the runner owns.
                unsafe { parent.addChildWindow_ordered(&window, NSWindowOrderingMode::Above) };
                window.makeKeyAndOrderFront(None);
            }
            None => {
                // `addWindow:` appends, as Finder places a new tab last.
                if let Some(group) = tab_of.and_then(|host| host.tabGroup()) {
                    group.addWindow(&window);
                }
                if panel.is_some_and(|behavior| behavior.key_only_if_needed) {
                    window.orderFront(None);
                } else {
                    window.makeKeyAndOrderFront(None);
                }
            }
        }
        // A window shown while the app is in the background is not main and gets no notification until it becomes main.
        self.main_changed(id);
        self.resized(id);
    }

    fn follow_scheme(&self, window: &NSWindow) {
        // SAFETY: both names are AppKit's own constants.
        let name = unsafe {
            if self.resolved.peek().scheme.is_dark() {
                NSAppearanceNameDarkAqua
            } else {
                NSAppearanceNameAqua
            }
        };
        window.setAppearance(NSAppearance::appearanceNamed(name).as_deref());
    }

    pub(super) fn resized(&mut self, id: u64) {
        let Some(window) = self.window(id) else {
            return;
        };
        let size = window.view.bounds().size;
        let scale = window.window.backingScaleFactor();
        let physical = (
            (size.width * scale).round() as u32,
            (size.height * scale).round() as u32,
        );
        if physical.0 == 0 || physical.1 == 0 {
            return;
        }
        // A chrome sizes its drawable in pixels when it is built, so a new screen scale builds the chromes again.
        if window.layer.contentsScale() != scale {
            window.chromes.drain(..).for_each(ChromeLayer::remove);
        }
        window.layer.setContentsScale(scale);
        window
            .layer
            .setDrawableSize(CGSize::new(f64::from(physical.0), f64::from(physical.1)));
        window.app.resize(physical, scale);
        window.needs_redraw = true;
        self.draw(id);
    }

    // The content view draws while AppKit autoresizes the container's subviews, so the chromes after it take the height change once more.
    pub(super) fn place_chromes(&mut self, id: u64) {
        let Some(window) = self.window(id) else {
            return;
        };
        let Some(container) = window.container.clone() else {
            return;
        };
        let height = container.bounds().size.height;
        for chrome in &mut window.chromes {
            chrome.slide(chrome.wanted.placement.origin, height);
        }
        // The bar row's view takes the container's coordinates, which a new height moves even when no chrome changes.
        window.place_bar();
    }

    pub(super) fn push(&mut self, id: u64, event: PlatformEvent) {
        // The cursor cache is the app's, not the window's: a window the pointer enters reads it again.
        if matches!(event, PlatformEvent::Mouse { .. })
            && self.pointer_window.replace(id) != Some(id)
            && let Some(window) = self.window(id)
        {
            window.window.invalidateCursorRectsForView(&window.view);
        }
        if let Some(window) = self.window(id) {
            window.app.push(event);
        }
    }

    pub(super) fn trackpad(&mut self, id: u64, event: crate::gesture::Trackpad) {
        if let Some(window) = self.window(id) {
            window.app.trackpad(event);
        }
    }

    pub(super) fn text_field_focused(&mut self, id: u64) -> bool {
        self.window(id)
            .is_some_and(|window| window.app.text_field_focused())
    }

    pub(super) fn ime_area(&mut self, id: u64) -> Option<(i32, i32, i32, i32)> {
        self.window(id)?.app.ime_area
    }

    pub(super) fn compose(&mut self, id: u64, text: String) {
        if let Some(window) = self.window(id) {
            window.app.compose(text);
        }
    }

    pub(super) fn commit_text(&mut self, id: u64, text: String, replaced: usize) {
        if let Some(window) = self.window(id) {
            window.app.commit_text(text, replaced);
        }
    }

    pub(super) fn cursor(&self) -> CursorIcon {
        self.cursor
    }

    // A toplevel looks active while it is the main window, whichever of its popups holds the keyboard. A sheet and
    // a panel are never main: they look active while they are key.
    pub(super) fn main_changed(&mut self, id: u64) {
        let Some(window) = self.window(id) else {
            return;
        };
        let Some(controls) = &window.controls else {
            return;
        };
        let activated = window.window.isMainWindow() || window.window.isKeyWindow();
        if controls.status.peek().activated != activated {
            let mut status = controls.status;
            status.write().activated = activated;
            window.app.set_focused(activated);
            window.needs_redraw = true;
        }
    }

    pub(super) fn attach_bar(
        &mut self,
        id: u64,
    ) -> Option<(
        Retained<NSWindow>,
        Retained<NSTitlebarAccessoryViewController>,
    )> {
        let mtm = self.mtm;
        let window = self.window(id)?;
        // The window's own title bar gives way to the full-screen one.
        window.hide_system_bar();
        let bar = window.new_bar(mtm, false)?;
        let accessory = bar.accessory.clone();
        window.bar = Some(bar);
        Some((window.window.clone(), accessory))
    }

    pub(super) fn detach_bar(
        &mut self,
        id: u64,
    ) -> Option<Retained<NSTitlebarAccessoryViewController>> {
        let riding = self
            .window(id)
            .and_then(|window| window.bar.as_ref())
            .is_some_and(|bar| bar.revealed);
        self.reveal_bar(id, false, 0.0);
        let window = self.window(id)?;
        // Riding chromes missed the container's resize to the windowed size, so the next draw builds them again where they belong.
        if riding {
            window.chromes.drain(..).for_each(ChromeLayer::remove);
            window.needs_redraw = true;
        }
        let bar = window.bar.take()?;
        if let Some(pocket) = bar.pocket {
            pocket.remove();
        }
        Some(bar.accessory)
    }

    fn show_system_bar(&mut self, id: u64) {
        let mtm = self.mtm;
        if let Some(window) = self.window(id) {
            // The toolbar sets the title bar's height, which decides whether a top bar takes its pocket: the next draw builds the chromes again.
            if window.host.is_some() {
                window.chromes.drain(..).for_each(ChromeLayer::remove);
                window.needs_redraw = true;
                return;
            }
            let shown = window.chromes.iter().any(|chrome| chrome.wanted.titlebar);
            window.show_system_bar(mtm, shown);
            window.place_bar();
        }
    }

    pub(super) fn rides_beside_lights(&mut self, id: u64) -> bool {
        self.window(id)
            .and_then(|window| window.bar.as_ref())
            .is_none_or(|bar| bar.row.0 == 0.0)
    }

    pub(super) fn bar_window(&mut self, id: u64) -> Option<Retained<NSWindow>> {
        let window = self.window(id)?;
        window.bar.as_ref()?;
        window
            .window
            .standardWindowButton(NSWindowButton::CloseButton)?
            .window()
    }

    pub(super) fn reveal_bar(&mut self, id: u64, revealed: bool, depth: f64) {
        let Some(window) = self.window(id) else {
            return;
        };
        if let Some(bar) = window.bar.as_mut() {
            bar.depth = depth;
        }
        window.place_pocket();
        window.place_band(revealed);
        if let Some(bar) = window.bar.as_mut().filter(|bar| bar.revealed != revealed) {
            bar.revealed = revealed;
            window.needs_redraw = true;
            // The menu bar is down, as Malaysia's focus bar: the title bar makes room for the lights.
            if let Some(controls) = &window.controls {
                let mut down = controls.focus_bar;
                down.set(revealed);
            }
        }
        // How far the revealed bar reaches, for the band the kit lays under it.
        if let Some(controls) = &window.controls {
            let mut reach = controls.system_bar_reach;
            reach.set_if_modified(if revealed { depth as f32 } else { 0.0 });
        }
        window.place_bar();
        self.poll_all();
        self.redraw_all();
    }

    pub(super) fn toolbar_on_hover(&mut self, id: u64) -> bool {
        self.window(id)
            .and_then(|window| window.controls.as_ref())
            .is_some_and(|controls| controls.toolbar_on_hover)
    }

    pub(super) fn toolbar(&mut self, id: u64) -> Option<Retained<NSToolbar>> {
        self.window(id)?.window.toolbar()
    }

    // `toggleFullScreen` runs inside AppKit (the green light, the Window menu), so the kit learns of it here.
    pub(super) fn fullscreen_changed(&mut self, id: u64) {
        let Some(window) = self.window(id) else {
            return;
        };
        let Some(controls) = &window.controls else {
            return;
        };
        let fullscreen = window
            .window
            .styleMask()
            .contains(NSWindowStyleMask::FullScreen);
        if controls.status.peek().fullscreen != fullscreen {
            let mut status = controls.status;
            status.write().fullscreen = fullscreen;
            // AppKit's 28 px strip carries the title of an expanded bar down with the menu bar, as under SwiftUI's `.expanded`.
            if window.window.toolbarStyle() == NSWindowToolbarStyle::Expanded
                && window.window.titlebarAppearsTransparent()
            {
                window.window.setTitleVisibility(if fullscreen {
                    NSWindowTitleVisibility::Visible
                } else {
                    NSWindowTitleVisibility::Hidden
                });
            }
            if !window
                .window
                .styleMask()
                .contains(NSWindowStyleMask::Titled)
            {
                let radius = if fullscreen {
                    0.0
                } else {
                    ctdesign::CORNER_WINDOW.fitted
                };
                window.layer.setCornerRadius(f64::from(radius));
            }
            // A top bar takes the title bar's pocket in a window and the split's hard edge in full screen, so its chrome is built again.
            if window.host.is_some() {
                window.chromes.drain(..).for_each(ChromeLayer::remove);
            }
            window.needs_redraw = true;
        }
    }

    pub(super) fn tab_bar_changed(&mut self, id: u64) {
        let mtm = self.mtm;
        let Some(window) = self.window(id) else {
            return;
        };
        let shown = window.tab_bar_shown();
        let (Some(controls), Some(container)) = (&window.controls, &window.container) else {
            return;
        };
        let obscured =
            container.bounds().size.height - window.window.contentLayoutRect().size.height;
        let inset = if shown { obscured as f32 } else { 0.0 };
        let mut tab_bar_inset = controls.tab_bar_inset;
        if *tab_bar_inset.peek() != inset {
            tab_bar_inset.set(inset);
            // The tab bar changes the title bar's pocket and the sidebar split it starts from, so the chromes are built again.
            if window.host.is_some() {
                if let Some(split) = &window.sidebar {
                    blur::follow_tab_bar(mtm, split, shown);
                }
                window.chromes.drain(..).for_each(ChromeLayer::remove);
            }
            window.needs_redraw = true;
            self.poll_all();
            self.redraw_all();
        }
    }

    pub(super) fn key_changed(&mut self, id: u64, key: bool) {
        self.main_changed(id);
        self.sync_secure_input();
        if key {
            menu::show(id);
            // A hidden tab may miss the tab bar's change while it is ordered out.
            self.tab_bar_changed(id);
        }
        if self.window(id).is_some_and(|window| window.popup.is_some()) {
            self.popups_key_changed();
            if !key {
                DispatchQueue::main().exec_async(|| {
                    with_runtime(|runtime| runtime.dismiss_grab_without_keyboard());
                });
            }
        }
    }

    fn window_of(&mut self, id: u64) -> Option<Retained<NSWindow>> {
        self.window(id).map(|found| found.window.clone())
    }

    // A document with unsaved changes keeps its window and asks first (crate::document).
    pub(super) fn should_close(&mut self, id: u64) -> bool {
        let intercepted = crate::document::intercept_close(&ObjectId::from_raw(id));
        if intercepted {
            self.poll_all();
            self.redraw_all();
        }
        !intercepted
    }

    pub(super) fn closed(&mut self, id: u64) {
        let owned: Vec<_> = self
            .windows
            .iter()
            .filter(|window| window.popup.as_ref().is_some_and(|popup| popup.owner == id))
            .filter_map(|window| window.popup.as_ref().map(|popup| popup.id))
            .collect();
        for popup in owned {
            self.close_popup(popup, crate::platform::popup::PopupClose::Instant);
        }
        for child in self
            .windows
            .iter()
            .filter(|window| window.parent == Some(id))
        {
            later(child.id, Native::Close);
        }
        self.windows.retain(|window| window.id != id);
        // An app that stays open with no window may hear no event for hours.
        self.sync_secure_input();
        menu::forget(id);
        self.statuses.retain(|(owner, _)| *owner != id);
        if !self.windows.iter().any(|window| window.main) && !stays_open() {
            stop(self.mtm);
        }
    }

    fn draw(&mut self, id: u64) {
        let Some(index) = self.windows.iter().position(|window| window.id == id) else {
            return;
        };
        {
            let window = &mut self.windows[index];
            window.needs_redraw = false;
            window.app.layout();
            window.app.pump();
        }
        self.sync_chromes(index);
        self.windows[index].place_pocket();
        self.windows[index].place_knob(self.mtm);
        let gpu = &mut self.gpu;
        let window = &mut self.windows[index];
        let scale = window.window.backingScaleFactor();
        let resolved = *window.app.resolved.read();
        // A popup and a `Borderless` window (style mask 0) show only what the kit draws, as SwiftUI's `.plain`.
        // A window on a material or glass of its own shows it.
        let background = if window.popup.is_some()
            || window.behind_window.is_some()
            || window.window.styleMask() == NSWindowStyleMask::Borderless
        {
            crate::theme::color(ctdesign::Rgba::TRANSPARENT)
        } else {
            let titled = window
                .window
                .styleMask()
                .contains(NSWindowStyleMask::Titled);
            crate::theme::color(
                if crate::theme::system_window_background(&resolved, titled) {
                    ctdesign::Rgba::TRANSPARENT
                } else {
                    crate::theme::surface_background(&resolved)
                },
            )
        };
        let Some((content, mut surface)) = target(gpu, &window.layer) else {
            window.needs_redraw = true;
            return;
        };
        let mut presented = Vec::new();
        let app = &mut window.app;
        let nodes: Vec<Rc<[NodeId]>> = app
            .chromes
            .iter()
            .map(|chrome| chrome.nodes.clone())
            .collect();
        let layers = &window.chromes;
        render_passes(&mut app.tree, &nodes, |pass, tree| match pass {
            Pass::Content => render_pass(
                &mut app.font_collection,
                &app.font_manager,
                tree,
                surface.canvas(),
                scale,
                (0, 0),
                background,
            ),
            Pass::Chrome(index) => {
                let Some(chrome) = layers.get(index) else {
                    return;
                };
                let Some((drawable, mut own)) = target(gpu, &chrome.layer) else {
                    return;
                };
                render_pass(
                    &mut app.font_collection,
                    &app.font_manager,
                    tree,
                    own.canvas(),
                    scale,
                    chrome.wanted.placement.origin,
                    freya_core::prelude::Color::TRANSPARENT,
                );
                gpu.context.flush_and_submit();
                presented.push(drawable);
            }
        });
        gpu.context.flush_and_submit();
        drop(surface);
        presented.push(content);
        // The layers of a window with chromes present inside one Core Animation transaction, so that the content and the glass over it move together.
        let together = !layers.is_empty();
        window.layer.setPresentsWithTransaction(together);
        for chrome in layers {
            chrome.layer.setPresentsWithTransaction(together);
        }
        if let Some(buffer) = gpu.queue.commandBuffer() {
            if together {
                buffer.commit();
                buffer.waitUntilScheduled();
                for drawable in &presented {
                    let drawable: Retained<ProtocolObject<dyn MTLDrawable>> = drawable.into();
                    drawable.present();
                }
            } else {
                for drawable in &presented {
                    let drawable: Retained<ProtocolObject<dyn MTLDrawable>> = drawable.into();
                    buffer.presentDrawable(&drawable);
                }
                buffer.commit();
            }
        }
    }

    fn sync_chromes(&mut self, index: usize) {
        let mtm = self.mtm;
        let device = self.gpu.device.clone();
        let window = &mut self.windows[index];
        let Some(container) = window.container.clone() else {
            return;
        };
        let scale = window.window.backingScaleFactor();
        let wanted: Vec<Wanted> = window
            .app
            .chromes
            .iter()
            .map(|chrome| Wanted {
                placement: chrome.placement(scale as f32),
                requests: Requests::of(chrome, scale as f32),
                glasses: chrome.glasses(scale as f32),
                native: chrome.effects.iter().find_map(|(effect, _)| match effect {
                    Declared::Material { material, .. } => Some(Backing::Visual(*material)),
                    Declared::Glass { .. } => Some(Backing::Glass),
                    Declared::ScrollEdge { .. }
                    | Declared::Pane
                    | Declared::Inspector
                    | Declared::Titlebar
                    | Declared::Layer
                    | Declared::Lifted => None,
                }),
                titlebar: chrome
                    .effects
                    .iter()
                    .any(|(effect, _)| *effect == Declared::Titlebar),
            })
            .collect();
        if wanted
            .iter()
            .eq(window.chromes.iter().map(|chrome| &chrome.wanted))
        {
            return;
        }
        let height = container.bounds().size.height;
        // A new glass view costs AppKit a SwiftUI layout pass, which drops refreshes while the toolbar slides with the sidebar.
        if window.chromes.len() == wanted.len()
            && window.chromes.iter().zip(&wanted).all(|(chrome, wanted)| {
                chrome.only_moves_to(wanted)
                    || chrome.only_resizes_to(wanted)
                    || chrome.only_reshapes_glass_to(wanted)
            })
        {
            for (chrome, wanted) in window.chromes.iter_mut().zip(&wanted) {
                if chrome.only_moves_to(wanted) {
                    chrome.slide(wanted.placement.origin, height);
                } else if chrome.only_resizes_to(wanted) {
                    chrome.resize(wanted.placement, height, scale);
                } else {
                    chrome.reshape(mtm, &container, wanted, height, scale);
                }
            }
            window.place_bar();
            return;
        }
        window.chromes.drain(..).for_each(ChromeLayer::remove);
        let (mut top_pocket, mut bottom_pocket) = (0, None);
        for wanted in wanted {
            let (x, y) = wanted.placement.origin;
            let (width, strip) = wanted.placement.size;
            let mut effects = Vec::new();
            let mut hard_edge = None;
            let pocket = wanted.requests.scroll_edge.filter(|edge| {
                edge.style == ScrollEdgeEffectStyle::Hard
                    && window.takes_pocket(edge.edge, (x, y, width, edge.depth))
            });
            match pocket.map(|edge| (edge.edge, edge.depth, edge.fill)) {
                Some((Edge::Top, depth, _)) => top_pocket = depth,
                Some((Edge::Bottom, depth, fill)) => bottom_pocket = Some((depth, fill)),
                None => {}
            }
            if let Some(edge) = wanted.requests.scroll_edge.filter(|_| pocket.is_none()) {
                let rect = blur::frame((x, y, width as i32, edge.depth as i32), height);
                hard_edge = (edge.style == ScrollEdgeEffectStyle::Hard)
                    .then(|| blur::hard_edge(mtm, edge.edge, edge.depth, edge.fill))
                    .flatten();
                if let Some(split) = &hard_edge {
                    split.view().setFrame(rect);
                    effects.push(split.view());
                } else {
                    let effect = blur::effect(mtm, Material::Titlebar, 0.0);
                    effect.setFrame(rect);
                    if edge.style == ScrollEdgeEffectStyle::Soft {
                        blur::fade(&effect, edge.edge);
                    }
                    effects.push(Retained::into_super(Retained::into_super(effect)));
                }
            }
            let radius = wanted.requests.backdrop.radius as f32;
            match wanted.native {
                Some(Backing::Visual(material)) => {
                    for &(left, top, w, h) in &wanted.requests.backdrop.rects {
                        let effect = blur::effect(mtm, material, radius);
                        effect.setFrame(blur::frame((x + left, y + top, w, h), height));
                        effects.push(Retained::into_super(Retained::into_super(effect)));
                    }
                }
                Some(Backing::Glass) => {
                    let strip_frame = blur::frame((x, y, width as i32, strip as i32), height);
                    if wanted.glasses.len() > 1 && wanted.requests.glass_spacing > 0 {
                        let members: Vec<_> = wanted
                            .glasses
                            .iter()
                            .map(|&((left, top, w, h), radius, clear, tint)| {
                                let glass = blur::glass(mtm, radius as f32, clear, tint);
                                glass.setFrame(blur::frame((left, top, w, h), f64::from(strip)));
                                glass
                            })
                            .collect();
                        let group = blur::glass_group(
                            mtm,
                            strip_frame,
                            &members,
                            f64::from(wanted.requests.glass_spacing),
                        );
                        effects.push(Retained::into_super(Retained::into_super(group)));
                    } else {
                        for &((left, top, w, h), radius, clear, tint) in &wanted.glasses {
                            let glass = blur::glass(mtm, radius as f32, clear, tint);
                            glass.setFrame(blur::frame((x + left, y + top, w, h), height));
                            effects.push(Retained::into_super(Retained::into_super(glass)));
                        }
                    }
                }
                None => {}
            }
            // A chrome is rebuilt only when its placement changes, so a taller window must keep its distance from the top.
            let anchor = NSAutoresizingMaskOptions::ViewMinYMargin;
            for effect in &effects {
                effect.setAutoresizingMask(anchor);
                container.addSubview(effect);
            }
            let view =
                ChromeView::new(mtm, blur::frame((x, y, width as i32, strip as i32), height));
            view.setAutoresizingMask(anchor);
            container.addSubview(&view);
            let layer = configure_metal_layer(&device, &view);
            layer.setOpaque(false);
            layer.setContentsScale(scale);
            layer.setDrawableSize(CGSize::new(
                f64::from(width) * scale,
                f64::from(strip) * scale,
            ));
            window.chromes.push(ChromeLayer {
                wanted,
                view,
                layer,
                effects,
                _edge: hard_edge,
            });
        }
        window.set_pockets(mtm, top_pocket, bottom_pocket);
        let titlebar = window.chromes.iter().any(|chrome| chrome.wanted.titlebar);
        window.show_system_bar(mtm, top_pocket > 0 || titlebar);
        // AppKit draws its title bar's band and separator only over content that starts below the bar, so the pinned host scroll view says it does.
        if top_pocket == 0 && titlebar {
            let depth = window.container.as_ref().map(|container| {
                container.bounds().size.height - window.window.contentLayoutRect().size.height
            });
            if let Some(depth) = depth {
                window.set_pockets(mtm, depth as u32, bottom_pocket);
            }
        }
        if top_pocket > 0 {
            window
                .window
                .setTitlebarSeparatorStyle(NSTitlebarSeparatorStyle::None);
        }
        window.place_bar();
        window.needs_redraw = true;
    }

    // A window nobody sees steps its animations once a second: they still end on time, and cost no frame between.
    pub(super) fn occlusion_changed(&mut self, id: u64) {
        let Some(window) = self.window(id) else {
            return;
        };
        let seen = window
            .window
            .occlusionState()
            .contains(NSWindowOcclusionState::Visible);
        // SAFETY: QuartzCore's own constant.
        let rate = match seen {
            true => unsafe { CAFrameRateRangeDefault },
            false => CAFrameRateRange::new(1.0, 1.0, 1.0),
        };
        window.link.setPreferredFrameRateRange(rate);
    }

    fn redraw_all(&mut self) {
        let pending: Vec<u64> = self
            .windows
            .iter()
            .filter(|window| window.needs_redraw && window.link.isPaused())
            .map(|window| window.id)
            .collect();
        for id in pending {
            if let Some(window) = self.window(id) {
                window.link.setPaused(false);
            }
            self.draw(id);
        }
    }

    // Animations step at the start of each refresh, so each frame shows them at its own time.
    pub(super) fn frame_due(&mut self, id: u64) {
        let Some(window) = self.window(id) else {
            return;
        };
        window.app.ticker_sender.notify();
        self.poll_all();
        let stepping = self.queue.borrow().iter().any(|(owner, event)| {
            owner.raw() == id && matches!(event, Sent::User(UserEvent::RequestRedraw))
        });
        let Some(window) = self.window(id) else {
            return;
        };
        if window.needs_redraw {
            self.draw(id);
        } else if !stepping {
            window.link.setPaused(true);
            self.gpu
                .context
                .perform_deferred_cleanup(IDLE_RESOURCE_RELEASE, None);
        }
    }

    fn poll_all(&mut self) {
        for window in &mut self.windows {
            if window
                .popup
                .as_ref()
                .is_some_and(|popup| closing(&self.popup_commands, popup.id))
            {
                continue;
            }
            window.needs_redraw |= window.app.pump();
        }
        self.process_window_commands();
        self.process_popup_commands();
        self.sync_glass();
        self.sync_cursor();
        self.sync_secure_input();
        menu::sync();
    }

    // The sidebar and the inspector are AppKit's own glass, which reads the content beside it as SwiftUI's does.
    fn sync_glass(&mut self) {
        let mtm = self.mtm;
        for window in &mut self.windows {
            let (Some(container), Some(panels)) =
                (window.container.clone(), window.app.glass.take())
            else {
                continue;
            };
            window.needs_redraw = true;
            let root = window.content_root();
            let alert = panels.material == PanelMaterial::Alert;
            let whole =
                (alert || panels.material == PanelMaterial::Window) && !panels.rects.is_empty();
            match (whole, &window.behind_window) {
                (true, None) => {
                    let effect = if alert {
                        window.window.setOpaque(false);
                        window
                            .window
                            .setBackgroundColor(Some(&NSColor::clearColor()));
                        blur::hide_frame_material(&container);
                        blur::panel_glass(mtm, container.bounds(), panels.radius as f32)
                    } else {
                        Retained::into_super(Retained::into_super(blur::behind_window(
                            mtm,
                            container.bounds(),
                        )))
                    };
                    container.addSubview_positioned_relativeTo(
                        &effect,
                        NSWindowOrderingMode::Below,
                        Some(&root),
                    );
                    window.behind_window = Some(effect);
                }
                (false, Some(effect)) => {
                    effect.removeFromSuperview();
                    window.behind_window = None;
                }
                _ => {}
            }
            let panels = GlassPanels {
                rects: if whole { Vec::new() } else { panels.rects },
                ..panels
            };
            let panes = [
                (
                    &mut window.sidebar,
                    panels.rects.first().copied(),
                    false,
                    panels.contents_above,
                ),
                (&mut window.inspector, panels.inspector, true, true),
            ];
            for (slot, rect, inspector, above) in panes {
                place_pane(mtm, &container, &root, slot, rect, inspector, above);
            }
            if let Some(split) = window.sidebar.as_ref().filter(|_| window.host.is_some()) {
                blur::follow_tab_bar(mtm, split, window.tab_bar_shown());
            }
            if let Some(host) = &window.host {
                let width = container.bounds().size.width;
                // An inspector whose glass starts below the bar lets the toolbar's pocket run over it, as Finder's band over its preview pane.
                host.set_trailing_inset(
                    panels
                        .inspector
                        .filter(|&(_, top, ..)| top <= 0)
                        .map_or(0.0, |(x, ..)| (width - f64::from(x)).max(0.0)),
                );
            }
            window.layer.setOpaque(false);
        }
    }

    fn sync_cursor(&mut self) {
        let Some(id) = self.pointer_window else {
            return;
        };
        let Some(window) = self.window(id) else {
            return;
        };
        let icon = window.app.cursor_icon();
        let (native, view) = (window.window.clone(), window.view.clone());
        if icon == self.cursor {
            return;
        }
        self.cursor = icon;
        native.invalidateCursorRectsForView(&view);
    }

    fn main_controls(&self) -> impl Iterator<Item = &WindowControls> {
        self.windows
            .iter()
            .filter(|window| window.main)
            .filter_map(|window| window.controls.as_ref())
    }

    fn process_window_commands(&mut self) {
        let mut open = Vec::new();
        for window in &self.windows {
            let Some(controls) = &window.controls else {
                continue;
            };
            let commands = std::mem::take(&mut *controls.queue.borrow_mut());
            for command in commands {
                let id = window.id;
                match command {
                    WindowCommand::Close => later(id, Native::Close),
                    WindowCommand::Minimize => later(id, Native::Minimize),
                    WindowCommand::Move(_) => window.view.begin_move(),
                    WindowCommand::Movable(movable) => later(id, Native::Movable(movable)),
                    WindowCommand::ToggleMaximize => later(id, Native::Zoom),
                    WindowCommand::ToggleFullscreen => later(id, Native::FullScreen),
                    WindowCommand::Present(_) => later(id, Native::Present),
                    WindowCommand::MakeKey => later(id, Native::Front),
                    WindowCommand::SetTitle(title) => later(id, Native::Title(title.to_string())),
                    WindowCommand::SetSubtitle(subtitle) => {
                        later(id, Native::Subtitle(subtitle.to_string()))
                    }
                    WindowCommand::Fit((width, height)) => {
                        later(id, Native::Size(width, height, true))
                    }
                    WindowCommand::ContentSize((width, height)) => {
                        later(id, Native::Size(width, height, false))
                    }
                    WindowCommand::Grow(height) => later(id, Native::Grow(height)),
                    WindowCommand::MinWidth(width) => later(id, Native::MinWidth(width)),
                    WindowCommand::Bar(bar, style) => later(id, Native::Toolbar(bar, style)),
                    WindowCommand::SelectNextTab => later(id, Native::Send(sel!(selectNextTab:))),
                    WindowCommand::SelectPreviousTab => {
                        later(id, Native::Send(sel!(selectPreviousTab:)))
                    }
                    WindowCommand::ToggleTabBar => later(id, Native::Send(sel!(toggleTabBar:))),
                    WindowCommand::MoveTabToNewWindow => {
                        later(id, Native::Send(sel!(moveTabToNewWindow:)))
                    }
                    WindowCommand::MergeAllWindows => {
                        later(id, Native::Send(sel!(mergeAllWindows:)))
                    }
                    WindowCommand::Open(window) => {
                        let tab_of = window.1.tabbed.then_some(id);
                        open.push((window, None, tab_of))
                    }
                    WindowCommand::Sheet(window) => open.push((window, Some(id), None)),
                    WindowCommand::CloseAll => self.main_controls().for_each(WindowControls::close),
                    WindowCommand::MinimizeAll => {
                        self.main_controls().for_each(WindowControls::minimize)
                    }
                    WindowCommand::Resize(..)
                    | WindowCommand::InhibitShortcuts(_)
                    | WindowCommand::ClickWallpaper
                    | WindowCommand::Export(_)
                    | WindowCommand::AttachTo(_) => {}
                }
            }
        }
        for (window, parent, tab_of) in open {
            let (app, options) = *window;
            self.create_window(app, options, parent, tab_of);
        }
    }

    fn install_timers(&mut self) {
        let pending = std::mem::take(&mut *self.timers.borrow_mut());
        for (delay, callback) in pending {
            let id = self.next_timer;
            self.next_timer += 1;
            self.scheduled.insert(id, callback);
            let when = DispatchTime::NOW.time(delay.as_nanos().min(i64::MAX as u128) as i64);
            let _ = DispatchQueue::main().after(when, move || fire(id));
        }
    }

    fn on_ping(&mut self) {
        let events = std::mem::take(&mut *self.queue.borrow_mut());
        for (owner, event) in events {
            if let Sent::Kit(event) = event {
                if event.is::<OpenUtility>() {
                    if let Ok(open) = event.downcast::<OpenUtility>() {
                        let open = *open;
                        self.create_window(open.app, open.options, Some(owner.raw()), None);
                    }
                    continue;
                }
                if event.is::<crate::drag::StartDrag>() {
                    if let Ok(drag) = event.downcast::<crate::drag::StartDrag>()
                        && let Some(window) = self.window(owner.raw())
                    {
                        window.view.begin_drag(&drag);
                    }
                    continue;
                }
                if let Ok(shortcut) = event.downcast::<EditShortcut>()
                    && let Some(window) = self.window(owner.raw())
                {
                    window.app.requested_focus =
                        Some(AccessibilityFocusStrategy::Node(shortcut.field));
                    window.app.pending_shortcuts.push(shortcut.key);
                    window.needs_redraw = true;
                }
                continue;
            }
            let Some(window) = self.window(owner.raw()) else {
                continue;
            };
            match event {
                Sent::User(UserEvent::RequestRedraw) => window.needs_redraw = true,
                Sent::User(UserEvent::FocusAccessibilityNode(strategy)) => {
                    window.app.requested_focus = Some(strategy);
                    window.needs_redraw = true;
                }
                _ => {}
            }
        }
        self.poll_all();
        self.install_timers();
        self.redraw_all();
    }
}

fn fire(id: u64) {
    let Some(callback) = with_runtime(|runtime| runtime.scheduled.remove(&id)).flatten() else {
        return;
    };
    callback();
    with_runtime(|runtime| {
        runtime.poll_all();
        runtime.install_timers();
        runtime.redraw_all();
    });
}

fn woken() {
    let Some(callbacks) = with_runtime(|runtime| runtime.wake.woken_callbacks()) else {
        return;
    };
    for callback in callbacks {
        callback();
    }
    GlobalTasks::get().poll();
    with_runtime(|runtime| {
        runtime.poll_all();
        runtime.redraw_all();
    });
}

// `NSApplication::stop` takes effect with the next event, so a closed last window needs one posted.
fn stop(mtm: MainThreadMarker) {
    let app = NSApplication::sharedApplication(mtm);
    app.stop(None);
    if let Some(event) = NSEvent::otherEventWithType_location_modifierFlags_timestamp_windowNumber_context_subtype_data1_data2(
        NSEventType::ApplicationDefined,
        NSPoint::new(0.0, 0.0),
        NSEventModifierFlags::empty(),
        0.0,
        0,
        None,
        0,
        0,
        0,
    ) {
        app.postEvent_atStart(&event, true);
    }
}

// The loop of `calloop` serves the pings; AppKit's run loop wakes it when its poll descriptor is readable.
fn serve_loop(event_loop: EventLoop<'static, ()>) -> Result<(), RunError> {
    let fd = event_loop.as_raw_fd();
    LOOP.with(|slot| *slot.borrow_mut() = Some(event_loop));
    extern "C-unwind" fn dispatch(
        descriptor: *mut CFFileDescriptor,
        _: usize,
        _: *mut std::ffi::c_void,
    ) {
        LOOP.with(|slot| {
            if let Some(event_loop) = slot.borrow_mut().as_mut() {
                let _ = event_loop.dispatch(Some(Duration::ZERO), &mut ());
            }
        });
        // SAFETY: CoreFoundation passes the descriptor that fired, alive for the call.
        unsafe { (*descriptor).enable_call_backs(1) };
    }
    let context = CFFileDescriptorContext {
        version: 0,
        info: std::ptr::null_mut(),
        retain: None,
        release: None,
        copyDescription: None,
    };
    // SAFETY: the descriptor belongs to the loop kept in `LOOP` for the whole run, and `close_on_invalidate` is false.
    let descriptor = unsafe { CFFileDescriptor::new(None, fd, false, Some(dispatch), &context) }
        .ok_or(RunError::EventLoop("CFFileDescriptor::new failed"))?;
    descriptor.enable_call_backs(1);
    let source = CFFileDescriptor::new_run_loop_source(None, Some(&descriptor), 0)
        .ok_or(RunError::EventLoop("the run loop source was not created"))?;
    CFRunLoop::current()
        .ok_or(RunError::EventLoop("no current run loop"))?
        // SAFETY: reading a CoreFoundation constant that is set when the framework loads.
        .add_source(Some(&source), unsafe { kCFRunLoopCommonModes });
    std::mem::forget((descriptor, source));
    Ok(())
}

// macOS has no D-Bus activation: Launch Services starts an app with its window.
pub(super) fn run_service(
    window: WindowFactory,
    desktop: Option<WindowFactory>,
    _requests: std::sync::Arc<std::sync::Mutex<crate::app::Requests>>,
    _stays_open: bool,
    _windowless_items: Vec<String>,
) -> Result<(), RunError> {
    run_application(window, desktop)
}

// An app of scenes stays open without windows, as a SwiftUI WindowGroup app on macOS; the Dock icon and New Window
// open its first window again (13-app.md#quit).
pub(super) fn run_application(
    window: WindowFactory,
    desktop: Option<WindowFactory>,
) -> Result<(), RunError> {
    let first = window();
    REOPEN.with(|slot| *slot.borrow_mut() = Some(window));
    run_windows(
        desktop
            .map(|desktop| desktop())
            .into_iter()
            .chain([first])
            .collect(),
    )
}

pub(super) fn stays_open() -> bool {
    REOPEN.with(|slot| slot.borrow().is_some())
}

fn windowless() -> bool {
    with_runtime(|runtime| !runtime.windows.iter().any(|window| window.main)) == Some(true)
}

/// Opens the app's first window again when no main window is left; false when one is or the app cannot.
pub(super) fn reopen() -> bool {
    if !windowless() {
        return false;
    }
    let Some((options, app)) = REOPEN.with(|slot| slot.borrow().as_ref().map(|window| window()))
    else {
        return false;
    };
    with_runtime(|runtime| {
        runtime.create_window(app, options, None, None);
        runtime.poll_all();
        runtime.redraw_all();
    })
    .is_some()
}

pub(super) fn run_window(app: AppComponent, options: WindowOptions) -> Result<(), RunError> {
    run_windows(vec![(options, app)])
}

fn run_windows(windows: Vec<(WindowOptions, AppComponent)>) -> Result<(), RunError> {
    let mtm = MainThreadMarker::new().ok_or(RunError::EventLoop("not on the main thread"))?;
    let application = NSApplication::sharedApplication(mtm);
    application.setActivationPolicy(NSApplicationActivationPolicy::Regular);
    let app_name = windows
        .first()
        .map(|(options, _)| options.app_name.as_str());
    menu::install(mtm, &application, app_name.unwrap_or_default());
    delegate::install(mtm, &application);

    let event_loop: EventLoop<'static, ()> = EventLoop::try_new()
        .map_err(|_| RunError::EventLoop("calloop EventLoop::try_new failed"))?;
    let (ping, ping_source) =
        make_ping().map_err(|_| RunError::EventLoop("calloop ping failed"))?;
    let (wake_ping, wake_source) =
        make_ping().map_err(|_| RunError::EventLoop("calloop wake ping failed"))?;
    event_loop
        .handle()
        .insert_source(ping_source, |_, _, _| {
            with_runtime(|runtime| runtime.on_ping());
        })
        .map_err(|_| RunError::EventLoop("inserting the Freya ping source"))?;
    event_loop
        .handle()
        .insert_source(wake_source, |_, _, _| woken())
        .map_err(|_| RunError::EventLoop("inserting the wake ping source"))?;
    let wake = Wake {
        ping: wake_ping,
        callbacks: WakeQueue::default(),
    };
    let runtime = Runtime::new(mtm, ping.clone(), wake)?;
    event_loop
        .handle()
        .insert_source(crate::app::defaults::changes(), |event, _, _| {
            if let calloop::channel::Event::Msg(change) = event {
                with_runtime(|runtime| runtime.preferences_changed(&change));
            }
        })
        .map_err(|_| RunError::EventLoop("inserting the preferences source"))?;
    RUNTIME.with(|cell| *cell.borrow_mut() = Some(runtime));
    let _dropped_before_exit = RuntimeGuard;
    system::observe(&NSApplication::sharedApplication(mtm));
    serve_loop(event_loop)?;

    with_runtime(|runtime| {
        for (options, app) in windows {
            runtime.create_window(app, options, None, None);
        }
    });
    ping.ping();
    application.activate();
    application.run();
    Ok(())
}

// Drops the runner on return and on a panic's unwind alike: a panic that leaves `main` reaches `exit`, whose
// thread-local destructors would drop it after Freya's and abort.
struct RuntimeGuard;

impl Drop for RuntimeGuard {
    fn drop(&mut self) {
        drop_runtime();
        LOOP.with(|slot| slot.try_borrow_mut().map(|mut slot| slot.take()).ok());
    }
}

#[cfg(test)]
mod tests {
    use crate::menu::format_shortcut;

    #[test]
    fn kit_menus_draw_control_as_command_in_mac_order() {
        assert_eq!(format_shortcut("Ctrl+D"), "⌘D");
        assert_eq!(format_shortcut("Ctrl+Shift+Super+Alt+D"), "⌃⌥⇧⌘D");
    }
}
