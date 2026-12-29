use ctdesign::{BODY, Font, PATH_CONTROL};

use crate::styles::{Animation, ControlStyle, Role, ShapeStyle, StateValue};

/// States: only `normal`.
#[derive(Clone, Debug)]
pub struct PathControlStyle {
    pub height: f32,
    /// Tengen: `PATH_CONTROL.gap`, between a name and its separator.
    pub gap: f32,
    /// Tengen: `PATH_CONTROL.lead`, before an item's icon.
    pub lead: f32,
    /// Tengen: `PATH_CONTROL.separator`, the box of the separator at the end of an item.
    pub separator: f32,
    /// Tengen: `PATH_CONTROL.name_padding`, the room a whole name keeps beyond its text, as AppKit's text cell.
    pub name_padding: f32,
    /// Tengen: `PATH_CONTROL.fade`, how far a cut name fades out before its end.
    pub fade: f32,
    /// Tengen: linear `PATH_CONTROL.hover_ms`: a cut item opens to its whole name under the pointer.
    pub animation: Animation,
    /// Tengen: `PATH_CONTROL.icon`.
    pub icon_size: f32,
    /// Tengen: `PATH_CONTROL.icon_gap`.
    pub icon_gap: f32,
    /// Tengen: `PATH_CONTROL.chevron`, off macOS; there AppKit draws the separator at its own size.
    pub chevron_size: f32,
    /// Tengen: `Role(SecondaryLabel)`.
    pub icon: StateValue<ShapeStyle>,
    /// Tengen: `Role(SecondaryLabel)`.
    pub label: StateValue<ShapeStyle>,
    /// Tengen: `Role(SecondaryLabel)`.
    pub chevron: StateValue<ShapeStyle>,
    /// Tengen: `1.0`.
    pub opacity: f32,
    /// Tengen: `BODY`.
    pub font: Font,
}

impl ControlStyle for PathControlStyle {
    fn tengen() -> Self {
        Self {
            height: PATH_CONTROL.height,
            gap: PATH_CONTROL.gap,
            lead: PATH_CONTROL.lead,
            separator: PATH_CONTROL.separator,
            name_padding: PATH_CONTROL.name_padding,
            fade: PATH_CONTROL.fade,
            animation: Animation::Custom {
                duration_ms: PATH_CONTROL.hover_ms,
                curve: |t| t,
            },
            icon_size: PATH_CONTROL.icon,
            icon_gap: PATH_CONTROL.icon_gap,
            chevron_size: PATH_CONTROL.chevron,
            icon: StateValue::new(ShapeStyle::Role(Role::SecondaryLabel)),
            label: StateValue::new(ShapeStyle::Role(Role::SecondaryLabel)),
            chevron: StateValue::new(ShapeStyle::Role(Role::SecondaryLabel)),
            opacity: 1.0,
            font: BODY,
        }
    }
}
