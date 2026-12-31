use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ops::Range;
use std::rc::Rc;

use freya_core::prelude::*;
use freya_edit::UseEditable;

use crate::platform::text_replacements;
use crate::text_editor::replace_text;

#[derive(Clone)]
pub(crate) struct TextReplacements(pub(crate) BTreeMap<String, String>);

/// Replaces words in `value` through the editor that shows it, so an undo brings back what was typed.
pub(crate) fn use_text_replacement(value: State<String>, editor: State<Option<UseEditable>>) {
    let replacements = use_hook(|| match try_consume_root_context() {
        Some(TextReplacements(table)) => table,
        None if cfg!(test) => BTreeMap::new(),
        None => text_replacements(),
    });
    let before = use_hook(|| Rc::new(RefCell::new(value.peek().clone())));
    use_side_effect(move || {
        let after = value.read().clone();
        let found = replaced(&before.borrow(), &after, &replacements);
        if let (Some((word, with)), Some(editable)) = (found, *editor.peek()) {
            replace_text(editable, value, word, with);
        }
        *before.borrow_mut() = value.peek().clone();
    });
}

fn replaced<'a>(
    before: &str,
    after: &str,
    replacements: &'a BTreeMap<String, String>,
) -> Option<(Range<usize>, &'a str)> {
    let mut typed = after.strip_prefix(before)?.chars();
    typed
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
    let end = before.chars().count();
    Some((end - text.chars().count()..end, with))
}

#[cfg(test)]
mod tests;
