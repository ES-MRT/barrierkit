use std::borrow::Cow;
use std::cell::Cell;
use std::collections::BTreeSet;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};

use freya_core::prelude::{Key, Modifiers, try_consume_root_context, use_hook};

use crate::app::{Action, COPY, CUT, PASTE, REDO, SELECT_ALL, UNDO};
use crate::lock;
use crate::menu::{CheckState, MenuItem, shortcut_matches};
use crate::platform::WakeHandle;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MainMenu {
    pub menus: Vec<Menu>,
}

impl MainMenu {
    pub fn new(menus: Vec<Menu>) -> Self {
        Self { menus }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Menu {
    pub title: Cow<'static, str>,
    pub items: Vec<MenuItem>,
}

impl Menu {
    pub fn new(title: impl Into<Cow<'static, str>>, items: Vec<MenuItem>) -> Self {
        Self {
            title: title.into(),
            items,
        }
    }
}

#[derive(Clone)]
pub struct MenuHandle {
    pub(crate) state: Arc<Mutex<MenuState>>,
    pub(crate) wake: Option<WakeHandle>,
    pub(crate) path: Arc<Mutex<Option<String>>>,
    #[allow(dead_code, reason = "only the Linux dbusmenu queues actions")]
    pub(crate) action_queue: Arc<Mutex<Vec<String>>>,
    pub(crate) field_focused: Arc<AtomicBool>,
}

#[derive(Clone, Debug)]
pub(crate) struct MenuState {
    menu: MainMenu,
    hidden: BTreeSet<String>,
    pub(crate) revision: u32,
}

impl MenuHandle {
    pub(crate) fn new(menu: MainMenu, wake: Option<WakeHandle>) -> Self {
        Self {
            state: Arc::new(Mutex::new(MenuState {
                menu,
                hidden: BTreeSet::new(),
                revision: 1,
            })),
            wake,
            path: Arc::new(Mutex::new(None)),
            action_queue: Arc::new(Mutex::new(Vec::new())),
            field_focused: Arc::default(),
        }
    }

    pub fn update(&self, id: impl AsRef<str>, f: impl Fn(&mut MenuItem)) {
        let mut state = lock(&self.state);
        let changed = Cell::new(false);
        update_item(&mut state.menu, id.as_ref(), &|item| {
            let before = item.clone();
            f(item);
            changed.set(*item != before);
        });
        if changed.get() {
            state.revision = state.revision.wrapping_add(1);
            drop(state);
            self.publish();
        }
    }

    pub fn set_hidden(&self, id: &str, hidden: bool) {
        let mut state = lock(&self.state);
        let changed = match hidden {
            true => state.hidden.insert(id.to_owned()),
            false => state.hidden.remove(id),
        };
        if changed {
            state.revision = state.revision.wrapping_add(1);
            drop(state);
            self.publish();
        }
    }

    pub fn set_menu_items(&self, title: &str, items: Vec<MenuItem>) {
        let mut state = lock(&self.state);
        let Some(menu) = state.menu.menus.iter_mut().find(|menu| menu.title == title) else {
            return;
        };
        if menu.items == items {
            return;
        }
        menu.items = items;
        state.revision = state.revision.wrapping_add(1);
        drop(state);
        self.publish();
    }

    /// Puts `items` where the run of actions whose id starts with `prefix` is, in the first top-level menu that has one.
    pub fn replace_items(&self, prefix: &str, items: Vec<MenuItem>) {
        let mut state = lock(&self.state);
        if replace_run(&mut state.menu, prefix, items) {
            state.revision = state.revision.wrapping_add(1);
            drop(state);
            self.publish();
        }
    }

    pub(crate) fn publish(&self) {
        if let Some(path) = lock(&self.path).as_ref() {
            crate::platform::menu_changed(path);
        }
        if let Some(wake) = &self.wake {
            wake.wake();
        }
    }

    // dbusmenu has no `validateMenuItem:`, so the exported menu itself enables the Edit items a focused field serves.
    pub(crate) fn snapshot(&self) -> (MainMenu, u32) {
        let state = lock(&self.state);
        let mut menu = state.menu.clone();
        if self.field_focused.load(Ordering::Relaxed) {
            for (action, _) in FIELD_EDITS {
                update_item(&mut menu, action.id, &|item| {
                    if let MenuItem::Action { enabled, .. } = item {
                        *enabled = true;
                    }
                });
            }
        }
        if !state.hidden.is_empty() {
            for shown in &mut menu.menus {
                shown.items = visible(std::mem::take(&mut shown.items), &state.hidden);
            }
        }
        (menu, state.revision)
    }
}

fn replace_run(menu: &mut MainMenu, prefix: &str, items: Vec<MenuItem>) -> bool {
    let ours =
        |item: &MenuItem| matches!(item, MenuItem::Action { id, .. } if id.starts_with(prefix));
    let Some((shown, start)) = menu
        .menus
        .iter_mut()
        .find_map(|menu| Some((menu.items.iter().position(ours)?, menu)))
        .map(|(start, menu)| (&mut menu.items, start))
    else {
        return false;
    };
    let end = start + shown[start..].iter().take_while(|item| ours(item)).count();
    if shown[start..end] == items[..] {
        return false;
    }
    shown.splice(start..end, items);
    true
}

// AppKit drops a hidden item's key equivalent too; leaving it out of the snapshot does that on every backend.
fn visible(items: Vec<MenuItem>, hidden: &BTreeSet<String>) -> Vec<MenuItem> {
    let kept = items.into_iter().filter_map(|item| match item {
        MenuItem::Action { ref id, .. } if hidden.contains(id) => None,
        MenuItem::Submenu {
            id: Some(ref id), ..
        } if hidden.contains(id) => None,
        MenuItem::Submenu {
            id,
            label,
            enabled,
            items,
            icon,
        } => Some(MenuItem::Submenu {
            id,
            label,
            enabled,
            items: visible(items, hidden),
            icon,
        }),
        MenuItem::Palette { items } => Some(MenuItem::Palette {
            items: visible(items, hidden),
        }),
        item => Some(item),
    });
    let mut shown: Vec<MenuItem> = Vec::new();
    for item in kept {
        let after_separator = shown.last().is_none_or(|last| *last == MenuItem::Separator);
        if !(item == MenuItem::Separator && after_separator) {
            shown.push(item);
        }
    }
    if shown.last() == Some(&MenuItem::Separator) {
        shown.pop();
    }
    shown
}

fn update_item(menu: &mut MainMenu, id: &str, f: &dyn Fn(&mut MenuItem)) -> bool {
    menu.menus
        .iter_mut()
        .any(|m| update_menu_items(&mut m.items, id, f))
}

fn update_menu_items(items: &mut [MenuItem], id: &str, f: &dyn Fn(&mut MenuItem)) -> bool {
    for item in items {
        let matched = match item {
            MenuItem::Action { id: item_id, .. } => item_id == id,
            MenuItem::Submenu { id: item_id, .. } => item_id.as_deref() == Some(id),
            _ => false,
        };
        if matched {
            f(item);
            return true;
        }
        if let MenuItem::Submenu {
            items: children, ..
        }
        | MenuItem::Palette { items: children } = item
            && update_menu_items(children, id, f)
        {
            return true;
        }
    }
    false
}

// A focused text field serves these Edit items before the app, as AppKit's responder chain does (docs/barrierkit/13-app.md#standard-menus).
const FIELD_EDITS: [(Action, &str); 6] = [
    (UNDO, "z"),
    (REDO, "y"),
    (CUT, "x"),
    (COPY, "c"),
    (PASTE, "v"),
    (SELECT_ALL, "a"),
];

pub(crate) fn field_edit_key(id: &str) -> Option<&'static str> {
    FIELD_EDITS
        .into_iter()
        .find_map(|(action, key)| (action.id == id).then_some(key))
}

pub(crate) fn edits_text(modifiers: Modifiers, key: &Key) -> bool {
    let Key::Character(text) = key else {
        return false;
    };
    let command = modifiers.contains(Modifiers::CONTROL)
        && !modifiers.intersects(Modifiers::ALT | Modifiers::META);
    command
        && FIELD_EDITS
            .iter()
            .any(|(_, letter)| text.eq_ignore_ascii_case(letter))
}

pub fn find_menu_shortcut(menu: &MainMenu, modifiers: Modifiers, key: &Key) -> Option<String> {
    menu.menus
        .iter()
        .find_map(|m| find_shortcut_in_items(&m.items, modifiers, key))
}

fn find_shortcut_in_items(items: &[MenuItem], modifiers: Modifiers, key: &Key) -> Option<String> {
    items.iter().find_map(|item| match item {
        MenuItem::Action {
            id,
            shortcut: Some(shortcut),
            enabled: true,
            ..
        } if shortcut_matches(shortcut, modifiers, key) => Some(id.clone()),
        MenuItem::Submenu {
            items: children, ..
        }
        | MenuItem::Palette { items: children } => find_shortcut_in_items(children, modifiers, key),
        _ => None,
    })
}

pub fn use_menu_update<T>(id: &'static str, value: T, apply: fn(&mut MenuItem, &T)) {
    if let Some(handle) = use_hook(try_consume_root_context::<MenuHandle>) {
        handle.update(id, |item| apply(item, &value));
    }
}

pub fn use_menu_enabled(id: &'static str, enabled: bool) {
    use_menu_update(id, enabled, |item, enabled| {
        if let MenuItem::Action { enabled: shown, .. } | MenuItem::Submenu { enabled: shown, .. } =
            item
        {
            *shown = *enabled;
        }
    });
}

/// Hides a menu item while `hidden`; a separator it leaves doubled or at an edge goes with it.
pub fn use_menu_hidden(id: &'static str, hidden: bool) {
    if let Some(handle) = use_hook(try_consume_root_context::<MenuHandle>) {
        handle.set_hidden(id, hidden);
    }
}

pub fn use_menu_label(id: &'static str, label: impl Into<Cow<'static, str>>) {
    use_menu_update(id, label.into(), |item, label| {
        if let MenuItem::Action { label: shown, .. } | MenuItem::Submenu { label: shown, .. } = item
        {
            *shown = label.clone();
        }
    });
}

pub fn use_menu_checked(id: &'static str, checked: bool) {
    use_menu_update(id, checked, |item, checked| {
        if let MenuItem::Action { check, .. } = item {
            *check = CheckState::Checkbox(*checked);
        }
    });
}

pub fn use_submenu_items(id: &'static str, items: Vec<MenuItem>) {
    use_menu_update(id, items, |item, items| {
        if let MenuItem::Submenu { items: shown, .. } = item {
            *shown = items.clone();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_items_take_their_dangling_separators() {
        let hidden = BTreeSet::from(["split".to_owned(), "panel".to_owned()]);
        let items = vec![
            MenuItem::action("status", "Status Bar"),
            MenuItem::Separator,
            MenuItem::action("split", "Split View"),
            MenuItem::submenu("Panel", vec![MenuItem::action("copy", "Copy")]).with_id("panel"),
            MenuItem::Separator,
            MenuItem::action("options", "View Options"),
        ];
        assert_eq!(
            visible(items, &hidden),
            vec![
                MenuItem::action("status", "Status Bar"),
                MenuItem::Separator,
                MenuItem::action("options", "View Options"),
            ]
        );
    }

    #[test]
    fn replace_items_swaps_the_run_with_the_prefix_and_keeps_what_surrounds_it() {
        let view = |items| MainMenu::new(vec![Menu::new("View", items)]);
        let mut menu = view(vec![
            MenuItem::action("search", "Search"),
            MenuItem::Separator,
            MenuItem::action("pane:", ""),
            MenuItem::Separator,
            MenuItem::action("full-screen", "Enter Full Screen"),
        ]);
        let panes = |ids: &[&'static str]| -> Vec<MenuItem> {
            ids.iter()
                .map(|id| MenuItem::action(format!("pane:{id}"), *id))
                .collect()
        };
        let around = |panes: Vec<MenuItem>| {
            let mut items = vec![MenuItem::action("search", "Search"), MenuItem::Separator];
            items.extend(panes);
            items.extend([
                MenuItem::Separator,
                MenuItem::action("full-screen", "Enter Full Screen"),
            ]);
            view(items)
        };
        assert!(replace_run(&mut menu, "pane:", panes(&["a", "b", "c"])));
        assert_eq!(menu, around(panes(&["a", "b", "c"])));
        assert!(!replace_run(&mut menu, "pane:", panes(&["a", "b", "c"])));
        assert!(replace_run(&mut menu, "pane:", panes(&["b"])));
        assert_eq!(menu, around(panes(&["b"])));
        assert!(!replace_run(&mut menu, "other:", panes(&["a"])));
    }
}
