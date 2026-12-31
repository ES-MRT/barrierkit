use freya_core::prelude::{Code, Key, Modifiers, MouseButton, NamedKey};
use sctk::seat::keyboard::{Keysym, Modifiers as SctkModifiers};

pub fn modifiers(m: SctkModifiers) -> Modifiers {
    let mut out = Modifiers::empty();
    out.set(Modifiers::CONTROL, m.ctrl);
    out.set(Modifiers::ALT, m.alt);
    out.set(Modifiers::SHIFT, m.shift);
    out.set(Modifiers::META, m.logo);
    out
}

fn named(keysym: Keysym) -> Option<NamedKey> {
    Some(match keysym {
        Keysym::Return | Keysym::KP_Enter => NamedKey::Enter,
        Keysym::BackSpace => NamedKey::Backspace,
        Keysym::Tab | Keysym::ISO_Left_Tab => NamedKey::Tab,
        Keysym::Escape => NamedKey::Escape,
        Keysym::Delete => NamedKey::Delete,
        Keysym::Insert => NamedKey::Insert,
        Keysym::Home => NamedKey::Home,
        Keysym::End => NamedKey::End,
        Keysym::Page_Up => NamedKey::PageUp,
        Keysym::Page_Down => NamedKey::PageDown,
        Keysym::Left => NamedKey::ArrowLeft,
        Keysym::Right => NamedKey::ArrowRight,
        Keysym::Up => NamedKey::ArrowUp,
        Keysym::Down => NamedKey::ArrowDown,
        Keysym::Shift_L | Keysym::Shift_R => NamedKey::Shift,
        Keysym::Control_L | Keysym::Control_R => NamedKey::Control,
        Keysym::Alt_L | Keysym::Alt_R => NamedKey::Alt,
        Keysym::Super_L | Keysym::Super_R => NamedKey::Meta,
        Keysym::Caps_Lock => NamedKey::CapsLock,
        Keysym::Num_Lock => NamedKey::NumLock,
        Keysym::F1 => NamedKey::F1,
        Keysym::F2 => NamedKey::F2,
        Keysym::F3 => NamedKey::F3,
        Keysym::F4 => NamedKey::F4,
        Keysym::F5 => NamedKey::F5,
        Keysym::F6 => NamedKey::F6,
        Keysym::F7 => NamedKey::F7,
        Keysym::F8 => NamedKey::F8,
        Keysym::F9 => NamedKey::F9,
        Keysym::F10 => NamedKey::F10,
        Keysym::F11 => NamedKey::F11,
        Keysym::F12 => NamedKey::F12,
        Keysym::Menu => NamedKey::ContextMenu,
        Keysym::Print | Keysym::Sys_Req => NamedKey::PrintScreen,
        _ => return None,
    })
}

// The keys of the digits and the letters and the one above Tab keep the code of their place, whatever the layout or
// Shift types there (evdev KEY_1 to KEY_M), so a recorded shortcut names the key and not its character.
const PLACED: [(u32, Code); 37] = [
    (2, Code::Digit1),
    (3, Code::Digit2),
    (4, Code::Digit3),
    (5, Code::Digit4),
    (6, Code::Digit5),
    (7, Code::Digit6),
    (8, Code::Digit7),
    (9, Code::Digit8),
    (10, Code::Digit9),
    (11, Code::Digit0),
    (16, Code::KeyQ),
    (17, Code::KeyW),
    (18, Code::KeyE),
    (19, Code::KeyR),
    (20, Code::KeyT),
    (21, Code::KeyY),
    (22, Code::KeyU),
    (23, Code::KeyI),
    (24, Code::KeyO),
    (25, Code::KeyP),
    (30, Code::KeyA),
    (31, Code::KeyS),
    (32, Code::KeyD),
    (33, Code::KeyF),
    (34, Code::KeyG),
    (35, Code::KeyH),
    (36, Code::KeyJ),
    (37, Code::KeyK),
    (38, Code::KeyL),
    (41, Code::Backquote),
    (44, Code::KeyZ),
    (45, Code::KeyX),
    (46, Code::KeyC),
    (47, Code::KeyV),
    (48, Code::KeyB),
    (49, Code::KeyN),
    (50, Code::KeyM),
];

