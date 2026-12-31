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
