use ctappearance::Resolved;
use ctdesign::{BODY, CHECKBOX, ControlSize, Font, KNOB_SHADOW, Rgba, SWITCH, cubic_bezier};

use crate::backdrop::Tint;

use super::{
    Animation, ControlStyle, Edge, Role, ShadowStyle, Shape, ShapeStyle, StateValue,
    disabled_palette, reduce_motion, toggle_disabled_opacity, toggle_tint,
};

fn press_curve(progress: f32) -> f32 {
    let [x1, y1, x2, y2] = SWITCH.press_curve;
    cubic_bezier(x1, y1, x2, y2, progress)
}

/// States: hovered, pressed, focused, disabled. `Switch::tint(Tint)` is an
/// instance override of `fill` that mixes a color as the accent and keeps it, dimmed, while disabled.
#[derive(Clone, Debug)]
pub struct SwitchStyle {
    /// Tengen: `SWITCH.width`.
    pub width: f32,
    /// Tengen: `SWITCH.height`.
    pub height: f32,
    /// Tengen: `(SWITCH.knob_width, SWITCH.knob_height)`.
    pub knob_size: (f32, f32),
    /// Tengen: `SWITCH.inset`: the knob's gap to the ends; it travels `width` − knob width − 2
    /// × `inset`.
    pub inset: f32,
    /// Tengen: `CHECKBOX.gap`.
    pub label_gap: f32,
    /// Tengen: `Capsule`.
    pub track_shape: Shape,
    /// Tengen: `Capsule`.
    pub knob_shape: Shape,
    /// Tengen, with `fill`: `Role(SystemFill)` while off, `Role(ToggleAccent)` while on.
    pub track: StateValue<ShapeStyle>,
    /// Tengen, with `track`: `Role(SystemFill)` while off, `Role(ToggleAccent)` while on,
    /// `Role(ToggleAccentDisabled)` while it is disabled; held or dragged, the track shows the
    /// end the knob would land on, so an off switch stays grey until its knob passes the middle. One
    /// fades into the other with `animation`.
    pub fill: StateValue<ShapeStyle>,
    /// Tengen: `Color(SWITCH.knob_color)`.
    pub knob: StateValue<ShapeStyle>,
    /// Tengen: `Role(Label)`.
    pub label: StateValue<ShapeStyle>,
    /// Tengen: `None`; `Some` draws it only while off.
    pub track_border: Option<(ShapeStyle, f32)>,
    /// Tengen: `None`.
    pub knob_border: Option<(ShapeStyle, f32)>,
    /// Tengen: `[KNOB_SHADOW]`; they fade out with the knob as the compositor draws it as glass.
    pub knob_shadows: Vec<ShadowStyle>,
    /// Tengen: `SWITCH.knob_pressed_scale`: how much the knob grows while it is held. Reduce
    /// Motion makes it `1.0`.
    pub knob_pressed_scale: f32,
    /// Tengen: `Some(Color(SWITCH.knob_color at SWITCH.knob_glass_alpha))`: while held, the
    /// compositor draws the knob as Liquid Glass (`set_knobs`) with its own lens: the paint is the
    /// tint with its own alpha. `knob` and the glass fade into each other as the knob grows and
    /// shrinks. Without compositor support, or under Reduce Transparency, the knob stays opaque;
    /// `None`, also under Reduce Motion, keeps the opaque knob.
    pub knob_glass: Option<ShapeStyle>,
    /// Tengen: `1.0`.
    pub opacity: f32,
    /// Tengen: `SWITCH.disabled_opacity` (`SWITCH.disabled_opacity_contrast` under Increase
    /// Contrast), for the track and the label; the knob stays opaque.
    pub disabled_opacity: f32,
    /// Tengen: `None`: the label is only accessible, as in a form row
    /// (`docs/barrierkit/11-views.md`); `Leading` and `Trailing` put it beside the switch,
    /// `Top` and `Bottom` above and below.
    pub label_position: Option<Edge>,
    /// Tengen: `BODY`.
    pub label_font: Font,
    /// Tengen: `Spring { duration_ms: SWITCH.transition_ms, bounce: SWITCH.transition_bounce }`: the knob slides to an end when it
    /// is released, and shrinks back; under a drag it follows the cursor. `None` makes it jump.
    /// Reduce Motion keeps it.
    pub animation: Animation,
    /// Tengen: `Custom` with the Bézier `SWITCH.press_curve` over `SWITCH.press_ms`: the knob grows
    /// as it is pressed.
    pub press_animation: Animation,
}

impl SwitchStyle {
    pub(crate) fn tinted(self, tint: Tint) -> Self {
        Self {
            fill: StateValue {
                pressed: None,
                ..toggle_tint(tint)
            },
            ..self
        }
    }

    pub(crate) fn sized(self, size: ControlSize) -> Self {
        let row = SWITCH.size(size);
        Self {
            width: row.width,
            height: row.height,
            knob_size: (row.knob_width, row.knob_height),
            inset: row.inset,
            ..self
        }
    }
}

impl ControlStyle for SwitchStyle {
    fn tengen() -> Self {
        Self {
            width: SWITCH.width,
            height: SWITCH.height,
            knob_size: (SWITCH.knob_width, SWITCH.knob_height),
            inset: SWITCH.inset,
            label_gap: CHECKBOX.gap,
            track_shape: Shape::Capsule,
            knob_shape: Shape::Capsule,
            track: StateValue::new(ShapeStyle::Role(Role::SystemFill))
                .disabled(ShapeStyle::Color(disabled_palette().switch_off)),
            fill: StateValue::new(ShapeStyle::Role(Role::ToggleAccent))
                .disabled(ShapeStyle::Role(Role::ToggleAccentDisabled)),
            knob: StateValue::new(ShapeStyle::Color(SWITCH.knob_color)),
            label: StateValue::new(ShapeStyle::Role(Role::Label)),
            track_border: None,
            knob_border: None,
            knob_shadows: vec![KNOB_SHADOW.into()],
            knob_pressed_scale: SWITCH.knob_pressed_scale,
            knob_glass: Some(ShapeStyle::Color(Rgba {
                a: SWITCH.knob_glass_alpha,
                ..SWITCH.knob_color
            })),
            opacity: 1.0,
            disabled_opacity: toggle_disabled_opacity(),
            label_position: None,
            label_font: BODY,
            animation: Animation::Spring {
                duration_ms: SWITCH.transition_ms,
                bounce: SWITCH.transition_bounce,
            },
            press_animation: Animation::Custom {
                duration_ms: SWITCH.press_ms,
                curve: press_curve,
            },
        }
    }

    fn accessible(self, appearance: &Resolved) -> Self {
        reduce_motion(self, appearance, |style| Self {
            knob_pressed_scale: 1.0,
            knob_glass: None,
            ..style
        })
    }
}
