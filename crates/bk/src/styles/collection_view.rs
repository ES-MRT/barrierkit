use ctdesign::{CALLOUT, COLLECTION, FOOTNOTE, Font, HAIRLINE, HEADLINE, Rgba, TITLE_3};

use crate::style::Palette;
use crate::styles::button::rounded;
use crate::styles::{ControlStyle, Edge, Role, ShadowStyle, Shape, ShapeStyle, StateValue};

/// States: tiles take hovered, pressed and focused.
#[derive(Clone, Debug)]
pub struct CollectionViewStyle {
    /// Tengen: `COLLECTION.tile`, the column pitch of Finder's grid at the default icon size.
    pub tile_width: f32,
    /// Tengen: `COLLECTION.tile`, the row pitch.
    pub tile_height: f32,
    /// Tengen: `COLLECTION.icon`.
    pub icon_size: f32,
    /// Tengen: `COLLECTION.inset`, the margin around the grid.
    pub padding: f32,
    /// Tengen: `COLLECTION.icon_inset`, how far the icon's backing reaches past an icon of `COLLECTION.icon`; it
    /// grows with `icon_size`, as Finder's (icon / 16).
    pub icon_padding: f32,
    /// Tengen: `COLLECTION.label_gap`, from the icon's backing to the name.
    pub label_spacing: f32,
    /// Tengen: `Edge::Bottom`; `Edge::Trailing` sets the name, left-aligned, right of the icon, as Finder's
    /// «Posición de la etiqueta: Derecha» (`COLLECTION.trailing_*`).
    pub label_position: Edge,
    /// Tengen: `FOOTNOTE`, the font of the line `CollectionView::item_info` adds under the name.
    pub info_font: Font,
    /// Tengen: `ShapeStyle::Accent`, the ink of that line, as Finder's.
    pub info: ShapeStyle,
    /// Tengen: `COLLECTION.label_inset_x`, the name's backing past the text on each side.
    pub label_padding_x: f32,
    /// Tengen: `COLLECTION.label_inset_y`, the name's backing above and below the text.
    pub label_padding_y: f32,
    /// Tengen: `RoundedRectangle { radius: COLLECTION.icon_radius, style: Circular }`, the icon's
    /// backing around an icon of `COLLECTION.icon`; its radius grows with `icon_size`.
    pub shape: Shape,
    /// Tengen: `RoundedRectangle { radius: COLLECTION.radius, style: Circular }`, the name's
    /// backing. A `Capsule` rounds it by half the `line_height` of `font`.
    pub label_shape: Shape,
    /// Tengen: `Role(ContentBackground)`, behind the whole view; `Clear` over a `Backdrop` and where it is the window's color.
    pub background: StateValue<ShapeStyle>,
    /// Tengen: `Clear`.
    pub icon_background: StateValue<ShapeStyle>,
    /// Tengen: `Color` of the label color at `COLLECTION.selection`.
    pub selected_icon_background: StateValue<ShapeStyle>,
    /// Tengen: `Clear`.
    pub label_background: StateValue<ShapeStyle>,
    /// Tengen: `Role(SelectedContentInactive)`, `Role(SelectedContent)` while the view has focus
    /// in the active window.
    pub selected_label_background: StateValue<ShapeStyle>,
    /// Tengen: `Role(Label)`.
    pub label: StateValue<ShapeStyle>,
    /// Tengen: `Role(Label)`, `Role(OnSelectedContent)` while the view has focus in the active
    /// window.
    pub selected_label: StateValue<ShapeStyle>,
    /// Tengen: `None`; the shadow under an unselected name, as Finder's desktop draws its white names.
    pub label_shadow: Option<ShadowStyle>,
    /// Tengen: `Color` of the label color at `COLLECTION.selection`, the rubber band's fill.
    pub band_background: ShapeStyle,
    /// Tengen: `Some((Role(SecondaryLabel), HAIRLINE))`, the rubber band's edge.
    pub band_border: Option<(ShapeStyle, f32)>,
    /// Tengen: `CALLOUT`, Finder's 12 pt names.
    pub font: Font,
    /// Tengen: `COLLECTION.header_height`, a section's header.
    pub header_height: f32,
    /// Tengen: `COLLECTION.header_inset`, from the section's edge to its title.
    pub header_inset: f32,
    /// Tengen: `TITLE_3` in bold, as Finder's group titles.
    pub header_font: Font,
    /// Tengen: `Role(SecondaryLabel)`.
    pub header_label: StateValue<ShapeStyle>,
    /// Tengen: `Role(Separator)`, the line above each section after the first.
    pub separator: ShapeStyle,
}

impl ControlStyle for CollectionViewStyle {
    fn tengen() -> Self {
        let shaded = ShapeStyle::Color(Rgba {
            a: COLLECTION.selection,
            ..Palette::current().label
        });
        Self {
            tile_width: COLLECTION.tile,
            tile_height: COLLECTION.tile,
            icon_size: COLLECTION.icon,
            padding: COLLECTION.inset,
            icon_padding: COLLECTION.icon_inset,
            label_spacing: COLLECTION.label_gap,
            label_position: Edge::Bottom,
            info_font: FOOTNOTE,
            info: ShapeStyle::Accent,
            label_padding_x: COLLECTION.label_inset_x,
            label_padding_y: COLLECTION.label_inset_y,
            shape: rounded(COLLECTION.icon_radius),
            label_shape: rounded(COLLECTION.radius),
            background: crate::styles::content_background(),
            icon_background: StateValue::new(ShapeStyle::Clear),
            selected_icon_background: StateValue::new(shaded.clone()),
            label_background: StateValue::new(ShapeStyle::Clear),
            selected_label_background: StateValue::new(ShapeStyle::Role(
                Role::SelectedContentInactive,
            ))
            .focused(ShapeStyle::Role(Role::SelectedContent)),
            label: StateValue::new(ShapeStyle::Role(Role::Label)),
            selected_label: StateValue::new(ShapeStyle::Role(Role::Label))
                .focused(ShapeStyle::Role(Role::OnSelectedContent)),
            label_shadow: None,
            band_background: shaded,
            band_border: Some((ShapeStyle::Role(Role::SecondaryLabel), HAIRLINE)),
            font: CALLOUT,
            header_height: COLLECTION.header_height,
            header_inset: COLLECTION.header_inset,
            header_font: Font {
                weight: HEADLINE.weight,
                ..TITLE_3
            },
            header_label: StateValue::new(ShapeStyle::Role(Role::SecondaryLabel)),
            separator: ShapeStyle::Role(Role::Separator),
        }
    }
}

impl CollectionViewStyle {
    pub(crate) fn icon_scale(&self) -> f32 {
        self.icon_size / COLLECTION.icon
    }

    pub(crate) fn backing_padding(&self) -> f32 {
        self.icon_padding * self.icon_scale()
    }
}
