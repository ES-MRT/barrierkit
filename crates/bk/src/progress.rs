use ctdesign::PROGRESS;
use freya_animation::prelude::{OnChange, OnCreation, OnFinish, use_animation};
use freya_components::cache::AssetAge;
use freya_core::prelude::*;
use std::borrow::Cow;
use torin::prelude::{Alignment, Direction, Position, Size};

use crate::animation::{Clock, effective, use_animated_own};
use crate::backdrop::Tint;
use crate::controls::{dimmed, shadowed};
use crate::elements::{Overrides, forward_key, forward_overrides};
use crate::styles::{
    Animation, ControlState, Gradient, LayoutDirection, Painted, Paints, ProgressRingStyle,
    ProgressViewStyle, ShapeStyle, SpinnerStyle, StateValue, Theme, resolve,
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
            fill: StateValue::new(tint.into()),
            ..style
        })
    }
}

fn use_running(animation: Animation, restart: bool) -> f32 {
    let animation = effective(animation, crate::theme::resolved().reduced_motion);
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
        let paints = Paints::current(ControlState::default());
        let sweep = use_running(
            if self.value.is_some() {
                Animation::None
            } else {
                style.animation
            },
            true,
        );
        let fill = use_animated_own(self.value.unwrap_or(0.0), style.fill_animation);
        let (start, length) = match self.value {
            Some(_) => (0.0, fill),
            None => {
                let head = sweep * (1.0 + style.indeterminate_length);
                let tail = (head - style.indeterminate_length).max(0.0);
                (tail, head.min(1.0) - tail)
            }
        };
        let fill_paint = match self.value {
            Some(_) => style.fill.clone(),
            None => StateValue::new(ShapeStyle::Gradient(Gradient::new(
                90.0,
                vec![
                    (style.fill.resolve(ControlState::default()).clone(), 0.0),
                    (ShapeStyle::Clear, 1.0),
                ],
            ))),
        };
        let value = self.value;
        let height = style.height;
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
            .direction(Direction::Horizontal)
            .child(rect().width(Size::percent(start * 100.0)))
            .child(
                rect()
                    .width(Size::percent(length * 100.0))
                    .height(Size::fill())
                    .corner_radius(radius)
                    .painted(&paints, &fill_paint),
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
        let layer = |svg: String, paint: &StateValue<_>| {
            svg_viewer(svg)
                .width(Size::px(size))
                .height(Size::px(size))
                .color(color(paints.color(paint.resolve(state))))
        };
        let value = self.value;

        let root = dimmed(
            rect()
                .a11y_role(AccessibilityRole::ProgressIndicator)
                .a11y_alt(&*self.label)
                .a11y_builder(move |node| node.set_numeric_value(f64::from(value)))
                .width(Size::px(size))
                .height(Size::px(size))
                .child(layer(circle(String::new()), &style.track))
                .maybe(value > 0.0, |ring| {
                    ring.child(
                        rect().position(Position::new_absolute()).child(
                            layer(
                                circle(format!(r#"stroke-dasharray="{filled} {circumference}""#)),
                                &style.fill,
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
        let turn_ms =
            effective(style.animation, crate::theme::resolved().reduced_motion).duration_ms();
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::styles::ControlStyle;

    #[test]
    fn the_spokes_reach_the_edge_of_the_spinner_and_are_a_sixteenth_by_five() {
        let svg = spinner_svg(PROGRESS.spinner_spokes, 0.0, SpinnerStyle::tengen().stroke);
        let svg = String::from_utf8_lossy(&svg).into_owned();
        assert!(svg.contains(r#"stroke-width="2""#));
        assert!(svg.contains(r#"y1="1" x2="8" y2="4""#));
    }
}
