use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use ctdesign::{ControlSize, PROGRESS_INACTIVE};
use freya_testing::TestingRunner;
use skia_safe::{Color as Pixel, Data, Image, surfaces};

use super::*;
use crate::modifiers::StyleModifiers;
use crate::platform::{Timers, WindowControls, WindowOptions, WindowStatus};
use crate::styles::ControlStyle;

const WIDTH: f32 = 200.0;
const SCALE: f32 = 2.0;

fn window(activated: bool, view: impl Fn() -> Element + 'static) -> TestingRunner {
    let (controls, timers) = WindowControls::detached(&WindowOptions::new("Bar", "bar"));
    let mut status = controls.status;
    let shown = *status.peek();
    status.set(WindowStatus { activated, ..shown });
    let (mut window, ()) = TestingRunner::new(
        move || rect().expanded().background((255, 255, 255)).child(view()),
        (WIDTH * SCALE, 40.0 * SCALE).into(),
        move |runner| {
            runner.provide_root_context(move || timers);
            runner.provide_root_context(move || controls);
        },
        f64::from(SCALE),
    );
    window.sync_and_update();
    window.sync_and_update();
    window
}

fn pixel(window: &mut TestingRunner, x: i32, y: i32) -> Pixel {
    let png = Image::from_encoded(Data::new_copy(&window.render())).expect("a picture");
    let mut surface = surfaces::raster_n32_premul(png.dimensions()).expect("a surface");
    surface.canvas().draw_image(png, (0, 0), None);
    surface
        .peek_pixels()
        .expect("pixels")
        .get_color((x * SCALE as i32, y * SCALE as i32))
}

fn fill_end(window: &TestingRunner, height: f32) -> f32 {
    window
        .find(|node, element| {
            let area = node.layout().area.scale(1.0 / SCALE, 1.0 / SCALE);
            (Rect::try_downcast(element).is_some()
                && area.height() == height
                && area.width() < WIDTH)
                .then_some(area.max_x())
        })
        .expect("the fill")
}

#[test]
fn the_indeterminate_segment_crosses_rests_and_comes_back_mirrored() {
    let at = |ms: f32| Sweep::at(ms / PROGRESS.indeterminate_ms as f32, 0.4, WIDTH, 8.0);
    assert!((at(0.0).left + 44.0).abs() < 0.01 && (at(0.0).length - 48.0).abs() < 0.01);
    assert!((at(415.0).length - WIDTH).abs() < 0.01);
    for resting in [830.0, 949.0] {
        assert!((at(resting).left - 196.0).abs() < 0.01);
    }
    for ms in [0.0, 100.0, 415.0, 700.0] {
        let (out, back) = (at(ms), at(950.0 + ms));
        assert!(!out.returning && back.returning);
        assert!((out.left + out.length - (WIDTH - back.left)).abs() < 0.1);
    }
}

#[test]
fn reduced_motion_stops_neither_the_bar_nor_the_spinner() {
    #[derive(PartialEq)]
    struct Reduced;
    impl Component for Reduced {
        fn render(&self) -> impl IntoElement {
            crate::theme::use_appearance(|config| config.reduced_motion = true);
            rect()
                .child(ProgressView::indeterminate("Copy"))
                .child(Spinner::new("Load"))
        }
    }
    let timers = Rc::new(RefCell::new(None));
    let seen = timers.clone();
    let mut window = window(true, move || {
        seen.replace(Some(Timers::get()));
        Reduced.into_element()
    });
    let widths = |window: &TestingRunner| {
        window.find_many(|node, element| {
            Rect::try_downcast(element).map(|_| node.layout().area.width())
        })
    };
    let before = widths(&window);
    window.poll_n(Duration::from_millis(5), 20);
    assert_ne!(widths(&window), before);
    let timers = timers.take().expect("the window's timers");
    assert!(!timers.queue.borrow().is_empty(), "the spinner's next step");
}

