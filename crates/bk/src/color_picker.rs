use ctdesign::{COLOR_PICKER, HAIRLINE, MULTICOLOR, Rgba};
use freya_core::prelude::*;
use std::borrow::Cow;
use torin::prelude::{Direction, Gaps, Size};

use crate::color_panel::{Target, next_target_id, present, shared};
use crate::controlled::commit;
use crate::controls::{dimmed, opacity_when, shadowed};
use crate::elements::{Overrides, forward_overrides};
use crate::environment::use_disabled;
use crate::interaction::{control_state, use_interaction};
use crate::styles::{
    ColorPickerStyle, ControlState, LayoutDirection, Painted, Paints, Theme, resolve,
};
use crate::theme::color;

pub fn hsb_to_rgb(hue: f32, saturation: f32, brightness: f32) -> Rgba {
    let sector = (hue.rem_euclid(1.0) * 6.0).min(5.999);
    let chroma = brightness * saturation;
    let x = chroma * (1.0 - (sector % 2.0 - 1.0).abs());
    let (r, g, b) = match sector as u32 {
        0 => (chroma, x, 0.0),
        1 => (x, chroma, 0.0),
        2 => (0.0, chroma, x),
        3 => (0.0, x, chroma),
        4 => (x, 0.0, chroma),
        _ => (chroma, 0.0, x),
    };
    let base = brightness - chroma;
    Rgba {
        r: r + base,
        g: g + base,
        b: b + base,
        a: 1.0,
    }
}

pub fn rgb_to_hsb(rgba: Rgba) -> (f32, f32, f32) {
    let max = rgba.r.max(rgba.g).max(rgba.b);
    let min = rgba.r.min(rgba.g).min(rgba.b);
    let chroma = max - min;
    let hue = if chroma == 0.0 {
        0.0
    } else if max == rgba.r {
        ((rgba.g - rgba.b) / chroma).rem_euclid(6.0) / 6.0
    } else if max == rgba.g {
        ((rgba.b - rgba.r) / chroma + 2.0) / 6.0
    } else {
        ((rgba.r - rgba.g) / chroma + 4.0) / 6.0
    };
    let saturation = if max == 0.0 { 0.0 } else { chroma / max };
    (hue, saturation, max)
}

