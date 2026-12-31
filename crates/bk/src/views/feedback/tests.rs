use super::*;

mod sheet {
    use freya_testing::TestingRunner;
    use torin::prelude::Size2D;

    use super::*;

    const WINDOW: (f32, f32) = (920.0, 600.0);
    const PADDING: f32 = 20.0;

    #[test]
    fn a_field_in_a_sheet_drawn_in_its_window_keeps_its_caret() {
        let app = || {
            Sheet::new(
                crate::controls::TextField::new(use_state(String::new), "Name").auto_focus(true),
            )
        };
        let (mut window, _) = TestingRunner::new(
            app,
            Size2D::new(300.0, 200.0),
            |runner| runner.provide_root_context(|| OpenSheets(State::create(0))),
            1.0,
        );
        window.poll_n(std::time::Duration::ZERO, 5);
        assert!(window.run_in(OpenSheets::any));
        let carets = window.find_many(|_, element| {
            (element as &dyn std::any::Any)
                .downcast_ref::<crate::caret::Caret>()
                .map(|_| ())
        });
        assert_eq!(carets.len(), 1);
    }

    #[test]
    fn an_alert_over_a_surface_that_is_no_window_opens_in_its_middle() {
        let spec = alert_spec((1280.0, 800.0), (260, 200));
        assert_eq!(spec.anchor_rect, (0, 300, 1280, 1));
        assert_eq!(spec.size, (260, 200));
        assert!(!spec.grab);
    }

    #[test]
    fn an_alert_grows_with_its_texts_between_the_short_and_the_long_widths() {
        let appkit = AlertStyle::tengen();
        let style = AlertStyle {
            max_width: ctdesign::DIALOG_ALERT_MAX_WIDTH,
            ..appkit.clone()
        };
        assert_eq!(alert_width(&style, PADDING, "Delete?", ""), style.width);
        let long = "¿Quieres cambiar la extensión “.txt” por “.md”? Si guardas este cambio, el documento se abrirá con otra aplicación.";
        assert_eq!(alert_width(&style, PADDING, long, ""), style.max_width);
        assert_eq!(alert_width(&appkit, PADDING, long, ""), 260.0);
        let middle = alert_width(&style, PADDING, "Delete the twelve selected items now?", "");
        assert!(style.width <= middle && middle <= style.max_width);
    }

    fn alert_window(alert: impl Fn() -> Alert + 'static) -> TestingRunner {
        let (mut window, _) = TestingRunner::new(
            move || rect().child(alert()),
            Size2D::new(600.0, 500.0),
            |_| {},
            1.0,
        );
        window.sync_and_update();
        window.sync_and_update();
        window
    }

    // How far the title's middle is from the alert's.
    fn title_off_center(alert: impl Fn() -> Alert + 'static) -> f32 {
        let title = alert_window(alert)
            .find(|node, element| {
                Label::try_downcast(element)
                    .filter(|label| label.text.starts_with("Delete"))
                    .map(|_| node.layout().area)
            })
            .expect("the title");
        title.center().x - 300.0
    }

    #[test]
    fn an_alert_centers_its_texts_only_while_each_takes_one_line_over_the_buttons() {
        const TITLE: &str = "Delete this file?";
        const DETAIL: &str = "You can’t undo this.";
        let long = "This file will be deleted from all your devices and you will not get it back.";
        assert!(title_off_center(|| Alert::new(TITLE, DETAIL)).abs() <= 0.5);
        assert!(title_off_center(|| Alert::new(TITLE, "")).abs() <= 0.5);
        assert!(title_off_center(move || Alert::new(TITLE, long)) < -20.0);
        assert!(title_off_center(|| Alert::new(TITLE, "One.\nTwo.")) < -20.0);
        assert!(
            title_off_center(
                || Alert::new(TITLE, DETAIL).accessory_view(rect().height(Size::px(20.0)))
            ) < -20.0
        );
        assert!(
            title_off_center(|| Alert::new(TITLE, DETAIL).suppression_toggle(use_state(|| false)))
                < -20.0
        );
    }

