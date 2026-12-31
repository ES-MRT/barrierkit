mod app_icon;
pub mod caret;
mod fonts;
pub mod group;
mod icon_document;
#[cfg(feature = "tracy")]
mod logging;
pub mod shader;

pub use ctappearance::tr;
pub use fonts::register_font;
#[cfg(feature = "tracy")]
pub use logging::init_tracing;
pub use {freya_core, freya_engine, torin};

pub mod i18n;

pub mod platform;

#[cfg(feature = "shell")]
#[doc(hidden)]
pub use platform::shell_extension as extension;

pub mod password;

pub mod theme;

mod tab_bar;

pub mod titlebar;
pub mod toolbar;

mod chrome;
mod disclosure;
mod sheet;

pub mod traffic;
mod traffic_raster;

pub mod animation;

pub mod interaction;

pub mod controls;

pub mod choices;

pub mod progress;

pub mod media;

mod scroll;
mod scroll_physics;
mod search_popover;

pub mod level;

pub mod compact;

#[cfg(feature = "charts")]
pub mod charts;

pub mod adornments;

pub mod popup_button;
pub mod rich_text;
mod styled_text;

pub mod buttons;

pub mod combo_box;

pub mod text_editor;
mod text_replacement;

mod text_selection;

pub mod popover;

pub mod drag;
pub mod image_well;
pub mod indicator;
pub mod pasteboard;

pub mod token_field;

pub mod path_control;

pub mod date;

pub mod date_picker;

pub mod portal;

pub mod file_dialog;

pub mod document;

#[cfg(feature = "color-picker")]
mod color_panel;
#[cfg(feature = "color-picker")]
pub mod color_picker;

pub mod font_panel;

pub mod spelling;

pub mod status_item;

pub mod rule_editor;

pub mod glass_container;

pub mod transition;

mod context_menu;

mod tooltip;

pub mod backdrop;

pub mod canvas;

pub mod mesh_gradient;

pub mod shapes;

pub mod notifications;

pub mod search;

pub mod secrets;

pub mod trash;

mod glass;
mod glass_panel;
pub use glass_panel::WindowGlass;

pub mod binding;
mod controlled;

pub mod style;

pub mod styles;

pub mod elements;

pub mod layout;

pub mod gesture;

pub mod modifiers;

pub mod accessibility;

pub mod environment;

pub mod focus;

pub mod prelude;

pub mod app;
#[cfg(feature = "mockup")]
mod mockup;
#[cfg(feature = "testing")]
pub mod testing;

pub mod views;

pub mod patterns;

pub mod symbol;

pub mod menu;

pub mod main_menu;

pub mod sidebar;

use std::rc::Rc;
use std::sync::{Mutex, MutexGuard, PoisonError};

use freya_core::element::ElementExt;
use freya_core::prelude::{AccessibilityExt, Rect};
use freya_core::tree::DiffModifies;

pub trait ProbeExt: Sized {
    fn probe(self, id: &'static str) -> Self;
}

impl ProbeExt for Rect {
    fn probe(self, id: &'static str) -> Self {
        self.a11y_builder(move |node| node.set_author_id(id))
    }
}

pub(crate) fn style_diff<T: PartialEq + 'static>(
    element: &T,
    other: &Rc<dyn ElementExt>,
) -> DiffModifies {
    match (other.as_ref() as &dyn std::any::Any).downcast_ref::<T>() {
        Some(other) if other == element => DiffModifies::empty(),
        Some(_) => DiffModifies::STYLE,
        None => DiffModifies::all(),
    }
}

pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
