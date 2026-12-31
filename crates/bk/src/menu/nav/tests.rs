use super::*;

#[test]
fn arrows_skip_rows_that_take_no_selection_and_wrap_around() {
    let items = [
        MenuItem::header("Recent"),
        MenuItem::action("a", "A"),
        MenuItem::Separator,
        MenuItem::action("b", "B").with_enabled(false),
        MenuItem::action("c", "C"),
    ];
    assert_eq!(next_selectable(&items, None, 1), Some(1));
    assert_eq!(next_selectable(&items, None, -1), Some(4));
    assert_eq!(next_selectable(&items, Some(1), 1), Some(4));
    assert_eq!(next_selectable(&items, Some(4), 1), Some(1));
    assert_eq!(next_selectable(&items, Some(1), -1), Some(4));
    assert_eq!(next_selectable(&items[..1], None, 1), None);
    assert_eq!(next_selectable(&[], None, 1), None);
}

#[test]
fn typed_letters_find_a_row_by_the_start_of_its_title() {
    let items = [
        MenuItem::header("Edición"),
        MenuItem::action("edit", "Editar").with_enabled(false),
        MenuItem::action("empty", "Vaciar"),
        MenuItem::action("open", "Órdenes nuevas"),
        MenuItem::submenu("Ordenar por", vec![MenuItem::action("name", "Nombre")]),
    ];
    let mut typed = TypeSelect::default();
    assert!(!typed.typing());
    assert_eq!(typed.find("o", &items), Some(3));
    assert_eq!(typed.find("rdena", &items), Some(4));
    assert!(typed.typing());
    assert_eq!(typed.find("z", &items), None);
    typed.last = Instant::now().checked_sub(TYPE_SELECT_PAUSE);
    assert_eq!(typed.find("e", &items), None);
    assert_eq!(typed.find("e", &[]), None);
}