    #[test]
    fn an_alert_wraps_its_texts_inside_their_column() {
        for words in 5..20 {
            let text = "la mi ".repeat(words);
            let widths = alert_window(move || Alert::new(text.clone(), text.clone())).find_many(
                |node, element| {
                    Label::try_downcast(element)
                        .filter(|label| label.text.starts_with("la"))
                        .map(|_| node.layout().area.width())
                },
            );
            assert_eq!(widths.len(), 2);
            // Freya lays a paragraph out one point wider than its column.
            assert!(widths.iter().all(|width| *width <= 217.0), "{widths:?}");
        }
    }

    #[test]
    fn an_assistive_app_reads_the_alert_its_message_and_which_button_confirms_or_cancels() {
        thread_local! {
            static SHOWN: Cell<Option<State<bool>>> = const { Cell::new(None) };
        }
        fn alert() -> impl IntoElement {
            let shown = use_state(|| false);
            SHOWN.set(Some(shown));
            rect().maybe_child(shown.read().then(|| {
                Alert::new("Delete “a.txt”?", "You cannot undo this action.")
                    .confirm("Delete", |_| {})
                    .cancel("Keep", |_| {})
            }))
        }
        let (mut window, _) = TestingRunner::new(alert, Size2D::new(600.0, 400.0), |_| {}, 1.0);
        window.sync_and_update();
        // An update names only what changed, so the alert shows after the first one.
        let mut shown = SHOWN.get().expect("the alert's flag");
        window.run_in(|| shown.set(true));
        let update = window.sync_and_update();
        let node = |found: &dyn Fn(&accesskit::Node) -> bool| {
            update
                .nodes
                .iter()
                .map(|(_, node)| node)
                .find(|node| found(node))
                .expect("the alert's node")
        };
        let dialog = node(&|node| node.role() == AccessibilityRole::AlertDialog);
        assert_eq!(dialog.label(), Some("Delete “a.txt”?"));
        assert_eq!(dialog.description(), Some("You cannot undo this action."));
        assert!(dialog.is_modal());
        let confirm = node(&|node| node.label() == Some("Delete"));
        assert_eq!(confirm.role(), AccessibilityRole::DefaultButton);
        assert_eq!(confirm.keyboard_shortcut(), Some("Enter"));
        let cancel = node(&|node| node.label() == Some("Keep"));
        assert_eq!(cancel.role(), AccessibilityRole::Button);
        assert_eq!(cancel.keyboard_shortcut(), Some("Escape"));
    }

