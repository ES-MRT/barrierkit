use super::*;

fn ids(toolbar: &[ToolbarContent]) -> Vec<String> {
    toolbar
        .iter()
        .map(|content| match content {
            ToolbarContent::Item(item) => item.id.unwrap_or("fixed").to_string(),
            ToolbarContent::Spacer(spacer) if spacer.flexible => FLEXIBLE_SPACE.to_string(),
            ToolbarContent::Spacer(_) => SPACE.to_string(),
        })
        .collect()
}

fn declared() -> Vec<ToolbarContent> {
    let item = |id: Option<&'static str>, shown: bool| {
        let item =
            ToolbarItem::new(ToolbarItemPlacement::PrimaryAction, rect()).shows_by_default(shown);
        ToolbarContent::from(match id {
            Some(id) => item.id(id),
            None => item,
        })
    };
    vec![
        item(Some("back"), true),
        item(None, true),
        item(Some("view"), true),
        item(Some("new-folder"), false),
        item(Some("search"), true),
    ]
}

// A window with a customizable bar, or a plain one, that is active once shown.
fn shown(customizable: bool) -> freya_testing::TestingRunner {
    let options = crate::platform::WindowOptions::new("Fotos", "fotos");
    let (controls, timers) = WindowControls::detached(&options);
    let (ping, _) = crate::platform::calloop::ping::make_ping().expect("a ping");
    let popups = Popups {
        queue: Rc::default(),
        ping,
        next_id: Rc::default(),
        last_serial: Rc::default(),
        owner: crate::platform::ObjectId::null(),
        current: None,
        placed: Rc::default(),
        scroll_shift: Rc::default(),
        glass_luma: State::create_global(None),
    };
    let bar = move || {
        let bar = crate::titlebar::Titlebar::new().title("Fotos");
        match customizable {
            true => {
                ["back", "view", "search"]
                    .into_iter()
                    .fold(bar.toolbar_id("fotos"), |bar, id| {
                        let view = rect().width(Size::px(40.0)).height(Size::px(30.0));
                        let view = view.a11y_focusable(true);
                        bar.toolbar(
                            ToolbarItem::new(ToolbarItemPlacement::PrimaryAction, view)
                                .id(id)
                                .label(id),
                        )
                    })
            }
            false => bar,
        }
    };
    let (mut window, ()) = freya_testing::TestingRunner::new(
        bar,
        torin::prelude::Size2D::new(600.0, 400.0),
        move |runner| {
            runner.provide_root_context(move || timers);
            runner.provide_root_context(move || controls);
            runner.provide_root_context(move || popups);
        },
        1.0,
    );
    settle(&mut window);
    window
}

fn settle(window: &mut freya_testing::TestingRunner) {
    for _ in 0..4 {
        window.sync_and_update();
    }
}

fn host(window: &freya_testing::TestingRunner) -> ToolbarHost {
    window
        .run_in(toolbar_host)
        .expect("the window's customizable bar")
}

#[test]
fn customize_toolbar_does_nothing_once_a_window_without_a_customizable_bar_is_active() {
    let customizable = shown(true);
    assert!(ACTIVE_TOOLBAR.get() == Some(host(&customizable).customizing));
    let _plain = shown(false);
    run_customization_palette();
    assert!(!*host(&customizable).customizing.peek());
}

#[test]
fn a_drag_cut_short_by_escape_or_by_closing_the_palette_changes_nothing_later() {
    let whole = ["back", "view", "search"];
    let mut window = shown(true);
    let host = host(&window);
    window.run_in(run_customization_palette);
    settle(&mut window);
    let entry = host.slots.peek()[0].expect("the first entry's place");
    let at = f64::from(entry.0 + entry.1) / 2.0;
    window.press_cursor((at, 26.0));
    window.move_cursor((at, 300.0));
    window.press_key(Key::Named(NamedKey::Escape));
    settle(&mut window);
    window.release_cursor((at, 300.0));
    settle(&mut window);
    assert_eq!(window.run_in(|| host.arranged()), whole);
    assert!(*host.customizing.peek());
    window.press_cursor((at, 26.0));
    window.move_cursor((at, 300.0));
    window.press_key(Key::Named(NamedKey::Enter));
    settle(&mut window);
    assert!(!*host.customizing.peek());
    window.run_in(run_customization_palette);
    settle(&mut window);
    window.release_cursor((at, 300.0));
    settle(&mut window);
    assert_eq!(window.run_in(|| host.arranged()), whole);
}

#[test]
fn the_keyboard_adds_moves_and_removes_items_while_the_palette_is_open() {
    let mut window = shown(true);
    let host = host(&window);
    window.run_in(run_customization_palette);
    settle(&mut window);
    let mut after = |modifiers: Modifiers, key: Key| {
        window.send_event(freya_core::integration::PlatformEvent::Keyboard {
            name: freya_core::integration::KeyboardEventName::KeyDown,
            key,
            code: Code::Unidentified,
            modifiers,
        });
        settle(&mut window);
        window.run_in(|| host.arranged()).join(" ")
    };
    let plain = Modifiers::empty();
    let named = Key::Named;
    let space = || Key::Character(" ".into());
    assert_eq!(after(plain, named(NamedKey::ArrowUp)), "back view search");
    assert_eq!(after(plain, named(NamedKey::Tab)), "back view search");
    assert_eq!(
        after(Modifiers::ALT, named(NamedKey::ArrowRight)),
        "view back search"
    );
    assert_eq!(after(plain, named(NamedKey::Backspace)), "view search");
    assert_eq!(after(plain, named(NamedKey::ArrowDown)), "view search");
    assert_eq!(after(plain, space()), "view search back");
    assert_eq!(after(plain, space()), "view search");
    assert_eq!(after(plain, named(NamedKey::End)), "view search");
    assert_eq!(after(plain, space()), "back view search");
    assert!(*host.customizing.peek());
    after(plain, named(NamedKey::Escape));
    assert!(!*host.customizing.peek());
}

