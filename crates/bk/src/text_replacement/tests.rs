use std::cell::Cell;

use freya_core::integration::{KeyboardEventName, PlatformEvent};

use super::*;
use crate::controls::{SecureField, TextField};
use crate::password::PasswordField;

fn table() -> BTreeMap<String, String> {
    BTreeMap::from([
        ("omw".to_owned(), "On my way!".to_owned()),
        (":shrug:".to_owned(), "¯\\_(ツ)_/¯".to_owned()),
    ])
}

#[test]
fn a_whole_word_is_replaced_when_a_space_or_a_punctuation_mark_follows_it() {
    let table = table();
    assert_eq!(replaced("omw", "omw ", &table), Some((0..3, "On my way!")));
    assert_eq!(
        replaced("sí omw", "sí omw,", &table),
        Some((3..6, "On my way!"))
    );
    assert_eq!(
        replaced("ok :shrug:", "ok :shrug: ", &table),
        Some((3..10, "¯\\_(ツ)_/¯"))
    );
    assert_eq!(replaced("nomw", "nomw ", &table), None);
    assert_eq!(replaced("omw", "omwx", &table), None);
    assert_eq!(replaced("omw", "omw  ", &table), None);
    assert_eq!(replaced("omw x", "omw ", &table), None);
    assert_eq!(replaced("", " ", &table), None);
}

fn typed_into<E: IntoElement>(
    field: impl Fn() -> E + 'static,
    typed: &str,
) -> freya_testing::TestingRunner {
    let app = move || field().into_element();
    let (mut window, ()) = freya_testing::TestingRunner::new(
        app,
        torin::prelude::Size2D::new(300.0, 100.0),
        |runner| {
            runner.provide_root_context(|| TextReplacements(table()));
        },
        1.0,
    );
    window.sync_and_update();
    window.click_cursor((100.0, 10.0));
    window.poll_n(std::time::Duration::ZERO, 5);
    for character in typed.chars() {
        window.write_text(character);
        window.poll_n(std::time::Duration::ZERO, 3);
    }
    window
}

#[test]
fn a_text_field_replaces_what_is_typed_and_a_secure_field_never_does() {
    thread_local! {
        static TEXT: Cell<Option<State<String>>> = const { Cell::new(None) };
        static SECRET: Cell<Option<State<PasswordField>>> = const { Cell::new(None) };
    }
    let mut window = typed_into(
        || {
            let text = use_state(String::new);
            TEXT.set(Some(text));
            TextField::new(text, "Name")
        },
        "omw ",
    );
    let text = TEXT.get().expect("the field rendered");
    assert_eq!(*text.peek(), "On my way! ");
    window.send_event(PlatformEvent::Keyboard {
        name: KeyboardEventName::KeyDown,
        key: Key::Character("z".to_owned()),
        code: Code::Unidentified,
        modifiers: Modifiers::ctrl_or_meta(),
    });
    window.poll_n(std::time::Duration::ZERO, 3);
    assert_eq!(*text.peek(), "omw ");
    window.write_text("x");
    window.poll_n(std::time::Duration::ZERO, 3);
    assert_eq!(*text.peek(), "omw x");
    let _window = typed_into(
        || {
            let secret = use_state(PasswordField::default);
            SECRET.set(Some(secret));
            SecureField::new(secret, "Password")
        },
        "omw ",
    );
    let secret = SECRET.get().expect("the field rendered");
    assert_eq!(&*secret.peek().revealed(), "omw ");
}