pub(super) fn code(keysym: Keysym, raw_code: u32) -> Code {
    if let Some((_, code)) = PLACED.iter().find(|(raw, _)| *raw == raw_code) {
        return *code;
    }
    match keysym {
        Keysym::Return | Keysym::KP_Enter => Code::Enter,
        Keysym::BackSpace => Code::Backspace,
        Keysym::Tab | Keysym::ISO_Left_Tab => Code::Tab,
        Keysym::Escape => Code::Escape,
        Keysym::Delete => Code::Delete,
        Keysym::Insert => Code::Insert,
        Keysym::Home => Code::Home,
        Keysym::End => Code::End,
        Keysym::Page_Up => Code::PageUp,
        Keysym::Page_Down => Code::PageDown,
        Keysym::Left => Code::ArrowLeft,
        Keysym::Right => Code::ArrowRight,
        Keysym::Up => Code::ArrowUp,
        Keysym::Down => Code::ArrowDown,
        Keysym::Shift_L => Code::ShiftLeft,
        Keysym::Shift_R => Code::ShiftRight,
        Keysym::Control_L => Code::ControlLeft,
        Keysym::Control_R => Code::ControlRight,
        Keysym::Alt_L => Code::AltLeft,
        Keysym::Alt_R => Code::AltRight,
        Keysym::Super_L => Code::MetaLeft,
        Keysym::Super_R => Code::MetaRight,
        Keysym::Caps_Lock => Code::CapsLock,
        Keysym::space => Code::Space,
        Keysym::Print | Keysym::Sys_Req => Code::PrintScreen,
        _ => Code::Unidentified,
    }
}

pub fn map_key(keysym: Keysym, utf8: Option<&str>) -> Key {
    if keysym == Keysym::space {
        return Key::Character(" ".into());
    }
    if let Some(name) = named(keysym) {
        return Key::Named(name);
    }
    let raw = keysym.raw();

    let character = utf8
        .filter(|text| !text.is_empty() && !(text.len() == 1 && text.starts_with(char::is_control)))
        .map(str::to_string)
        .or_else(|| keysym.key_char().map(|c| c.to_string()));

    match character {
        Some(text) => Key::Character(text),
        None if (0x20..=0x7e).contains(&raw) => Key::Character((raw as u8 as char).to_string()),
        None => Key::Named(NamedKey::Unidentified),
    }
}

// A shortcut names a Latin letter or digit, so a key that types another script gives one while Control or Super is held: the
// letter of the user's Latin layout, which xkb answers as a control character, or else what a US keyboard has there.
// GTK and Qt look in the user's other layouts too (gdk_key_event_matches, QXkbCommon::lookupLatinKeysym).
pub(super) fn command_key(key: Key, code: Code, utf8: Option<&str>, modifiers: Modifiers) -> Key {
    let Key::Character(text) = &key else {
        return key;
    };
    if text.is_ascii() || !modifiers.intersects(Modifiers::CONTROL | Modifiers::META) {
        return key;
    }
    let letter = match utf8.map(str::as_bytes) {
        Some(&[control @ 1..=26]) => Some(char::from(control - 1 + b'a').to_string()),
        _ => {
            let place = code.to_string();
            (place.strip_prefix("Key").or(place.strip_prefix("Digit"))).map(str::to_ascii_lowercase)
        }
    };
    match letter {
        Some(letter) if modifiers.contains(Modifiers::SHIFT) => {
            Key::Character(letter.to_ascii_uppercase())
        }
        Some(letter) => Key::Character(letter),
        None => key,
    }
}

pub fn mouse_button(button: u32) -> MouseButton {
    use sctk::seat::pointer::{BTN_BACK, BTN_FORWARD, BTN_LEFT, BTN_MIDDLE, BTN_RIGHT};
    match button {
        BTN_LEFT => MouseButton::Left,
        BTN_RIGHT => MouseButton::Right,
        BTN_MIDDLE => MouseButton::Middle,
        BTN_BACK => MouseButton::Back,
        BTN_FORWARD => MouseButton::Forward,
        other => MouseButton::Other(other as u16),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shortcut_finds_its_letter_on_a_keyboard_of_another_script() {
        let pressed = |keysym: Keysym, raw_code, utf8, modifiers| {
            let code = code(keysym, raw_code);
            command_key(map_key(keysym, utf8), code, utf8, modifiers).to_string()
        };
        let (control, shift) = (Modifiers::CONTROL, Modifiers::SHIFT);
        // The Russian layout alone, then with a Dvorak one, whose letter on that key is J.
        assert_eq!(pressed(Keysym::Cyrillic_es, 46, Some("с"), control), "c");
        assert_eq!(
            pressed(Keysym::Cyrillic_es, 46, Some("\u{a}"), control),
            "j"
        );
        assert_eq!(
            pressed(Keysym::Cyrillic_YA, 44, Some("Я"), control | shift),
            "Z"
        );
        assert_eq!(
            pressed(Keysym::Greek_alpha, 30, Some("α"), Modifiers::META),
            "a"
        );
        assert_eq!(pressed(Keysym::Farsi_2, 3, Some("۲"), control), "2");
        // What is typed, a Latin layout and a key that is no letter stay as they are.
        assert_eq!(
            pressed(Keysym::Cyrillic_es, 46, Some("с"), Modifiers::empty()),
            "с"
        );
        assert_eq!(pressed(Keysym::a, 16, Some("\u{1}"), control), "a");
        assert_eq!(pressed(Keysym::ntilde, 39, Some("ñ"), control), "ñ");
    }
}
