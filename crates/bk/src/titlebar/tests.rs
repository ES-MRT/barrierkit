use super::*;

// Finder's View control, Group, Share, Edit Tags, Action and Keka at sidebar 222 (https://github.com/ES-MRT/fushi/blob/main/docs/finder-behavior/micro-animations.md §1, §5).
const ITEMS: [f32; 6] = [162.0, 49.0, 36.0, 38.0, 37.0, 51.0];
const VIEW_POPUP: f32 = 47.0;
const GAP: f32 = 6.0;
const BUTTON: f32 = 38.0 + GAP;

fn measured(title: f32, collapsed: bool, (own, shown): (f32, f32)) -> Measured {
    Measured {
        title,
        hidden: 0,
        collapsed,
        spread: ITEMS[0] - VIEW_POPUP,
        collapsible: true,
        search: (own, shown, TOOLBAR_SEARCH_OPEN_WIDTH - own),
        squeezed: 0.0,
    }
}

// The title of a window `width` wide: it starts at 307 and the field ends 7 before the edge.
fn title_of(width: f32, fitted: Fitted, shown: f32) -> f32 {
    let visible = ITEMS.len() - fitted.hidden;
    let items: f32 = (0..visible)
        .map(|index| match (index, fitted.collapsed) {
            (0, true) => VIEW_POPUP,
            _ => ITEMS[index],
        })
        .map(|item| item + GAP)
        .sum();
    let button = if fitted.hidden > 0 { BUTTON } else { 0.0 };
    width - 307.0 - 7.0 - GAP - shown - items - button - squeezed_room(fitted)
}

fn squeezed_room(fitted: Fitted) -> f32 {
    match ITEMS.len().checked_sub(fitted.hidden) {
        Some(index) if fitted.hidden > 0 && fitted.squeeze < 1.0 => {
            fitted.squeeze * (ITEMS[index] + GAP)
        }
        _ => 0.0,
    }
}

#[test]
fn a_leaving_item_keeps_the_room_the_opening_field_does_not_need_yet() {
    let fit = |title| {
        fit_bar(
            measured(title, true, (120.0, 120.0)),
            &ITEMS,
            6,
            BUTTON,
            GAP,
        )
    };
    let (just, almost) = (fit(TITLEBAR_TITLE_MIN_WIDTH - 1.0), fit(150.0));
    assert_eq!((just.hidden, almost.hidden), (1, 1));
    assert!(
        just.squeeze > almost.squeeze && almost.squeeze > 0.0,
        "{just:?} {almost:?}"
    );
    let closed = fit_bar(measured(150.0, true, (38.0, 38.0)), &ITEMS, 6, BUTTON, GAP);
    assert_eq!(closed.squeeze, 0.0);
    let open = (TOOLBAR_SEARCH_OPEN_WIDTH, TOOLBAR_SEARCH_OPEN_WIDTH);
    let settled = fit_bar(measured(150.0, true, open), &ITEMS, 6, BUTTON, GAP);
    assert_eq!((settled.hidden, settled.squeeze), (1, 0.0));
}

#[test]
fn closed_bar_keeps_the_expanded_form_while_the_title_has_its_reserve() {
    let fit = |title| fit_bar(measured(title, false, (38.0, 38.0)), &ITEMS, 6, BUTTON, GAP);
    assert!(!fit(252.0).collapsed);
    assert!(fit(251.0).collapsed);
}

#[test]
fn a_grown_field_also_keeps_the_circle_for_the_expanded_form() {
    let fit = |title| fit_bar(measured(title, false, (94.0, 94.0)), &ITEMS, 6, BUTTON, GAP);
    assert!(!fit(290.0).collapsed);
    assert!(fit(289.0).collapsed);
}

#[test]
fn a_field_that_collapses_the_view_holds_its_neighbours_still() {
    let fitted = fit_bar(
        measured(280.0, false, (101.0, 101.0)),
        &ITEMS,
        6,
        BUTTON,
        GAP,
    );
    assert!(fitted.collapsed);
    // Finder fills 224 at 1100 pt.
    assert!((200.0..=230.0).contains(&fitted.room.fill), "{fitted:?}");
}

#[test]
fn the_field_stays_open_from_finders_width() {
    let full = |width: f32| {
        let closed = Fitted {
            hidden: 0,
            collapsed: false,
            room: SearchRoom::default(),
            squeeze: 1.0,
        };
        fit_bar(
            measured(title_of(width, closed, 38.0), false, (38.0, 38.0)),
            &ITEMS,
            6,
            BUTTON,
            GAP,
        )
        .room
        .full
    };
    assert_eq!(full(1160.0), None);
    assert!(full(1200.0).is_some_and(|width| width >= TOOLBAR_SEARCH_MIN_WIDTH));
}

