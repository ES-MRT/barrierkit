use std::cell::Cell;

use freya_testing::TestingRunner;
use torin::prelude::Size2D;

use super::*;

#[test]
fn a_drag_moves_the_sheet_between_its_bar_and_its_highest_detent() {
    let stops = Stops::new(46.0, 560.0, 60.0, &[PresentationDetent::Large]);
    assert_eq!(stops.dragged(0, 100.0), 46.0);
    assert_eq!(stops.dragged(0, -100.0), 146.0);
    assert_eq!(stops.dragged(1, -100.0), 500.0);
    assert_eq!(stops.place(500.0), 1.0);
    assert_eq!(stops.height(0.5), 273.0);
    let unmeasured = Stops::new(46.0, 0.0, 60.0, &[PresentationDetent::Large]);
    assert_eq!(unmeasured.place(46.0), 0.0);
}

#[test]
fn a_sheet_ends_at_the_detent_nearest_to_where_a_drag_heads() {
    let detents = [PresentationDetent::Large, PresentationDetent::Medium];
    let stops = Stops::new(0.0, 560.0, 60.0, &detents);
    assert_eq!(stops.landing(0, -130.0), 0);
    assert_eq!(stops.landing(0, -150.0), 1);
    assert_eq!(stops.landing(1, -120.0), 2);
    assert_eq!(stops.landing(2, 400.0), 0);
    assert_eq!(stops.height(1.5), 390.0);
}
thread_local! {
    static OPEN: Cell<Option<State<bool>>> = const { Cell::new(None) };
    static PRESSES: Cell<u32> = const { Cell::new(0) };
}

#[test]
fn a_closed_sheet_lets_presses_through_and_one_outside_closes_it() {
    let (mut window, _) = TestingRunner::new(
        || {
            let open = use_state(|| false);
            OPEN.set(Some(open));
            let content = rect()
                .expanded()
                .on_press(|_| PRESSES.set(PRESSES.get() + 1));
            BottomSheet::new("Sheet", open, rect()).child(content)
        },
        Size2D::new(300.0, 400.0),
        |_| {},
        1.0,
    );
    window.sync_and_update();
    let outside = (150.0, 20.0);
    window.click_cursor(outside);
    window.sync_and_update();
    assert_eq!(PRESSES.get(), 1);
    let mut open = OPEN.get().expect("the sheet's state");
    window.run_in(|| open.set(true));
    window.sync_and_update();
    window.click_cursor(outside);
    window.sync_and_update();
    assert!(!window.run_in(|| *open.peek()));
    assert_eq!(PRESSES.get(), 1);
}
