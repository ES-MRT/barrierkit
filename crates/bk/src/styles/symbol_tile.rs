use ctdesign::SIDEBAR;

use crate::styles::button::rounded;
use crate::styles::{ControlStyle, Role, Shape, ShapeStyle, StateValue};

#[derive(Clone, Debug)]
pub struct SymbolTileStyle {
    pub size: f32,
    pub symbol_size: f32,
    pub shape: Shape,
    pub background: StateValue<ShapeStyle>,
    pub symbol: StateValue<ShapeStyle>,
    /// Tengen: `border` `None`, drawn inside.
    pub border: Option<(ShapeStyle, f32)>,
}

impl SymbolTileStyle {
    pub(crate) fn sized(self, size: f32) -> Self {
        let scale = size / self.size;
        Self {
            size,
            symbol_size: self.symbol_size * scale,
            shape: rounded(SIDEBAR.item_tile_radius * scale),
            ..self
        }
    }
}

impl ControlStyle for SymbolTileStyle {
    fn tengen() -> Self {
        Self {
            size: SIDEBAR.app_icon as f32,
            symbol_size: SIDEBAR.item_icon as f32,
            shape: rounded(SIDEBAR.item_tile_radius),
            background: StateValue::new(ShapeStyle::Accent),
            symbol: StateValue::new(ShapeStyle::Role(Role::OnAccent)),
            border: None,
        }
    }
}
