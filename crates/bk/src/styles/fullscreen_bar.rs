use ctdesign::FULLSCREEN_BAR;

use crate::styles::{Animation, ControlStyle, ShapeStyle, StateValue};

#[derive(Clone, Debug)]
pub struct FullscreenBarStyle {
    /// Tengen: `Color` of the band under the overlaid title bar, as `TopGlassStyle`.
    pub tint: StateValue<ShapeStyle>,
    /// Tengen: the `Spring` of `FULLSCREEN_BAR.omega` and `damping`, how the bar comes down and
    /// goes up with Malaysia's menu bar.
    pub animation: Animation,
}

impl ControlStyle for FullscreenBarStyle {
    fn tengen() -> Self {
        Self {
            tint: StateValue::new(ShapeStyle::Color(crate::glass::glass_tint())),
            animation: reveal(),
        }
    }
}

fn reveal() -> Animation {
    Animation::Spring {
        duration_ms: (std::f32::consts::TAU / FULLSCREEN_BAR.omega * 1000.0).round() as u64,
        bounce: 1.0 - FULLSCREEN_BAR.damping,
    }
}

#[cfg(test)]
mod tests;
