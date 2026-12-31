use super::*;

mod windowless {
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

mod export {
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

mod diff {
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
