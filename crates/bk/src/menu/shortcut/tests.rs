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
