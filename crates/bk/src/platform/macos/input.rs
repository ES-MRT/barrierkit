use ctdesign::SCROLL_PHYSICS;
use freya_core::{
    integration::{KeyboardEventName, MouseEventName, PlatformEvent, WheelEventName, WheelSource},
    prelude::{Code, CursorIcon, Key, Modifiers, MouseButton, NamedKey, TouchPhase},
};
use objc2::rc::Retained;
use objc2_app_kit::{NSCursor, NSEvent, NSEventModifierFlags, NSEventPhase};
use torin::prelude::CursorPoint;

use crate::platform::{app::AppInstance, inserts_text};

// The kit's shortcuts are written with Ctrl and Super, so Command is Ctrl and Control is Super here, as the menu draws them.
pub(super) fn modifiers(flags: NSEventModifierFlags) -> Modifiers {
    let mut out = Modifiers::empty();
    out.set(
        Modifiers::CONTROL,
        flags.contains(NSEventModifierFlags::Command),
    );
    out.set(
        Modifiers::META,
        flags.contains(NSEventModifierFlags::Control),
    );
    out.set(Modifiers::ALT, flags.contains(NSEventModifierFlags::Option));
    out.set(
        Modifiers::SHIFT,
        flags.contains(NSEventModifierFlags::Shift),
    );
    out
}

pub(super) fn mouse_button(number: isize) -> MouseButton {
    match number {
        0 => MouseButton::Left,
        1 => MouseButton::Right,
        2 => MouseButton::Middle,
        3 => MouseButton::Back,
        4 => MouseButton::Forward,
        other => MouseButton::Other(other as u16),
    }
}

pub(super) fn mouse(name: MouseEventName, event: &NSEvent, position: CursorPoint) -> PlatformEvent {
    PlatformEvent::Mouse {
        name,
        cursor: position,
        button: Some(mouse_button(event.buttonNumber())),
    }
}

pub(super) fn moved(position: CursorPoint) -> PlatformEvent {
    PlatformEvent::Mouse {
        name: MouseEventName::MouseMove,
        cursor: position,
        button: None,
    }
}

pub(super) fn wheel(event: &NSEvent, position: CursorPoint, started: &mut bool) -> PlatformEvent {
    let precise = event.hasPreciseScrollingDeltas();
    let (dx, dy) = (event.scrollingDeltaX(), event.scrollingDeltaY());
    let (source, phase) = if precise {
        let phase = if wheel_ended(event.phase(), event.momentumPhase()) {
            *started = false;
            TouchPhase::Ended
        } else if std::mem::replace(started, true) {
            TouchPhase::Moved
        } else {
            TouchPhase::Started
        };
        (WheelSource::Pixel, phase)
    } else {
        (WheelSource::Line, TouchPhase::Moved)
    };
    PlatformEvent::Wheel {
        name: WheelEventName::Wheel,
        scroll: scrolled(dx, dy, precise),
        cursor: position,
        source,
        phase,
    }
}

fn wheel_ended(phase: NSEventPhase, momentum: NSEventPhase) -> bool {
    let over = NSEventPhase::Ended | NSEventPhase::Cancelled;
    if momentum.is_empty() {
        phase.is_empty() || phase.intersects(over)
    } else {
        momentum.intersects(over)
    }
}

// Freya takes AppKit's sign, as winit's: a positive delta moves the content down, towards the start.
fn scrolled(dx: f64, dy: f64, precise: bool) -> CursorPoint {
    let step = if precise {
        1.0
    } else {
        f64::from(SCROLL_PHYSICS.line_step)
    };
    CursorPoint::from((dx * step, dy * step))
}

pub(super) fn is_named(code: u16) -> bool {
    named(code).is_some()
}

fn named(code: u16) -> Option<NamedKey> {
    Some(match code {
        36 | 76 => NamedKey::Enter,
        48 => NamedKey::Tab,
        51 => NamedKey::Backspace,
        53 => NamedKey::Escape,
        117 => NamedKey::Delete,
        115 => NamedKey::Home,
        119 => NamedKey::End,
        116 => NamedKey::PageUp,
        121 => NamedKey::PageDown,
        123 => NamedKey::ArrowLeft,
        124 => NamedKey::ArrowRight,
        125 => NamedKey::ArrowDown,
        126 => NamedKey::ArrowUp,
        122 => NamedKey::F1,
        120 => NamedKey::F2,
        99 => NamedKey::F3,
        118 => NamedKey::F4,
        96 => NamedKey::F5,
        97 => NamedKey::F6,
        98 => NamedKey::F7,
        100 => NamedKey::F8,
        101 => NamedKey::F9,
        109 => NamedKey::F10,
        103 => NamedKey::F11,
        111 => NamedKey::F12,
        _ => return None,
    })
}

