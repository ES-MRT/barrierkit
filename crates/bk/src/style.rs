use std::borrow::Cow;

use ctdesign::{CORNER_SMOOTHING, Font, Rgba};
use freya_core::prelude::*;
use freya_engine::prelude::{Color4f, Colors, Gradient, Interpolation, Shader, TileMode, shaders};

use crate::{fonts::optical, theme::color};
use torin::prelude::Gaps;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub label: Rgba,
    pub secondary_label: Rgba,
    pub tertiary_label: Rgba,
    pub separator: Rgba,
    pub outline: Rgba,
    pub control_border: Rgba,
    pub window_background: Rgba,
    pub content_background: Rgba,
    pub control_background: Rgba,
    pub system_fill: Rgba,
    pub toggle_accent: Rgba,
    pub selected_content: Rgba,
    pub selected_content_inactive: Rgba,
    pub combo_button: Rgba,
    pub segment_divider: Rgba,
    pub ring_accent: Rgba,
    pub toggle_accent_disabled: Rgba,
    pub on_selected_content: Rgba,
    pub separator_strong: Rgba,
    pub control_background_disabled: Rgba,
    pub text_background: Rgba,
    pub control_hover: Rgba,
    pub accent: Rgba,
    pub accent_inactive: Rgba,
    pub on_accent: Rgba,
    pub destructive: Rgba,
    pub raised_background: Rgba,
    pub sunken_background: Rgba,
    pub scrim: Rgba,
    pub selected_control: Rgba,
    pub card_border: Rgba,
}

impl Palette {
    pub fn current() -> Self {
        let palette = try_consume_context::<State<Palette>>()
            .map_or_else(Self::system, |state| *state.read());
        if crate::platform::window_activated() {
            palette
        } else {
            let (toggle_accent, ring_accent) = if crate::backdrop::tinted().is_some() {
                (palette.accent_inactive, palette.accent_inactive)
            } else {
                let inactive = crate::styles::inactive_palette();
                (inactive.on, inactive.ring)
            };
            Self {
                accent: palette.accent_inactive,
                toggle_accent,
                ring_accent,
                selected_content: palette.selected_content_inactive,
                on_selected_content: palette.label,
                on_accent: palette.label,
                ..palette
            }
        }
    }

    pub fn system() -> Self {
        let resolved = crate::theme::resolved();
        let base = resolved.palette();
        let outline = if resolved.contrast {
            base.separator
        } else {
            base.line
        };
        Self {
            label: base.ink_strong,
            secondary_label: base.ink_muted,
            tertiary_label: base.ink_faint,
            separator: base.separator,
            outline,
            control_border: base.line_strong,
            window_background: resolved.surfaces.window,
            content_background: resolved.surfaces.content,
            control_background: resolved.surfaces.control,
            system_fill: base.system_fill,
            control_background_disabled: base.control_disabled,
            text_background: base.text_background,
            control_hover: resolved.surfaces.hover,
            accent: resolved.control_accent,
            toggle_accent: resolved.toggle_accent,
            selected_content: resolved.accent,
            selected_content_inactive: base.selected_content_inactive,
            combo_button: base.combo_button,
            segment_divider: base.segment_divider,
            ring_accent: resolved.ring_accent,
            toggle_accent_disabled: resolved.toggle_accent_disabled,
            on_selected_content: resolved.on_accent,
            separator_strong: base.separator_strong,
            accent_inactive: base.accent_inactive,
            on_accent: resolved.on_accent,
            destructive: base.danger,
            raised_background: resolved.surfaces.raised,
            sunken_background: resolved.surfaces.sunken,
            scrim: base.scrim,
            selected_control: resolved.text_highlight,
            card_border: base.card_border,
        }
    }
}

pub fn text(content: impl Into<Cow<'static, str>>, face: Font, ink: Rgba) -> Label {
    with_font(label().text(content), face)
        .max_lines(1)
        .color(color(ink))
}

pub(crate) fn with_font(label: Label, face: Font) -> Label {
    text_style(label, face).line_height(face.line_height as f32 / face.size as f32)
}

// SwiftUI advances a wrapped line by the pitch and keeps a single line its height; Skia puts the extra above the glyphs, so the text gives it back at the top.
pub(crate) fn with_pitch(label: Label, face: Font) -> Label {
    let trim = face.line_height as f32 - face.line_pitch as f32;
    let lift = face.glyph_lift as f32;
    text_style(label, face)
        .line_height(face.line_pitch as f32 / face.size as f32)
        .margin(Gaps::new(trim - lift, 0.0, lift, 0.0))
}

pub(crate) fn text_style<T: TextStyleExt>(element: T, face: Font) -> T {
    sized_font(element, face.family, face.size as f32).font_weight(face.weight as i32)
}

pub(crate) fn sized_font<T: TextStyleExt>(mut element: T, family: &str, size: f32) -> T {
    let (family, spacing) = optical(crate::fonts::system_family(family), size);
    // Freya's `font_family` appends a fallback; a restyled text replaces its face.
    element.text_style_data_mut().font_families.clear();
    let element = element.font_family(family).font_size(size);
    if let Some(spacing) = spacing {
        element.letter_spacing(spacing)
    } else {
        element
    }
}

pub fn continuous_corner(radius: f32) -> CornerRadius {
    continuous(CornerRadius::new_all(radius))
}

// The curve macOS draws on screen for cornerCurve = .continuous: Freya's smoothing s runs it to (1 + s) R (docs/barrierkit/04-appearance-and-tokens.md#corners).
pub(crate) fn continuous(radius: CornerRadius) -> CornerRadius {
    radius.with_smoothing(CORNER_SMOOTHING)
}

pub(crate) fn concentric(outer: CornerRadius, inset: f32) -> CornerRadius {
    let inner = |radius| ctappearance::corner::concentric(radius, inset, inset, 0.0);
    CornerRadius::new(
        inner(outer.top_left()),
        inner(outer.top_right()),
        inner(outer.bottom_right()),
        inner(outer.bottom_left()),
    )
    .with_smoothing(outer.smoothing())
}

fn gradient(stops: &[(f32, Rgba)], shader: impl Fn(&Gradient) -> Option<Shader>) -> Option<Shader> {
    let (colors, offsets): (Vec<Color4f>, Vec<f32>) = stops
        .iter()
        .map(|&(offset, c)| (Color4f::new(c.r, c.g, c.b, c.a), offset))
        .unzip();
    shader(&Gradient::new(
        Colors::new(&colors, Some(&offsets), TileMode::Clamp, None),
        Interpolation::default(),
    ))
}

pub(crate) fn linear(from: (f32, f32), to: (f32, f32), stops: &[(f32, Rgba)]) -> Option<Shader> {
    gradient(stops, |gradient| {
        shaders::linear_gradient((from, to), gradient, None)
    })
}

pub(crate) fn radial(center: (f32, f32), radius: f32, stops: &[(f32, Rgba)]) -> Option<Shader> {
    gradient(stops, |gradient| {
        shaders::radial_gradient((center, radius), gradient, None)
    })
}
