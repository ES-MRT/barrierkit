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