fn code(key_code: u16) -> Code {
    match key_code {
        0 => Code::KeyA,
        11 => Code::KeyB,
        8 => Code::KeyC,
        2 => Code::KeyD,
        14 => Code::KeyE,
        3 => Code::KeyF,
        5 => Code::KeyG,
        4 => Code::KeyH,
        34 => Code::KeyI,
        38 => Code::KeyJ,
        40 => Code::KeyK,
        37 => Code::KeyL,
        46 => Code::KeyM,
        45 => Code::KeyN,
        31 => Code::KeyO,
        35 => Code::KeyP,
        12 => Code::KeyQ,
        15 => Code::KeyR,
        1 => Code::KeyS,
        17 => Code::KeyT,
        32 => Code::KeyU,
        9 => Code::KeyV,
        13 => Code::KeyW,
        7 => Code::KeyX,
        16 => Code::KeyY,
        6 => Code::KeyZ,
        29 => Code::Digit0,
        18 => Code::Digit1,
        19 => Code::Digit2,
        20 => Code::Digit3,
        21 => Code::Digit4,
        23 => Code::Digit5,
        22 => Code::Digit6,
        26 => Code::Digit7,
        28 => Code::Digit8,
        25 => Code::Digit9,
        27 => Code::Minus,
        24 => Code::Equal,
        33 => Code::BracketLeft,
        30 => Code::BracketRight,
        42 => Code::Backslash,
        41 => Code::Semicolon,
        39 => Code::Quote,
        50 => Code::Backquote,
        43 => Code::Comma,
        47 => Code::Period,
        44 => Code::Slash,
        36 | 76 => Code::Enter,
        48 => Code::Tab,
        49 => Code::Space,
        51 => Code::Backspace,
        117 => Code::Delete,
        53 => Code::Escape,
        115 => Code::Home,
        119 => Code::End,
        116 => Code::PageUp,
        121 => Code::PageDown,
        122 => Code::F1,
        120 => Code::F2,
        99 => Code::F3,
        118 => Code::F4,
        96 => Code::F5,
        97 => Code::F6,
        98 => Code::F7,
        100 => Code::F8,
        101 => Code::F9,
        109 => Code::F10,
        103 => Code::F11,
        111 => Code::F12,
        123 => Code::ArrowLeft,
        124 => Code::ArrowRight,
        125 => Code::ArrowDown,
        126 => Code::ArrowUp,
        _ => Code::Unidentified,
    }
}

pub(super) fn key(event: &NSEvent, name: KeyboardEventName) -> PlatformEvent {
    let key_code = event.keyCode();
    let modifiers = modifiers(event.modifierFlags());
    let characters = if inserts_text(modifiers) {
        event.characters()
    } else {
        event.charactersIgnoringModifiers()
    };
    let characters = characters
        .map(|text| text.to_string())
        .filter(|text| !text.is_empty() && !text.starts_with(char::is_control));
    let key = match (named(key_code), characters) {
        (Some(named), _) => Key::Named(named),
        (None, Some(text)) => Key::Character(text),
        (None, None) => Key::Named(NamedKey::Unidentified),
    };
    PlatformEvent::Keyboard {
        name,
        key,
        code: code(key_code),
        modifiers,
    }
}

fn modifier_key(key_code: u16, held: Modifiers) -> Option<(KeyboardEventName, NamedKey)> {
    let (key, modifier) = match key_code {
        54 | 55 => (NamedKey::Control, Modifiers::CONTROL),
        59 | 62 => (NamedKey::Meta, Modifiers::META),
        58 | 61 => (NamedKey::Alt, Modifiers::ALT),
        56 | 60 => (NamedKey::Shift, Modifiers::SHIFT),
        _ => return None,
    };
    let name = if held.contains(modifier) {
        KeyboardEventName::KeyDown
    } else {
        KeyboardEventName::KeyUp
    };
    Some((name, key))
}

pub(super) fn modifier_changed(event: &NSEvent) -> Option<PlatformEvent> {
    let key_code = event.keyCode();
    let modifiers = modifiers(event.modifierFlags());
    let (name, key) = modifier_key(key_code, modifiers)?;
    Some(PlatformEvent::Keyboard {
        name,
        key: Key::Named(key),
        code: code(key_code),
        modifiers,
    })
}

fn as_meta(modifiers: Modifiers) -> Modifiers {
    (modifiers - Modifiers::CONTROL) | Modifiers::META
}

// Freya's text editor reads Command as META on macOS, while the kit's shortcuts read it as Ctrl.
pub(super) fn edit_chord(event: &NSEvent) -> Option<PlatformEvent> {
    if !event
        .modifierFlags()
        .contains(NSEventModifierFlags::Command)
    {
        return None;
    }
    match key(event, KeyboardEventName::KeyDown) {
        PlatformEvent::Keyboard {
            name,
            key,
            code,
            modifiers,
        } if crate::main_menu::edits_text(modifiers, &key) => Some(PlatformEvent::Keyboard {
            name,
            key,
            code,
            modifiers: as_meta(modifiers),
        }),
        _ => None,
    }
}

