use std::time::Duration;

use freya_testing::TestingRunner;
use torin::prelude::Size2D;

use freya_engine::prelude::{Color as SkColor, SkImage, raster_n32_premul};

use super::*;
use crate::prelude::*;

fn long_sidebar() -> impl IntoElement {
    Sidebar::new().children((0..40).map(|row| SidebarItem::new(format!("Row {row}"))))
}

#[test]
fn the_scroller_of_a_sidebar_lies_on_its_edge_not_on_its_rows() {
    let size = Size2D::new(240.0, 200.0);
    let (mut window, _) = TestingRunner::new(long_sidebar, size, |_| {}, 1.0);
    window.sync_and_update();
    window.scroll((100.0, 100.0), (0.0, -40.0));
    window.poll_n(Duration::from_millis(5), 20);
    let style: ScrollViewStyle = window.run_in(|| resolve(&Theme::tengen()));
    let right = window.find(|node, _| {
        let area = node.layout().area;
        (area.width() == style.thumb_width && area.height() >= style.min_thumb_length)
            .then(|| area.max_x())
    });
    assert_eq!(right, Some(size.width - style.inset));
}

#[test]
fn a_row_is_24_32_or_40_high_by_the_sidebar_icon_size() {
    use ctappearance::SidebarIconSize::{Large, Medium, Small};
    let (mut window, _) = TestingRunner::new(long_sidebar, Size2D::new(240.0, 200.0), |_| {}, 1.0);
    window.sync_and_update();
    let heights = window.run_in(|| {
        [Small, Medium, Large].map(|sidebar_icon_size| {
            let mut appearance = theme::resolved();
            appearance.sidebar_icon_size = sidebar_icon_size;
            SidebarItemStyle::tengen().accessible(&appearance).height
        })
    });
    assert_eq!(heights, [24.0, 32.0, 40.0]);
}

thread_local! {
    static ICON_SIZE: Cell<ctappearance::SidebarIconSize> = const { Cell::new(ctappearance::SidebarIconSize::Medium) };
}

fn icons() -> impl IntoElement {
    crate::theme::use_appearance(|appearance| appearance.sidebar_icon_size = ICON_SIZE.get());
    Sidebar::new()
        .child(SidebarItem::new("Symbol").symbol(Symbol::Folder))
        .child(SidebarItem::new("Tile").symbol_tile(Symbol::Folder, Rgba::rgba8(0, 0, 0, 1.0)))
        .child(SidebarItem::new("Image").image(crate::prelude::Image::rgba(1, 1, vec![255; 4])))
}

#[test]
fn labels_after_a_symbol_a_tile_and_an_image_start_together_at_42_46_or_48() {
    use ctappearance::SidebarIconSize::{Large, Medium, Small};
    for (icon_size, start) in [(Small, 42.0), (Medium, 46.0), (Large, 48.0)] {
        ICON_SIZE.set(icon_size);
        let (mut window, _) = TestingRunner::new(icons, Size2D::new(240.0, 200.0), |_| {}, 1.0);
        window.sync_and_update();
        let starts = window.find_many(|node, element| {
            freya_core::prelude::Label::try_downcast(element)
                .map(|label| (label.text.to_string(), node.layout().area.min_x()))
        });
        let expected = ["Symbol", "Tile", "Image"].map(|label| (label.to_owned(), start));
        assert_eq!(starts, expected, "{icon_size:?}");
    }
}

fn badged() -> impl IntoElement {
    SidebarItem::new("Inbox").badge("12")
}

fn badge_ink(activated: bool) -> Option<freya_core::prelude::Color> {
    let (controls, timers) = WindowControls::detached(&WindowOptions::new("Mail", "mail"));
    let mut status = controls.status;
    let (mut window, ()) = TestingRunner::new(
        badged,
        Size2D::new(240.0, 100.0),
        move |runner| {
            runner.provide_root_context(move || timers);
            runner.provide_root_context(move || controls);
        },
        1.0,
    );
    window.run_in(|| status.write().activated = activated);
    window.sync_and_update();
    window.find(|_, element| {
        freya_core::prelude::Label::try_downcast(element)
            .filter(|label| label.text == "12")
            .and_then(|label| match label.text_style_data.color {
                Some(Fill::Color(ink)) => Some(ink),
                _ => None,
            })
    })
}

#[test]
fn a_badge_fades_with_its_row_in_an_inactive_window() {
    let (active, inactive) = (
        badge_ink(true).expect("ink"),
        badge_ink(false).expect("ink"),
    );
    assert!(inactive.a() < active.a(), "{active:?} {inactive:?}");
}