#[test]
fn an_item_that_leaves_a_glass_group_does_not_come_back_at_once() {
    let widths = [75.0, 47.0, 49.0, 34.5, 34.0, 38.0];
    let hidden = |title, hidden| {
        let measured = Measured {
            title,
            hidden,
            collapsed: true,
            spread: 113.0,
            collapsible: true,
            search: (242.0, 242.0, 0.0),
            squeezed: 0.0,
        };
        fit_bar(measured, &widths, 6, BUTTON, GAP).hidden
    };
    assert_eq!(hidden(158.0, 2), 3);
    assert_eq!(hidden(202.0, 3), 3);
}

#[test]
fn fit_settles_in_one_pass_at_every_width() {
    for width in 538..1400 {
        for own in [38.0, 94.0, 160.0, TOOLBAR_SEARCH_OPEN_WIDTH] {
            let mut fitted = Fitted {
                hidden: 0,
                collapsed: false,
                room: SearchRoom::default(),
                squeeze: 1.0,
            };
            let mut passes = Vec::new();
            for _ in 0..4 {
                let shown = own.max(fitted.room.fill);
                let title = title_of(width as f32, fitted, shown);
                let mut next = measured(title, fitted.collapsed, (own, shown));
                next.hidden = fitted.hidden;
                next.squeezed = squeezed_room(fitted);
                fitted = fit_bar(next, &ITEMS, 6, BUTTON, GAP);
                passes.push(fitted);
            }
            assert_eq!(
                passes[2], passes[3],
                "width {width}, field {own}: {passes:?}"
            );
        }
    }
}

mod bar_fill {
    use super::*;

    #[test]
    fn over_the_platforms_glass_the_bar_stays_clear_with_or_without_a_sidebar() {
        let fill = |beside_sidebar, glass_under| {
            bar_fill(false, false, false, beside_sidebar, glass_under)
        };
        assert_eq!(fill(true, true), BarFill::Clear);
        assert_eq!(fill(false, true), BarFill::Clear);
        assert_eq!(fill(true, false), BarFill::Clear);
        assert_eq!(fill(false, false), BarFill::Window);
    }
}

#[cfg(feature = "testing")]
mod title_drop {
    use std::cell::RefCell;
    use std::path::PathBuf;

    use freya_core::integration::{FileEventName, PlatformEvent};
    use freya_testing::TestingRunner;
    use torin::prelude::{CursorPoint, Size2D};

    use super::*;
    use crate::platform::WindowOptions;

    thread_local! {
        static DROPPED: RefCell<Vec<PathBuf>> = const { RefCell::new(Vec::new()) };
    }

    fn bar() -> impl IntoElement {
        Titlebar::new()
            .title("Fotos")
            .title_drop_destination(|paths: Vec<PathBuf>| {
                DROPPED.with(|kept| kept.borrow_mut().extend(paths))
            })
    }

    fn drop_at(x: f64, y: f64) -> Vec<PathBuf> {
        let (controls, timers) = WindowControls::detached(&WindowOptions::new("Fotos", "fotos"));
        let (mut window, ()) = TestingRunner::new(
            bar,
            Size2D::new(600.0, 120.0),
            move |runner| {
                runner.provide_root_context(move || timers);
                runner.provide_root_context(move || controls);
            },
            1.0,
        );
        window.sync_and_update();
        for (name, paths) in [
            (FileEventName::FileHover, vec![]),
            (FileEventName::FileDrop, vec![PathBuf::from("/tmp/a.txt")]),
            (FileEventName::FileHoverCancelled, vec![]),
        ] {
            window.send_event(PlatformEvent::File {
                name,
                cursor: CursorPoint::new(x, y),
                file_paths: paths,
            });
            window.sync_and_update();
        }
        DROPPED.with(|kept| kept.take())
    }

    #[test]
    fn files_dropped_on_the_title_reach_it_and_a_drop_elsewhere_does_not() {
        // The plain bar's title stands after the traffic lights, 85 points in.
        assert_eq!(drop_at(110.0, 20.0), vec![PathBuf::from("/tmp/a.txt")]);
        assert!(drop_at(20.0, 100.0).is_empty());
    }
}

#[cfg(feature = "testing")]
mod overflow {
    use freya_testing::TestingRunner;
    use torin::prelude::Size2D;

    use super::*;
    use crate::compact::{IconButton, ToolbarSearch};
    use crate::platform::WindowOptions;
    use crate::styles::ToolbarSearchStyle;
    use crate::symbol::Symbol;

