use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

use zbus::zvariant::OwnedValue;

use crate::lock;
use crate::main_menu::{MainMenu, MenuHandle};
use crate::menu::{CheckState, MenuIcon, MenuItem, shortcut_keys};
use crate::platform::linux::dbusmenu::{IdMap, check_state, dbusmenu_label, owned};

pub type LayoutItem = (i32, HashMap<String, OwnedValue>, Vec<OwnedValue>);

pub type DbusMenuLayout = (u32, LayoutItem);

pub(crate) type Properties = (i32, HashMap<String, OwnedValue>);

pub(crate) type RemovedProperties = (i32, Vec<String>);

pub(crate) struct RegisteredMenu {
    pub(crate) handle: MenuHandle,
    pub(crate) last_layout: Mutex<Option<LayoutSnapshot>>,
}

impl RegisteredMenu {
    pub(crate) fn new(handle: MenuHandle) -> Arc<Self> {
        Arc::new(Self {
            handle,
            last_layout: Mutex::new(None),
        })
    }

    pub(crate) fn layout(&self) -> MutexGuard<'_, Option<LayoutSnapshot>> {
        lock(&self.last_layout)
    }
}

#[derive(Clone, Debug)]
pub(crate) struct LayoutSnapshot {
    pub(crate) revision: u32,
    pub(crate) nodes: HashMap<i32, LayoutNode>,
}

#[derive(Clone, Debug)]
pub(crate) struct LayoutNode {
    pub(crate) properties: HashMap<String, OwnedValue>,
    pub(crate) children: Vec<i32>,
    pub(crate) action_id: Option<String>,
}

pub(crate) fn build_layout(menu: &MainMenu, id_map: &mut IdMap, revision: u32) -> LayoutSnapshot {
    let mut snapshot = LayoutSnapshot {
        revision,
        nodes: HashMap::new(),
    };
    let mut root_children = Vec::new();
    for m in &menu.menus {
        let key = format!("menu:{}", m.title);
        if m.title.is_empty() {
            root_children.extend(layout_items(&m.items, &key, id_map, &mut snapshot));
            continue;
        }
        let id = id_map.get(&key);
        let children = layout_items(&m.items, &key, id_map, &mut snapshot);
        snapshot
            .nodes
            .insert(id, submenu_node(&m.title, true, children));
        root_children.push(id);
    }
    snapshot.nodes.insert(
        0,
        LayoutNode {
            properties: HashMap::from([("children-display".to_string(), owned("submenu"))]),
            children: root_children,
            action_id: None,
        },
    );
    snapshot
}

// What dbusmenu cannot say travels in `x-bk-*` properties for the kit's own menu bar; KDE and GNOME ignore them
// (docs/barrierkit/13-app.md, "Menu bar on Linux").
fn icon_properties(icon: Option<&MenuIcon>, properties: &mut HashMap<String, OwnedValue>) {
    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";
    let (key, value) = match icon {
        Some(MenuIcon::System(symbol)) => ("x-bk-symbol", owned(symbol.name())),
        Some(MenuIcon::Svg(svg)) => ("x-bk-svg", owned(svg.to_string())),
        Some(MenuIcon::Swatch(color)) => {
            let [r, g, b, a] = color.to_rgba8();
            (
                "x-bk-color",
                owned(format!("#{r:02x}{g:02x}{b:02x}{a:02x}")),
            )
        }
        Some(MenuIcon::Image(bytes)) if bytes.starts_with(PNG) => {
            ("icon-data", owned(bytes.to_vec()))
        }
        Some(MenuIcon::Image(bytes)) => ("x-bk-image", owned(bytes.to_vec())),
        _ => return,
    };
    properties.insert(key.to_string(), value);
}

fn submenu_node(label: &str, enabled: bool, children: Vec<i32>) -> LayoutNode {
    let properties = HashMap::from([
        ("label".to_string(), owned(dbusmenu_label(label))),
        ("enabled".to_string(), owned(enabled)),
        ("children-display".to_string(), owned("submenu")),
    ]);
    LayoutNode {
        properties,
        children,
        action_id: None,
    }
}

fn layout_items(
    items: &[MenuItem],
    parent_key: &str,
    id_map: &mut IdMap,
    snapshot: &mut LayoutSnapshot,
) -> Vec<i32> {
    let mut ids = Vec::new();
    for (index, item) in items.iter().enumerate() {
        ids.extend(layout_item(item, parent_key, index, id_map, snapshot));
    }
    ids
}

