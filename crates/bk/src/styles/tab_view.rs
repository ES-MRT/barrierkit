use ctdesign::{BODY, CAPTION, ControlSize, Font, Rgba, SPRING_SHEET_MS, TAB_VIEW, TOOLBAR_TABS};

use crate::style::Palette;
use crate::styles::button::continuous_rounded;
use crate::styles::{
    Animation, ControlStyle, Gradient, GradientColorSpace, Role, ShadowStyle, Shape, ShapeStyle,
    StateValue, appearance_index,
};

/// Where the tabs are, like `NSTabView.TabType`: a strip of segments on one side of a bezel box,
/// the icon-over-title tabs of a settings window, or a box without tabs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabType {
    /// SwiftUI's `TabView` in a window on macOS 26 and later: a segmented control centered in the title bar, the title hidden.
    Automatic,
    Top,
    Bottom,
    Toolbar,
    /// The window tab bar's glass track, as wide as the view, with equal tabs over the page.
    TabBar,
    NoTabsBezelBorder,
    NoTabsLineBorder,
    NoTabsNoBorder,
}

/// States: a tab of either view takes hovered, pressed and focused.
#[derive(Clone, Debug)]
pub struct TabViewStyle {
    /// Tengen: `Top`.
    pub tab_type: TabType,
    pub padding: f32,
    pub spacing: f32,
    /// Tengen: `0`; `TOOLBAR_TABS.tab_min_width` in `toolbar`.
    pub tab_min_width: f32,
    /// Tengen: `TAB_VIEW.strip_padding_x` on each side of a title along a horizontal strip;
    /// `TOOLBAR_TABS.tab_padding_x` in `toolbar`.
    pub tab_padding_x: f32,
    /// Tengen: `(0, 0)` with a strip of `strip_height`; `(tab_padding_top, tab_padding_bottom)`
    /// in `toolbar`.
    pub tab_padding: (f32, f32),
    /// Tengen: `TOOLBAR_TABS.icon`, only drawn in `toolbar`.
    pub icon_size: f32,
    /// Tengen: `TOOLBAR_TABS.icon_gap`.
    pub icon_spacing: f32,
    /// Tengen: `RoundedRectangle` of `TAB_VIEW.strip_radius`. `Circular`.
    pub shape: Shape,
    /// Tengen: `RoundedRectangle` of `TAB_VIEW.pill_radius`; `TOOLBAR_TABS.tab_radius` in
    /// `toolbar`. A `Capsule` rounds by half the height of the tab.
    pub tab_shape: Shape,
    /// Tengen: the label color at `TAB_VIEW.strip_opacity` over the window background, opaque like
    /// AppKit's, the strip; `Clear` in `toolbar`.
    pub background: StateValue<ShapeStyle>,
    /// Tengen: `Clear`, hovered `Role(ControlBackground)` in `toolbar`.
    pub tab_background: StateValue<ShapeStyle>,
    /// Tengen: a gradient from `TAB_VIEW.pill_highlight` to `TAB_VIEW.pill_fill`, the chosen
    /// tab; `Role(ControlHover)` in `toolbar`.
    pub selected_tab_background: StateValue<ShapeStyle>,
    /// Tengen: `Role(Label)`; `Role(SecondaryLabel)` in `toolbar`.
    pub label: StateValue<ShapeStyle>,
    /// Tengen: `Role(Label)`; `Accent` in `toolbar`, where the icon takes the same paint.
    pub selected_label: StateValue<ShapeStyle>,
    /// Tengen: `None`, around the strip.
    pub border: Option<(ShapeStyle, f32)>,
    /// Tengen: `BODY` at `TAB_VIEW`'s label size; `CAPTION` at `TOOLBAR_TABS.font_size` with
    /// `TOOLBAR_TABS.font_weight` in `toolbar`; one line, so `line_height` only sets the tab's
    /// height there.
    pub font: Font,
    /// Tengen: `TAB_VIEW.strip_height`, the thickness of the strip.
    pub strip_height: f32,
    /// Tengen: `TAB_VIEW.strip_inset`, from the edge of the view to the strip.
    pub strip_inset: f32,
    /// Tengen: `TAB_VIEW.page_gap`, from the strip to the page.
    pub page_gap: f32,
    /// Tengen: `TAB_VIEW.bottom_page_offset`, what a `Bottom` strip takes off `page_gap`.
    pub bottom_page_offset: f32,
    /// Tengen: `TAB_VIEW.box_offset`, from the middle of a `Top` and of a `Bottom` strip to the
    /// edge of the box.
    pub box_offset: [f32; 2],
    /// Tengen: `(TAB_VIEW.pill_inset_x, TAB_VIEW.pill_inset)`: the chosen tab inside its
    /// segment; the ring of `tab_shadows` takes 1 of the vertical inset.
    pub tab_inset: (f32, f32),
    /// Tengen: the 1 thick ring around the chosen tab, black at `TAB_VIEW.pill_ring`, with
    /// `TAB_VIEW.pill_ring_sides` more at its sides.
    pub tab_shadows: Vec<ShadowStyle>,
    /// Tengen: `RoundedRectangle` of `TAB_VIEW.box_radius`, the box of the page.
    pub box_shape: Shape,
    /// Tengen: the label color at `TAB_VIEW.box_fill_opacity`; `Clear` in `toolbar`.
    pub box_background: StateValue<ShapeStyle>,
    /// Tengen: the label color at `TAB_VIEW.box_border_opacity`, 1 inside the box.
    pub box_border: Option<(ShapeStyle, f32)>,
    /// Tengen: the label color at `TAB_VIEW.line_border_opacity`, the 1 line of
    /// `NoTabsLineBorder`, which is square.
    pub line_border: Option<(ShapeStyle, f32)>,
    /// Tengen: `Spring { duration_ms: SPRING_SHEET_MS, bounce: 0.0 }`, the measured spring of the
    /// pill of an `NSTabView` strip (`Top` and `Bottom`) moving to the chosen tab; `None` makes
    /// it jump.
    pub animation: Animation,
}

