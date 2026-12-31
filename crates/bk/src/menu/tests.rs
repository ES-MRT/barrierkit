use freya_core::integration::{KeyboardEventName, PlatformEvent};
use freya_testing::TestingRunner;
use torin::prelude::Size2D;

use super::*;

fn top_of_row_50(reveal: Option<usize>) -> Option<f32> {
    let rows = (0..60)
        .map(|row| MenuItem::action(format!("row{row}"), format!("Row {row}")))
        .collect();
    let menu = AppComponent::new(MenuView::new(rows, |_| {}, || {}).reveal(reveal));
    let (mut popup, ()) = TestingRunner::new(menu, Size2D::new(240.0, 300.0), |_| {}, 1.0);
    popup.sync_and_update();
    popup.sync_and_update();
    popup.find(|node, element| {
        Label::try_downcast(element)
            .filter(|label| label.text == "Row 50")
            .map(|_| node.layout().area.min_y())
    })
}

#[test]
fn leaving_a_scroll_arrow_and_coming_back_keeps_one_scroll_running() {
    let rows = (0..60)
        .map(|row| MenuItem::action(format!("row{row}"), format!("Row {row}")))
        .collect();
    let menu = AppComponent::new(MenuView::new(rows, |_| {}, || {}));
    let (timers, queue) = Timers::for_tests();
    let size = Size2D::new(240.0, 300.0);
    let (mut popup, _) = TestingRunner::new(
        menu,
        size,
        move |runner| runner.provide_root_context(move || timers),
        1.0,
    );
    popup.sync_and_update();
    for y in [290.0, 150.0, 290.0] {
        popup.move_cursor((120.0, y));
        popup.sync_and_update();
    }
    let pending: Vec<_> = queue.borrow_mut().drain(..).collect();
    pending.iter().for_each(|(_, tick)| tick());
    assert_eq!((pending.len(), queue.borrow().len()), (2, 1));
}

fn press(window: &mut TestingRunner, key: Key) -> accesskit::TreeUpdate {
    window.send_event(PlatformEvent::Keyboard {
        name: KeyboardEventName::KeyDown,
        key,
        code: Code::Unidentified,
        modifiers: Modifiers::empty(),
    });
    window.sync_and_update()
}

#[test]
fn an_assistive_app_reads_each_row_and_the_lit_one_and_presses_it() {
    thread_local!(static SHOWN: Cell<Option<State<bool>>> = const { Cell::new(None) });
    let long =
        "A title far longer than the widest menu, so that the row draws it cut in its middle";
    let chosen = Rc::new(RefCell::new(Vec::new()));
    let menu = {
        let chosen = chosen.clone();
        let rows = vec![
            MenuItem::header("Sort"),
            MenuItem::action("name", long).with_shortcut("ctrl+n"),
            MenuItem::Separator,
            MenuItem::action("size", "Size").with_check(CheckState::Radio(true)),
            MenuItem::action("date", "Date").with_enabled(false),
            MenuItem::submenu("Group", vec![MenuItem::action("kind", "Kind")]),
        ];
        AppComponent::new(MenuView::new(
            rows,
            move |id| chosen.borrow_mut().push(id),
            || {},
        ))
    };
    // An update names only what changed: shown in a second pass, the whole menu is in it.
    let app = move || {
        let shown = use_state(|| false);
        SHOWN.set(Some(shown));
        rect().maybe_child(shown.read().then(|| menu.clone()))
    };
    let (mut window, ()) = TestingRunner::new(app, Size2D::new(300.0, 300.0), |_| {}, 1.0);
    let mut shown = SHOWN.get().expect("the window rendered");
    window.run_in(|| shown.set(true));
    let mut update = window.sync_and_update();
    let menu = update
        .nodes
        .iter()
        .find(|(_, node)| node.role() == AccessibilityRole::Menu);
    update.tree = menu.map(|(id, _)| accesskit::TreeInfo::new(*id));
    crate::accessibility::resolve_marks(&mut update);
    let command = |label: &str| {
        let mut nodes = update.nodes.iter();
        let (id, node) = nodes
            .find(|(_, node)| node.label() == Some(label) && node.size_of_set().is_some())
            .expect("a node for the row");
        (*id, node.clone())
    };
    let (name, row) = command(long);
    assert_eq!(row.role(), AccessibilityRole::MenuItem);
    assert_eq!(
        (row.position_in_set(), row.size_of_set()),
        (Some(0), Some(4))
    );
    assert!(row.children().is_empty() && row.keyboard_shortcut().is_some());
    let (_, row) = command("Size");
    assert_eq!(row.role(), AccessibilityRole::MenuItemRadio);
    assert_eq!(row.toggled(), Some(accesskit::Toggled::True));
    let (_, row) = command("Date");
    assert!(row.is_disabled() && !row.supports_action(AccessibilityAction::Click));
    let (_, row) = command("Group");
    assert_eq!(row.has_popup(), Some(accesskit::HasPopup::Menu));
    assert_eq!(
        (row.position_in_set(), row.is_expanded()),
        (Some(3), Some(false))
    );

    let update = press(&mut window, Key::Named(NamedKey::ArrowDown));
    let (_, focused) = update
        .nodes
        .iter()
        .find(|(id, _)| *id == update.focus)
        .expect("the menu has the focus");
    assert_eq!(focused.role(), AccessibilityRole::Menu);
    assert_eq!(focused.active_descendant(), Some(name));

    window.send_accessibility_action(accesskit::ActionRequest {
        action: AccessibilityAction::Click,
        target_tree: accesskit::TreeId::ROOT,
        target_node: name,
        data: None,
    });
    window.sync_and_update();
    assert_eq!(*chosen.borrow(), ["name"]);
}

#[test]
fn a_letter_lights_a_row_and_space_chooses_it_only_after_a_pause() {
    let chosen = Rc::new(RefCell::new(Vec::new()));
    let mirror = chosen.clone();
    let rows = vec![
        MenuItem::action("copy", "Copy"),
        MenuItem::action("paste", "Paste"),
        MenuItem::action("plain", "Paste Plain"),
    ];
    let menu = MenuView::new(rows, move |id| mirror.borrow_mut().push(id), || {});
    let (mut window, ()) = TestingRunner::new(
        AppComponent::new(menu),
        Size2D::new(300.0, 300.0),
        |_| {},
        1.0,
    );
    for letter in "paste p".chars() {
        press(&mut window, Key::Character(letter.to_string()));
    }
    assert!(chosen.borrow().is_empty());
    press(&mut window, Key::Named(NamedKey::Enter));
    assert_eq!(*chosen.borrow(), ["plain"]);
}

#[test]
fn a_menu_taller_than_its_popup_opens_at_the_row_to_reveal() {
    assert!(top_of_row_50(None).is_some_and(|top| top > 300.0));
    assert!(top_of_row_50(Some(50)).is_some_and(|top| (0.0..300.0).contains(&top)));
}