fn layout_item(
    item: &MenuItem,
    parent_key: &str,
    index: usize,
    id_map: &mut IdMap,
    snapshot: &mut LayoutSnapshot,
) -> Option<i32> {
    let (id, node) = match item {
        MenuItem::Search { .. } => return None,
        MenuItem::Separator => (
            id_map.get(format!("separator:{parent_key}:{index}")),
            LayoutNode {
                properties: HashMap::from([("type".to_string(), owned("separator"))]),
                children: Vec::new(),
                action_id: None,
            },
        ),
        MenuItem::Action {
            id: action_id,
            label,
            shortcut,
            enabled,
            check,
            icon,
            badge,
            alternate,
        } => {
            let mut properties = HashMap::from([
                ("label".to_string(), owned(dbusmenu_label(label))),
                ("enabled".to_string(), owned(*enabled)),
            ]);
            icon_properties(icon.as_ref(), &mut properties);
            if let Some(badge) = badge {
                properties.insert("x-bk-badge".to_string(), owned(badge.to_string()));
            }
            // An Option alternate follows its primary, hidden; the kit's bar swaps them while the modifier is held.
            if *alternate {
                properties.insert("x-bk-alternate".to_string(), owned(true));
                properties.insert("visible".to_string(), owned(false));
            }
            if *check == CheckState::Minimized {
                properties.insert("x-bk-minimized".to_string(), owned(true));
            }
            let keys = shortcut.as_deref().map(shortcut_keys).unwrap_or_default();
            if !keys.is_empty() {
                properties.insert("shortcut".to_string(), owned(vec![keys]));
            }
            let (toggle_type, toggle_state) = check_state(check);
            if let Some(toggle_type) = toggle_type {
                properties.insert("toggle-type".to_string(), owned(toggle_type));
                properties.insert("toggle-state".to_string(), owned(toggle_state));
            }
            (
                unique_id(id_map, snapshot, action_id),
                LayoutNode {
                    properties,
                    children: Vec::new(),
                    action_id: enabled.then(|| action_id.clone()),
                },
            )
        }
        MenuItem::Submenu {
            id,
            label,
            enabled,
            items,
            icon,
        } => {
            let key = id
                .clone()
                .unwrap_or_else(|| format!("submenu:{parent_key}/{label}"));
            let children = layout_items(items, &key, id_map, snapshot);
            let mut node = submenu_node(label, *enabled, children);
            icon_properties(icon.as_ref(), &mut node.properties);
            (unique_id(id_map, snapshot, &key), node)
        }
        MenuItem::Header {
            label,
            icon,
            detail,
        } => {
            let mut properties = HashMap::from([
                ("label".to_string(), owned(dbusmenu_label(label))),
                ("enabled".to_string(), owned(false)),
                ("x-bk-kind".to_string(), owned("header")),
            ]);
            icon_properties(icon.as_ref(), &mut properties);
            if let Some(detail) = detail {
                properties.insert("x-bk-detail".to_string(), owned(detail.to_string()));
            }
            (
                id_map.get(format!("header:{parent_key}:{index}")),
                LayoutNode {
                    properties,
                    children: Vec::new(),
                    action_id: None,
                },
            )
        }
        // The swatches keep their own ids, so a click on one is the same Event as before.
        MenuItem::Palette { items } => {
            let key = format!("{parent_key}:palette{index}");
            let children = layout_items(items, &key, id_map, snapshot);
            let mut node = submenu_node("", true, children);
            node.properties
                .insert("x-bk-kind".to_string(), owned("palette"));
            (id_map.get(key), node)
        }
    };
    snapshot.nodes.insert(id, node);
    Some(id)
}

// dbusmenu ids name one item each; an action listed twice gets a second, stable id.
fn unique_id(id_map: &mut IdMap, snapshot: &LayoutSnapshot, key: &str) -> i32 {
    let mut id = id_map.get(key);
    let mut copy = 1;
    while snapshot.nodes.contains_key(&id) {
        id = id_map.get(format!("{key}#{copy}"));
        copy += 1;
    }
    id
}

