use ctdesign::{
    BODY, BUTTON, ControlSize, Font, ICON_BUTTON, PopupSize, SETTINGS, SPACE_1, SYMBOL,
    TOOLBAR_MENU_ITEM_HIGHLIGHT_BORDERED,
};

use crate::styles::button::{continuous_rounded, sized_shape};
use crate::styles::{
    ControlStyle, IconButtonStyle, Role, ShadowStyle, Shape, ShapeStyle, StateValue,
    pressed_palette,
};

/// States: pressed and focused; each half of a `ComboButton` on its own,
/// and its group only `normal`. `ShareLink` is a `MenuButton`: its `.style` takes
/// a `MenuButtonStyle`.
#[derive(Clone, Debug)]
pub struct MenuButtonStyle {
    /// Tengen: `BUTTON.height`; in a toolbar the height of its bar's items, as an `IconButton` there.
    pub height: f32,
    /// Tengen: `height` square, in a compact or expanded toolbar as wide as an `IconButton` there: what an `IconOnly` button without indicator lights under the pointer, a press and its
    /// open menu.
    pub icon_only_size: (f32, f32),
    /// Tengen: `SYMBOL.grid`; in a toolbar `ICON_BUTTON.toolbar_icon`. The symbol of an `IconOnly` button.
    pub icon_size: f32,
    /// Tengen: `BUTTON.padding_x`; in a toolbar none, as its `ToolGroup` slot sets the room.
    pub padding_x: f32,
    /// Tengen: what `BUTTON.popup.regular` leaves after the chevron of a titled button; in a toolbar none.
    pub trailing_padding: f32,
    /// Tengen: what `BUTTON.popup.regular` leaves between a title and its chevron; in a toolbar none.
    pub title_gap: f32,
    /// Tengen: `SPACE_1`, after an `IconOnly` symbol; in a toolbar none, as Finder's view and group items.
    pub chevron_gap: f32,
    /// Tengen: `SETTINGS.dropdown_chevron_glyph`.
    pub chevron_size: f32,
    /// Tengen: `BUTTON.popup.regular.pulldown_drop`, how far the chevron of a titled button sits below its center.
    pub chevron_drop: f32,
    /// Tengen: `ICON_BUTTON.toolbar_popup_chevron`, the up-and-down chevron of a button that does not pull down.
    pub popup_chevron_size: f32,
    /// Tengen: `BUTTON.popup.regular.glyph_stroke`, in points; in a toolbar `ICON_BUTTON.toolbar_stroke`, as bold as Finder's.
    pub indicator_stroke: f32,
    /// Tengen: `RoundedRectangle { radius: BUTTON.radius, style: Continuous }`; in a toolbar `Capsule`, so its press and hover light a circle or a capsule segment as Finder's.
    pub shape: Shape,
    /// Tengen: `Role(ControlBackground)`, pressed `Color(PressedPalette.bezel)`, disabled `Role(ControlBackgroundDisabled)`.
    pub background: StateValue<ShapeStyle>,
    /// Tengen: `Clear`, in a toolbar pressed `Color(PressedPalette.bezel)`: the `IconOnly` button is a square of `height`.
    pub icon_only_background: StateValue<ShapeStyle>,
    /// Tengen: `Role(Label)`.
    pub label: StateValue<ShapeStyle>,
    /// Tengen: `Role(Label)`. Also the symbol of an `IconOnly` button.
    pub chevron: StateValue<ShapeStyle>,
    /// Tengen: `None`.
    pub border: Option<(ShapeStyle, f32)>,
    /// Tengen: empty.
    pub shadows: Vec<ShadowStyle>,
    /// Tengen: `1.0`.
    pub opacity: f32,
    /// Tengen: `BODY`.
    pub font: Font,
}

// What stands before and after the chevron of a titled button.
fn chevron_room(popup: PopupSize) -> (f32, f32) {
    let inset = (popup.indicator - popup.pulldown_glyph) / 2.0;
    (popup.gap + inset, popup.trailing + inset)
}