fn label_at(opacity: f32) -> ShapeStyle {
    ShapeStyle::Color(Rgba {
        a: opacity,
        ..Palette::current().label
    })
}

fn over_window(opacity: f32) -> ShapeStyle {
    let palette = Palette::current();
    ShapeStyle::Color(palette.window_background.mix(palette.label, opacity))
}

fn pill() -> StateValue<ShapeStyle> {
    let (fill, highlight) = (
        TAB_VIEW.pill_fill[appearance_index()],
        TAB_VIEW.pill_highlight[appearance_index()],
    );
    let depth = TAB_VIEW.pill_highlight_depth;
    let (edge, soft, base) = (
        ShapeStyle::Color(highlight),
        ShapeStyle::Color(fill.mix(highlight, TAB_VIEW.pill_soft_mix)),
        ShapeStyle::Color(fill),
    );
    StateValue::new(ShapeStyle::Gradient(
        Gradient::new(
            0.0,
            vec![
                (edge.clone(), 0.0),
                (soft.clone(), TAB_VIEW.pill_soft_stop * depth),
                (base.clone(), depth),
                (base, 1.0 - depth),
                (soft, 1.0 - TAB_VIEW.pill_soft_stop * depth),
                (edge, 1.0),
            ],
        )
        .color_space(GradientColorSpace::Device),
    ))
}

fn pill_edges(mode: usize) -> Vec<ShadowStyle> {
    let edge = |opacity, x, spread| ShadowStyle {
        color: Rgba {
            a: opacity,
            ..Rgba::TRANSPARENT
        },
        x,
        y: 0.0,
        blur: 0.0,
        spread,
        inner: false,
    };
    let sides = TAB_VIEW.pill_ring_sides[mode];
    vec![
        edge(TAB_VIEW.pill_ring[mode], 0.0, 1.0),
        edge(sides, -1.0, 0.0),
        edge(sides, 1.0, 0.0),
    ]
}

impl TabViewStyle {
    pub fn automatic() -> Self {
        Self {
            tab_type: TabType::Automatic,
            ..Self::tengen()
        }
    }

    pub fn tab_bar_only() -> Self {
        Self {
            tab_type: TabType::TabBar,
            ..Self::tengen()
        }
    }