pub(crate) fn diff_layout(registered: &RegisteredMenu, new: LayoutSnapshot) -> Update {
    let mut guard = registered.layout();
    let old = guard.replace(new);
    let new = guard.as_ref().expect("snapshot just stored");
    let Some(old) = old.filter(|old| {
        old.nodes.len() == new.nodes.len()
            && old.nodes.iter().all(|(id, node)| {
                new.nodes
                    .get(id)
                    .is_some_and(|n| n.children == node.children)
            })
    }) else {
        return Update::Layout;
    };
    let updated: Vec<Properties> = new
        .nodes
        .iter()
        .filter(|(id, node)| old.nodes[*id].properties != node.properties)
        .map(|(id, node)| (*id, node.properties.clone()))
        .collect();
    let removed = new
        .nodes
        .iter()
        .filter_map(|(id, node)| {
            let gone: Vec<String> = old.nodes[id]
                .properties
                .keys()
                .filter(|key| !node.properties.contains_key(*key))
                .cloned()
                .collect();
            (!gone.is_empty()).then_some((*id, gone))
        })
        .collect();
    if updated.is_empty() {
        Update::None
    } else {
        Update::Properties(updated, removed)
    }
}

pub(crate) enum Update {
    None,
    Layout,
    Properties(Vec<Properties>, Vec<RemovedProperties>),
}

pub(crate) fn action_id_for_numeric(
    registered: &RegisteredMenu,
    numeric_id: i32,
) -> Option<String> {
    registered
        .layout()
        .as_ref()
        .and_then(|snapshot| snapshot.nodes.get(&numeric_id))
        .and_then(|node| node.action_id.clone())
}

/// The menu bar an app shows with no window open, as Finder's: the actions in `enabled` are on, every other action
/// is greyed; nothing is removed.
pub(crate) fn windowless(mut menu: MainMenu, enabled: &[String]) -> MainMenu {
    fn grey(items: &mut [MenuItem], enabled: &[String]) {
        for item in items {
            match item {
                MenuItem::Action {
                    id, enabled: on, ..
                } => *on = enabled.contains(id),
                MenuItem::Submenu { items, .. } | MenuItem::Palette { items } => {
                    grey(items, enabled)
                }
                _ => {}
            }
        }
    }
    for menu in &mut menu.menus {
        grey(&mut menu.items, enabled);
    }
    menu
}

#[cfg(test)]
mod windowless_tests {
    use super::*;
    use crate::main_menu::{MainMenu, Menu};

    #[test]
    fn a_windowless_menu_turns_on_the_listed_actions_greys_the_rest_and_keeps_them_all() {
        let menu = MainMenu::new(vec![
            Menu::new(
                "File",
                vec![
                    MenuItem::action("new-window", "New Window"),
                    MenuItem::action("close", "Close"),
                ],
            ),
            Menu::new(
                "Go",
                vec![MenuItem::submenu(
                    "Places",
                    vec![
                        MenuItem::action("home", "Home"),
                        MenuItem::action("back", "Back").with_enabled(false),
                    ],
                )],
            ),
        ]);
        fn enabled(items: &[MenuItem], id: &str) -> Option<bool> {
            items.iter().find_map(|item| match item {
                MenuItem::Action {
                    id: own, enabled, ..
                } if own == id => Some(*enabled),
                MenuItem::Submenu { items, .. } => enabled(items, id),
                _ => None,
            })
        }
        let enabled =
            |menu: &MainMenu, id: &str| menu.menus.iter().find_map(|menu| enabled(&menu.items, id));
        let shown = windowless(menu, &["new-window".into(), "back".into()]);
        assert_eq!(enabled(&shown, "new-window"), Some(true));
        assert_eq!(enabled(&shown, "close"), Some(false));
        assert_eq!(enabled(&shown, "home"), Some(false));
        assert_eq!(enabled(&shown, "back"), Some(true));
    }
}

#[cfg(test)]
mod export_tests {
    use super::*;
    use crate::main_menu::Menu;
    use crate::symbol::Symbol;
    use ctdesign::Rgba;

