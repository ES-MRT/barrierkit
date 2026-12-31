use super::*;

mod typing {
    use std::any::Any;

    use freya_core::elements::paragraph::ParagraphElement;
    use freya_core::integration::GlobalContexts;
    use freya_core::prelude::{AccessibilityFocusMovement, ChildrenExt, Element, rect, use_state};

    use super::*;
    use crate::controls::{SecureField, TextField};
    use crate::password::PasswordField;

    // A popup has no `WindowControls`, so this covers a field in a popover as well as one in a window.
    fn popup(app: fn() -> Element) -> AppInstance {
        let platform = Platform::new(|_| {});
        GlobalContexts::register().insert_context(platform);
        let role = InstanceRole::Popup {
            id: PopupId::default(),
            placed: Rc::default(),
            frame: None,
            speaks: true,
        };
        let mut app = AppInstance::new(
            &Host::detached(),
            ObjectId::null(),
            app.into(),
            1.0,
            (300, 60),
            role,
            |_| {},
        );
        settle(&mut app);
        app
    }

    fn settle(app: &mut AppInstance) {
        while app.poll() {
            app.update();
        }
    }

    fn drawn(app: &AppInstance) -> String {
        app.tree
            .elements
            .values()
            .filter_map(|element| (&**element as &dyn Any).downcast_ref::<ParagraphElement>())
            .flat_map(|paragraph| paragraph.spans.iter().map(|span| span.text.to_string()))
            .collect()
    }

    #[test]
    fn a_field_in_a_popup_shows_what_an_input_method_composes_and_keeps_what_it_commits() {
        let field = || {
            let value = use_state(String::new);
            TextField::new(value, "").auto_focus(true).into_element()
        };
        let mut app = popup(field);
        assert!(app.text_field_focused());
        assert!(app.ime_area.is_some());
        app.compose("´".into());
        settle(&mut app);
        assert_eq!(drawn(&app), "´");
        app.commit_text("e".into(), 0);
        settle(&mut app);
        assert_eq!(drawn(&app), "e");
        // The accents a held key offers take the place of its letter.
        app.commit_text("é".into(), 1);
        settle(&mut app);
        assert_eq!(drawn(&app), "é");
    }

    #[test]
    fn a_composition_leaves_with_the_focus() {
        let fields = || {
            let [first, second] = [use_state(String::new), use_state(String::new)];
            rect()
                .child(TextField::new(first, "").auto_focus(true))
                .child(TextField::new(second, ""))
                .into_element()
        };
        let mut app = popup(fields);
        app.compose("´".into());
        settle(&mut app);
        assert_eq!(drawn(&app), "´");
        let next = AccessibilityFocusMovement::OutsideGroup;
        app.requested_focus = Some(AccessibilityFocusStrategy::Forward(next));
        app.update();
        settle(&mut app);
        assert_eq!(drawn(&app), "");
    }

    #[test]
    fn a_password_field_says_it_is_one() {
        let field = || {
            let field = use_state(PasswordField::default);
            SecureField::new(field, "").auto_focus(true).into_element()
        };
        assert_eq!(popup(field).focused_role(), Role::PasswordInput);
    }
}

mod snap {
    use super::*;

    #[test]
    fn edges_round_to_device_pixels_and_a_hairline_keeps_one() {
        let centered = snapped(Area::new((76.5, 10.25).into(), (12.0, 20.5).into()));
        assert_eq!(
            centered,
            Area::new((77.0, 10.0).into(), (12.0, 21.0).into())
        );
        let hairline = snapped(Area::new((0.0, 52.5).into(), (100.0, 0.5).into()));
        assert_eq!(hairline.height(), 1.0);
    }
}

mod input {
    use std::{cell::RefCell, collections::HashMap, rc::Rc};

    use freya_core::prelude::*;
    use freya_testing::TestingRunner;
    use torin::prelude::Size2D;

    use crate::controls::SearchField;

    #[test]
    fn a_key_after_a_resize_reaches_the_field_once_the_window_is_laid_out_again() {
        let shown = Rc::new(RefCell::new(String::new()));
        let mirror = shown.clone();
        let field = move || {
            let value = use_state(String::new);
            mirror.replace(value.read().clone());
            SearchField::new(value, "").auto_focus(true)
        };
        let (mut window, ()) = TestingRunner::new(field, Size2D::new(300.0, 60.0), |_| {}, 1.0);
        window.sync_and_update();
        window.write_text("a");
        assert_eq!(*shown.borrow(), "a");
        window.set_fonts(HashMap::new());
        window.write_text("b");
        assert_eq!(*shown.borrow(), "a");
        window.set_fonts(HashMap::new());
        window.process_events_and_layout();
        window.write_text("c");
        assert_eq!(*shown.borrow(), "ac");
    }
}

