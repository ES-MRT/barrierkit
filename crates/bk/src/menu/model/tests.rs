use super::*;

#[test]
fn an_alternate_takes_its_primarys_row_only_while_option_is_held() {
    let items = vec![
        MenuItem::action("close", "Close Window"),
        MenuItem::action("close-all", "Close All").with_alternate(true),
        MenuItem::Separator,
        MenuItem::action("info", "Get Info"),
        MenuItem::action("inspector", "Show Inspector").with_alternate(true),
    ];
    assert_eq!(
        with_alternates(&items, false),
        [items[0].clone(), items[2].clone(), items[3].clone()]
    );
    assert_eq!(
        with_alternates(&items, true),
        [items[1].clone(), items[2].clone(), items[4].clone()]
    );
    let m = ctdesign::MENU_LIGHT;
    let rows: f32 = with_alternates(&items, false)
        .iter()
        .map(|item| item.height(m))
        .sum();
    assert_eq!(
        crate::menu::MenuView::preferred_size(&items, m).1,
        (rows + 2.0 * m.padding).ceil()
    );
}

#[test]
fn a_menu_is_as_wide_as_its_widest_title_plus_its_widest_submenu_arrow_as_appkits_columns() {
    let m = ctdesign::MenuPalette {
        min_width: 0.0,
        ..ctdesign::MENU_LIGHT
    };
    let long = "Show All Windows of This App";
    let items = vec![
        MenuItem::submenu("Options", vec![MenuItem::action("keep", "Keep")]),
        MenuItem::action("all", long),
    ];
    let arrow = crate::menu::trailing_width(&items[0], m);
    let width = m.padding * 2.0
        + crate::menu::row_text_inset(&items, m)
        + crate::menu::measure_text(long, m.font_size)
        + m.item_padding_x
        + arrow;
    assert!(arrow > 0.0);
    assert_eq!(
        crate::menu::MenuView::preferred_size(&items, m).0,
        width.ceil()
    );
}
