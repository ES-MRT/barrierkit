use ctdesign::{DARK, PROGRESS, PROGRESS_RING_FULL_DARK, Rgba, ease_in_ease_out};
use freya_animation::prelude::{OnChange, OnCreation, OnFinish, use_animation};
use freya_components::cache::AssetAge;
use freya_core::prelude::*;
use std::borrow::Cow;
use torin::prelude::{Alignment, Position, Size};

use crate::animation::{Clock, effective, use_animated_always};
use crate::backdrop::Tint;
use crate::controls::{dimmed, shadowed};
use crate::elements::{Overrides, forward_key, forward_overrides};
use crate::styles::{
    Animation, ControlState, Gradient, LayoutDirection, Painted, Paints, ProgressRingStyle,
    ProgressViewStyle, ShapeStyle, SpinnerStyle, StateValue, Theme, resolve, window_fill,
};
use crate::symbol::svg_viewer;
use crate::theme::color;

#[derive(PartialEq)]
pub struct ProgressView {
    label: Cow<'static, str>,
    value: Option<f32>,
    style: Theme,
    key: DiffKey,
    overrides: Overrides,
}

impl ProgressView {
    pub fn determinate(label: impl Into<Cow<'static, str>>, value: f32) -> Self {
        Self {
            label: label.into(),
            value: Some(value.clamp(0.0, 1.0)),
            style: Theme::tengen(),
            key: DiffKey::None,
            overrides: Overrides::default(),
        }
    }

    pub fn indeterminate(label: impl Into<Cow<'static, str>>) -> Self {
        Self {
            label: label.into(),
            value: None,
            style: Theme::tengen(),
            key: DiffKey::None,
            overrides: Overrides::default(),
        }
    }

    pub fn style(
        mut self,
        restyle: impl Fn(ProgressViewStyle) -> ProgressViewStyle + 'static,
    ) -> Self {
        self.style = self.style.style(restyle);
        self
    }

    pub fn tint(self, tint: Tint) -> Self {
        self.style(move |style| ProgressViewStyle {
            fill: StateValue::new(window_fill(tint)),
            ..style
        })
    }
}

struct Sweep {
    left: f32,
    length: f32,
    squash: f32,
    tail_opacity: f32,
    returning: bool,
}

impl Sweep {
    fn at(cycle: f32, share: f32, width: f32, height: f32) -> Self {
        let returning = cycle >= 0.5;
        let pass_ms = (cycle % 0.5) * PROGRESS.indeterminate_ms as f32;
        let travelled = (pass_ms / PROGRESS.indeterminate_travel_ms as f32).min(1.0);
        let scale = |at| keyed(PROGRESS.indeterminate_scale, at);
        let first = height / 2.0 - share * width * scale(0.0);
        let last = width - height / 2.0;
        let grown = share + (1.0 - share) * keyed(PROGRESS.indeterminate_growth, travelled);
        let length = width * grown * scale(travelled);
        let left = first + (last - first) * ease_in_ease_out(travelled);
        Self {
            left: if returning {
                width - left - length
            } else {
                left
            },
            length,
            squash: keyed(PROGRESS.indeterminate_squash, travelled),
            tail_opacity: keyed(PROGRESS.indeterminate_tail_opacity, travelled),
            returning,
        }
    }
}

fn keyed(keys: &[(f32, f32)], at: f32) -> f32 {
    let next = keys.partition_point(|(time, _)| *time < at);
    match (
        next.checked_sub(1).and_then(|last| keys.get(last)),
        keys.get(next),
    ) {
        (Some((from, start)), Some((to, end))) => start + (end - start) * (at - from) / (to - from),
        (Some((_, value)), None) | (None, Some((_, value))) => *value,
        (None, None) => 0.0,
    }
}

fn use_running(animation: Animation, restart: bool) -> f32 {
    let animation = effective(animation, false);
    let duration_ms = use_reactive(&animation.duration_ms());
    let elapsed = use_animation(move |conf| {
        let duration_ms = *duration_ms.read();
        if duration_ms > 0 {
            conf.on_creation(OnCreation::Run)
                .on_change(OnChange::Rerun)
                .on_finish(if restart {
                    OnFinish::restart()
                } else {
                    OnFinish::reverse()
                });
        }
        Clock::new(0.0, 1.0).time(duration_ms)
    });
    if animation.duration_ms() == 0 {
        0.0
    } else {
        animation.progress(elapsed.get().value())
    }
}

forward_overrides!(ProgressView);

forward_key!(ProgressView);

impl Component for ProgressView {
    forward_key!();

