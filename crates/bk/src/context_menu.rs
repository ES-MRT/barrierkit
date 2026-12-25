use std::ops::Range;

use freya_core::prelude::*;
use ragnarok::CursorPoint;

use crate::i18n::text;
use crate::menu::MenuItem;
use crate::platform::{EditShortcut, PopupAnchor};
use crate::popup_button::open_popover_menu;
use crate::rich_text::{StyleRun, restyle_after_edit};
use crate::spelling::{ignore, learn, replace_chars, suggestion};

pub(crate) fn context_menu<E: EventHandlersExt>(
    element: E,
    items: Vec<MenuItem>,
    on_activate: impl Into<Callback<String, ()>>,
) -> E {
    context_menu_with(element, move || items.clone(), on_activate)
}

pub(crate) fn context_menu_with<E: EventHandlersExt>(
    element: E,
    items: impl Fn() -> Vec<MenuItem> + 'static,
    on_activate: impl Into<Callback<String, ()>>,
) -> E {
    let on_activate = on_activate.into();
    element.on_secondary_down(move |event: Event<PressEventData>| {
        // The innermost view's menu wins, as AppKit asks the view under the pointer.
        event.stop_propagation();
        if let PressEventData::Mouse(mouse) = event.data() {
            open_context_menu(items(), mouse.global_location, on_activate.clone());
        }
    })
}

pub(crate) fn open_context_menu(
    items: Vec<MenuItem>,
    at: CursorPoint,
    on_activate: Callback<String, ()>,
) {
    open_popover_menu(
        items,
        PopupAnchor::TopLeft,
        (at.x.round() as i32, at.y.round() as i32, 1, 1),
        None,
        move |id| on_activate.call(id),
    );
}

#[derive(Clone, Copy)]
pub(crate) struct Spelling {
    pub value: State<String>,
    pub index: State<Option<usize>>,
    pub styles: Option<State<Vec<StyleRun>>>,
}

const GUESS: &str = "guess:";
const IGNORE: &str = "spelling:ignore";
const LEARN: &str = "spelling:learn";

pub(crate) fn edit_menu(
    element: Rect,
    field: AccessibilityId,
    has_selection: bool,
    (can_undo, can_redo): (bool, bool),
    spelling: Option<Spelling>,
) -> Rect {
    let runtime = crate::platform::KitSender::get();
    let suggest = move || {
        let spelling = spelling?;
        let index = (*spelling.index.peek())?;
        suggestion(&spelling.value.peek(), index)
    };
    let items = move || {
        let mut items: Vec<MenuItem> = Vec::new();
        if let Some(found) = suggest() {
            if found.guesses.is_empty() {
                items.push(MenuItem::action("", text!("no-guesses")).with_enabled(false));
            }
            items.extend(
                found
                    .guesses
                    .into_iter()
                    .enumerate()
                    .map(|(index, guess)| MenuItem::action(format!("{GUESS}{index}"), guess)),
            );
            items.extend([
                MenuItem::Separator,
                MenuItem::action(IGNORE, text!("ignore-spelling")),
                MenuItem::action(LEARN, text!("learn-spelling")),
                MenuItem::Separator,
            ]);
        }
        items.extend([
            MenuItem::action("z", text!("undo")).with_enabled(can_undo),
            MenuItem::action("y", text!("redo")).with_enabled(can_redo),
            MenuItem::Separator,
            MenuItem::action("x", text!("cut")).with_enabled(has_selection),
            MenuItem::action("c", text!("copy")).with_enabled(has_selection),
            MenuItem::action("v", text!("paste")),
            MenuItem::Separator,
            MenuItem::action("a", text!("select-all")),
        ]);
        items
    };
    context_menu_with(element, items, move |key: String| {
        if key == IGNORE || key == LEARN {
            if let Some(found) = suggest() {
                if key == LEARN {
                    learn(found.word);
                } else {
                    ignore(found.word);
                }
            }
            return;
        }
        if let (Some(spelling), Some(index)) = (spelling, key.strip_prefix(GUESS)) {
            if let (Some(found), Ok(index)) = (suggest(), index.parse::<usize>())
                && let Some(guess) = found.guesses.get(index)
            {
                replace_word(spelling, found.range, guess);
            }
            return;
        }
        runtime.send(EditShortcut {
            field,
            key: Key::Character(key),
        });
    })
}

fn replace_word(mut spelling: Spelling, range: Range<usize>, guess: &str) {
    let old = spelling.value.peek().clone();
    let new = replace_chars(&old, range, guess);
    if let Some(mut styles) = spelling.styles {
        let next = restyle_after_edit(&styles.peek(), &old, &new);
        styles.set(next);
    }
    spelling.value.set(new);
}
