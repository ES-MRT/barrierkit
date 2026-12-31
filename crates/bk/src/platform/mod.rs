pub(crate) mod app;
pub(crate) mod backdrop;
mod glass;
mod input;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use linux as sys;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use macos as sys;
mod main_menu_export;
mod popup;
#[cfg(any(target_os = "linux", test))]
mod tab_group;
pub(crate) mod timer;
mod window;
mod window_style;

pub(crate) use app::KitSender;
#[cfg(all(feature = "shell", target_os = "linux"))]
pub(crate) use linux::{dbusmenu, extension, session_bus, status_item};
#[cfg(feature = "shell")]
#[doc(hidden)]
pub mod shell_extension {
    #[cfg(target_os = "linux")]
    pub use crate::platform::{
        app::{AppInstance, InstanceRole, KitSender},
        dbusmenu::layout::{DbusMenuLayout, LayoutItem},
        extension::{Extension, ExtensionHooks, packed},
        runtime::{Connected, Runtime},
        session_bus::{connection, export},
        status_item::{ITEM_PATH, Pixmaps, WATCHER, WATCHER_PATH},
        surface::{ExtensionRole, SurfaceRole},
    };
}
#[cfg(target_os = "linux")]
pub(crate) use linux::{runtime, surface};
pub use sys::ObjectId;
#[cfg(feature = "color-picker")]
pub(crate) use sys::color_panel;
pub(crate) use sys::{
    COMPOSITOR_DRAWS_REDUCED, MOST_CHROMES, NATIVE_LIGHTS, NATIVE_PANES, OPTICAL_SIZING,
    SYSTEM_FONTS, SYSTEM_GLASS_RIM, SYSTEM_MOMENTUM, app_folders, appearance, dominant, font_panel,
    full_keyboard_access, instance, key_labels, keychain, menu_changed, notifications, panels,
    pasteboard, preferred_languages, search, spelling, system_symbol, text_replacements, trash,
};

// What Skia may keep on the GPU, and how long it keeps what no frame uses.
const GPU_CACHE_LIMIT: usize = 128 * 1024 * 1024;
const IDLE_RESOURCE_RELEASE: std::time::Duration = std::time::Duration::from_secs(10);

#[cfg(target_os = "macos")]
pub(crate) use ::calloop;
#[cfg(target_os = "linux")]
pub(crate) use sctk::reexports::calloop;

pub(crate) use input::SCROLLED_WITH_A_MOUSE;
pub use input::{inserts_text, modifier_flags};
pub use main_menu_export::MainMenuAddress;
pub use popup::{
    GlassShape, PopupAnchor, PopupConstraintAdjustment, PopupGravity, PopupHandle, PopupId,
    PopupSpec, Popups,
};
pub(crate) use timer::{OwnedTimers, SETTINGS_WRITE_DELAY, use_owned_timers};
pub use timer::{Timer, Timers, WakeHandle};

pub(crate) enum Sent {
    User(freya_core::integration::UserEvent),
    Kit(Box<dyn std::any::Any>),
}

pub(crate) struct EditShortcut {
    pub(crate) field: freya_core::prelude::AccessibilityId,
    pub(crate) key: freya_core::prelude::Key,
}
pub use window::{
    DecorationResponse, PanelBehavior, WindowControls, WindowEdge, WindowLevel, WindowOptions,
    WindowResizability, WindowStatus, WindowStyle, WindowToolbarFullScreenVisibility, run_window,
};
pub(crate) use window::{
    WindowFactory, app_name, open_utility_window, run_application, run_service, window_activated,
};
pub(crate) use window_style::Knob;
pub use window_style::{Bar, PopoverShape};

pub(crate) use glass::{
    GlassOutbox, GlassPanels, GlassSupport, KnobOutbox, KnobSupport, Knobs, PanelMaterial,
};
pub(crate) use popup::{PopupFrame, PopupMaterials, PopupSurface, SystemPopupFrames, anchor_rect};
#[derive(Debug, thiserror::Error)]
pub enum RunError {
    #[error("no Wayland display: {0}")]
    NoDisplay(String),
    #[error("the compositor does not advertise {0}")]
    MissingGlobal(&'static str),
    #[error("Vulkan failed: {0}")]
    Vulkan(&'static str),
    #[error("the Vulkan device was lost")]
    DeviceLost,
    #[error("the Vulkan surface was lost")]
    SurfaceLost,
    #[error("a layer surface without a width or height must be anchored to both opposite edges")]
    LayerSize,
    #[error("the application declares no window")]
    NoWindow,
    #[error("event loop failed: {0}")]
    EventLoop(&'static str),
    #[error("the connection to the compositor ended: {0}")]
    Disconnected(String),
    #[error("Skia could not create its GPU context")]
    Skia,
    #[error(transparent)]
    Io(#[from] std::io::Error),
}
