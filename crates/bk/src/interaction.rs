use std::cell::Cell;

use ctdesign::{FOCUS_RING, Rgba, cubic_bezier};
use freya_core::prelude::*;
use torin::prelude::CursorPoint;

use crate::animation::use_animated_always;
use crate::focus::use_focus_target;
use crate::platform::WindowControls;
use crate::styles::{Animation, ControlState};

thread_local! {
    static REFUSED: Cell<Option<CursorPoint>> = const { Cell::new(None) };
}

/// Whether the press at `at` was on a control that refuses first responder, asked once: the text view being typed in
/// keeps the keyboard.
pub(crate) fn refused_first_responder(at: CursorPoint) -> bool {
    REFUSED.take() == Some(at)
}

#[derive(Clone, Copy)]
pub struct Interaction {
    pub(crate) a11y_id: AccessibilityId,
    hovered: State<bool>,
    pressed: State<bool>,
    focus: Memo<Focus>,
    focus_on_press: bool,
    refuses_focus: bool,
    ring: f32,
}

pub fn use_interaction() -> Interaction {
    let a11y_id = use_a11y();
    use_focus_target(a11y_id);
    let focus = use_focus(a11y_id);
    let keyboard_focused = matches!(*focus.read(), Focus::Keyboard);
    Interaction {
        a11y_id,
        hovered: use_state(|| false),
        pressed: use_state(|| false),
        focus,
        // AppKit's toolbar items never take first responder on a click, so the view keeps its accented selection.
        focus_on_press: crate::compact::toolbar_style().is_none(),
        refuses_focus: false,
        ring: use_ring_progress(keyboard_focused),
    }
}

// 0 without the focus, then up to 1 while the ring closes in.
pub(crate) fn use_ring_progress(focused: bool) -> f32 {
    use_animated_always(
        f32::from(u8::from(focused)),
        if focused {
            Animation::Custom {
                duration_ms: FOCUS_RING.appear_ms,
                curve: |progress| progress,
            }
        } else {
            Animation::None
        },
    )
}

impl Interaction {
    pub(crate) fn refusing_first_responder(self, refuses: bool) -> Self {
        Self {
            focus_on_press: self.focus_on_press && !refuses,
            refuses_focus: refuses,
            ..self
        }
    }

    pub fn hovered(&self) -> bool {
        *self.hovered.read()
    }

    pub fn pressed(&self) -> bool {
        self.held() && self.hovered()
    }

    pub fn held(&self) -> bool {
        *self.pressed.read()
    }

    pub fn focused(&self) -> bool {
        !matches!(*self.focus.read(), Focus::Not)
    }

    pub fn keyboard_focused(&self) -> bool {
        matches!(*self.focus.read(), Focus::Keyboard)
    }

    pub fn attach(&self, element: Rect, enabled: bool) -> Rect {
        let mut hovered = self.hovered;
        let mut pressed = self.pressed;
        let a11y_id = self.a11y_id;
        let (focus_on_press, refuses_focus) = (self.focus_on_press, self.refuses_focus);
        element
            .a11y_id(self.a11y_id)
            .a11y_focusable(enabled)
            .maybe(!enabled, |el| el.a11y_builder(|node| node.set_disabled()))
            .on_pointer_enter(move |_| hovered.set(true))
            .on_pointer_leave(move |_| hovered.set(false))
            .maybe(enabled, |el| {
                el.on_pointer_down(move |event: Event<PointerEventData>| {
                    if !event.is_primary() {
                        return;
                    }
                    pressed.set(true);
                    if focus_on_press {
                        a11y_id.request_focus();
                    }
                    // Not prevent_default: Freya then forgets the button was pressed, and on_press never runs.
                    if refuses_focus {
                        REFUSED.set(Some(event.global_location()));
                    }
                })
            })
            .on_global_pointer_up(move |_| pressed.set_if_modified(false))
    }

    // An element that sets its own on_global_pointer_up replaces attach's; it calls this instead.
    pub(crate) fn release(&self) {
        let mut pressed = self.pressed;
        pressed.set_if_modified(false);
    }

    pub fn request_focus(&self) {
        self.a11y_id.request_focus();
    }

    pub(crate) fn shows_focus(&self) -> bool {
        self.keyboard_focused() && window_shows_focus()
    }

    pub fn focus_ring(&self, element: Rect, corner_radius: f32) -> Rect {
        if !self.shows_focus() {
            return element;
        }
        closing_ring(
            element,
            corner_radius,
            crate::theme::resolved().focus_ring,
            self.ring,
        )
    }

    pub fn inner_focus_ring(&self, element: Rect) -> Rect {
        element.maybe(self.shows_focus(), |el| {
            el.border(
                Border::new()
                    .width(FOCUS_RING.width)
                    .alignment(BorderAlignment::Inner)
                    .fill(crate::theme::color(crate::theme::resolved().focus_ring)),
            )
        })
    }
}

// A window under its sheet stays main but not key, and AppKit draws no focus ring there.
pub(crate) fn window_shows_focus() -> bool {
    use crate::{platform::backdrop::OpenSheets, sheet::InSheet};
    crate::platform::window_activated()
        && (!OpenSheets::any() || try_consume_context::<State<InSheet>>().is_some())
}

