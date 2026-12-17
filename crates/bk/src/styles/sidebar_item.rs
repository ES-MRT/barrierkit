use ctappearance::Resolved;
use ctdesign::{BODY, Font, SIDEBAR};

use crate::styles::button::continuous_rounded;
use crate::styles::{ControlStyle, Shape, ShapeStyle, StateValue};

#[derive(Clone, Debug)]
pub struct SidebarItemStyle {
    /// Tengen: `SIDEBAR.item_height`.
    pub height: f32,
    /// Tengen: `item_padding_x`.
    pub padding_x: f32,
    /// Tengen: `item_text_padding_x`, the leading padding of a row without a symbol.
    pub text_padding_x: f32,
    /// Tengen: `item_gap`.
    pub spacing: f32,
    /// Tengen: `RoundedRectangle { radius: SIDEBAR.item_radius, style: Continuous }`.
    pub shape: Shape,
    pub background: StateValue<ShapeStyle>,
    pub selected_background: StateValue<ShapeStyle>,
    pub label: StateValue<ShapeStyle>,
    pub selected_label: StateValue<ShapeStyle>,
    /// Tengen: `SIDEBAR.item_glyph`, the symbol drawn without a tile.
    pub symbol_size: f32,
    /// Tengen: `SIDEBAR.item_glyph_stroke`.
    pub symbol_stroke: f32,
    /// Tengen: `SIDEBAR.app_icon`, the side of a tile; its symbol and corner scale with it.
    pub tile_size: f32,
    /// Tengen: `Color` of the sidebar icon, the accent; the inactive ink in an inactive window.
    pub symbol: StateValue<ShapeStyle>,
    /// Tengen: `Color` of the selected ink.
    pub selected_symbol: StateValue<ShapeStyle>,
    /// Tengen: `selected_tile_border` `Some((Color of the selected icon rim,
    /// SIDEBAR.rim_width))`, the tile of a selected item.
    pub selected_tile_border: Option<(ShapeStyle, f32)>,
    /// Tengen: `font`, `selected_font`: `BODY` at `SIDEBAR.item_text_size` with
    /// `SIDEBAR.item_weight` and `SIDEBAR.item_selected_weight`.
    pub font: Font,
    /// Tengen: one line.
    pub selected_font: Font,
}

impl ControlStyle for SidebarItemStyle {
    fn tengen() -> Self {
        let palette = crate::sidebar::item_palette(true);
        let font = |weight: u16| Font {
            size: SIDEBAR.item_text_size,
            weight,
            ..BODY
        };
        Self {
            height: SIDEBAR.item_height as f32,
            padding_x: SIDEBAR.item_padding_x as f32,
            text_padding_x: SIDEBAR.item_text_padding_x as f32,
            spacing: SIDEBAR.item_gap as f32,
            shape: continuous_rounded(SIDEBAR.item_radius as f32),
            background: StateValue::new(ShapeStyle::Clear),
            selected_background: StateValue::new(ShapeStyle::Color(palette.selected_bg)),
            label: StateValue::new(ShapeStyle::Color(palette.item_ink)),
            selected_label: StateValue::new(ShapeStyle::Color(palette.selected_ink)),
            symbol_size: SIDEBAR.item_glyph,
            symbol_stroke: SIDEBAR.item_glyph_stroke,
            tile_size: SIDEBAR.app_icon as f32,
            symbol: StateValue::new(ShapeStyle::Color(palette.item_icon)),
            selected_symbol: StateValue::new(ShapeStyle::Color(palette.selected_ink)),
            selected_tile_border: Some((
                ShapeStyle::Color(palette.selected_icon_rim),
                SIDEBAR.rim_width,
            )),
            font: font(SIDEBAR.item_weight),
            selected_font: font(SIDEBAR.item_selected_weight),
        }
    }

    fn accessible(self, appearance: &Resolved) -> Self {
        let sizes = ctdesign::SIDEBAR_TEXT_SIZES;
        let icon_scale = sizes[appearance.sidebar_icon_size as usize] / sizes[1];
        let scale = appearance.text_size * icon_scale;
        Self {
            height: self.height * scale,
            symbol_size: self.symbol_size * icon_scale,
            tile_size: self.tile_size * icon_scale,
            font: self.font.scaled(scale),
            selected_font: self.selected_font.scaled(scale),
            ..self
        }
    }
}