#[test]
fn an_assistive_press_on_a_cell_adds_its_item_or_removes_it() {
    let window = shown(true);
    let host = host(&window);
    let take = |offer| {
        window.run_in(|| host.take(offer));
        window.run_in(|| host.arranged()).join(" ")
    };
    assert_eq!(take(Dragged::Palette("view")), "back search");
    assert_eq!(take(Dragged::Palette("view")), "back search view");
    assert_eq!(take(Dragged::Palette(SPACE)), "back search view space");
    assert_eq!(take(Dragged::DefaultSet), "back view search");
}

#[test]
fn an_items_menu_starts_with_remove_item_above_the_bars_menu() {
    let menu = item_menu(ToolbarDisplayMode::IconOnly);
    assert!(matches!(&menu[0], MenuItem::Action { id, .. } if id == REMOVE_ITEM));
    assert_eq!(menu[1], MenuItem::Separator);
    assert_eq!(menu[2..], display_menu(ToolbarDisplayMode::IconOnly)[..]);
}

#[test]
fn the_default_set_leaves_out_items_that_do_not_show_by_default() {
    assert_eq!(
        ids(&configured(&declared(), None)),
        ["back", "fixed", "view", "search"]
    );
    assert_eq!(default_ids(&declared()), ["back", "view", "search"]);
}

#[test]
fn an_arrangement_keeps_fixed_items_first_then_the_users_order() {
    let arranged = ["search", "space", "new-folder", "gone", "back"].map(String::from);
    assert_eq!(
        ids(&configured(&declared(), Some(&arranged))),
        ["fixed", "search", "space", "new-folder", "back"]
    );
}

#[test]
fn the_palette_keeps_finders_size_under_the_bar_past_a_narrow_window() {
    for (width, left) in [(1100.0, 15.5), (700.0, -184.5), (1400.0, 165.5)] {
        assert_eq!(palette_origin(width, 52.0), (left, 52.0));
        let spec = palette_spec(width, 52.0, 419.4);
        assert_eq!(spec.size, (1069, 420));
        assert!(!spec.grab && spec.sheet);
        // xdg_positioner: the anchor's top middle, the palette centred below it.
        let (x, y, w, _) = spec.anchor_rect;
        assert_eq!(
            (x as f32 + w as f32 / 2.0 - 1069.0 / 2.0, y as f32),
            (left, 52.0)
        );
    }
}

#[test]
fn palette_rows_break_as_finders() {
    // Finder's palette at macOS 27.2: View 160 wide, Search 120, the rest 100, in 953 with 4 between.
    let mut widths = [100.0; 21];
    widths[3] = 160.0;
    widths[13] = 120.0;
    assert_eq!(palette_rows(&widths, 953.0, 4.0), [0..8, 8..17, 17..21]);
    assert_eq!(palette_rows(&[300.0, 300.0], 200.0, 4.0), [0..1, 1..2]);
    assert!(palette_rows(&[], 953.0, 4.0).is_empty());
}

#[test]
fn a_drop_lands_after_each_entry_whose_middle_is_left_of_the_pointer() {
    let slots = [(0.0, 40.0), (50.0, 90.0), (100.0, 140.0)];
    assert_eq!(drop_index(&slots, -5.0), 0);
    assert_eq!(drop_index(&slots, 21.0), 1);
    assert_eq!(drop_index(&slots, 69.0), 1);
    assert_eq!(drop_index(&slots, 71.0), 2);
    assert_eq!(drop_index(&slots, 500.0), 3);
    assert_eq!(drop_index(&[], 10.0), 0);
    let overflowed = (f32::INFINITY, f32::INFINITY);
    assert_eq!(drop_index(&[(0.0, 40.0), overflowed], 500.0), 1);
}

#[test]
fn drags_insert_move_remove_and_restore_as_finders_palette() {
    let items = ["a", "b", "c"].map(String::from);
    let defaults = ["d", SPACE, "e"].map(String::from);
    let drop = |dragged, at| dropped(&items, &defaults, dragged, at);
    assert_eq!(drop(Dragged::Palette("x"), Some(1)), ["a", "x", "b", "c"]);
    assert_eq!(drop(Dragged::Palette("x"), Some(9)), ["a", "b", "c", "x"]);
    assert_eq!(drop(Dragged::Palette("x"), None), items);
    assert_eq!(
        drop(Dragged::Palette(SPACE), Some(0)),
        [SPACE, "a", "b", "c"]
    );
    assert_eq!(drop(Dragged::Bar(0), Some(2)), ["b", "c", "a"]);
    assert_eq!(drop(Dragged::Bar(2), Some(0)), ["c", "a", "b"]);
    assert_eq!(drop(Dragged::Bar(1), Some(1)), items);
    assert_eq!(drop(Dragged::Bar(1), None), ["a", "c"]);
    assert_eq!(drop(Dragged::Bar(7), None), items);
    assert_eq!(drop(Dragged::DefaultSet, Some(3)), defaults);
    assert_eq!(drop(Dragged::DefaultSet, None), items);
}