    pub fn toolbar() -> Self {
        Self {
            tab_type: TabType::Toolbar,
            padding: TOOLBAR_TABS.padding,
            spacing: TOOLBAR_TABS.gap,
            tab_min_width: TOOLBAR_TABS.tab_min_width,
            tab_padding_x: TOOLBAR_TABS.tab_padding_x,
            tab_padding: (
                TOOLBAR_TABS.tab_padding_top,
                TOOLBAR_TABS.tab_padding_bottom,
            ),
            tab_shape: continuous_rounded(TOOLBAR_TABS.tab_radius),
            background: StateValue::new(ShapeStyle::Clear),
            tab_background: StateValue::new(ShapeStyle::Clear),
            selected_tab_background: StateValue::new(ShapeStyle::Role(Role::ControlHover)),
            label: StateValue::new(ShapeStyle::Role(Role::SecondaryLabel)),
            selected_label: StateValue::new(ShapeStyle::Accent),
            tab_shadows: Vec::new(),
            box_background: StateValue::new(ShapeStyle::Clear),
            box_border: None,
            line_border: None,
            font: Font {
                size: TOOLBAR_TABS.font_size as u32,
                weight: TOOLBAR_TABS.font_weight as u16,
                ..CAPTION
            },
            ..Self::tengen()
        }
    }

    pub(crate) fn sized(self, size: ControlSize) -> Self {
        if self.tab_type == TabType::Toolbar {
            return self;
        }
        let row = TAB_VIEW.size(size);
        Self {
            strip_height: row.strip_height,
            strip_inset: row.strip_inset,
            page_gap: row.page_gap,
            bottom_page_offset: row.bottom_page_offset,
            box_offset: row.box_offset,
            tab_padding_x: row.strip_padding_x,
            shape: continuous_rounded(row.strip_radius),
            ..self
        }
    }
}

impl ControlStyle for TabViewStyle {
    fn tengen() -> Self {
        let mode = appearance_index();
        Self {
            tab_type: TabType::Top,
            padding: 0.0,
            spacing: 0.0,
            tab_min_width: 0.0,
            tab_padding_x: TAB_VIEW.strip_padding_x,
            tab_padding: (0.0, 0.0),
            icon_size: TOOLBAR_TABS.icon,
            icon_spacing: TOOLBAR_TABS.icon_gap,
            shape: continuous_rounded(TAB_VIEW.strip_radius),
            tab_shape: continuous_rounded(TAB_VIEW.pill_radius),
            background: StateValue::new(over_window(TAB_VIEW.strip_opacity[mode])),
            tab_background: StateValue::new(ShapeStyle::Clear),
            selected_tab_background: pill(),
            label: StateValue::new(ShapeStyle::Role(Role::Label)),
            selected_label: StateValue::new(ShapeStyle::Role(Role::Label)),
            border: None,
            font: BODY,
            strip_height: TAB_VIEW.strip_height,
            strip_inset: TAB_VIEW.strip_inset,
            page_gap: TAB_VIEW.page_gap,
            bottom_page_offset: TAB_VIEW.bottom_page_offset,
            box_offset: TAB_VIEW.box_offset,
            tab_inset: (TAB_VIEW.pill_inset_x, TAB_VIEW.pill_inset),
            tab_shadows: pill_edges(mode),
            box_shape: continuous_rounded(TAB_VIEW.box_radius),
            box_background: StateValue::new(label_at(TAB_VIEW.box_fill_opacity)),
            box_border: Some((
                label_at(TAB_VIEW.box_border_opacity[mode]),
                ctdesign::HAIRLINE,
            )),
            line_border: Some((
                label_at(TAB_VIEW.line_border_opacity[mode]),
                ctdesign::HAIRLINE,
            )),
            animation: Animation::Spring {
                duration_ms: SPRING_SHEET_MS,
                bounce: 0.0,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ring_of_the_chosen_tab_is_darker_at_its_sides() {
        // macOS 27.3: the ring over the strip, at the top and at the right of the chosen tab.
        for (mode, top, side) in [(0, 0.09, 0.29), (1, 0.02, 0.69)] {
            let edges = pill_edges(mode);
            let covered = |reaches: fn(&ShadowStyle) -> bool| {
                1.0 - edges
                    .iter()
                    .filter(|edge| reaches(edge))
                    .map(|edge| 1.0 - edge.color.a)
                    .product::<f32>()
            };
            assert!((covered(|edge| edge.spread >= 1.0) - top).abs() < 0.01);
            assert!((covered(|edge| edge.x + edge.spread >= 1.0) - side).abs() < 0.01);
        }
    }
}
