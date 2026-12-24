use freya_core::prelude::{Key, Modifiers};

// The label of each modifier, in the order they are shown, and the keys shown by name instead of by glyph.
pub(crate) type KeyLabels = (
    &'static [(Modifiers, &'static str); 4],
    &'static [(&'static str, &'static str)],
);

type Names = &'static [&'static str];

const MODIFIERS: [(Modifiers, &str, Names); 4] = [
    (
        Modifiers::CONTROL,
        "Control",
        &["ctrl", "control", "primary"],
    ),
    (Modifiers::ALT, "Alt", &["alt", "option", "opt", "mod1"]),
    (Modifiers::SHIFT, "Shift", &["shift"]),
    (
        Modifiers::META,
        "Super",
        &["super", "meta", "cmd", "command"],
    ),
];

const KEYS: [(&str, &str, Names); 26] = [
    ("Escape", "⎋", &["esc"]),
    ("Return", "↩", &["enter"]),
    ("Tab", "⇥", &[]),
    ("space", "␣", &[" "]),
    ("BackSpace", "⌫", &[]),
    ("Delete", "⌦", &[]),
    ("Left", "←", &["arrowleft"]),
    ("Right", "→", &["arrowright"]),
    ("Up", "↑", &["arrowup"]),
    ("Down", "↓", &["arrowdown"]),
    ("Home", "↖", &[]),
    ("End", "↘", &[]),
    ("Page_Up", "⇞", &["pageup"]),
    ("Page_Down", "⇟", &["pagedown"]),
    ("comma", ",", &[]),
    ("period", ".", &[]),
    ("minus", "-", &[]),
    ("plus", "+", &[]),
    ("equal", "=", &[]),
    ("slash", "/", &[]),
    ("question", "?", &[]),
    ("backslash", "\\", &[]),
    ("semicolon", ";", &[]),
    ("apostrophe", "'", &[]),
    ("bracketleft", "[", &[]),
    ("bracketright", "]", &[]),
];

struct Shortcut {
    modifiers: Modifiers,
    key: Option<(String, String)>,
}

fn names(names: Names, token: &str) -> bool {
    names.iter().any(|name| name.eq_ignore_ascii_case(token))
}

fn key_token(token: &str) -> (String, String) {
    let named = KEYS.iter().find(|(keysym, glyph, aliases)| {
        keysym.eq_ignore_ascii_case(token) || *glyph == token || names(aliases, token)
    });
    match named {
        Some((keysym, glyph, _)) => (keysym.to_string(), glyph.to_string()),
        None if token.chars().count() == 1 => (token.to_string(), token.to_uppercase()),
        None => (token.to_string(), token.to_string()),
    }
}

fn parse_shortcut(text: &str) -> Shortcut {
    let mut shortcut = Shortcut {
        modifiers: Modifiers::empty(),
        key: None,
    };
    for token in text.split('+').map(str::trim).filter(|t| !t.is_empty()) {
        match MODIFIERS.iter().find(|(.., aliases)| names(aliases, token)) {
            Some((modifier, ..)) => shortcut.modifiers |= *modifier,
            None if token.eq_ignore_ascii_case("num") => {}
            None => shortcut.key = Some(key_token(token)),
        }
    }
    shortcut
}

fn held_modifiers(shortcut: &Shortcut) -> impl Iterator<Item = &(Modifiers, &str, Names)> {
    MODIFIERS
        .iter()
        .filter(|(modifier, ..)| shortcut.modifiers.contains(*modifier))
}

pub fn format_shortcut(text: &str) -> String {
    let labels = crate::platform::key_labels();
    text.split(' ')
        .filter(|chord| !chord.is_empty())
        .map(|chord| format_chord(chord, labels))
        .collect::<Vec<_>>()
        .join(" ")
}

fn format_chord(text: &str, (modifiers, keys): KeyLabels) -> String {
    let shortcut = parse_shortcut(text);
    let key = shortcut.key.as_ref().map(|(keysym, glyph)| {
        keys.iter()
            .find(|(named, _)| named == keysym)
            .map_or(glyph.as_str(), |(_, name)| name)
    });
    modifiers
        .iter()
        .filter(|(modifier, _)| shortcut.modifiers.contains(*modifier))
        .map(|(_, label)| *label)
        .chain(key)
        .collect()
}

pub(crate) fn shortcut_keys(text: &str) -> Vec<String> {
    let shortcut = parse_shortcut(text);
    held_modifiers(&shortcut)
        .map(|(_, keysym, ..)| keysym.to_string())
        .chain(shortcut.key.clone().map(|(keysym, _)| keysym))
        .collect()
}

pub fn shortcut_matches(text: &str, modifiers: Modifiers, key: &Key) -> bool {
    let shortcut = parse_shortcut(text);
    let held =
        modifiers & (Modifiers::CONTROL | Modifiers::ALT | Modifiers::SHIFT | Modifiers::META);
    shortcut.modifiers == held
        && shortcut
            .key
            .is_some_and(|(_, glyph)| glyph == key_token(&key.to_string()).1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sequence_of_chords_shows_each_chord_in_turn() {
        assert_eq!(
            format_shortcut("Ctrl+K Ctrl+O"),
            [format_shortcut("Ctrl+K"), format_shortcut("Ctrl+O")].join(" ")
        );
    }

    #[test]
    fn a_chord_reads_as_key_names_joined_by_plus_where_the_keys_carry_words() {
        const NAMES: KeyLabels = (
            &[
                (Modifiers::CONTROL, "Ctrl+"),
                (Modifiers::ALT, "Alt+"),
                (Modifiers::SHIFT, "Shift+"),
                (Modifiers::META, "Super+"),
            ],
            &[("Escape", "Esc")],
        );
        assert_eq!(format_chord("Alt+Super+Escape", NAMES), "Alt+Super+Esc");
        assert_eq!(format_chord("Super+Shift+q", NAMES), "Shift+Super+Q");
    }

    #[test]
    fn ctrl_space_matches_the_space_key() {
        assert!(shortcut_matches(
            "Ctrl+space",
            Modifiers::CONTROL,
            &Key::Character(" ".into())
        ));
    }
}