pub(crate) mod instance {
    use accesskit::Role;
    use freya_core::{integration::GlobalContexts, prelude::*};
    use torin::prelude::{Area, Size};

    use super::*;
    use crate::scroll::ScrollView;

    impl Host {
        /// A host with no runner behind it: what an instance asks of it stays in its queues.
        pub(super) fn detached() -> Self {
            let (ping, source) =
                crate::platform::calloop::ping::make_ping().expect("a ping for the test");
            std::mem::forget(source);
            Self {
                resolved: State::create_global(crate::theme::resolved()),
                ping: ping.clone(),
                queue: Rc::default(),
                popup_commands: Rc::default(),
                popup_next_id: Rc::default(),
                last_input_serial: Rc::default(),
                timers: Rc::default(),
                wake: Wake {
                    ping,
                    callbacks: Rc::default(),
                },
                font_collection: crate::fonts::collection(),
                font_manager: crate::fonts::manager(),
                defaults_revision: State::create_global(0),
                glass: false,
                backdrop: false,
                native_glass: false,
                native_sheets: false,
                native_popovers: false,
                popup_frames: false,
                popup_materials: false,
                window_background: false,
                knobs: false,
            }
        }
    }

    pub(crate) fn instance(app: fn() -> Element, size: (u32, u32), scale: f64) -> AppInstance {
        GlobalContexts::register();
        GlobalContexts::get().insert_context(Platform::new(|_| {}));
        let role = InstanceRole::Popup {
            id: PopupId::default(),
            placed: Rc::default(),
            frame: None,
            speaks: true,
        };
        let mut app = AppInstance::new(
            &Host::detached(),
            ObjectId::null(),
            app.into(),
            scale,
            size,
            role,
            |_| {},
        );
        app.settle();
        app
    }

    impl AppInstance {
        pub(crate) fn settle(&mut self) {
            while self.poll() || self.accessibility_pending() {
                self.update();
            }
        }
    }

    fn button(app: &AppInstance, index: usize) -> Area {
        let mut areas = Vec::new();
        app.tree.traverse_depth(|node| {
            if app.tree.elements[&node].accessibility().builder.role() == Role::Button {
                areas.push(app.tree.layout.get(&node).expect("laid out").area);
            }
        });
        areas[index]
    }

    fn buttons() -> Element {
        let button = |_| {
            rect()
                .width(Size::px(50.0))
                .height(Size::px(40.0))
                .a11y_focusable(true)
                .a11y_role(Role::Button)
                .into_element()
        };
        ScrollView::new()
            .children((0..6).map(button))
            .into_element()
    }

    #[test]
    fn tab_brings_the_whole_control_into_view_at_any_scale() {
        for scale in [1.0, 1.5, 2.0] {
            let side = (100.0 * scale) as u32;
            let mut app = instance(buttons, (side, side), scale);
            let window = Area::from_size((side as f32, side as f32).into());
            for index in [0, 1, 2, 3, 4, 5, 0] {
                app.requested_focus = Some(AccessibilityFocusStrategy::Forward(
                    AccessibilityFocusMovement::OutsideGroup,
                ));
                app.settle();
                let area = button(&app, index);
                assert!(window.contains_rect(&area), "{index} at {scale}: {area:?}");
            }
        }
    }

    #[test]
    fn a_scroll_view_moves_the_least_that_shows_an_item() {
        assert_eq!(nearest_shift(20.0..40.0, 0.0..100.0), 0.0);
        assert_eq!(nearest_shift(80.0..120.0, 0.0..100.0), -20.0);
        assert_eq!(nearest_shift(-30.0..10.0, 0.0..100.0), 30.0);
        assert_eq!(nearest_shift(-30.0..130.0, 0.0..100.0), 0.0);
        assert_eq!(nearest_shift(5.0..305.0, 0.0..100.0), 0.0);
        assert_eq!(nearest_shift(150.0..350.0, 0.0..100.0), -150.0);
    }

    #[test]
    fn a_screen_reader_hears_of_the_views_a_resize_moves() {
        fn centered() -> Element {
            let button = rect()
                .width(Size::px(50.0))
                .height(Size::px(40.0))
                .a11y_role(Role::Button);
            rect().expanded().center().child(button).into_element()
        }
        let mut app = instance(centered, (100, 100), 1.0);
        let before: FxHashMap<_, _> = areas(&app.tree).collect();
        app.resize((200, 200), 1.0);
        app.layout();
        assert!(app.tree.accessibility_diff.added_or_updated.is_empty());
        report_moved(&mut app.tree, &before);
        let moved = &app.tree.accessibility_diff.added_or_updated;
        assert!(
            moved
                .iter()
                .any(|node| app.tree.layout.get(node).expect("laid out").area == button(&app, 0))
        );
    }
}