pub(crate) fn control_state(interaction: Interaction, disabled: bool) -> ControlState {
    ControlState {
        hovered: interaction.hovered(),
        pressed: interaction.pressed(),
        focused: interaction.focused(),
        disabled,
    }
}

pub(crate) fn ring<E: DecorationExt>(element: E, corner_radius: f32, color: Rgba) -> E {
    ring_of_width(element, corner_radius, color, FOCUS_RING.width)
}

// AppKit's ring comes in wide and faint and closes in on the control (docs/research/macos-focus-ring.md).
pub(crate) fn closing_ring(element: Rect, corner_radius: f32, color: Rgba, progress: f32) -> Rect {
    let along = |[x1, y1, x2, y2]: [f32; 4]| cubic_bezier(x1, y1, x2, y2, progress);
    let color = Rgba {
        a: color.a * along(FOCUS_RING.appear_opacity_curve),
        ..color
    };
    let shrunk =
        (FOCUS_RING.appear_width - FOCUS_RING.width) * along(FOCUS_RING.appear_width_curve);
    ring_of_width(
        element,
        corner_radius,
        color,
        FOCUS_RING.appear_width - shrunk,
    )
}

pub(crate) fn ring_of_width<E: DecorationExt>(
    mut element: E,
    corner_radius: f32,
    color: Rgba,
    width: f32,
) -> E {
    if element.style_mut().corner_radius == CornerRadius::default() {
        element.style_mut().corner_radius = CornerRadius::new_all(corner_radius);
    }
    let fill = crate::theme::color(color);
    // AppKit's ring is solid and also covers the control's outermost half point (docs/research/macos-focus-ring.md).
    element
        .border(
            Border::new()
                .width(width)
                .alignment(BorderAlignment::Outer)
                .fill(fill),
        )
        .border(
            Border::new()
                .width(FOCUS_RING.inset)
                .alignment(BorderAlignment::Inner)
                .fill(fill),
        )
}

pub(crate) fn use_held_modifiers() -> State<Modifiers> {
    let mut held = use_state(Modifiers::empty);
    let status = try_consume_root_context::<WindowControls>().map(|controls| controls.status);
    // The keyboard leaves for another window or for this window's sheet with the keys still down; their release goes there.
    use_side_effect(move || {
        if status.is_some_and(|status| !status.read().activated)
            || crate::platform::backdrop::OpenSheets::any()
        {
            held.set_if_modified(Modifiers::empty());
        }
    });
    held
}

fn modifier_of(key: &Key) -> Modifiers {
    match key {
        Key::Named(NamedKey::Control) => Modifiers::CONTROL,
        Key::Named(NamedKey::Shift) => Modifiers::SHIFT,
        Key::Named(NamedKey::Meta) => Modifiers::META,
        Key::Named(NamedKey::Alt) => Modifiers::ALT,
        _ => Modifiers::empty(),
    }
}

pub(crate) fn track_modifiers(element: Rect, mut held: State<Modifiers>) -> Rect {
    element
        .on_global_key_down(move |event: Event<KeyboardEventData>| {
            held.set_if_modified(event.modifiers | modifier_of(&event.key));
        })
        .on_global_key_up(move |event: Event<KeyboardEventData>| {
            held.set_if_modified(event.modifiers - modifier_of(&event.key));
        })
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use freya_testing::TestingRunner;
    use torin::prelude::Size2D;

    use super::*;

    fn focus_ring(window: &TestingRunner) -> Option<(f32, f32)> {
        let rest = window.run_in(|| crate::theme::resolved().focus_ring);
        window.find(|_, element| {
            let style = element.style();
            let ring = style.borders.iter().find(|border| {
                border.alignment == BorderAlignment::Outer && border.width.top >= FOCUS_RING.width
            })?;
            let alpha = f32::from(ring.fill.a()) / 255.0;
            Some((alpha / rest.a, ring.width.top))
        })
    }

    #[test]
    fn the_ring_of_a_key_closes_in_on_any_control_and_drops_at_once() {
        let app = || {
            rect()
                .child(crate::controls::Button::new("One"))
                .child(crate::controls::Checkbox::new("Two", use_state(|| false)))
        };
        let (mut window, ()) = TestingRunner::new(app, Size2D::new(200.0, 100.0), |_| {}, 1.0);
        window.sync_and_update();
        window.run_in(|| {
            Platform::get()
                .current_window()
                .navigation_mode
                .set(NavigationMode::Keyboard)
        });
        window.press_key(Key::Named(NamedKey::Tab));
        let (opacity, width) = (0..200)
            .find_map(|_| {
                window.poll_n(Duration::from_millis(1), 1);
                focus_ring(&window)
            })
            .expect("a ring");
        assert!(
            opacity < 1.0 && width > FOCUS_RING.width,
            "{opacity} {width}"
        );
        window.poll_n(Duration::from_millis(5), 120);
        let (opacity, width) = focus_ring(&window).expect("the ring at rest");
        assert!((opacity - 1.0).abs() < 0.02, "{opacity}");
        assert_eq!(width, FOCUS_RING.width);
        window.run_in(|| {
            Platform::get()
                .current_window()
                .navigation_mode
                .set(NavigationMode::NotKeyboard)
        });
        window.sync_and_update();
        window.sync_and_update();
        assert_eq!(focus_ring(&window), None);
    }
}
