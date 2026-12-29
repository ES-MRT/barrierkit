use ctdesign::{CAPTION, Font, GAUGE};

use crate::styles::{Animation, ControlStyle, Role, ShapeStyle, StateValue};

#[derive(Clone, Debug)]
pub struct GaugeStyle {
    /// Tengen: `GAUGE.size`.
    pub size: f32,
    pub stroke: f32,
    pub arc: f32,
    pub marker_size: f32,
    /// Tengen: `GAUGE.marker_gap`, how far around the marker the open ring is cut away.
    pub marker_gap: f32,
    /// Tengen: `Role(Label)`, the open ring.
    pub track: StateValue<ShapeStyle>,
    pub marker: StateValue<ShapeStyle>,
    /// Tengen: `Role(Label)`, the part of the closed ring that `value` fills.
    pub capacity_fill: StateValue<ShapeStyle>,
    /// Tengen: `GAUGE.track_opacity`: the closed ring is `capacity_fill` at this opacity.
    pub capacity_track_opacity: f32,
    pub label: StateValue<ShapeStyle>,
    /// Tengen: `1.0`.
    pub opacity: f32,
    /// Tengen: `GAUGE.font`, the value in the center; it shrinks to fit `GAUGE.content_width`, and in
    /// the closed ring it is `GAUGE.capacity_font_scale` times as large.
    pub font: Font,
    /// Tengen: `CAPTION`, the name under the value in the open ring.
    pub name_font: Font,
    /// Tengen: `Animation::None`: the marker of the open ring follows a new value only inside
    /// `with_animation`, with that animation; the closed capacity ring is always instant.
    pub animation: Animation,
}

impl ControlStyle for GaugeStyle {
    fn tengen() -> Self {
        Self {
            size: GAUGE.size,
            stroke: GAUGE.stroke,
            arc: GAUGE.arc,
            marker_size: GAUGE.marker,
            marker_gap: GAUGE.marker_gap,
            track: StateValue::new(ShapeStyle::Role(Role::Label)),
            marker: StateValue::new(ShapeStyle::Role(Role::Label)),
            capacity_fill: StateValue::new(ShapeStyle::Role(Role::Label)),
            capacity_track_opacity: GAUGE.track_opacity,
            label: StateValue::new(ShapeStyle::Role(Role::Label)),
            opacity: 1.0,
            font: GAUGE.font,
            name_font: CAPTION,
            animation: Animation::None,
        }
    }
}
