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
