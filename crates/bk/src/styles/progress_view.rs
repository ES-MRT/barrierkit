use ctappearance::Resolved;
use ctdesign::{
    BAR_BORDER_DARK, BAR_BORDER_DARK_TINT, BAR_BORDER_LIGHT, BAR_TRACK_DARK, BAR_TRACK_DARK_TINT,
    BAR_TRACK_LIGHT, ControlSize, HAIRLINE, PROGRESS, PROGRESS_INACTIVE, cubic_bezier,
};

use crate::backdrop::Tint;
use crate::styles::{
    Animation, ControlStyle, Role, ShadowStyle, Shape, ShapeStyle, StateValue, per_scheme,
    reduce_motion,
};

/// An SVG part (the ring and the spinner) takes one color: a `Gradient` gives its
/// first stop and a `Material` its tint.
///
/// States: only `normal`. `ProgressView::tint(Tint)` is an instance override of
/// `fill`, and an inactive window drops it. With `Animation::None` (also with reduce motion) the
/// indeterminate segment rests at the start and the determinate fill jumps.
#[derive(Clone, Debug)]
pub struct ProgressViewStyle {
    /// Tengen: `PROGRESS.height`, `PROGRESS.small_height` at mini and small; the bar fills its width.
    pub height: f32,
    /// Tengen: `PROGRESS.frames` of the control size (20 at regular), the box the bar is centered in.
    pub frame_height: f32,
    /// Tengen: `PROGRESS.indeterminate_segment`, the share of the track the sweeping segment
    /// takes when it leaves an end; it grows to the whole track on its way.
    pub indeterminate_length: f32,
    /// Tengen: `Capsule`, the track and the fill.
    pub shape: Shape,
    /// Tengen: `Color` of `BAR_TRACK`; `Role(ControlBackground)` over a tinted `Backdrop`.
    pub track: StateValue<ShapeStyle>,
    /// Tengen: `Accent`; `Color` of `PROGRESS_INACTIVE` in an inactive window, unless it sits over a
    /// tinted `Backdrop`.
    pub fill: StateValue<ShapeStyle>,
    /// Tengen: `Some((Color of BAR_BORDER, HAIRLINE / 2.0))`, over the track and under the fill; `None`
    /// over a tinted `Backdrop`.
    pub border: Option<(ShapeStyle, f32)>,
    /// Tengen: empty.
    pub shadows: Vec<ShadowStyle>,
    /// Tengen: `1.0`.
    pub opacity: f32,
    /// Tengen: `Custom { duration_ms: PROGRESS.indeterminate_ms, curve: identity }`: the segment
    /// crosses the track, rests at the end, comes back and rests again.
    pub animation: Animation,
    /// Tengen: `Custom { duration_ms: PROGRESS.fill_ms, curve }` along the Bézier
    /// `PROGRESS.fill_curve`: the determinate fill follows a new value, with or without
    /// `with_animation`. A value that arrives while it moves waits for it to end.
    pub fill_animation: Animation,
}

pub(crate) fn window_fill(tint: Tint) -> ShapeStyle {
    if crate::platform::window_activated() || crate::backdrop::tinted().is_some() {
        tint.into()
    } else {
        ShapeStyle::Color(PROGRESS_INACTIVE)
    }
}

fn fill_curve(progress: f32) -> f32 {
    let [x1, y1, x2, y2] = PROGRESS.fill_curve;
    cubic_bezier(x1, y1, x2, y2, progress)
}

impl ProgressViewStyle {
    pub(crate) fn sized(self, size: ControlSize) -> Self {
        Self {
            height: match size {
                ControlSize::Mini | ControlSize::Small => PROGRESS.small_height,
                _ => PROGRESS.height,
            },
            frame_height: PROGRESS.frames[size as usize],
            ..self
        }
    }
}

impl ControlStyle for ProgressViewStyle {
    fn tengen() -> Self {
        Self {
            height: PROGRESS.height,
            frame_height: PROGRESS.frames[ControlSize::Regular as usize],
            indeterminate_length: PROGRESS.indeterminate_segment,
            shape: Shape::Capsule,
            track: StateValue::new(if crate::backdrop::tinted().is_some() {
                ShapeStyle::Role(Role::ControlBackground)
            } else {
                ShapeStyle::Color(per_scheme([
                    BAR_TRACK_LIGHT,
                    BAR_TRACK_DARK,
                    BAR_TRACK_DARK_TINT,
                ]))
            }),
            fill: StateValue::new(window_fill(Tint::Accent)),
            border: crate::backdrop::tinted().is_none().then(|| {
                (
                    ShapeStyle::Color(per_scheme([
                        BAR_BORDER_LIGHT,
                        BAR_BORDER_DARK,
                        BAR_BORDER_DARK_TINT,
                    ])),
                    HAIRLINE / 2.0,
                )
            }),
            shadows: Vec::new(),
            opacity: 1.0,
            animation: Animation::Custom {
                duration_ms: PROGRESS.indeterminate_ms,
                curve: std::convert::identity,
            },
            fill_animation: Animation::Custom {
                duration_ms: PROGRESS.fill_ms,
                curve: fill_curve,
            },
        }
    }

    fn accessible(self, appearance: &Resolved) -> Self {
        reduce_motion(self, appearance, |style| Self {
            animation: Animation::None,
            fill_animation: Animation::None,
            ..style
        })
    }
}