    #[test]
    fn return_presses_no_button_of_an_alert_that_destroys_and_space_presses_its_cancel() {
        thread_local! {
            static PRESSED: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
        }
        fn pressed(name: &'static str) {
            PRESSED.with_borrow_mut(|pressed| pressed.push(name));
        }
        fn opened(alert: fn(Alert) -> Alert) -> TestingRunner {
            let mut window = alert_window(move || {
                alert(
                    Alert::new("Delete this file?", "You can’t undo this.")
                        .confirm("Delete", |_| pressed("Delete"))
                        .cancel("Cancel", |_| pressed("Cancel")),
                )
            });
            window.poll_n(std::time::Duration::ZERO, 5);
            window
        }
        fn keyed(alert: fn(Alert) -> Alert, key: Key) -> Vec<&'static str> {
            opened(alert).press_key(key);
            PRESSED.take()
        }
        let enter = || Key::Named(NamedKey::Enter);
        let space = || Key::Character(" ".into());
        assert_eq!(keyed(|alert| alert, enter()), ["Delete"]);
        let shows_ring = |alert| {
            opened(alert).run_in(|| {
                let window = Platform::get().current_window();
                *window.navigation_mode.peek() == NavigationMode::Keyboard
            })
        };
        assert!(shows_ring(Alert::destructive) && !shows_ring(|alert| alert));
        let archive = |alert: Alert| {
            alert
                .destructive()
                .add_button("Archive", |_| pressed("Archive"))
        };
        for alert in [Alert::destructive, Alert::no_default_button, archive] {
            assert!(keyed(alert, enter()).is_empty());
            assert_eq!(keyed(alert, space()), ["Cancel"]);
            assert_eq!(keyed(alert, Key::Named(NamedKey::Escape)), ["Cancel"]);
        }
        let mut window = opened(|alert| alert.destructive().single_button());
        window.press_key(enter());
        window.press_key(space());
        assert!(PRESSED.take().is_empty());
        let mut window = opened(|alert| {
            let password = crate::controls::TextField::new(use_state(String::new), "Password");
            alert
                .destructive()
                .accessory_view(password.auto_focus(true))
        });
        window.press_key(space());
        assert!(PRESSED.take().is_empty());
    }

    #[test]
    fn escape_presses_a_sheets_cancel_unless_the_focused_field_takes_the_key() {
        thread_local! {
            static CANCELLED: Cell<u32> = const { Cell::new(0) };
            static RECORDING: Cell<bool> = const { Cell::new(true) };
        }
        fn sheet() -> impl IntoElement {
            rect()
                .child(
                    rect()
                        .a11y_focusable(true)
                        .a11y_auto_focus(true)
                        .on_key_down(|event: Event<KeyboardEventData>| {
                            if RECORDING.get() {
                                event.prevent_default();
                                event.stop_propagation();
                            }
                        }),
                )
                .child(SheetButtons::new(
                    "Cancel",
                    |_| CANCELLED.set(CANCELLED.get() + 1),
                    "OK",
                    |_| {},
                ))
        }
        let (mut window, _) = TestingRunner::new(sheet, Size2D::new(600.0, 400.0), |_| {}, 1.0);
        window.sync_and_update();
        window.press_key(Key::Named(NamedKey::Escape));
        assert_eq!(CANCELLED.get(), 0);
        RECORDING.set(false);
        window.press_key(Key::Named(NamedKey::Escape));
        assert_eq!(CANCELLED.get(), 1);
    }

    #[test]
    fn content_that_follows_its_sheet_stops_at_the_window() {
        // The palette's first version took its sheet's width less 32 while the sheet fitted it plus its padding.
        let mut sheet = 510.0;
        for _ in 0..200 {
            sheet = sheet_fit((sheet - 32.0 + 2.0 * PADDING, 400.0), WINDOW).0 as f32;
        }
        assert_eq!(sheet, WINDOW.0);
    }
}

#[cfg(feature = "testing")]
mod sheet_window {
    use torin::prelude::Size2D;

    use super::*;
    use crate::app::Application;
    use crate::testing::TestWindow;
    use crate::views::form::{Form, Row, Section};

    const WINDOW: (f32, f32) = (920.0, 600.0);

    #[test]
    fn a_form_in_a_sheet_window_leaves_the_buttons_under_it_on_screen() {
        thread_local! {
            static BUTTONS_END: Cell<f32> = const { Cell::new(0.0) };
        }
        fn sheet() -> impl IntoElement {
            let content = use_hook(|| {
                State::create_global(
                    rect()
                        .child(Form::new().section(Section::new().row(Row::new("Name"))))
                        .child(rect().height(Size::px(20.0)).on_sized(
                            |event: Event<SizedEventData>| BUTTONS_END.set(event.area.max_y()),
                        ))
                        .into_element(),
                )
            });
            sheet_window_root(
                content,
                &Theme::tengen(),
                &Rc::default(),
                &Rc::default(),
                None,
                PanelMaterial::Sheet,
            )
        }
        let app = Application::new("com.example.sheet").window("Sheet", sheet);
        TestWindow::new(app, Size2D::new(WINDOW.0, WINDOW.1));
        let end = BUTTONS_END.get();
        assert!(0.0 < end && end < WINDOW.1, "{end}");
    }
}