impl MenuButtonStyle {
    pub(crate) fn sized(self, size: ControlSize) -> Self {
        // A toolbar gives its items their size.
        if crate::compact::toolbar_style().is_some() {
            return self;
        }
        let button = BUTTON.size(size);
        let popup = BUTTON.popup.size(size);
        let (title_gap, trailing_padding) = chevron_room(popup);
        Self {
            height: button.height,
            icon_only_size: (button.height, button.height),
            icon_size: SYMBOL.grid * button.font_size / BUTTON.font_size,
            padding_x: button.padding_x,
            trailing_padding,
            title_gap,
            chevron_size: popup.pulldown_glyph,
            chevron_drop: popup.pulldown_drop,
            indicator_stroke: popup.glyph_stroke,
            shape: sized_shape(button.radius, button.height),
            font: Font {
                size: button.font_size as u32,
                ..self.font
            },
            ..self
        }
    }

    /// `NSToolbarItem.isBordered`, as `IconButtonStyle::bordered`, and part of `tengen`: on native glass an `IconOnly` button in a shared
    /// capsule lights `TOOLBAR_MENU_ITEM_HIGHLIGHT_BORDERED`, Finder's Action disc, and a lone one its whole capsule.
    pub fn bordered(self) -> Self {
        if !crate::compact::toolbar_glass() {
            return self;
        }
        let lit = IconButtonStyle::lit(TOOLBAR_MENU_ITEM_HIGHLIGHT_BORDERED);
        Self {
            icon_only_size: if crate::compact::toolbar_item_alone() {
                self.icon_only_size
            } else {
                lit.size
            },
            icon_only_background: lit.background,
            ..self
        }
    }
}

impl ControlStyle for MenuButtonStyle {
    fn tengen() -> Self {
        let toolbar = crate::compact::toolbar_style().is_some();
        // An inactive window's toolbar dims its items' ink in one frame, as Finder's (as `IconButtonStyle`).
        let ink = if toolbar && !crate::platform::window_activated() {
            Role::TertiaryLabel
        } else {
            Role::Label
        };
        let height = if toolbar {
            crate::compact::toolbar_item_height()
        } else {
            BUTTON.height
        };
        let popup = BUTTON.popup.regular;
        let (title_gap, trailing_padding) = chevron_room(popup);
        Self {
            height,
            icon_only_size: crate::compact::slim_toolbar_items()
                .map_or((height, height), |(width, height, inset)| {
                    (width - 2.0 * inset, height)
                }),
            icon_size: if toolbar {
                ICON_BUTTON.toolbar_icon
            } else {
                SYMBOL.grid
            },
            padding_x: if toolbar { 0.0 } else { BUTTON.padding_x },
            trailing_padding: if toolbar { 0.0 } else { trailing_padding },
            title_gap: if toolbar { 0.0 } else { title_gap },
            chevron_gap: if toolbar { 0.0 } else { SPACE_1 },
            chevron_size: SETTINGS.dropdown_chevron_glyph as f32,
            chevron_drop: popup.pulldown_drop,
            popup_chevron_size: ICON_BUTTON.toolbar_popup_chevron,
            indicator_stroke: if toolbar {
                ICON_BUTTON.toolbar_stroke
            } else {
                popup.glyph_stroke
            },
            shape: if toolbar {
                Shape::Capsule
            } else {
                continuous_rounded(BUTTON.radius)
            },
            background: StateValue::new(ShapeStyle::Role(Role::ControlBackground))
                .pressed(ShapeStyle::Color(pressed_palette().bezel))
                .disabled(ShapeStyle::Role(Role::ControlBackgroundDisabled)),
            icon_only_background: if toolbar {
                StateValue::new(ShapeStyle::Clear)
                    .pressed(ShapeStyle::Color(pressed_palette().bezel))
            } else {
                StateValue::new(ShapeStyle::Clear)
            },
            label: StateValue::new(ShapeStyle::Role(ink))
                .disabled(ShapeStyle::Role(Role::TertiaryLabel)),
            chevron: StateValue::new(ShapeStyle::Role(ink))
                .disabled(ShapeStyle::Role(Role::TertiaryLabel)),
            border: None,
            shadows: Vec::new(),
            opacity: 1.0,
            font: BODY,
        }
        // Toolbar menus are bordered by base, as Finder's Action disc.
        .bordered()
    }
}