pub(super) fn cursor(icon: CursorIcon) -> Retained<NSCursor> {
    match icon {
        CursorIcon::Text => NSCursor::IBeamCursor(),
        CursorIcon::VerticalText => NSCursor::IBeamCursorForVerticalLayout(),
        CursorIcon::Pointer => NSCursor::pointingHandCursor(),
        CursorIcon::Grab => NSCursor::openHandCursor(),
        CursorIcon::Grabbing => NSCursor::closedHandCursor(),
        CursorIcon::NotAllowed | CursorIcon::NoDrop => NSCursor::operationNotAllowedCursor(),
        CursorIcon::Crosshair | CursorIcon::Cell => NSCursor::crosshairCursor(),
        CursorIcon::ContextMenu => NSCursor::contextualMenuCursor(),
        CursorIcon::Copy => NSCursor::dragCopyCursor(),
        CursorIcon::Alias => NSCursor::dragLinkCursor(),
        CursorIcon::EResize
        | CursorIcon::WResize
        | CursorIcon::EwResize
        | CursorIcon::ColResize => NSCursor::columnResizeCursor(),
        CursorIcon::NResize
        | CursorIcon::SResize
        | CursorIcon::NsResize
        | CursorIcon::RowResize => NSCursor::rowResizeCursor(),
        _ => NSCursor::arrowCursor(),
    }
}

// A trackpad pinch or rotation: its phase and what changed since the last event.
pub(super) fn trackpad(
    event: &NSEvent,
    kind: fn(f32) -> crate::gesture::TrackpadKind,
) -> crate::gesture::Trackpad {
    use crate::gesture::{Trackpad, TrackpadPhase};
    use objc2_app_kit::NSEventPhase;
    let phase = event.phase();
    let phase = if phase.contains(NSEventPhase::Began) {
        TrackpadPhase::Began
    } else if phase.contains(NSEventPhase::Ended) || phase.contains(NSEventPhase::Cancelled) {
        TrackpadPhase::Ended
    } else {
        TrackpadPhase::Changed
    };
    Trackpad {
        phase,
        kind: kind(match event.r#type() {
            objc2_app_kit::NSEventType::Rotate => event.rotation(),
            _ => event.magnification() as f32,
        }),
    }
}

impl AppInstance {
    pub(crate) fn trackpad(&mut self, event: crate::gesture::Trackpad) {
        self.runner.run_in(|| crate::gesture::trackpad(event));
        self.waker.wake_by_ref();
    }
}

#[cfg(test)]
mod tests {
    use objc2_app_kit::NSEventType;
    use objc2_foundation::{NSPoint, NSString};

    use super::*;

    #[test]
    fn digits_punctuation_and_named_keys_have_their_codes() {
        assert_eq!(code(29), Code::Digit0);
        assert_eq!(code(26), Code::Digit7);
        assert_eq!(code(47), Code::Period);
        assert_eq!(code(44), Code::Slash);
        assert_eq!(code(117), Code::Delete);
        for (named_code, key) in (0..=127).filter_map(|key| Some((code(key), named(key)?))) {
            assert_ne!(named_code, Code::Unidentified, "{key:?}");
        }
    }

    #[test]
    fn a_wheel_towards_the_end_keeps_appkits_negative_delta_in_lines_of_the_kits_step() {
        let lines = scrolled(0.0, -3.0, false);
        assert_eq!(lines.y, -3.0 * f64::from(SCROLL_PHYSICS.line_step));
        assert_eq!(scrolled(2.0, -20.0, true), CursorPoint::from((2.0, -20.0)));
    }

    #[test]
    fn a_wheel_gesture_ends_with_its_fingers_or_its_momentum_and_not_between() {
        let (none, began, changed, ended, cancelled) = (
            NSEventPhase::empty(),
            NSEventPhase::Began,
            NSEventPhase::Changed,
            NSEventPhase::Ended,
            NSEventPhase::Cancelled,
        );
        assert!(wheel_ended(ended, none));
        assert!(wheel_ended(cancelled, none));
        assert!(wheel_ended(none, ended));
        assert!(wheel_ended(none, cancelled));
        assert!(!wheel_ended(began, none));
        assert!(!wheel_ended(changed, none));
        assert!(!wheel_ended(none, began));
        assert!(!wheel_ended(none, changed));
    }

    #[test]
    fn command_key_goes_down_as_control_and_up_when_released() {
        assert_eq!(
            modifier_key(55, Modifiers::CONTROL),
            Some((KeyboardEventName::KeyDown, NamedKey::Control))
        );
        assert_eq!(
            modifier_key(55, Modifiers::empty()),
            Some((KeyboardEventName::KeyUp, NamedKey::Control))
        );
        assert_eq!(
            modifier_key(59, Modifiers::META),
            Some((KeyboardEventName::KeyDown, NamedKey::Meta))
        );
        assert_eq!(modifier_key(57, Modifiers::empty()), None);
    }

    #[test]
    fn command_option_s_reads_s_not_the_composed_character() {
        let event = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
            NSEventType::KeyDown,
            NSPoint::ZERO,
            NSEventModifierFlags::Command | NSEventModifierFlags::Option,
            0.0,
            0,
            None,
            &NSString::from_str("ß"),
            &NSString::from_str("s"),
            false,
            1,
        )
        .unwrap();
        assert!(matches!(
            key(&event, KeyboardEventName::KeyDown),
            PlatformEvent::Keyboard { key: Key::Character(text), .. } if text == "s"
        ));
    }
}