    #[test]
    fn the_layout_carries_icons_headers_palettes_badges_and_alternates_for_the_kits_bar() {
        let png = b"\x89PNG\r\n\x1a\nrest".to_vec();
        let red = Rgba::rgb8(255, 59, 48);
        let menu = MainMenu::new(vec![Menu::new(
            "File",
            vec![
                MenuItem::Header {
                    label: "Share".into(),
                    icon: Some(MenuIcon::System(Symbol::Clock)),
                    detail: Some("2 items".into()),
                },
                MenuItem::action("home", "Home")
                    .with_icon(MenuIcon::System(Symbol::Clock))
                    .with_shortcut("Shift+Ctrl+H")
                    .with_badge("3"),
                MenuItem::action("home-alone", "Home Alone").with_alternate(true),
                MenuItem::action("custom", "Custom").with_icon(MenuIcon::svg("<svg/>")),
                MenuItem::action("photo", "Photo").with_icon(MenuIcon::Image(png.clone().into())),
                MenuItem::action("window", "Window").with_check(CheckState::Minimized),
                MenuItem::palette(vec![
                    MenuItem::action("tag-red", "Red").with_icon(MenuIcon::Swatch(red)),
                ]),
            ],
        )]);
        let snapshot = build_layout(&menu, &mut IdMap::default(), 1);
        let node = |label: &str| {
            snapshot
                .nodes
                .values()
                .find(|node| node.properties.get("label") == Some(&owned(label.to_string())))
                .unwrap_or_else(|| panic!("no item {label}"))
        };
        let property = |label: &str, key: &str| node(label).properties.get(key).cloned();
        assert_eq!(property("Share", "x-bk-kind"), Some(owned("header")));
        assert_eq!(property("Share", "x-bk-detail"), Some(owned("2 items")));
        assert_eq!(property("Share", "x-bk-symbol"), Some(owned("Clock")));
        assert_eq!(property("Share", "enabled"), Some(owned(false)));
        assert_eq!(property("Home", "x-bk-symbol"), Some(owned("Clock")));
        assert_eq!(property("Home", "x-bk-badge"), Some(owned("3")));
        assert!(property("Home", "shortcut").is_some());
        assert_eq!(property("Home Alone", "x-bk-alternate"), Some(owned(true)));
        assert_eq!(property("Home Alone", "visible"), Some(owned(false)));
        assert_eq!(property("Custom", "x-bk-svg"), Some(owned("<svg/>")));
        assert_eq!(property("Photo", "icon-data"), Some(owned(png)));
        assert_eq!(property("Window", "x-bk-minimized"), Some(owned(true)));
        let palette = snapshot
            .nodes
            .values()
            .find(|node| node.properties.get("x-bk-kind") == Some(&owned("palette")))
            .expect("a palette node");
        assert_eq!(palette.children.len(), 1);
        assert_eq!(property("Red", "x-bk-color"), Some(owned("#ff3b30ff")));
        assert_eq!(node("Red").action_id.as_deref(), Some("tag-red"));
        assert_eq!(Symbol::from_name(Symbol::Clock.name()), Some(Symbol::Clock));
    }
}

#[cfg(test)]
mod diff_tests {
    use super::*;
    use crate::main_menu::Menu;

    #[test]
    fn a_new_snapshot_sends_its_changed_properties_or_the_whole_layout_when_rows_move() {
        let menu = |items: Vec<MenuItem>| MainMenu::new(vec![Menu::new("File", items)]);
        let one = |label: &'static str, alternate| {
            menu(vec![MenuItem::action("a", label).with_alternate(alternate)])
        };
        let registered = RegisteredMenu::new(MenuHandle::new(one("A", false), None));
        let mut ids = IdMap::default();
        let mut diff = |menu: MainMenu| diff_layout(&registered, build_layout(&menu, &mut ids, 1));
        assert!(matches!(diff(one("A", false)), Update::Layout));
        assert!(matches!(diff(one("A", false)), Update::None));
        assert!(
            matches!(diff(one("B", false)), Update::Properties(changed, gone) if changed.len() == 1 && gone.is_empty())
        );
        assert!(matches!(diff(one("B", true)), Update::Properties(_, gone) if gone.is_empty()));
        assert!(
            matches!(diff(one("B", false)), Update::Properties(_, gone) if gone.len() == 1 && gone[0].1.len() == 2 && gone[0].1.contains(&"visible".to_string()))
        );
        let two = menu(vec![MenuItem::action("a", "B"), MenuItem::action("b", "C")]);
        assert!(matches!(diff(two), Update::Layout));
    }
}
