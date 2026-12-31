use std::cell::Cell;
use std::time::Duration;

use ctdesign::SPLIT_VIEW;
use freya_testing::TestingRunner;
use torin::prelude::Size2D;

use crate::prelude::*;

thread_local! {
    static SIDEBAR: Cell<Option<State<bool>>> = const { Cell::new(None) };
    static OCCUPIED: Cell<f32> = const { Cell::new(0.0) };
    static WISH: Cell<f32> = const { Cell::new(250.0) };
    static KEPT: Cell<Option<State<f32>>> = const { Cell::new(None) };
    static LAID: Cell<f32> = const { Cell::new(0.0) };
}

fn window() -> impl IntoElement {
    let width = use_state(|| WISH.get());
    KEPT.set(Some(width));
    let pane = rect()
        .expanded()
        .on_sized(|event: Event<SizedEventData>| LAID.set(event.area.width()));
    SplitView::new(Sidebar::new(), rect().expanded())
        .inspector(pane, true)
        .inspector_column_width(240.0, 480.0, width)
}

fn open(wish: f32, width: f32) -> TestingRunner {
    WISH.set(wish);
    let (mut window, _) = TestingRunner::new(window, Size2D::new(width, 600.0), |_| {}, 1.0);
    for _ in 0..4 {
        window.sync_and_update();
    }
    window
}

#[derive(PartialEq)]
struct Detail;

impl Component for Detail {
    fn render(&self) -> impl IntoElement {
        let occupied = crate::sidebar::sidebar_control().map_or(0.0, |it| it.occupied());
        OCCUPIED.set(occupied);
        rect().expanded()
    }
}

fn collapsible() -> impl IntoElement {
    let shown = use_state(|| true);
    SIDEBAR.set(Some(shown));
    SplitView::new(Sidebar::new(), Detail).sidebar_visible(*shown.read())
}

#[test]
fn a_visibility_set_by_the_app_animates_on_its_own_curve_and_only_inside_with_animation() {
    let (mut window, _) = TestingRunner::new(collapsible, Size2D::new(1000.0, 600.0), |_| {}, 1.0);
    window.sync_and_update();
    window.sync_and_update();
    let mut shown = SIDEBAR.get().expect("the visibility");
    window.run_in(|| shown.set(false));
    for _ in 0..3 {
        window.sync_and_update();
    }
    assert_eq!(OCCUPIED.get(), 0.0);
    let slow = Animation::Ease {
        duration_ms: 60_000,
    };
    window.run_in(|| with_animation(slow, || shown.set(true)));
    let mut between = false;
    for _ in 0..2000 {
        window.poll_n(Duration::from_millis(5), 1);
        let occupied = OCCUPIED.get();
        if occupied == SPLIT_VIEW.sidebar_width {
            break;
        }
        between |= occupied > 0.0;
    }
    assert!(between && OCCUPIED.get() == SPLIT_VIEW.sidebar_width);
}

#[test]
fn the_columns_stay_mounted_when_the_sidebar_hides() {
    use crate::elements::tests::Counted;
    let window = || {
        let shown = use_state(|| true);
        SIDEBAR.set(Some(shown));
        SplitView::new(Sidebar::new(), Detail)
            .content(rect().child(Counted))
            .inspector(rect().child(Counted), true)
            .sidebar_visible(*shown.read())
    };
    let (mut window, _) = TestingRunner::new(window, Size2D::new(1000.0, 600.0), |_| {}, 1.0);
    window.sync_and_update();
    window.sync_and_update();
    Counted::take();
    let mut shown = SIDEBAR.get().expect("the visibility");
    window.run_in(|| shown.set(false));
    for _ in 0..3 {
        window.sync_and_update();
    }
    assert_eq!((OCCUPIED.get(), Counted::take()), (0.0, 0));
}

#[test]
fn the_inspectors_divider_drags_between_its_limits_and_a_narrow_window_narrows_the_pane() {
    let mut window = open(250.0, 1600.0);
    assert_eq!(LAID.get(), 250.0);
    let mut drag = |from: f64, to: f64| {
        window.press_cursor((from, 300.0));
        window.move_cursor((to, 300.0));
        window.release_cursor((to, 300.0));
        for _ in 0..3 {
            window.sync_and_update();
        }
        (*KEPT.get().expect("the pane's width").peek(), LAID.get())
    };
    let grip = |pane: f64| 1600.0 - pane + f64::from(SPLIT_VIEW.grip) / 2.0;
    assert_eq!(drag(grip(250.0), grip(250.0) - 100.0), (350.0, 350.0));
    assert_eq!(drag(grip(350.0), grip(350.0) - 400.0), (480.0, 480.0));
    assert_eq!(drag(grip(480.0), grip(480.0) + 600.0), (240.0, 240.0));
    // The detail keeps its room beside the pane: a narrower window narrows the pane, down to its minimum.
    let beside = |width: f32| width - SPLIT_VIEW.sidebar_width - SPLIT_VIEW.inspector_detail_min;
    for width in [1000.0, 800.0, 700.0] {
        open(480.0, width);
        assert_eq!(LAID.get(), beside(width).clamp(240.0, 480.0), "at {width}");
    }
}

#[test]
fn a_trailing_toggle_stands_at_the_shown_sidebars_edge_and_else_after_the_lights() {
    let center = |trailing: bool| {
        let app = move || {
            let detail = rect()
                .expanded()
                .child(Titlebar::new().title("Jobs").with_sidebar(true));
            SplitView::new(Sidebar::new().traffic_lights(true), detail)
                .sidebar_width(258.0)
                .sidebar_toggle_trailing(trailing)
        };
        let (mut window, ()) = TestingRunner::new(app, Size2D::new(800.0, 400.0), |_| {}, 1.0);
        window.sync_and_update();
        window.poll_n(Duration::from_millis(5), 120);
        window
            .find(|node, element| {
                let button = element.accessibility().builder.role() == AccessibilityRole::Button;
                let area = node.layout().area;
                (button && area.width() > ctdesign::TRAFFIC_UTILITY_SIZE * 2.0)
                    .then(|| area.center().x)
            })
            .expect("the toggle")
    };
    let platter = ctdesign::TOOLGROUP.height as f32;
    assert_eq!(
        center(true),
        258.0 - ctdesign::SIDEBAR.toggle_end_inset - platter / 2.0
    );
    assert!(center(false) < 258.0 / 2.0);
}