#[test]
fn a_row_with_a_title_view_takes_its_height_and_the_padding_of_a_subtitle() {
    let app = || {
        Sidebar::new().child(
            SidebarItem::new("Printer")
                .title(|| rect().height(Size::px(41.0)).child(Text::new("Printer"))),
        )
    };
    let (mut window, _) = TestingRunner::new(app, Size2D::new(240.0, 200.0), |_| {}, 1.0);
    window.sync_and_update();
    let row = window.find(|node, element| {
        (element.accessibility().builder.role() == AccessibilityRole::ListItem)
            .then(|| node.layout().area.height())
    });
    assert_eq!(row, Some(41.0 + 2.0 * SIDEBAR.item_subtitle_padding_y));
}

#[test]
fn a_row_selected_out_of_sight_scrolls_into_view() {
    let app = || {
        let page = use_state(|| 30);
        Sidebar::new()
            .children((0..40).map(|row| SidebarItem::new(format!("Row {row}")).tag(page, row)))
    };
    let size = Size2D::new(240.0, 200.0);
    let (mut window, _) = TestingRunner::new(app, size, |_| {}, 1.0);
    window.sync_and_update();
    window.poll_n(Duration::from_millis(5), 20);
    let selected = window.find(|node, element| {
        freya_core::prelude::Label::try_downcast(element)
            .filter(|label| label.text == "Row 30")
            .map(|_| node.layout().area)
    });
    let selected = selected.expect("row 30");
    assert!(selected.min_y() >= 0.0 && selected.max_y() <= size.height);
}

#[test]
fn a_pinned_search_field_stays_mounted_when_the_rows_get_their_fade() {
    use crate::elements::tests::Counted;
    let sidebar = || Sidebar::new().searchable(rect().child(Counted));
    let size = Size2D::new(240.0, 200.0);
    let (mut window, _) = TestingRunner::new(sidebar, size, |_| {}, 1.0);
    window.sync_and_update();
    window.poll_n(Duration::from_millis(5), 10);
    assert_eq!(Counted::take(), 1);
}

#[test]
fn a_pinned_search_field_is_larger_than_one_in_the_content_and_clears_the_rows() {
    let searchable = || {
        let query = use_state(String::new);
        Sidebar::new()
            .searchable(SearchField::new(query, "Search"))
            .child(SearchField::new(query, "Search"))
    };
    let size = Size2D::new(240.0, 200.0);
    let (mut window, _) = TestingRunner::new(searchable, size, |_| {}, 1.0);
    window.sync_and_update();
    window.poll_n(Duration::from_millis(5), 10);
    let field = |height: f32| {
        let area = window.find(|node, _| {
            let area = node.layout().area;
            (area.height() == height && area.width() > 100.0).then_some(area)
        });
        area.unwrap_or_else(|| panic!("no field {height} high"))
    };
    let pinned = field(ctdesign::SEARCH_FIELD.sidebar.height);
    let row = field(ctdesign::TEXT_FIELD.height);
    let style: SidebarStyle = window.run_in(|| resolve(&Theme::tengen()));
    assert_eq!(row.min_y() - pinned.max_y(), style.search_gap);
    let rows_fade_at_its_foot = window.find(|node, _| {
        let area = node.layout().area;
        (area.min_y() == pinned.max_y() - SIDEBAR_SEARCH_EDGE.ramp && area.max_y() == size.height)
            .then_some(())
    });
    assert!(rows_fade_at_its_foot.is_some());
}

