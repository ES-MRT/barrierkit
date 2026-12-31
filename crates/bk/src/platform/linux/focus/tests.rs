use std::cell::Cell;

use freya_core::integration::AppComponent;
use freya_core::prelude::IntoElement;

use super::*;
use crate::menu::{MenuItem, MenuView};
use crate::platform::app::tests::instance::instance;

thread_local!(static CHOSEN: Cell<bool> = const { Cell::new(false) });

#[test]
fn the_menu_key_chooses_nothing_from_an_open_menu() {
    let menu = || {
        let rows = vec![MenuItem::action("trash", "Move to Trash")];
        AppComponent::new(MenuView::new(rows, |_| CHOSEN.set(true), || {})).into_element()
    };
    let mut app = instance(menu, (240, 40), 1.0);
    assert_eq!(app.focused_role(), Role::Menu);
    assert!(!app.open_focused_menu());
    app.settle();
    assert!(!CHOSEN.get());
}