    fn bar() -> impl IntoElement {
        let item = |view: Element, name: &'static str| {
            ToolbarItem::new(ToolbarItemPlacement::PrimaryAction, view)
                .menu_form(vec![MenuItem::action(name, name)], |_| {})
        };
        let button = |name| IconButton::new(Symbol::Tag, name).into_element();
        let form = |width| rect().width(Size::px(width)).into_element();
        let search =
            ToolbarSearch::new(use_state(String::new), "Search").style(|_| ToolbarSearchStyle {
                width: TOOLBAR_SEARCH_OPEN_WIDTH,
            });
        Titlebar::new()
            .title("Documents")
            .toolbar(item(form(162.0), "View").collapsed(form(47.0)))
            .toolbar(item(button("Share"), "Share"))
            .toolbar(item(button("Tags"), "Tags"))
            .toolbar(item(button("Action"), "Action"))
            .toolbar(ToolbarItem::new(
                ToolbarItemPlacement::PrimaryAction,
                search,
            ))
    }

    #[test]
    fn a_bar_that_starts_with_its_field_open_shows_the_items_that_fit_and_whole() {
        let shown = |width| {
            let options = WindowOptions::new("Documents", "documents");
            let (controls, timers) = WindowControls::detached(&options);
            let (mut window, ()) = TestingRunner::new(
                bar,
                Size2D::new(width, 120.0),
                move |runner| {
                    runner.provide_root_context(move || timers);
                    runner.provide_root_context(move || controls);
                },
                1.0,
            );
            for _ in 0..8 {
                window.sync_and_update();
            }
            window.find_many(|node, element| {
                let label = element.accessibility().builder.label().map(str::to_owned)?;
                ["Share", "Tags", "Action"]
                    .contains(&label.as_str())
                    .then(|| (label, node.layout().area.width()))
            })
        };
        let whole = |names: &[&str]| -> Vec<(String, f32)> {
            let width = TOOLGROUP.height as f32;
            names.iter().map(|name| (name.to_string(), width)).collect()
        };
        assert_eq!(shown(560.0), whole(&[]));
        assert_eq!(shown(680.0), whole(&["Share"]));
        assert_eq!(shown(800.0), whole(&["Share", "Tags", "Action"]));
    }
}

#[cfg(feature = "testing")]
mod sheet_shield {
    use freya_testing::TestingRunner;
    use torin::prelude::Size2D;

    use super::*;
    use crate::elements::tests::Counted;
    use crate::platform::WindowOptions;
    use crate::platform::backdrop::OpenSheets;

    fn bar() -> impl IntoElement {
        let open = try_consume_root_context::<OpenSheets>();
        use_side_effect(move || {
            if let Some(OpenSheets(mut open)) = open
                && *open.peek() == 0
            {
                open.set(1);
            }
        });
        Titlebar::new().title("Fotos").toolbar(ToolbarItem::new(
            ToolbarItemPlacement::PrimaryAction,
            Counted,
        ))
    }

    #[test]
    fn a_sheet_opening_keeps_the_toolbar_items_mounted() {
        let (controls, timers) = WindowControls::detached(&WindowOptions::new("Fotos", "fotos"));
        let (mut window, ()) = TestingRunner::new(
            bar,
            Size2D::new(600.0, 120.0),
            move |runner| {
                runner.provide_root_context(move || timers);
                runner.provide_root_context(move || controls);
                runner.provide_root_context(|| OpenSheets(State::create(0)));
            },
            1.0,
        );
        for _ in 0..4 {
            window.sync_and_update();
        }
        assert_eq!(Counted::take(), 1);
    }

    #[test]
    fn an_item_stays_mounted_when_another_comes_before_it() {
        fn bar() -> impl IntoElement {
            let mut more = use_state(|| false);
            use_side_effect(move || more.set_if_modified(true));
            let item = |view: Element| ToolbarItem::new(ToolbarItemPlacement::PrimaryAction, view);
            Titlebar::new()
                .toolbar(item(rect().into_element()))
                .map(more.read().then_some(()), |bar, ()| {
                    bar.toolbar(item(rect().into_element()))
                })
                .toolbar(item(Counted.into_element()))
        }
        let (controls, timers) = WindowControls::detached(&WindowOptions::new("Fotos", "fotos"));
        let (mut window, ()) = TestingRunner::new(
            bar,
            Size2D::new(600.0, 120.0),
            move |runner| {
                runner.provide_root_context(move || timers);
                runner.provide_root_context(move || controls);
            },
            1.0,
        );
        for _ in 0..4 {
            window.sync_and_update();
        }
        assert_eq!(Counted::take(), 1);
    }
}

