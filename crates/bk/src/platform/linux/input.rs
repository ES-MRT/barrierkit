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

// The digit row and the key above Tab keep the code of their place, whatever the layout or Shift types there
// (evdev KEY_1 to KEY_0 and KEY_GRAVE), so a recorded shortcut names the key and not its character.
const PLACED: [(u32, Code); 11] = [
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
    (41, Code::Backquote),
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
