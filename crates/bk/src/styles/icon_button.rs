use ctappearance::{ColorScheme, Resolved};
use ctdesign::{
    BUTTON, DURATION_FAST_MS, HAIRLINE, ICON_BUTTON, SYMBOL, TOOLBAR_ITEM_HIGHLIGHT_BORDERED,
    TOOLGROUP, ToolbarItemHighlight,
};

use crate::styles::button::{borderless_label, rounded};
use crate::styles::{
    Animation, ControlStyle, Role, ShadowStyle, Shape, ShapeStyle, StateValue, glass_ink,
    pressed_palette, show_borders,
};

/// States: pressed, focused, disabled; hovered in a toolbar on native glass. `ToolbarOverflow` is an
/// `IconButton`: its `.style` takes an `IconButtonStyle`.
#[derive(Clone, Debug)]
pub struct IconButtonStyle {
    /// Tengen: width and height, `ICON_BUTTON.size` square; in a unified toolbar `TOOLGROUP.height`
    /// square; in a compact one `TOOLGROUP.compact_width` less twice `TOOLGROUP.compact_inset` by
    /// `TOOLGROUP.compact_height`, in an expanded one the same with the `expanded_` metrics. On
    /// native glass `TOOLBAR_ITEM_HIGHLIGHT_BORDERED.size`, Finder's bordered capsule, or the whole
    /// capsule alone in its `ToolGroup`.
    pub size: (f32, f32),
    /// Tengen: `ICON_BUTTON.icon`, in a toolbar `ICON_BUTTON.toolbar_icon`.
    pub icon_size: f32,
    /// Tengen: `SYMBOL.stroke` scaled to `icon_size`, in a toolbar `ICON_BUTTON.toolbar_stroke`. In
    /// pixels, not grid units.
    pub stroke: f32,
    /// Tengen: `RoundedRectangle { radius: ICON_BUTTON.radius, style: Circular }`, in a toolbar
    /// `Capsule`.
    pub shape: Shape,
    /// Tengen: `Clear`; in a toolbar pressed `Color(PressedPalette.bezel)`. On native glass
    /// hovered and pressed take `TOOLBAR_ITEM_HIGHLIGHT_BORDERED`, its `alone_` hover alone in a `ToolGroup`.
    pub background: StateValue<ShapeStyle>,
    /// Tengen: `Role(SecondaryLabel)`, pressed `Role(Label)`, disabled `Role(TertiaryLabel)`. In a toolbar
    /// `Role(Label)`, on native glass `GLASS_CONTROL`'s ink;
    /// in a toolbar of an inactive window `Role(TertiaryLabel)`, hovered the active ink, as AppKit
    /// dims toolbar items and lights the one under the pointer.
    pub icon: StateValue<ShapeStyle>,
    /// Tengen: `None`.
    pub border: Option<(ShapeStyle, f32)>,
    /// Tengen: empty.
    pub shadows: Vec<ShadowStyle>,
    /// Tengen: `1.0`.
    pub opacity: f32,
    /// Tengen: `1.0`.
    pub disabled_opacity: f32,
    /// Tengen: `BUTTON.pressed_scale`.
    pub pressed_scale: f32,
    /// Tengen: `Ease { duration_ms: DURATION_FAST_MS }`: the pressed scale eases; `None` makes it
    /// jump.
    pub animation: Animation,
}

impl IconButtonStyle {
    /// `NSToolbarItem.isBordered`, Finder's items: already the default, as toolbar items are bordered by base; kept for callers.
    pub fn bordered(self) -> Self {
        let lit = Self::lit(TOOLBAR_ITEM_HIGHLIGHT_BORDERED);
        Self {
            size: lit.size,
            background: lit.background,
            ..self
        }
    }

    pub(crate) fn lit(highlight: ToolbarItemHighlight) -> Self {
        let toolbar = crate::compact::toolbar_style();
        let dimmed = toolbar.is_some() && !crate::platform::window_activated();
        // shortcut: assumes interactive glass (macOS 27+), so a press on macOS 26 shows nothing; pass the platform's answer if 26 matters.
        let on_glass = crate::compact::toolbar_glass();
        let alone = on_glass && crate::compact::toolbar_item_alone();
        let (size, icon_size, stroke, shape) = match toolbar {
            Some(_) => {
                let height = TOOLGROUP.height as f32;
                let item = match (on_glass, alone) {
                    (true, false) => highlight.size,
                    // The glass's rim lies inside the capsule, and SwiftUI lights only within it.
                    (true, true) => (height - 2.0 * HAIRLINE, height - 2.0 * HAIRLINE),
                    (false, _) => (height, height),
                };
                let size = crate::compact::slim_toolbar_items()
                    .map_or(item, |(width, height, inset)| (width - 2.0 * inset, height));
                (
                    size,
                    ICON_BUTTON.toolbar_icon,
                    ICON_BUTTON.toolbar_stroke,
                    Shape::Capsule,
                )
            }
            None => (
                (ICON_BUTTON.size, ICON_BUTTON.size),
                ICON_BUTTON.icon,
                SYMBOL.stroke * ICON_BUTTON.icon / SYMBOL.grid,
                rounded(ICON_BUTTON.radius),
            ),
        };
        Self {
            size,
            icon_size,
            stroke,
            shape,
            // On native glass the glass lights a press itself, as in SwiftUI, and the item lays its own circle over that light.
            background: if on_glass {
                let light = crate::theme::resolved().scheme == ColorScheme::Light;
                let (hover, pressed) = match (light, alone) {
                    (true, false) => (highlight.hover_light, highlight.pressed_light),
                    (true, true) => (highlight.alone_hover_light, highlight.pressed_light),
                    (false, false) => (highlight.hover_dark, highlight.pressed_dark),
                    (false, true) => (highlight.alone_hover_dark, highlight.pressed_dark),
                };
                StateValue::new(ShapeStyle::Clear)
                    .hovered(ShapeStyle::Color(hover))
                    .pressed(ShapeStyle::Color(pressed))
                    .disabled(ShapeStyle::Clear)
            } else if toolbar.is_some() {
                StateValue::new(ShapeStyle::Clear)
                    .pressed(ShapeStyle::Color(pressed_palette().bezel))
                    .disabled(ShapeStyle::Clear)
            } else {
                StateValue::new(ShapeStyle::Clear)
            },
            icon: if toolbar.is_none() {
                borderless_label()
            } else {
                let label = if on_glass {
                    ShapeStyle::Color(glass_ink())
                } else {
                    ShapeStyle::Role(Role::Label)
                };
                StateValue::new(if dimmed {
                    ShapeStyle::Role(Role::TertiaryLabel)
                } else {
                    label.clone()
                })
                .hovered(label)
                .disabled(ShapeStyle::Role(Role::TertiaryLabel))
            },
            border: None,
            shadows: Vec::new(),
            opacity: 1.0,
            disabled_opacity: 1.0,
            pressed_scale: BUTTON.pressed_scale,
            animation: Animation::Ease {
                duration_ms: DURATION_FAST_MS,
            },
        }
    }
}

impl ControlStyle for IconButtonStyle {
    fn tengen() -> Self {
        // Toolbar items are bordered by base, as Finder's, not SwiftUI's 32 pt circle.
        Self::lit(TOOLBAR_ITEM_HIGHLIGHT_BORDERED)
    }

    fn accessible(self, appearance: &Resolved) -> Self {
        show_borders(self, appearance, |style| Self {
            border: Some((ShapeStyle::Role(Role::ControlBorder), HAIRLINE)),
            ..style
        })
    }
}