#[cfg(feature = "testing")]
mod overlaid_bar {
    use std::any::Any;

    use freya_testing::TestingRunner;
    use torin::prelude::Size2D;

    use super::*;
    use crate::platform::backdrop::{Declared, Effect};
    use crate::platform::{WindowOptions, WindowStatus};

    #[test]
    fn the_revealed_full_screen_bar_paints_its_band_on_a_layer_of_its_own() {
        let (mut controls, timers) =
            WindowControls::detached(&WindowOptions::new("Fotos", "fotos"));
        controls.focus_overlay = true;
        let mut status = controls.status;
        let shown = *status.peek();
        status.set(WindowStatus {
            fullscreen: true,
            ..shown
        });
        let mut progress = controls.focus_bar_progress;
        progress.set(1.0);
        let overlaid = controls.clone();
        let (mut window, ()) = TestingRunner::new(
            move || {
                place_overlaid(
                    rect().height(Size::px(52.0)).into_element(),
                    52.0,
                    Some(&overlaid),
                    true,
                )
            },
            Size2D::new(600.0, 400.0),
            move |runner| {
                runner.provide_root_context(move || timers);
                runner.provide_root_context(move || controls.clone());
            },
            1.0,
        );
        window.sync_and_update();
        let band = window.find(|node, element| {
            (element as &dyn Any)
                .downcast_ref::<Declared>()
                .filter(|declared| matches!(declared.effect, Effect::Layer))
                .map(|_| node.layout().area)
                .filter(|area| area.width() > 0.0)
        });
        let band = band.expect("the band declares a layer");
        assert_eq!((band.width(), band.height()), (600.0, 52.0));
    }
}

#[cfg(feature = "testing")]
mod title_alignment {
    use freya_testing::TestingRunner;
    use torin::prelude::Size2D;

    use super::*;
    use crate::platform::WindowOptions;

    #[test]
    fn a_principal_item_is_centered_and_a_title_follows_the_theme_else_its_bar() {
        assert_eq!(
            title_alignment(true, Some(Alignment::Start), false),
            Alignment::Center
        );
        assert_eq!(
            title_alignment(false, Some(Alignment::Center), false),
            Alignment::Center
        );
        assert_eq!(title_alignment(false, None, true), Alignment::Center);
        assert_eq!(title_alignment(false, None, false), Alignment::Start);
    }

    // The bar's height and the x of an 80 by 17 view in it, in a 600 wide window.
    fn laid_out(bar: fn() -> Titlebar) -> (f32, f32) {
        let (controls, timers) = WindowControls::detached(&WindowOptions::new("Fotos", "fotos"));
        let height = controls.titlebar_height;
        let (mut window, ()) = TestingRunner::new(
            bar,
            Size2D::new(600.0, 120.0),
            move |runner| {
                runner.provide_root_context(move || timers);
                runner.provide_root_context(move || controls);
            },
            1.0,
        );
        for _ in 0..3 {
            window.sync_and_update();
        }
        let x = window.find(|node, _| {
            let area = node.layout().area;
            (area.width() == 80.0 && area.height() == 17.0).then_some(area.min_x())
        });
        (*height.peek(), x.unwrap_or(-1.0))
    }

    fn marker() -> Rect {
        rect().width(Size::px(80.0)).height(Size::px(17.0))
    }

    #[test]
    fn a_compact_bar_centers_its_principal_item_on_the_window() {
        let (height, x) = laid_out(|| {
            Titlebar::new()
                .toolbar_style(WindowToolbarStyle::UnifiedCompact)
                .toolbar(ToolbarItem::new(ToolbarItemPlacement::Principal, marker()))
        });
        assert_eq!((height, x), (40.0, 260.0));
    }

    #[test]
    fn a_bar_without_a_toolbar_is_appkits_titled_bar() {
        let (height, _) = laid_out(|| Titlebar::new().title("Fotos"));
        assert_eq!(height, ctdesign::TITLEBAR.thickness as f32);
    }
}

mod rollover {
    use freya_testing::TestingRunner;
    use torin::prelude::Size2D;

    use super::*;
    use crate::elements::tests::Counted;

