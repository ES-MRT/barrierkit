use ctdesign::{DARK, PROGRESS, PROGRESS_RING_FULL_DARK, Rgba, ease_in_ease_out};
use freya_animation::prelude::{OnChange, OnCreation, OnFinish, use_animation};
use freya_components::cache::AssetAge;
use freya_core::prelude::*;
use std::borrow::Cow;
use torin::prelude::{Alignment, Position, Size};

use crate::animation::{Clock, effective, use_animated_always};
use crate::backdrop::Tint;
use crate::controls::{dimmed, shadowed};
use crate::elements::{Overrides, forward_overrides};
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
    overrides: Overrides,
}

impl ProgressView {
    pub fn determinate(label: impl Into<Cow<'static, str>>, value: f32) -> Self {
        Self {
            label: label.into(),
            value: Some(value.clamp(0.0, 1.0)),
            style: Theme::tengen(),
            overrides: Overrides::default(),
        }
    }

    pub fn indeterminate(label: impl Into<Cow<'static, str>>) -> Self {
        Self {
            label: label.into(),
            value: None,
            style: Theme::tengen(),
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

impl Component for ProgressView {
    forward_overrides!();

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
    overrides: Overrides,
}

impl ProgressRing {
    pub fn new(label: impl Into<Cow<'static, str>>, value: f32) -> Self {
        Self {
            label: label.into(),
            value: value.clamp(0.0, 1.0),
            style: Theme::tengen(),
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

impl Component for ProgressRing {
    forward_overrides!();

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
    overrides: Overrides,
}

impl Spinner {
    pub fn new(label: impl Into<Cow<'static, str>>) -> Self {
        Self {
            label: label.into(),
            style: Theme::tengen(),
            overrides: Overrides::default(),
        }
    }

    pub fn style(mut self, restyle: impl Fn(SpinnerStyle) -> SpinnerStyle + 'static) -> Self {
        self.style = self.style.style(restyle);
        self
    }
}

forward_overrides!(Spinner);

impl Component for Spinner {
    forward_overrides!();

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
mod tests;
