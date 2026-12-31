use std::cell::{Cell, RefCell};
use std::time::Duration;

use freya_testing::TestingRunner;
use torin::prelude::{Area, Size2D};

use super::*;
use crate::prelude::*;

thread_local! {
    static PATH: Cell<Option<State<NavigationPath<u8>>>> = const { Cell::new(None) };
    static DETAIL: Cell<Area> = Cell::new(Area::default());
    static ROOT: Cell<Area> = Cell::new(Area::default());
    static DRAWN: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

#[derive(PartialEq)]
struct Detail(u8);

impl Component for Detail {
    fn render(&self) -> impl IntoElement {
        let route = self.0;
        use_hook(|| DRAWN.with_borrow_mut(|drawn| drawn.push(route)));
        use_drop(move || DRAWN.with_borrow_mut(|drawn| drawn.retain(|shown| *shown != route)));
        rect()
            .expanded()
            .on_sized(|event: Event<SizedEventData>| DETAIL.set(event.area))
    }
}

fn window() -> impl IntoElement {
    let path = use_state(NavigationPath::<u8>::new);
    PATH.set(Some(path));
    let root = rect()
        .width(Size::px(60.0))
        .height(Size::px(20.0))
        .on_sized(|event: Event<SizedEventData>| ROOT.set(event.area));
    NavigationStack::new(path, root, |route| Detail(*route))
}

fn open() -> (TestingRunner, State<NavigationPath<u8>>) {
    let (mut window, _) = TestingRunner::new(window, Size2D::new(300.0, 120.0), |_| {}, 1.0);
    window.sync_and_update();
    window.sync_and_update();
    (window, PATH.get().expect("the path"))
}

fn poll_until(window: &mut TestingRunner, done: impl Fn() -> bool) {
    for _ in 0..2000 {
        if done() {
            return;
        }
        window.poll_n(Duration::from_millis(5), 1);
    }
    panic!("it never happened");
}

#[test]
fn a_page_smaller_than_the_stack_is_centered() {
    let _window = open();
    let area = ROOT.get();
    assert_eq!((area.min_x(), area.min_y()), (120.0, 50.0));
}

// Slow enough to be seen midway on a loaded machine.
fn push_midway(window: &mut TestingRunner, mut path: State<NavigationPath<u8>>) {
    crate::animation::set_animation_speed(0.2);
    DETAIL.set(Area::default());
    window.run_in(|| with_animation(Animation::default(), || path.write().push(1)));
    poll_until(window, || (1.0..299.0).contains(&DETAIL.get().min_x()));
}

#[test]
fn a_path_change_outside_with_animation_is_instant() {
    let (mut window, mut path) = open();
    DETAIL.set(Area::default());
    window.run_in(|| path.write().push(1));
    window.poll_n(Duration::ZERO, 3);
    let area = DETAIL.get();
    assert_eq!((area.min_x(), area.max_x()), (0.0, 300.0));
}

#[test]
fn a_page_popped_while_it_comes_in_slides_back_out() {
    let (mut window, mut path) = open();
    push_midway(&mut window, path);
    window.run_in(|| with_animation(Animation::default(), || path.write().pop()));
    window.poll_n(Duration::from_millis(5), 10);
    assert_eq!(DRAWN.with_borrow(Vec::clone), [1]);
    poll_until(&mut window, || DRAWN.with_borrow(Vec::is_empty));
}

#[test]
fn the_page_below_ends_where_the_page_coming_in_begins() {
    let (mut window, path) = open();
    push_midway(&mut window, path);
    let pages = window.find_many(|node, element| {
        element
            .effect()
            .is_some_and(|effect| effect.overflow == Overflow::Clip)
            .then(|| (node.layout().area.min_x(), node.layout().area.max_x()))
    });
    let [_, (below_left, below_right), (above_left, _)] = pages[..] else {
        panic!("{pages:?}")
    };
    assert_eq!((below_left, below_right), (0.0, above_left));
    assert!(above_left > 0.0 && above_left < 300.0, "{above_left}");
    assert_eq!(ROOT.get().min_x(), 120.0);
}