    #[test]
    fn a_sidebar_bar_lights_up_under_the_pointer_only_over_a_view_that_scrolls() {
        let lit = |scrolls: bool| {
            let window = move || {
                use_hook(|| {
                    provide_root_context(crate::platform::backdrop::BackdropSupport(true));
                    provide_root_context(ScrollFrames(State::create(Vec::new())));
                });
                crate::theme::use_appearance(|config| config.reduce_transparency = false);
                let content = rect().width(Size::fill()).height(Size::px(2000.0));
                rect()
                    .expanded()
                    .child(Titlebar::new().title("Notes").with_sidebar(true).toolbar(
                        ToolbarItem::new(ToolbarItemPlacement::PrimaryAction, Counted),
                    ))
                    .child(match scrolls {
                        true => crate::scroll::ScrollView::new()
                            .expanded()
                            .child(content)
                            .into_element(),
                        false => content.into_element(),
                    })
            };
            let size = Size2D::new(600.0, 400.0);
            let (mut runner, ()) = TestingRunner::new(window, size, |_| {}, 1.0);
            runner.sync_and_update();
            Counted::take();
            runner.move_cursor((300.0, 20.0));
            runner.poll_n(Duration::from_millis(10), 40);
            assert_eq!(Counted::take(), 0, "the band mounts the bar again");
            runner
                .find(|node, element| {
                    let area = node.layout().area;
                    let opacity = Rect::try_downcast(element)?.effect.as_ref()?.opacity?;
                    (area.min_y() == 0.0 && area.width() == size.width).then_some(opacity)
                })
                .is_some()
        };
        assert!(lit(true));
        assert!(!lit(false));
    }
}

mod window {
    use freya_testing::TestingRunner;
    use torin::prelude::Size2D;

    use super::*;
    use crate::platform::{WindowOptions, WindowToolbarFullScreenVisibility};

    fn window(app: impl Fn() -> Titlebar + 'static, controls: &WindowControls) -> TestingRunner {
        let controls = controls.clone();
        let (_, timers) = WindowControls::detached(&WindowOptions::new("Fotos", "fotos"));
        let (mut window, ()) = TestingRunner::new(
            app,
            Size2D::new(600.0, 120.0),
            move |runner| {
                runner.provide_root_context(move || timers);
                runner.provide_root_context(move || controls);
            },
            1.0,
        );
        for _ in 0..3 {
            window.sync_and_update();
        }
        window
    }

    #[test]
    fn every_empty_part_of_a_bar_moves_the_window_and_its_items_do_not() {
        let item = || rect().width(Size::px(80.0)).height(Size::px(17.0));
        for (style, sidebar) in [
            (WindowToolbarStyle::Unified, true),
            (WindowToolbarStyle::Unified, false),
            (WindowToolbarStyle::UnifiedCompact, false),
            (WindowToolbarStyle::Expanded, false),
        ] {
            let bar = move || {
                let trailing = ToolbarItem::new(ToolbarItemPlacement::PrimaryAction, item());
                Titlebar::new()
                    .toolbar_style(style)
                    .with_sidebar(sidebar)
                    .title("Fotos")
                    .left(item())
                    .toolbar(trailing)
            };
            let (controls, _) = WindowControls::detached(&WindowOptions::new("Fotos", "fotos"));
            let mut window = window(bar, &controls);
            let items = window.find_many(|node, _| {
                let area = node.layout().area;
                (area.size == Size2D::new(80.0, 17.0)).then_some(area)
            });
            assert!(items.len() >= 2, "{style:?}: {items:?}");
            let mut moves = |x: f32, y: f32| {
                controls.asked_moves();
                window.click_cursor((f64::from(x), f64::from(y)));
                window.sync_and_update();
                controls.asked_moves()
            };
            for item in items {
                let (x, y) = (item.center().x, item.center().y);
                assert_eq!(moves(x, y), 0, "{style:?}: on an item");
                assert_eq!(moves(x, item.min_y() - 4.0), 1, "{style:?}: over an item");
                assert_eq!(moves(item.max_x() + 6.0, y), 1, "{style:?}: past an item");
            }
        }
    }

    #[test]
    fn a_bar_hidden_in_full_screen_comes_down_with_the_systems() {
        let options = WindowOptions::new("Fotos", "fotos")
            .window_toolbar_full_screen_visibility(WindowToolbarFullScreenVisibility::OnHover);
        let (controls, _) = WindowControls::detached(&options);
        let mut status = controls.status;
        status.set(WindowStatus {
            fullscreen: true,
            decoration: DecorationResponse::Hybrid,
            ..WindowStatus::default()
        });
        let bar = || Titlebar::new().title("Fotos").toolbar_id("fotos");
        let mut window = window(bar, &controls);
        assert_eq!(*controls.bar_height.peek(), 0.0);
        let mut bar_down = controls.focus_bar;
        window.run_in(|| bar_down.set(true));
        window.sync_and_update();
        assert!(*controls.bar_height.peek() > 0.0);
    }
}
