use std::cell::Cell;
use std::time::Duration;

use freya_testing::TestingRunner;
use torin::prelude::Size2D;

use super::*;
use crate::views::form::Section;

thread_local! {
    static LINK: Cell<Option<PageLink>> = const { Cell::new(None) };
}

#[derive(PartialEq)]
struct MountedOn(&'static str);

impl Component for MountedOn {
    fn render(&self) -> impl IntoElement {
        LINK.set(PageLink::current());
        label().text(format!("mounted on {}", use_hook(|| self.0)))
    }
}

#[test]
fn a_page_does_not_take_the_hooks_of_the_page_shown_before_it() {
    let page = |id| {
        let form = Form::new().section(Section::new().child(MountedOn(id)));
        Pane::new(id, id, Symbol::Gear, Rgba::rgb8(0, 0, 0), form)
    };
    let settings = move || {
        SettingsWindow::new().group(PaneGroup::new(None).pane(page("one")).pane(page("two")))
    };
    let size = Size2D::new(800.0, 600.0);
    let (mut window, ()) = TestingRunner::new(settings, size, |_| {}, 1.0);
    window.sync_and_update();
    LINK.take().expect("the first page rendered").open("two");
    window.sync_and_update();
    window.sync_and_update();
    let shown = window.find(|_, element| {
        Label::try_downcast(element)
            .filter(|label| label.text.starts_with("mounted on"))
            .map(|label| label.text.to_string())
    });
    assert_eq!(shown.as_deref(), Some("mounted on two"));
}

#[test]
fn only_going_back_from_a_page_to_the_one_that_opened_it_keeps_the_scroll() {
    let page = |id| {
        let form = Form::new()
            .section(Section::new().child(MountedOn(id)))
            .section(Section::new().child(rect().height(Size::px(2000.0))));
        Pane::new(id, id, Symbol::Gear, Rgba::rgb8(0, 0, 0), form)
    };
    let settings = move || {
        SettingsWindow::new().group(
            PaneGroup::new(None)
                .pane(page("one").page(page("pushed")))
                .pane(page("two")),
        )
    };
    let size = Size2D::new(800.0, 600.0);
    let (mut window, ()) = TestingRunner::new(settings, size, |_| {}, 1.0);
    let shown = |window: &mut TestingRunner| {
        window.poll_n(Duration::from_millis(1), 5);
        window
            .find(|node, element| {
                Label::try_downcast(element)
                    .and_then(|label| label.text.strip_prefix("mounted on ").map(str::to_owned))
                    .map(|page| (page, node.layout().area.min_y()))
            })
            .expect("a page is drawn")
    };
    let (_, top) = shown(&mut window);
    let PageLink(mut history) = LINK.take().expect("the first page rendered");
    let mut visit = |go: &dyn Fn(&mut History<&'static str>), page: &str, scrolled: f32| {
        go(&mut history.write());
        assert_eq!(shown(&mut window), (page.to_owned(), top - scrolled));
        window.scroll((600.0, 400.0), (0.0, f64::from(scrolled) - 300.0));
        assert_eq!(shown(&mut window), (page.to_owned(), top - 300.0));
    };
    visit(&|_| (), "one", 0.0);
    visit(&|history| history.push("pushed"), "pushed", 0.0);
    visit(&History::back, "one", 300.0);
    visit(&History::forward, "pushed", 0.0);
    visit(&|history| history.push("two"), "two", 0.0);
    visit(&History::back, "pushed", 0.0);
    visit(&History::back, "one", 0.0);
}

#[test]
fn the_title_bar_lights_up_only_while_the_pointer_is_over_it() {
    let page = |pinned: bool| {
        let form = Form::new().section(Section::new().child(MountedOn("row")));
        let form = match pinned {
            true => form.pinned(Section::new().header(label().text("pinned"))),
            false => form,
        };
        Pane::new("one", "one", Symbol::Gear, Rgba::rgb8(0, 0, 0), form)
    };
    for pinned in [false, true] {
        let settings = move || {
            use_hook(|| {
                provide_root_context(crate::platform::backdrop::BackdropSupport(true));
                provide_root_context(crate::titlebar::ScrollFrames(State::create(Vec::new())));
            });
            crate::theme::use_appearance(|config| config.reduce_transparency = false);
            SettingsWindow::new().group(PaneGroup::new(None).pane(page(pinned)))
        };
        let size = Size2D::new(800.0, 600.0);
        let (mut window, ()) = TestingRunner::new(settings, size, |_| {}, 1.0);
        let band = |window: &mut TestingRunner, (x, y): (f64, f64), steps: u32| {
            window.move_cursor((x, y));
            window.poll_n(Duration::from_millis(10), steps);
            window.find(|node, element| {
                let area = node.layout().area;
                let opacity = Rect::try_downcast(element)?.effect.as_ref()?.opacity?;
                (area.min_y() == 0.0 && area.max_x() == size.width).then_some((area, opacity))
            })
        };
        window.sync_and_update();
        assert_eq!(band(&mut window, (600.0, 400.0), 5), None, "over the rows");
        assert_eq!(band(&mut window, (60.0, 20.0), 5), None, "over the sidebar");
        let (area, opacity) = band(&mut window, (600.0, 20.0), 40).expect("over the bar");
        assert_eq!((area.height(), opacity), (52.0, 1.0), "the title bar alone");
        let back = f64::from(area.min_x()) + 40.0;
        assert!(
            band(&mut window, (back, 26.0), 45).is_some(),
            "over a button"
        );
        assert_eq!(band(&mut window, (600.0, 400.0), 60), None, "after leaving");
    }
}

#[test]
fn a_pinned_section_keeps_its_height_and_the_rows_start_under_it() {
    let settings = || {
        let form = Form::new()
            .pinned(Section::new().header(label().text("pinned").height(Size::px(200.0))))
            .section(Section::new().header(label().text("scrolling")));
        SettingsWindow::new().group(PaneGroup::new(None).pane(Pane::new(
            "one",
            "one",
            Symbol::Gear,
            Rgba::rgb8(0, 0, 0),
            form,
        )))
    };
    let size = Size2D::new(800.0, 600.0);
    let (mut window, ()) = TestingRunner::new(settings, size, |_| {}, 1.0);
    window.sync_and_update();
    window.sync_and_update();
    let area = |name: &str| {
        window
            .find(|node, element| {
                Label::try_downcast(element)
                    .filter(|label| label.text == name)
                    .map(|_| node.layout().area)
            })
            .expect("the section is drawn")
    };
    assert_eq!(area("pinned").height(), 200.0);
    assert!(area("scrolling").min_y() >= area("pinned").max_y());
}

#[test]
fn the_help_button_under_the_last_section_calls_back_with_the_page_shown() {
    thread_local! {
        static HELPED: Cell<&'static str> = const { Cell::new("") };
    }
    let settings = || {
        let form = Form::new().section(Section::new().child(MountedOn("one")));
        SettingsWindow::new()
            .help(|id| HELPED.set(id))
            .group(PaneGroup::new(None).pane(Pane::new(
                "one",
                "one",
                Symbol::Gear,
                Rgba::rgb8(0, 0, 0),
                form,
            )))
    };
    let size = Size2D::new(800.0, 600.0);
    let (mut window, ()) = TestingRunner::new(settings, size, |_| {}, 1.0);
    window.sync_and_update();
    window.sync_and_update();
    let side = ctdesign::BUTTON.height;
    let help = window
        .find(|node, _| {
            let area = node.layout().area;
            (area.size == Size2D::new(side, side) && area.min_x() > size.width / 2.0)
                .then_some(area)
        })
        .expect("a help button at the trailing edge");
    let center = help.center().to_f64();
    window.click_cursor((center.x, center.y));
    window.sync_and_update();
    assert_eq!(HELPED.get(), "one");
}

#[test]
fn a_press_on_the_account_row_opens_its_pane() {
    let page = |id| {
        let form = Form::new().section(Section::new().child(MountedOn(id)));
        Pane::new(id, id, Symbol::Gear, Rgba::rgb8(0, 0, 0), form)
    };
    let settings = move || {
        SettingsWindow::new()
            .account("JA", "Jane Appleseed", "Local account")
            .account_pane(page("account"))
            .group(PaneGroup::new(None).pane(page("one")))
    };
    let size = Size2D::new(800.0, 600.0);
    let (mut window, ()) = TestingRunner::new(settings, size, |_| {}, 1.0);
    window.sync_and_update();
    window.sync_and_update();
    let shown = |window: &TestingRunner| {
        window.find(|_, element| {
            Label::try_downcast(element)
                .filter(|label| label.text.starts_with("mounted on"))
                .map(|label| label.text.to_string())
        })
    };
    assert_eq!(shown(&window).as_deref(), Some("mounted on one"));
    let name = window
        .find(|node, element| {
            Label::try_downcast(element)
                .filter(|label| label.text == "Jane Appleseed")
                .map(|_| node.layout().area)
        })
        .expect("the account row");
    let center = name.center().to_f64();
    window.click_cursor((center.x, center.y));
    window.sync_and_update();
    window.sync_and_update();
    assert_eq!(shown(&window).as_deref(), Some("mounted on account"));
}

#[test]
fn the_view_menu_lists_the_panes_by_title_whatever_the_case_and_checks_the_shown_one() {
    let panes = vec![
        ("wifi", "Wi-Fi".into()),
        ("general", "General".into()),
        ("icloud", "iCloud".into()),
        ("printers", "Impresoras".into()),
    ];
    let listed: Vec<(String, bool)> = pane_items(panes, "icloud")
        .into_iter()
        .filter_map(|item| match item {
            MenuItem::Action { id, check, .. } => Some((id, check == CheckState::Checkbox(true))),
            _ => None,
        })
        .collect();
    let expected = [
        ("settings-pane:general", false),
        ("settings-pane:icloud", true),
        ("settings-pane:printers", false),
        ("settings-pane:wifi", false),
    ];
    assert_eq!(
        listed,
        expected.map(|(id, checked)| (id.to_owned(), checked))
    );
}

#[test]
fn suggestions_are_the_most_visited_panes_and_the_apps_own_picks_lead_among_equals() {
    let panes = ["wifi", "bluetooth", "network", "vpn", "energy"];
    let none = HashMap::new();
    assert_eq!(
        suggested(&["energy", "sound"], &panes, &none, 3),
        ["energy", "wifi", "bluetooth"]
    );
    let visits = HashMap::from([("vpn", 5), ("network", 2), ("energy", 2)]);
    assert_eq!(
        suggested(&["energy"], &panes, &visits, 4),
        ["vpn", "energy", "network", "wifi"]
    );
}

#[test]
fn a_visited_pane_moves_to_the_front_of_the_recents_once_and_the_oldest_fall_off() {
    let mut recents = vec!["wifi", "bluetooth", "vpn"];
    visited(&mut recents, "vpn", 3);
    assert_eq!(recents, ["vpn", "wifi", "bluetooth"]);
    visited(&mut recents, "energy", 3);
    assert_eq!(recents, ["energy", "vpn", "wifi"]);
    visited(&mut recents, "energy", 3);
    assert_eq!(recents, ["energy", "vpn", "wifi"]);
}

#[test]
fn a_settings_address_opens_the_pane_named_after_its_scheme() {
    let panes = ["wifi", "bluetooth"];
    assert_eq!(
        linked_pane("x-malaysia-settings:bluetooth", &panes),
        Some("bluetooth")
    );
    assert_eq!(linked_pane("x-malaysia-settings:sound", &panes), None);
    assert_eq!(linked_pane("wifi", &panes), None);
}