#[test]
fn rows_behind_a_pinned_search_field_fade_beside_it_and_blur_through_it() {
    let searchable = || {
        let query = use_state(String::new);
        let row = rect().width(Size::fill()).height(Size::px(900.0));
        Sidebar::new()
            .searchable(SearchField::new(query, "").style(|style| SearchFieldStyle {
                background: StateValue::new(ShapeStyle::Clear),
                ..style
            }))
            .child(row.background(SkColor::BLUE))
    };
    let size = Size2D::new(240.0, 200.0);
    let (mut window, _) = TestingRunner::new(searchable, size, |_| {}, 1.0);
    window.sync_and_update();
    window.scroll((100.0, 100.0), (0.0, -300.0));
    window.poll_n(Duration::from_millis(5), 80);
    let height = ctdesign::SEARCH_FIELD.sidebar.height;
    let field = window.find(|node, _| {
        let area = node.layout().area;
        (area.height() == height && area.width() > 100.0).then_some(area)
    });
    let field = field.expect("the pinned field");
    let picture = SkImage::from_encoded(window.render()).unwrap();
    let mut surface = raster_n32_premul((240, 200)).unwrap();
    surface.canvas().draw_image(&picture, (0, 0), None);
    let picture = surface.image_snapshot();
    let pixels = picture.peek_pixels().unwrap();
    let (corner, middle) = (SIDEBAR.padding_x as i32, field.center().x as i32);
    // How far a pixel is from the sidebar's own gray, in blue over red.
    let blue = |x: i32, above_foot: f32| {
        let color = pixels.get_color((x, (field.max_y() - above_foot) as i32));
        i32::from(color.b()) - i32::from(color.r())
    };
    assert!(blue(corner, -2.0) > 240);
    assert!((60..200).contains(&blue(corner, SIDEBAR_SEARCH_EDGE.ramp / 2.0)));
    assert!(blue(corner, SIDEBAR_SEARCH_EDGE.ramp + 2.0) < 10);
    assert!((20..200).contains(&blue(middle, 3.0)));
    assert!(blue(middle, 3.0) > blue(middle, height - 3.0));
}

#[test]
fn a_tile_symbol_lies_a_whole_pixel_in_from_each_edge_at_every_scale() {
    for scale in [1.0, 1.25, 1.5, 2.0] {
        for size in [20.0, 20.0 * 11.0 / 13.0, 20.0 * 15.0 / 13.0] {
            let (side, symbol) = whole_pixels(size, size * 0.8, scale);
            let inset = (side - symbol) * scale / 2.0;
            assert!((side * scale).fract().abs() < 1e-3, "{scale} {size}");
            assert!((inset - inset.round()).abs() < 1e-3, "{scale} {size}");
        }
    }
}

mod drop {
    use std::cell::RefCell;
    use std::path::PathBuf;

    use freya_core::integration::{FileEventName, PlatformEvent};
    use freya_testing::TestingRunner;
    use torin::prelude::{CursorPoint, Size2D};

    use super::*;

    thread_local! {
        static DROPPED: RefCell<Vec<PathBuf>> = const { RefCell::new(Vec::new()) };
    }

    fn row() -> impl IntoElement {
        SidebarItem::new("Fotos").drop_destination(|paths: Vec<PathBuf>| {
            DROPPED.with(|dropped| dropped.borrow_mut().extend(paths))
        })
    }

    fn file(window: &mut TestingRunner, name: FileEventName, y: f64, paths: &[&str]) {
        window.send_event(PlatformEvent::File {
            name,
            cursor: CursorPoint::new(40.0, y),
            file_paths: paths.iter().map(PathBuf::from).collect(),
        });
        window.sync_and_update();
    }

    fn dropped() -> Vec<PathBuf> {
        DROPPED.with(|dropped| dropped.borrow().clone())
    }

    #[test]
    fn files_dropped_on_a_sidebar_row_reach_it_when_the_drag_ends() {
        let (mut window, _) = TestingRunner::new(row, Size2D::new(240.0, 100.0), |_| {}, 1.0);
        window.sync_and_update();
        file(&mut window, FileEventName::FileHover, 10.0, &[]);
        file(&mut window, FileEventName::FileDrop, 10.0, &["/tmp/a.txt"]);
        file(&mut window, FileEventName::FileDrop, 10.0, &["/tmp/b.txt"]);
        assert!(dropped().is_empty());
        file(&mut window, FileEventName::FileHoverCancelled, 10.0, &[]);
        assert_eq!(
            dropped(),
            vec![PathBuf::from("/tmp/a.txt"), PathBuf::from("/tmp/b.txt")]
        );
    }

    thread_local! {
        static INSERTED: RefCell<Vec<(usize, Vec<PathBuf>)>> = const { RefCell::new(Vec::new()) };
    }

    fn section() -> impl IntoElement {
        SidebarSection::new("Favoritos")
            .on_insert(|inserted: (usize, Vec<PathBuf>)| {
                INSERTED.with(|kept| kept.borrow_mut().push(inserted))
            })
            .child(row())
            .child(SidebarItem::new("Música"))
    }

    fn tall_section() -> impl IntoElement {
        let tall = |style| SidebarItemStyle {
            height: 50.0,
            ..style
        };
        SidebarSection::new("Favoritos")
            .on_insert(|_: (usize, Vec<PathBuf>)| {})
            .child(SidebarItem::new("Uno").style(tall))
            .child(SidebarItem::new("Dos").style(tall))
    }

