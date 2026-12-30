use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use freya_core::prelude::*;

use crate::platform::{EditShortcut, KitSender, text_replacements};

#[derive(Clone)]
pub(crate) struct TextReplacements(pub(crate) BTreeMap<String, String>);

pub(crate) fn use_text_replacement(mut value: State<String>, field: AccessibilityId) {
    let replacements = use_hook(|| {
        try_consume_root_context::<TextReplacements>()
            .map_or_else(text_replacements, |TextReplacements(table)| table)
    });
    let before = use_hook(|| Rc::new(RefCell::new(value.peek().clone())));
    use_side_effect(move || {
        let after = value.read().clone();
        let replaced = replaced(&before.borrow(), &after, &replacements);
        *before.borrow_mut() = replaced.clone().unwrap_or(after);
        if let Some(text) = replaced {
            value.set(text);
            KitSender::get().send(EditShortcut {
                field,
                key: Key::Named(NamedKey::End),
            });
        }
    });
}

fn replaced(before: &str, after: &str, replacements: &BTreeMap<String, String>) -> Option<String> {
    let mut typed = after.strip_prefix(before)?.chars();
    let ender = typed
        .next()
        .filter(|ender| ender.is_whitespace() || ender.is_ascii_punctuation())?;
    if typed.next().is_some() {
        return None;
    }
    let (text, with) = replacements.iter().find(|(text, _)| {
        before.strip_suffix(text.as_str()).is_some_and(|start| {
            !text.is_empty() && start.chars().last().is_none_or(char::is_whitespace)
        })
    })?;
    Some(format!(
        "{}{with}{ender}",
        &before[..before.len() - text.len()]
    ))
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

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
        assert_eq!(
            replaced("omw", "omw ", &table).as_deref(),
            Some("On my way! ")
        );
        assert_eq!(
            replaced("ok omw", "ok omw,", &table).as_deref(),
            Some("ok On my way!,")
        );
        assert_eq!(
            replaced("ok :shrug:", "ok :shrug: ", &table).as_deref(),
            Some("ok ¯\\_(ツ)_/¯ ")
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
        let _window = typed_into(
            || {
                let text = use_state(String::new);
                TEXT.set(Some(text));
                TextField::new(text, "Name")
            },
            "omw ",
        );
        let text = TEXT.get().expect("the field rendered");
        assert_eq!(*text.peek(), "On my way! ");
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
}