    fn render(&self) -> impl IntoElement {
        let style: ProgressViewStyle = resolve(&self.style);
        let state = ControlState::default();
        let paints = Paints::current(state);
        let cycle = use_running(
            if self.value.is_some() {
                Animation::None
            } else {
                style.animation
            },
            true,
        );
        let target = self.value.unwrap_or(0.0);
        let mut goal = use_state(|| target);
        let fill = use_animated_always(*goal.read(), style.fill_animation);
        if fill == *goal.peek() {
            goal.set_if_modified(target);
        }
        let mut width = use_state(|| 0.0f32);
        let height = style.height;
        let (left, length, thickness, paint) = match self.value {
            Some(_) => {
                let end = (*width.read() * fill).max(height / 2.0);
                (
                    (end - height).min(0.0),
                    Size::percent(fill * 100.0),
                    height,
                    style.fill.clone(),
                )
            }
            None => {
                let sweep = Sweep::at(cycle, style.indeterminate_length, *width.read(), height);
                let solid = paints.color(style.fill.resolve(state));
                let tail = Rgba {
                    a: solid.a * sweep.tail_opacity,
                    ..solid
                };
                (
                    sweep.left,
                    Size::px(sweep.length),
                    height * sweep.squash,
                    StateValue::new(ShapeStyle::Gradient(Gradient::new(
                        if sweep.returning { 90.0 } else { -90.0 },
                        vec![
                            (ShapeStyle::Color(tail), 0.0),
                            (ShapeStyle::Color(solid), PROGRESS.indeterminate_tail),
                        ],
                    ))),
                )
            }
        };
        let value = self.value;
        let radius = style
            .shape
            .corner_radius(height, height, LayoutDirection::LeftToRight);

        let bar = rect()
            .a11y_role(AccessibilityRole::ProgressIndicator)
            .a11y_alt(&*self.label)
            .a11y_builder(move |node| {
                if let Some(value) = value {
                    node.set_numeric_value(f64::from(value));
                }
            })
            .width(Size::fill())
            .height(Size::px(height))
            .corner_radius(radius)
            .overflow(Overflow::Clip)
            .painted(&paints, &style.track)
            .bordered(&paints, style.border.as_ref())
            .on_sized(move |event: Event<SizedEventData>| {
                width.set_if_modified(event.area.width());
            })
            .main_align(Alignment::Center)
            .offset_x(left)
            .child(
                rect()
                    .width(length)
                    .min_width(Size::px(height))
                    .height(Size::px(thickness))
                    .corner_radius(radius)
                    .painted(&paints, &paint),
            );
        self.overrides.apply(
            rect()
                .width(Size::fill())
                .height(Size::px(style.frame_height))
                .main_align(Alignment::Center)
                .child(dimmed(shadowed(bar, &style.shadows), style.opacity)),
        )
    }
}

#[derive(PartialEq)]
pub struct ProgressRing {
    label: Cow<'static, str>,
    value: f32,
    style: Theme,
    key: DiffKey,
    overrides: Overrides,
}

impl ProgressRing {
    pub fn new(label: impl Into<Cow<'static, str>>, value: f32) -> Self {
        Self {
            label: label.into(),
            value: value.clamp(0.0, 1.0),
            style: Theme::tengen(),
            key: DiffKey::None,
            overrides: Overrides::default(),
        }
    }

    pub fn style(
        mut self,
        restyle: impl Fn(ProgressRingStyle) -> ProgressRingStyle + 'static,
    ) -> Self {
        self.style = self.style.style(restyle);
        self
    }
}

fn ring_ink(ink: Rgba, value: f32) -> Rgba {
    if value >= 1.0 && ink == DARK.accent_ring {
        PROGRESS_RING_FULL_DARK
    } else {
        ink
    }
}

forward_overrides!(ProgressRing);

forward_key!(ProgressRing);

impl Component for ProgressRing {
    forward_key!();

