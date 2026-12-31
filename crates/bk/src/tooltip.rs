use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use ctdesign::{Rgba, SUBHEADLINE, TOOLTIP};
use freya_core::events::name::EventName;
use freya_core::integration::AppComponent;
use freya_core::prelude::*;
use torin::prelude::{CursorPoint, Gaps};

use crate::gesture::earlier;
use crate::menu::{measure_text_weight, measure_wrapped};
use crate::platform::{PopupAnchor, PopupGravity, PopupId, PopupSpec, Popups, Timers};
use crate::style::text;
use crate::styles::{PopupRoot, Theme, current_theme};
use crate::theme::{color, resolved};

#[derive(Default)]
struct Shared {
    pointer: Cell<CursorPoint>,
    hovers: Cell<u64>,
    shown: RefCell<Option<(Popups, PopupId)>>,
}

impl Shared {
    fn hide(&self) {
        self.hovers.set(self.hovers.get() + 1);
        if let Some((popups, id)) = self.shown.take() {
            popups.close(id);
        }
    }
}

#[derive(Clone)]
pub(crate) struct Tooltip {
    text: Cow<'static, str>,
    shared: Rc<Shared>,
    popups: Option<Popups>,
    theme: Theme,
}

pub(crate) fn use_tooltip(text: impl Into<Cow<'static, str>>) -> Tooltip {
    let shared = use_hook(|| Rc::new(Shared::default()));
    let on_drop = shared.clone();
    use_drop(move || on_drop.hide());
    Tooltip {
        text: text.into(),
        shared,
        popups: try_consume_root_context(),
        theme: current_theme(),
    }
}

impl Tooltip {
    pub(crate) fn attach<E: EventHandlersExt>(self, mut element: E) -> E {
        // Not PointerEnter: only the deepest view that hears it gets it, and a button hears its own.
        let was_entered = earlier(&mut element, EventName::PointerOver);
        let was_moved = earlier(&mut element, EventName::PointerMove);
        let was_left = earlier(&mut element, EventName::PointerOut);
        let was_pressed = earlier(&mut element, EventName::PointerDown);
        let (enter, moved, left, pressed) = (
            self.clone(),
            self.shared.clone(),
            self.shared.clone(),
            self.shared,
        );
        element
            .on_pointer_over(move |event: Event<PointerEventData>| {
                let shared = &enter.shared;
                shared.pointer.set(event.global_location());
                shared.hovers.set(shared.hovers.get() + 1);
                let (hover, tooltip) = (shared.hovers.get(), enter.clone());
                Timers::get().after(Duration::from_millis(TOOLTIP.delay_ms), move || {
                    if tooltip.shared.hovers.get() == hover {
                        tooltip.show();
                    }
                });
                was_entered(event);
            })
            .on_pointer_move(move |event: Event<PointerEventData>| {
                moved.pointer.set(event.global_location());
                was_moved(event);
            })
            .on_pointer_out(move |event| {
                left.hide();
                was_left(event);
            })
            .on_pointer_down(move |event| {
                pressed.hide();
                was_pressed(event);
            })
    }

    fn show(&self) {
        let at = self.shared.pointer.get();
        let (text_width, lines) = lines_of(&self.text);
        let width = text_width + 2.0 * TOOLTIP.padding_x;
        let height = lines as f32 * SUBHEADLINE.line_height as f32 + 2.0 * TOOLTIP.padding_y;
        let spec = PopupSpec {
            anchor_rect: (at.x.round() as i32, at.y.round() as i32, 1, 1),
            anchor: PopupAnchor::TopLeft,
            gravity: PopupGravity::BottomRight,
            offset: (0, TOOLTIP.pointer_gap.round() as i32),
            size: (width.ceil() as u32, height.ceil() as u32),
            ..PopupSpec::default()
        };
        let Some(popups) = self.popups.clone() else {
            return;
        };
        let content = AppComponent::new(PopupRoot {
            theme: self.theme.clone(),
            content: AppComponent::new(Tag {
                text: self.text.clone(),
                lines,
            }),
        });
        let id = popups.open(spec, content);
        if let Some((popups, id)) = self.shared.shown.replace(Some((popups, id))) {
            popups.close(id);
        }
    }
}

fn lines_of(text: &str) -> (f32, usize) {
    let weight = FontWeight::from(SUBHEADLINE.weight as i32);
    let size = SUBHEADLINE.size as f32;
    let single = measure_text_weight(text, size, weight);
    if single <= TOOLTIP.wrap_after {
        (single, 1)
    } else {
        measure_wrapped(text, size, weight, TOOLTIP.wrap_width)
    }
}

// Where the system draws no tooltip material, the kit's fill is the same color made solid.
fn tooltip_colors() -> (Rgba, Rgba) {
    let resolved = resolved();
    let (bg, ink) = match (resolved.scheme.is_dark(), resolved.contrast) {
        (false, false) => (TOOLTIP.bg_light, TOOLTIP.ink_light),
        (true, false) => (TOOLTIP.bg_dark, TOOLTIP.ink_dark),
        (false, true) => (TOOLTIP.bg_contrast_light, TOOLTIP.ink_contrast_light),
        (true, true) => (TOOLTIP.bg_contrast_dark, TOOLTIP.ink_contrast_dark),
    };
    match crate::platform::PopupMaterials::get() {
        true => (bg, ink),
        false => (Rgba { a: 1.0, ..bg }, ink),
    }
}

struct Tag {
    text: Cow<'static, str>,
    lines: usize,
}

impl App for Tag {
    fn render(&self) -> impl IntoElement {
        let (bg, ink) = tooltip_colors();
        rect()
            .expanded()
            .center()
            .padding(Gaps::new_symmetric(TOOLTIP.padding_y, TOOLTIP.padding_x))
            .corner_radius(TOOLTIP.radius)
            .background(color(bg))
            .child(text(self.text.clone(), SUBHEADLINE, ink).max_lines(self.lines))
    }
}

#[cfg(test)]
mod tests;
