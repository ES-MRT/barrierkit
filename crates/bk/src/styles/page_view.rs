use ctdesign::PAGE_VIEW;

use crate::style::Palette;
use crate::styles::{Animation, ControlStyle, ShapeStyle, StateValue};

#[derive(Clone, Debug)]
pub struct PageViewStyle {
    /// Tengen: `PAGE_VIEW.strip`: the strip of the indicators, and the same room on the other side, which keeps the
    /// pages centred.
    pub strip: f32,
    /// Tengen: `PAGE_VIEW.dot`, along and across the pages.
    pub indicator_size: (f32, f32),
    /// Tengen: `PAGE_VIEW.spacing`.
    pub indicator_spacing: f32,
    /// Tengen: `indicator` `Color` of the label color.
    pub indicator: StateValue<ShapeStyle>,
    /// Tengen: `PAGE_VIEW.opacity`, of an indicator at rest and of the one of the page shown.
    pub indicator_opacity: (f32, f32),
    /// Tengen: `Spring` of `PAGE_VIEW.transition_ms` without bounce.
    pub animation: Animation,
}

impl PageViewStyle {
    /// Lines in place of the dots.
    pub fn lines(self) -> Self {
        Self {
            indicator_size: PAGE_VIEW.line.into(),
            ..self
        }
    }
}

impl ControlStyle for PageViewStyle {
    fn tengen() -> Self {
        Self {
            strip: PAGE_VIEW.strip,
            indicator_size: PAGE_VIEW.dot.into(),
            indicator_spacing: PAGE_VIEW.spacing,
            indicator: StateValue::new(ShapeStyle::Color(Palette::current().label)),
            indicator_opacity: PAGE_VIEW.opacity.into(),
            animation: Animation::Spring {
                duration_ms: PAGE_VIEW.transition_ms,
                bounce: 0.0,
            },
        }
    }
}