    fn render(&self) -> impl IntoElement {
        let style: ProgressRingStyle = resolve(&self.style);
        let state = ControlState::default();
        let paints = Paints::current(state);
        let size = style.size;
        let stroke = style.stroke;
        let radius = (size - stroke) / 2.0;
        let circumference = std::f32::consts::TAU * radius;
        let filled = circumference * (self.value - style.trim / 360.0).max(0.0);
        let circle = |dash: String| {
            format!(
                r#"<svg viewBox="0 0 {size} {size}"><circle cx="{c}" cy="{c}" r="{radius}" fill="none" stroke="currentColor" stroke-width="{stroke}" stroke-linecap="round" {dash} transform="rotate(-90 {c} {c})"/></svg>"#,
                c = size / 2.0,
            )
        };
        let layer = |svg: String, ink: Rgba| {
            svg_viewer(svg)
                .width(Size::px(size))
                .height(Size::px(size))
                .color(color(ink))
        };
        let value = self.value;
        let ink = ring_ink(paints.color(style.fill.resolve(state)), value);

        let root = dimmed(
            rect()
                .a11y_role(AccessibilityRole::ProgressIndicator)
                .a11y_alt(&*self.label)
                .a11y_builder(move |node| node.set_numeric_value(f64::from(value)))
                .width(Size::px(size))
                .height(Size::px(size))
                .child(layer(
                    circle(String::new()),
                    paints.color(style.track.resolve(state)),
                ))
                .maybe(value > 0.0, |ring| {
                    ring.child(
                        rect().position(Position::new_absolute()).child(
                            layer(
                                circle(format!(r#"stroke-dasharray="{filled} {circumference}""#)),
                                ink,
                            )
                            .asset_age(AssetAge::zero()),
                        ),
                    )
                }),
            style.opacity,
        );
        self.overrides.apply(root)
    }
}

#[derive(PartialEq)]
pub struct Spinner {
    label: Cow<'static, str>,
    style: Theme,
    key: DiffKey,
    overrides: Overrides,
}

impl Spinner {
    pub fn new(label: impl Into<Cow<'static, str>>) -> Self {
        Self {
            label: label.into(),
            style: Theme::tengen(),
            key: DiffKey::None,
            overrides: Overrides::default(),
        }
    }

    pub fn style(mut self, restyle: impl Fn(SpinnerStyle) -> SpinnerStyle + 'static) -> Self {
        self.style = self.style.style(restyle);
        self
    }
}

forward_overrides!(Spinner);

forward_key!(Spinner);

impl Component for Spinner {
    forward_key!();

    fn render(&self) -> impl IntoElement {
        let style: SpinnerStyle = resolve(&self.style);
        let state = ControlState::default();
        let paints = Paints::current(state);
        let spokes = style.spokes;
        let turn_ms = effective(style.animation, false).duration_ms();
        let started = use_hook(std::time::Instant::now);
        let step = std::time::Duration::from_millis(turn_ms) / style.frames;
        crate::app::use_timeline(turn_ms > 0, step);
        let frame = match step.as_nanos() {
            0 => 0,
            nanos => (started.elapsed().as_nanos() / nanos % u128::from(style.frames)) as u32,
        };
        let phase = frame as f32 * spokes as f32 / style.frames as f32;
        let size = style.size;

        let root = dimmed(
            rect()
                .a11y_role(AccessibilityRole::ProgressIndicator)
                .a11y_alt(&*self.label)
                .width(Size::px(size))
                .height(Size::px(size))
                .child(
                    svg_viewer(spinner_svg(spokes, phase, style.stroke))
                        .width(Size::px(size))
                        .height(Size::px(size))
                        .color(color(paints.color(style.spoke.resolve(state)))),
                ),
            style.opacity,
        );
        self.overrides.apply(root)
    }
}

fn spinner_svg(spokes: u32, phase: f32, stroke: f32) -> Bytes {
    let (top, bottom) = (stroke / 2.0, PROGRESS.spinner_length - stroke / 2.0);
    let lines: String = (0..spokes)
        .map(|spoke| {
            let angle = spoke as f32 * 360.0 / spokes as f32;
            let opacity = 1.0 - (spoke as f32 + phase).rem_euclid(spokes as f32) / spokes as f32;
            format!(
                r#"<line x1="8" y1="{top}" x2="8" y2="{bottom}" stroke-opacity="{opacity}" transform="rotate(-{angle} 8 8)"/>"#
            )
        })
        .collect();
    Bytes::from(format!(
        r#"<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="{}" stroke-linecap="round">{lines}</svg>"#,
        stroke
    ))
}

#[cfg(feature = "testing")]
#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::time::{Duration, Instant};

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
        window.poll(Duration::from_millis(5), Duration::from_millis(100));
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
        window.poll(Duration::from_millis(5), Duration::from_millis(150));
        let rising = fill_end(&window, 8.0);
        assert!(rising > 0.2 * WIDTH && rising < 0.8 * WIDTH, "{rising}");
        value.set(0.2);
        let started = Instant::now();
        let mut widest = 0.0f32;
        while started.elapsed() < Duration::from_millis(1500) {
            window.poll_n(Duration::from_millis(2), 1);
            widest = widest.max(fill_end(&window, 8.0));
        }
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
}
