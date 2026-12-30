mod activation;
mod app;
#[cfg(feature = "a11y")]
pub(super) mod atspi;
mod chrome_surface;
pub(crate) mod clipboard;
#[cfg(feature = "color-picker")]
pub(crate) mod color_panel;
pub(crate) mod dbusmenu;
mod desktop;
mod dialog;
mod effects;
pub(crate) mod extension;
mod focus;
pub(crate) mod font_panel;
mod foreign;
mod glass;
mod ime;
pub(crate) mod input;
pub(crate) mod instance;
pub(crate) mod keychain;
mod main_menu_export;
pub(crate) mod notifications;
pub(crate) mod panels;
pub(crate) mod pasteboard;
mod popup;
mod portal;
pub(crate) mod runtime;
pub(crate) mod search;
mod seat;
pub(crate) mod session_bus;
pub(crate) mod spelling;
pub(crate) mod status_item;
pub(crate) mod surface;
mod system;
mod timer;
pub(crate) mod trash;
mod vulkan;
mod window;
mod window_style;

use std::collections::BTreeMap;
use std::path::PathBuf;

pub(crate) use ctappearance::language::locale_languages as preferred_languages;
use freya_core::prelude::Modifiers;
pub use sctk::reexports::client::backend::ObjectId;

pub(crate) fn blocking_session_bus() -> zbus::Result<zbus::blocking::Connection> {
    async_io::block_on(session_bus::connection()).map(Into::into)
}

pub(crate) const SYSTEM_MOMENTUM: bool = false;
pub(crate) const NATIVE_LIGHTS: bool = false;
// Malaysia's compositor draws each effect's solid under Reduce Transparency, so the kit keeps asking for it.
pub(crate) const COMPOSITOR_DRAWS_REDUCED: bool = true;
// The compositor draws the rim of each glass the kit asks it for (Malaysia's GlassRim); a kit-drawn glass keeps its own.
pub(crate) const SYSTEM_GLASS_RIM: bool = true;
// No system split view draws the sidebar's pane on Linux: the kit sends it as its own visual effect.
pub(crate) const NATIVE_PANES: bool = false;
pub(crate) use ctappearance::load_dominant as dominant;
pub(crate) use dbusmenu::server::update as menu_changed;
pub(crate) const OPTICAL_SIZING: bool = false;
// Fontconfig resolves the generic names to the faces the desktop sets as default.
pub(crate) const SYSTEM_FONTS: (&str, &str) = ("sans-serif", "monospace");
const MODIFIER_GLYPHS: [(Modifiers, &str); 4] = [
    (Modifiers::CONTROL, "⌃"),
    (Modifiers::ALT, "⌥"),
    (Modifiers::SHIFT, "⇧"),
    (Modifiers::META, "⌘"),
];
// A keyboard that is not Apple's prints words on its keys, so a shortcut reads «Ctrl+Alt+Esc» there.
const MODIFIER_NAMES: [(Modifiers, &str); 4] = [
    (Modifiers::CONTROL, "Ctrl+"),
    (Modifiers::ALT, "Alt+"),
    (Modifiers::SHIFT, "Shift+"),
    (Modifiers::META, "Super+"),
];
const KEY_NAMES: [(&str, &str); 10] = [
    ("Escape", "Esc"),
    ("Return", "Enter"),
    ("Tab", "Tab"),
    ("space", "Space"),
    ("BackSpace", "Backspace"),
    ("Delete", "Del"),
    ("Home", "Home"),
    ("End", "End"),
    ("Page_Up", "PgUp"),
    ("Page_Down", "PgDn"),
];

const KEYBOARD: &str = "keyboard";

pub(crate) fn full_keyboard_access() -> bool {
    ctappearance::preferences::read(KEYBOARD)
        .get("keyboard-navigation")
        .and_then(toml::Value::as_bool)
        .unwrap_or(true)
}

pub(crate) fn text_replacements() -> BTreeMap<String, String> {
    ctappearance::preferences::read(KEYBOARD)
        .remove("text-substitutions")
        .and_then(|table| table.try_into().ok())
        .unwrap_or_default()
}

pub(crate) fn key_labels() -> crate::menu::KeyLabels {
    if crate::theme::resolved().mac_key_labels {
        (&MODIFIER_GLYPHS, &[])
    } else {
        (&MODIFIER_NAMES, &KEY_NAMES)
    }
}
// Malaysia serves effects on every subsurface of a window (up to 16 rects each), so the cap is macOS's.
pub(crate) const MOST_CHROMES: usize = 8;

pub(crate) fn app_folders(app_id: &str) -> (PathBuf, PathBuf) {
    let folder = |home: Option<PathBuf>, fallback: &str| {
        home.unwrap_or_else(|| PathBuf::from(fallback)).join(app_id)
    };
    (
        folder(ctappearance::xdg::config_home(), ".config"),
        folder(ctappearance::xdg::data_home(), ".local/share"),
    )
}

// Linux has no system symbol set: the kit draws its own (docs/barrierkit/04-appearance-and-tokens.md#symbols).
pub(crate) fn system_symbol(
    _name: &str,
    _points: f32,
    _weight: crate::symbol::SymbolWeight,
    _scale: crate::symbol::ImageScale,
    _hierarchical: bool,
    _dark: bool,
    _backing: f32,
) -> Option<crate::symbol::SymbolMask> {
    None
}

#[cfg(feature = "a11y")]
pub(super) use atspi::Bridge;
pub(crate) use system::appearance;
pub(super) use window::{run_application, run_service, run_window};
