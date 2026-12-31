use freya_testing::TestingRunner;
use torin::prelude::Size2D;

use super::*;
use crate::styles::SystemColor;

#[test]
fn a_view_that_did_not_change_takes_the_new_ink_of_its_text_scope() {
    thread_local! {
        static SHOWN: RefCell<Option<ShapeStyle>> = const { RefCell::new(None) };
        static INK: RefCell<Option<State<SystemColor>>> = const { RefCell::new(None) };
    }
    #[derive(PartialEq)]
    struct Shown;
    impl Component for Shown {
        fn render(&self) -> impl IntoElement {
            let style: TextStyle = resolve(&Theme::tengen());
            SHOWN.set(Some(style.foreground.resolve(Default::default()).clone()));
            rect()
        }
    }
    let app = || {
        let ink = use_state(|| SystemColor::Red);
        INK.set(Some(ink));
        let shown = Callback::new(|()| Shown.into_element());
        TextStyleScope::new(ctdesign::BODY, ShapeStyle::System(*ink.read()), shown)
    };
    let (mut window, ()) = TestingRunner::new(app, Size2D::new(100.0, 100.0), |_| {}, 1.0);
    window.sync_and_update();
    assert_eq!(SHOWN.take(), Some(ShapeStyle::System(SystemColor::Red)));
    window.run_in(|| INK.take().expect("the ink").set(SystemColor::Blue));
    window.sync_and_update();
    window.sync_and_update();
    assert_eq!(SHOWN.take(), Some(ShapeStyle::System(SystemColor::Blue)));
}

#[test]
fn label_inks_take_the_selections_ink_only_in_a_selected_scope() {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let inks = seen.clone();
    let app = move || {
        let scope = |foreground: Role| {
            let inks = inks.clone();
            let probe = move |()| {
                let roles = [Role::Label, Role::SecondaryLabel, Role::TertiaryLabel];
                let found =
                    roles.map(|role| on_selection(&ShapeStyle::Role(role)).map(|ink| ink.a));
                inks.borrow_mut().push(found);
                rect().into_element()
            };
            TextStyleScope::new(
                ctdesign::BODY,
                ShapeStyle::Role(foreground),
                Callback::new(probe),
            )
        };
        rect()
            .child(scope(Role::OnSelectedContent))
            .child(scope(Role::Label))
    };
    let (mut window, ()) = TestingRunner::new(app, Size2D::new(100.0, 100.0), |_| {}, 1.0);
    window.sync_and_update();
    let dimmed = ctdesign::TABLE.selected_secondary_alpha;
    let seen = seen.borrow();
    assert!(seen.contains(&[Some(1.0), Some(dimmed), None]));
    assert!(seen.contains(&[None, None, None]));
}