    #[test]
    fn the_insertion_line_lies_on_the_gap_of_rows_with_their_own_height() {
        let (mut window, _) =
            TestingRunner::new(tall_section, Size2D::new(240.0, 200.0), |_| {}, 1.0);
        window.sync_and_update();
        let (top, _) = rows(&mut window);
        file(&mut window, FileEventName::FileHover, top + 50.0, &[]);
        window.sync_and_update();
        let line = window.find(|node, _| {
            let area = node.layout().area;
            (area.height() == SIDEBAR_INSERTION_LINE).then(|| area.center().y)
        });
        assert_eq!(line, Some(top as f32 + 50.0));
    }

    // The window y of the first row's top and of a row's height, as the section lays them out.
    fn rows(window: &mut TestingRunner) -> (f64, f64) {
        window.run_in(|| {
            let header = resolve::<SidebarSectionStyle>(&Theme::tengen()).height;
            let row = resolve::<SidebarItemStyle>(&Theme::tengen()).height;
            (f64::from(header), f64::from(row))
        })
    }

    #[test]
    fn a_drop_near_a_gap_lands_between_the_rows_and_one_on_a_row_lands_in_it() {
        assert_eq!(insertion_index(28.0, 0.0, 28.0, 2), Some(1));
        assert_eq!(insertion_index(-5.0, 0.0, 28.0, 2), Some(0));
        assert_eq!(insertion_index(60.0, 0.0, 28.0, 2), Some(2));
        assert_eq!(insertion_index(14.0, 0.0, 28.0, 2), None);
        assert_eq!(insertion_index(120.0, 0.0, 28.0, 2), None);
    }

    #[test]
    fn files_dropped_between_favorites_reach_the_section_with_their_place() {
        let (mut window, _) = TestingRunner::new(section, Size2D::new(240.0, 200.0), |_| {}, 1.0);
        window.sync_and_update();
        let (top, height) = rows(&mut window);
        let between = top + height;
        file(&mut window, FileEventName::FileHover, between, &[]);
        file(
            &mut window,
            FileEventName::FileDrop,
            between,
            &["/tmp/Fotos"],
        );
        file(&mut window, FileEventName::FileHoverCancelled, between, &[]);
        let inserted = INSERTED.with(|kept| kept.borrow().clone());
        assert_eq!(inserted, vec![(1, vec![PathBuf::from("/tmp/Fotos")])]);
        assert!(dropped().is_empty());
    }

    #[test]
    fn files_dropped_under_the_last_favorite_join_the_end() {
        let (mut window, _) = TestingRunner::new(section, Size2D::new(240.0, 200.0), |_| {}, 1.0);
        window.sync_and_update();
        let (top, height) = rows(&mut window);
        let under = top + 2.2 * height;
        file(&mut window, FileEventName::FileHover, under, &[]);
        file(&mut window, FileEventName::FileDrop, under, &["/tmp/Fotos"]);
        file(&mut window, FileEventName::FileHoverCancelled, under, &[]);
        let inserted = INSERTED.with(|kept| kept.borrow().clone());
        assert_eq!(inserted, vec![(2, vec![PathBuf::from("/tmp/Fotos")])]);
    }

    #[test]
    fn files_dropped_on_the_middle_of_a_favorite_go_into_it_not_between() {
        let (mut window, _) = TestingRunner::new(section, Size2D::new(240.0, 200.0), |_| {}, 1.0);
        window.sync_and_update();
        let (top, height) = rows(&mut window);
        let middle = top + height / 2.0;
        file(&mut window, FileEventName::FileHover, middle, &[]);
        file(
            &mut window,
            FileEventName::FileDrop,
            middle,
            &["/tmp/a.txt"],
        );
        file(&mut window, FileEventName::FileHoverCancelled, middle, &[]);
        assert_eq!(dropped(), vec![PathBuf::from("/tmp/a.txt")]);
        assert!(INSERTED.with(|kept| kept.borrow().is_empty()));
    }

    #[test]
    fn a_drop_beside_a_sidebar_row_does_not_reach_it() {
        let (mut window, _) = TestingRunner::new(row, Size2D::new(240.0, 100.0), |_| {}, 1.0);
        window.sync_and_update();
        file(&mut window, FileEventName::FileHover, 80.0, &[]);
        file(&mut window, FileEventName::FileDrop, 80.0, &["/tmp/a.txt"]);
        file(&mut window, FileEventName::FileHoverCancelled, 80.0, &[]);
        assert!(dropped().is_empty());
    }
}

