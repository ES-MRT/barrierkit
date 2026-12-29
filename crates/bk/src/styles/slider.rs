use ctappearance::Resolved;
use ctdesign::{CAPTION, ControlSize, Font, KNOB_SHADOW, SETTINGS, SLIDER, SWITCH, slider_press};

use super::{
    Animation, Axis, ControlStyle, Edge, Role, ShadowStyle, Shape, ShapeStyle, StateValue,
    disabled_slider_fill, reduce_motion,
};

/// On a horizontal slider `Leading` is `Top` and `Trailing` is `Bottom`; on a
/// vertical one `Top` is `Leading` and `Bottom` is `Trailing`. The arrow keys
/// follow the axis: ↑ always adds one increment (a step, or 5% of a free slider's range) and ↓
/// removes one.
#[derive(Clone, Debug)]
pub struct SliderStyle {
    /// Tengen: `SETTINGS.strength.width`, the length along the axis.
    pub width: f32,
    /// Tengen: `SETTINGS.strength.track`.
    pub track_height: f32,
    /// Tengen: `(SLIDER.knob_width, SLIDER.knob_height)`: along the axis, across it.
    pub knob_size: (f32, f32),
    /// Tengen, with `tick_gap`, `label_gap`: `SETTINGS.strength.{tick, tick_gap, label_gap}`.
    pub tick_size: f32,
    /// Tengen, with `tick_size`, `label_gap`: `SETTINGS.strength.{tick, tick_gap, label_gap}`.
    pub tick_gap: f32,
    /// Tengen, with `tick_size`, `tick_gap`: `SETTINGS.strength.{tick, tick_gap, label_gap}`.
    pub label_gap: f32,
    /// Tengen: `Capsule`; the fill takes the same shape.
    pub track_shape: Shape,
    /// Tengen: `Capsule`.
    pub knob_shape: Shape,
    /// Tengen: `Circle`.
    pub tick_shape: Shape,
    /// Tengen: `Role(SystemFill)`.
    pub track: StateValue<ShapeStyle>,
    /// Tengen: `Role(ToggleAccent)`, disabled `Color(DisabledPalette.slider_fill)` (`on` in an inactive window).
    pub fill: StateValue<ShapeStyle>,
    /// Tengen: `Color(SWITCH.knob_color)`.
    pub knob: StateValue<ShapeStyle>,
    /// Tengen: `Role(TertiaryLabel)`, disabled `Role(SystemFill)`.
    pub tick: StateValue<ShapeStyle>,
    /// Tengen: `Role(Label)`.
    pub label: StateValue<ShapeStyle>,
    /// Tengen: `None`; paint and width, drawn inside the knob in one color.
    pub knob_border: Option<(ShapeStyle, f32)>,
    /// Tengen: `[KNOB_SHADOW]`; they fade out with the knob as the compositor draws it as glass.
    pub knob_shadows: Vec<ShadowStyle>,
    /// Tengen: `SLIDER.knob_pressed_scale`: how much the knob grows while it is held.
    pub knob_pressed_scale: f32,
    /// Tengen: `Some(Role(ControlBackground))`: while held, the compositor draws the knob as Liquid
    /// Glass (`set_knobs`): this paint at `SLIDER.knob_glass_alpha` over `SLIDER.knob_lens`
    /// (`knob_lens_dark` in dark), so its outline is part of the glass. Without compositor support, or under Reduce Transparency, the knob stays opaque; `None` keeps the opaque knob.
    pub knob_glass: Option<ShapeStyle>,
    /// Tengen: `1.0`, for every part.
    pub opacity: f32,
    /// Tengen: `1.0`: a disabled slider changes its fill, not its opacity.
    pub disabled_opacity: f32,
    /// Tengen: `Horizontal`; `Vertical` grows upwards.
    pub axis: Axis,
    /// Tengen: `Some(Edge::Bottom)`; the ticks sit on the same side, below when `None` hides
    /// the labels and their space.
    pub labels: Option<Edge>,
    /// Tengen: `CAPTION`.
    pub label_font: Font,
    /// Tengen: `Spring { duration_ms: SLIDER.click_ms, bounce: SLIDER.click_bounce }`: the knob
    /// and the fill move to a click on the track; a drag, a key and a value set in code are
    /// instant unless inside `with_animation`; `None` makes the click jump.
    pub animation: Animation,
    /// Tengen: `Custom { duration_ms: SLIDER.press_ms, curve: slider_press }`: the knob grows
    /// when it is held and shrinks when it is let go.
    pub press_animation: Animation,
}

impl SliderStyle {
    pub(crate) fn sized(self, size: ControlSize) -> Self {
        let row = SLIDER.size(size);
        Self {
            track_height: row.track,
            knob_size: (row.knob_width, row.height),
            ..self
        }
    }
}

impl ControlStyle for SliderStyle {
    fn tengen() -> Self {
        let strength = SETTINGS.strength;
        Self {
            width: strength.width as f32,
            track_height: strength.track as f32,
            knob_size: (SLIDER.knob_width, SLIDER.knob_height),
            tick_size: strength.tick as f32,
            tick_gap: strength.tick_gap as f32,
            label_gap: strength.label_gap as f32,
            track_shape: Shape::Capsule,
            knob_shape: Shape::Capsule,
            tick_shape: Shape::Circle,
            track: StateValue::new(ShapeStyle::Role(Role::SystemFill)),
            fill: StateValue::new(ShapeStyle::Role(Role::ToggleAccent))
                .disabled(disabled_slider_fill()),
            knob: StateValue::new(ShapeStyle::Color(SWITCH.knob_color)),
            tick: StateValue::new(ShapeStyle::Role(Role::TertiaryLabel))
                .disabled(ShapeStyle::Role(Role::SystemFill)),
            label: StateValue::new(ShapeStyle::Role(Role::Label))
                .disabled(ShapeStyle::Role(Role::TertiaryLabel)),
            knob_border: None,
            knob_shadows: vec![KNOB_SHADOW.into()],
            knob_pressed_scale: SLIDER.knob_pressed_scale,
            knob_glass: Some(ShapeStyle::Role(Role::ControlBackground)),
            opacity: 1.0,
            disabled_opacity: 1.0,
            axis: Axis::Horizontal,
            labels: Some(Edge::Bottom),
            label_font: CAPTION,
            animation: Animation::Spring {
                duration_ms: SLIDER.click_ms,
                bounce: SLIDER.click_bounce,
            },
            press_animation: Animation::Custom {
                duration_ms: SLIDER.press_ms,
                curve: slider_press,
            },
        }
    }

    fn accessible(self, appearance: &Resolved) -> Self {
        reduce_motion(self, appearance, |style| Self {
            animation: Animation::None,
            press_animation: Animation::None,
            knob_pressed_scale: 1.0,
            ..style
        })
    }
}