#[test]
fn an_empty_bar_keeps_a_tip_half_as_wide_as_it_is_tall() {
    let bar = || ProgressView::determinate("Copy", 0.0).into_element();
    assert_eq!(fill_end(&window(true, bar), 8.0), 4.0);
}

#[test]
fn mini_and_small_bars_are_thinner() {
    let shown = |size| {
        let bar = move || {
            rect()
                .child(ProgressView::determinate("Copy", 0.5))
                .control_size(size)
                .into_element()
        };
        fill_end(
            &window(true, bar),
            if size == ControlSize::Regular {
                8.0
            } else {
                6.0
            },
        )
    };
    for size in [ControlSize::Mini, ControlSize::Small, ControlSize::Regular] {
        assert_eq!(shown(size), WIDTH / 2.0);
    }
}

#[test]
fn an_inactive_window_grays_the_bar_whatever_its_tint() {
    let tint = Tint::Color(Rgba::rgb8(255, 0, 0));
    let bar = move || {
        ProgressView::determinate("Copy", 0.5)
            .tint(tint)
            .into_element()
    };
    let gray = color(PROGRESS_INACTIVE);
    let shown = pixel(&mut window(false, bar), 50, 10);
    assert_eq!(
        (shown.r(), shown.g(), shown.b()),
        (gray.r(), gray.g(), gray.b())
    );
    let shown = pixel(&mut window(true, bar), 50, 10);
    assert_eq!((shown.r(), shown.g(), shown.b()), (255, 0, 0));
}

#[test]
fn the_track_has_a_darker_edge() {
    let mut window = window(true, || {
        ProgressView::determinate("Copy", 0.1).into_element()
    });
    assert!(pixel(&mut window, 150, 6).r() < pixel(&mut window, 150, 10).r());
}

#[test]
fn a_value_that_arrives_mid_way_waits_for_the_running_fill_also_under_reduce_motion() {
    thread_local!(static VALUE: std::cell::Cell<Option<State<f32>>> = const { std::cell::Cell::new(None) });
    fn copying() -> Element {
        let value = use_state(|| 0.2f32);
        VALUE.set(Some(value));
        ProgressView::determinate("Copy", *value.read()).into_element()
    }
    #[derive(PartialEq)]
    struct Copying;
    impl Component for Copying {
        fn render(&self) -> impl IntoElement {
            crate::theme::use_appearance(|config| config.reduced_motion = true);
            copying()
        }
    }
    let mut window = window(true, || Copying.into_element());
    let mut value = VALUE.get().expect("the value");
    value.set(0.8);
    let mut frame = || {
        window.poll_n(Duration::from_millis(5), 1);
        fill_end(&window, 8.0)
    };
    let rising = (0..200).map(|_| frame()).find(|end| *end > 0.2 * WIDTH);
    assert!(rising.is_some_and(|end| end < 0.8 * WIDTH), "{rising:?}");
    value.set(0.2);
    let widest = (0..300).map(|_| frame()).fold(0.0, f32::max);
    assert!(widest > 0.78 * WIDTH, "{widest}");
    assert_eq!(fill_end(&window, 8.0), 0.2 * WIDTH);
}

#[test]
fn only_the_dark_blue_ring_brightens_when_it_is_full() {
    assert_eq!(ring_ink(DARK.accent_ring, 1.0), PROGRESS_RING_FULL_DARK);
    assert_eq!(ring_ink(DARK.accent_ring, 0.99), DARK.accent_ring);
    let orange = Rgba::rgb8(255, 149, 0);
    assert_eq!(ring_ink(orange, 1.0), orange);
}

#[test]
fn the_spokes_reach_the_edge_of_the_spinner_and_are_a_sixteenth_by_five() {
    let svg = spinner_svg(PROGRESS.spinner_spokes, 0.0, SpinnerStyle::tengen().stroke);
    let svg = String::from_utf8_lossy(&svg).into_owned();
    assert!(svg.contains(r#"stroke-width="2""#));
    assert!(svg.contains(r#"y1="1" x2="8" y2="4""#));
}