mod row {
    use freya_testing::TestingRunner;
    use torin::prelude::Size2D;

    use super::*;

    thread_local! {
        static CHOSEN: Cell<&'static str> = const { Cell::new("") };
        static DRAWN: Cell<usize> = const { Cell::new(0) };
        static FOLDED: Cell<bool> = const { Cell::new(false) };
        static DISABLED: Cell<bool> = const { Cell::new(false) };
    }

    #[derive(PartialEq)]
    struct Stop;

    impl Component for Stop {
        fn render(&self) -> impl IntoElement {
            use_interaction()
                .attach(rect(), true)
                .a11y_alt("Stop")
                .width(Size::px(40.0))
                .height(Size::px(20.0))
        }
    }

    // Two sections of two rows, with two stops of the keyboard after them.
    fn window() -> TestingRunner {
        let app = || {
            let selection = use_state(|| "Fotos");
            CHOSEN.set(*selection.read());
            let open = use_state(|| !FOLDED.get());
            let row = |name: &'static str| {
                SidebarItem::new(name).tag(selection, name).title(move || {
                    DRAWN.set(DRAWN.get() + 1);
                    label().text(name)
                })
            };
            let sidebar = Sidebar::new()
                .child(
                    SidebarSection::new("Places")
                        .child(row("Fotos"))
                        .child(row("Notas")),
                )
                .child(
                    SidebarSection::new("Tags")
                        .is_expanded(open)
                        .child(row("Rojo"))
                        .child(row("Azul")),
                );
            rect()
                .expanded()
                .direction(Direction::Horizontal)
                .child(rect().width(Size::px(200.0)).child(sidebar))
                .child(Stop)
                .child(Stop)
                .disabled(DISABLED.get())
        };
        let (mut window, ()) = TestingRunner::new(app, Size2D::new(400.0, 400.0), |_| {}, 1.0);
        settle(&mut window);
        window
    }

    fn settle(window: &mut TestingRunner) {
        for _ in 0..4 {
            window.sync_and_update();
        }
    }

    fn press(window: &mut TestingRunner, key: NamedKey) {
        window.press_key(Key::Named(key));
        settle(window);
    }

    fn click(window: &mut TestingRunner, name: &str) {
        let at = window
            .find(|node, element| {
                (element.accessibility().builder.label() == Some(name))
                    .then(|| node.layout().area.center())
            })
            .expect("the row");
        window.click_cursor((f64::from(at.x), f64::from(at.y)));
        settle(window);
    }

    #[test]
    fn arrows_home_and_end_select_another_row_across_the_sections() {
        let mut window = window();
        click(&mut window, "Notas");
        assert_eq!(CHOSEN.get(), "Notas");
        for (key, chosen) in [
            (NamedKey::ArrowDown, "Rojo"),
            (NamedKey::ArrowUp, "Notas"),
            (NamedKey::End, "Azul"),
            (NamedKey::ArrowDown, "Azul"),
            (NamedKey::Home, "Fotos"),
            (NamedKey::ArrowUp, "Fotos"),
        ] {
            press(&mut window, key);
            assert_eq!(CHOSEN.get(), chosen, "{key:?}");
        }
    }

    #[test]
    fn a_folded_sections_rows_take_no_key() {
        FOLDED.set(true);
        let mut window = window();
        click(&mut window, "Fotos");
        press(&mut window, NamedKey::End);
        assert_eq!(CHOSEN.get(), "Notas");
    }

    #[test]
    fn a_disabled_sidebar_keeps_its_selection() {
        DISABLED.set(true);
        let mut window = window();
        click(&mut window, "Notas");
        assert_eq!(CHOSEN.get(), "Fotos");
    }

    #[test]
    fn the_focus_moving_outside_the_sidebar_draws_no_row_again() {
        let mut window = window();
        let stops = window.find_many(|node, element| {
            (element.accessibility().builder.label() == Some("Stop"))
                .then(|| node.layout().area.center())
        });
        let mut drawn = |at: usize| {
            DRAWN.set(0);
            window.click_cursor((f64::from(stops[at].x), f64::from(stops[at].y)));
            settle(&mut window);
            DRAWN.get()
        };
        drawn(0);
        assert_eq!((drawn(1), drawn(0)), (0, 0));
    }
}
