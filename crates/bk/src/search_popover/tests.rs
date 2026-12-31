use super::*;

#[test]
fn arrows_move_within_the_rows_and_up_from_the_first_leaves_none() {
    assert_eq!(moved_cursor(None, 3, NamedKey::ArrowDown), Some(0));
    assert_eq!(moved_cursor(Some(2), 3, NamedKey::ArrowDown), Some(2));
    assert_eq!(moved_cursor(Some(0), 3, NamedKey::ArrowUp), None);
    assert_eq!(moved_cursor(None, 0, NamedKey::ArrowDown), None);
}

#[test]
fn a_popover_whose_field_went_before_its_first_drawing_draws_no_results() {
    thread_local!(static RESULTS: Cell<Option<State<SearchResults>>> = const { Cell::new(None) });
    #[derive(PartialEq)]
    struct Field;
    impl Component for Field {
        fn render(&self) -> impl IntoElement {
            RESULTS.set(Some(use_state(SearchResults::default)));
            rect()
        }
    }
    let window = || {
        let mut gone = use_state(|| false);
        use_side_effect(move || gone.set_if_modified(true));
        match gone.read().then(|| RESULTS.get()).flatten() {
            Some(results) => rect().child(AppComponent::new(SearchPopover {
                results,
                theme: Theme::tengen(),
            })),
            None => rect().child(Field),
        }
    };
    let size = torin::prelude::Size2D::new(300.0, 200.0);
    let (mut window, _) = freya_testing::TestingRunner::new(window, size, |_| {}, 1.0);
    for _ in 0..4 {
        window.sync_and_update();
    }
    assert!(RESULTS.get().expect("the field drew").try_peek().is_none());
}