pub fn hex(rgba: Rgba) -> String {
    let byte = |channel: f32| (channel.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!(
        "#{:02X}{:02X}{:02X}",
        byte(rgba.r),
        byte(rgba.g),
        byte(rgba.b)
    )
}

#[derive(PartialEq)]
pub struct ColorPicker {
    label: Cow<'static, str>,
    color: State<Rgba>,
    disabled: bool,
    style: Theme,
    overrides: Overrides,
}

impl ColorPicker {
    pub fn new(label: impl Into<Cow<'static, str>>, color: State<Rgba>) -> Self {
        Self {
            label: label.into(),
            color,
            disabled: false,
            style: Theme::tengen(),
            overrides: Overrides::default(),
        }
    }

    pub fn style(
        mut self,
        restyle: impl Fn(ColorPickerStyle) -> ColorPickerStyle + 'static,
    ) -> Self {
        self.style = self.style.style(restyle);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

forward_overrides!(ColorPicker);

impl Component for ColorPicker {
    fn render(&self) -> impl IntoElement {
        let style: ColorPickerStyle = resolve(&self.style);
        let interaction = use_interaction();
        let disabled = use_disabled(self.disabled);
        let paints = Paints::current(control_state(interaction, disabled));
        let bound = self.color;
        let shown = *bound.read();
        let id = use_hook(next_target_id);
        let active = shared()
            .read()
            .target
            .as_ref()
            .is_some_and(|target| target.id == id);
        use_drop(move || {
            let mut panel = shared();
            if panel
                .peek()
                .target
                .as_ref()
                .is_some_and(|target| target.id == id)
            {
                panel.write().target = None;
            }
        });
        let paints = if active {
            Paints::current(ControlState {
                pressed: true,
                ..control_state(interaction, disabled)
            })
        } else {
            paints
        };
        let (width, height) = style.size;
        let radius = style
            .well_shape
            .corner_radius(width, height, LayoutDirection::LeftToRight);
        let shift = if crate::theme::resolved().scheme == ctappearance::ColorScheme::Light {
            -style.ring_shift
        } else {
            style.ring_shift
        };
        let moved = |channel: f32| (channel + shift).clamp(0.0, 1.0);
        let ring = Rgba {
            r: moved(shown.r),
            g: moved(shown.g),
            b: moved(shown.b),
            ..shown
        };
        let well = interaction
            .attach(rect(), !disabled)
            .a11y_role(AccessibilityRole::ColorWell)
            .a11y_alt(&*self.label)
            .width(Size::px(width))
            .height(Size::px(height))
            .corner_radius(radius)
            .painted(&paints, &style.bezel)
            .center()
            .child(
                rect()
                    .width(Size::px(width - 2.0 * style.inset))
                    .height(Size::px(height - 2.0 * style.inset))
                    .corner_radius(crate::style::concentric(radius, style.inset))
                    .background(color(shown))
                    .border(
                        Border::new()
                            .width(HAIRLINE)
                            .alignment(BorderAlignment::Inner)
                            .fill(color(ring)),
                    ),
            )
            .on_press(move |_| {
                if disabled {
                    return;
                }
                // AppKit: a click on the active well deactivates it and leaves the panel open.
                if active {
                    shared().write().target = None;
                } else {
                    let on_change = Callback::new(move |picked| commit(bound, picked));
                    present(shown, Some(Target { id, on_change }));
                }
            });
        let well = interaction.focus_ring(shadowed(well, &style.shadows), radius.top_left());
        let wheel =
            style.wheel.then(|| {
                rect()
                    .margin(Gaps::new(0.0, 0.0, 0.0, COLOR_PICKER.expanded_gap))
                    .width(Size::px(COLOR_PICKER.wheel_size))
                    .height(Size::px(height))
                    .corner_radius(COLOR_PICKER.wheel_radius)
                    .painted(&paints, &style.wheel_background)
                    .center()
                    .child(
                        rect()
                            .width(Size::px(COLOR_PICKER.wheel_diameter))
                            .height(Size::px(COLOR_PICKER.wheel_diameter))
                            .corner_radius(COLOR_PICKER.wheel_diameter / 2.0)
                            .background(ConicGradient::new().stops(
                                MULTICOLOR.iter().enumerate().map(|(index, stop)| {
                                    GradientStop::new(
                                        color(*stop),
                                        index as f32 * 100.0 / (MULTICOLOR.len() - 1) as f32,
                                    )
                                }),
                            ))
                            .child(
                                rect()
                                    .expanded()
                                    .corner_radius(COLOR_PICKER.wheel_diameter / 2.0)
                                    .background(RadialGradient::new().stops([
                                        GradientStop::new(color(COLOR_PICKER.wheel_center), 0.0),
                                        GradientStop::new(
                                            color(Rgba {
                                                a: 0.0,
                                                ..COLOR_PICKER.wheel_center
                                            }),
                                            70.0,
                                        ),
                                    ])),
                            ),
                    )
            });
        let root = dimmed(
            rect()
                .direction(Direction::Horizontal)
                .child(well)
                .maybe_child(wheel),
            opacity_when(disabled, style.opacity, COLOR_PICKER.disabled_opacity),
        );
        self.overrides.apply(root)
    }
}

pub struct ColorPanel;

impl ColorPanel {
    /// `NSColorPanel.shared`: shows the panel with `initial` and sends each change to `on_change`.
    pub fn show(initial: Rgba, on_change: impl Into<Callback<Rgba, ()>>) {
        let on_change = on_change.into();
        present(
            initial,
            Some(Target {
                id: next_target_id(),
                on_change,
            }),
        );
    }
}
