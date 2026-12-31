use super::*;

#[test]
fn only_what_changed_in_a_menu_is_written_to_appkit() {
    let bar = |undo: &'static str, paste: bool| {
        entries(&[
            MenuItem::submenu(
                "Edit",
                vec![
                    MenuItem::action("undo", undo),
                    MenuItem::action("paste", "Paste").with_enabled(paste),
                ],
            ),
            MenuItem::submenu("View", vec![MenuItem::action("zoom", "Zoom")]),
        ])
    };
    let places =
        |new: &[Entry], old: &[Entry]| stale(new, old).map(|(index, ..)| index).collect::<Vec<_>>();
    let (before, after) = (bar("Undo", false), bar("Undo", true));
    assert!(places(&before, &bar("Undo", false)).is_empty());
    assert_eq!(places(&after, &before), [0]);
    assert_eq!(places(&after, &[]), [0, 1]);
    let (Entry::Submenu { items: new, .. }, Entry::Submenu { items: old, .. }) =
        (&after[0], &before[0])
    else {
        panic!("Edit is a submenu");
    };
    assert_eq!(places(new, old), [1]);
}

#[test]
fn a_palette_becomes_a_row_of_swatches_and_drops_an_item_without_one() {
    let red = Rgba::rgb8(255, 0, 0);
    let items = [MenuItem::palette(vec![
        MenuItem::action("tag-dot:0", "Rojo").with_icon(MenuIcon::Swatch(red)),
        MenuItem::action("plain", "Plain"),
    ])];
    let swatch = Swatch {
        id: "tag-dot:0".into(),
        title: "Rojo".into(),
        fill: red,
        enabled: true,
    };
    assert_eq!(
        entries(&items),
        [Entry::Palette {
            swatches: vec![swatch]
        }]
    );
}
