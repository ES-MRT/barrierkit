use ctdesign::{BODY, DURATION_OUTLINE_EXPAND_MS, Font, SIDEBAR, ease_out_appkit};

use crate::styles::{Animation, ControlStyle, Role, ShapeStyle, StateValue};

#[derive(Clone, Debug)]
pub struct SidebarSectionStyle {
    pub height: f32,
    /// Tengen: `section_margin_bottom`: the gap to the next section.
    pub margin_bottom: f32,
    pub padding_x: f32,
    pub chevron_size: f32,
    pub title: StateValue<ShapeStyle>,
    pub chevron: StateValue<ShapeStyle>,
    /// Tengen: `font`: `BODY` at `SIDEBAR.section_size` with `SIDEBAR.section_weight`.
    pub font: Font,
    /// Tengen: `Custom { duration_ms: DURATION_OUTLINE_EXPAND_MS, curve: ease_out_appkit }`, Finder's sidebar both ways: the rows unroll while the chevron flips at once; `None` makes them jump.
    pub animation: Animation,
}

impl ControlStyle for SidebarSectionStyle {
    fn tengen() -> Self {
        let palette = crate::sidebar::sidebar_palette();
        // Finder dims the header's title in a window that is not key; its hover chevron stays near the active ink.
        let title = match crate::platform::window_activated() {
            true => palette.section_ink,
            false => palette.section_ink_inactive,
        };
        Self {
            height: SIDEBAR.section_height as f32,
            margin_bottom: SIDEBAR.section_margin_bottom as f32,
            padding_x: SIDEBAR.section_padding_x as f32,
            chevron_size: SIDEBAR.chevron as f32,
            title: StateValue::new(ShapeStyle::Color(title))
                .disabled(ShapeStyle::Role(Role::TertiaryLabel)),
            chevron: StateValue::new(ShapeStyle::Color(palette.section_chevron)),
            font: Font {
                size: SIDEBAR.section_size,
                weight: SIDEBAR.section_weight,
                ..BODY
            },
            animation: Animation::Custom {
                duration_ms: DURATION_OUTLINE_EXPAND_MS,
                curve: ease_out_appkit,
            },
        }
    }
}
