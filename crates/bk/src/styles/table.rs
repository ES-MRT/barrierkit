use ctdesign::{
    BODY, CAPTION, DURATION_LIST_ROW_MS, Font, HAIRLINE, Rgba, SPACE_1, TABLE,
    TABLE_HEADER_LINE_DARK, TABLE_HEADER_LINE_DARK_TINT, TABLE_HEADER_LINE_LIGHT,
    TABLE_HEADER_SORTED_DARK, TABLE_HEADER_SORTED_DARK_TINT, TABLE_HEADER_SORTED_LIGHT,
    TABLE_STRIPE_DARK, TABLE_STRIPE_DARK_TINT, TABLE_STRIPE_LIGHT, TITLEBAR_SYSTEM_VEIL,
};

use crate::style::Palette;
use crate::styles::{Animation, ControlStyle, Role, ShapeStyle, StateValue, per_scheme};

/// States: a header cell takes hovered, pressed and focused; rows only `normal`.
/// The resize handle and the minimum column width stay `TABLE.resize_handle` and
/// `TABLE.min_column_width`: they are behavior.
#[derive(Clone, Debug)]
pub struct TableStyle {
    pub header_height: f32,
    pub row_height: f32,
    pub padding_x: f32,
    pub header_spacing: f32,
    pub header_padding_x: f32,
    pub column_shift: f32,
    /// Tengen: `TABLE.header_column_shift` (-3): a later column's title starts 5 from its edge, as Finder's list view.
    pub header_column_shift: f32,
    /// Tengen: `Role(Label)`.
    pub header_label: StateValue<ShapeStyle>,
    /// Tengen: under a bar, over the platform's window material or native glass,
    /// `TITLEBAR_SYSTEM_VEIL`, the band of Finder's toolbar continued over its list header;
    /// otherwise and under Reduce Transparency `Clear`.
    pub header_background: StateValue<ShapeStyle>,
    pub row_inset: f32,
    pub row_radius: f32,
    pub body_inset: f32,
    /// Tengen: `Some((Role(SeparatorStrong), TABLE.header_separator))`, the 1 wide separator
    /// after each header cell, with its height; none before the first, as Finder's list view.
    pub header_separator: Option<(ShapeStyle, f32)>,
    /// Tengen: `TABLE_HEADER_SORTED_*` for the sorted column: white in dark, black 70% in light, as Finder's list view.
    pub sorted_header_label: StateValue<ShapeStyle>,
    /// Tengen: `Role(ContentBackground)`, behind the whole view; `Clear` over a `Backdrop`, where it is the window's color and in `source_list`.
    pub background: StateValue<ShapeStyle>,
    /// Tengen: `Clear` for even rows.
    pub row_background: StateValue<ShapeStyle>,
    /// Tengen: `Color(TABLE_STRIPE_*)` for odd rows; with Increase Contrast the label color at `TABLE.zebra_contrast`.
    pub alternate_row_background: StateValue<ShapeStyle>,
    /// Tengen: `Role(SelectedContentInactive)`, `Role(SelectedContent)` while the table has focus.
    pub selected_row_background: StateValue<ShapeStyle>,
    /// The rubber band's fill and border, as `CollectionViewStyle`'s.
    pub band_background: ShapeStyle,
    pub band_border: Option<(ShapeStyle, f32)>,
    /// Tengen: `Role(Label)`.
    pub label: StateValue<ShapeStyle>,
    /// Tengen: `Role(Label)`, `Role(OnSelectedContent)` while the table has focus.
    pub selected_label: StateValue<ShapeStyle>,
    /// Tengen: `None`; the list styles draw `Role(Separator)` under every row that is not next to a selected one.
    pub row_separator: Option<ShapeStyle>,
    /// Tengen: `(0, 0)`, the gap before and after a separator inside the row; the list styles take `padding_x` and, in `plain_list`, `(plain_padding_x, 0)`.
    pub separator_margin: (f32, f32),
    /// Tengen: `None`; `bordered_list` draws `(Role(Separator), HAIRLINE)` inside the edge.
    pub border: Option<(ShapeStyle, f32)>,
    /// Tengen: `Some([Role(Separator), Color(TABLE_HEADER_LINE_*)])`, the two hairlines under the
    /// header, the second 1 into the first row; Finder's second is fainter in dark.
    pub header_border: Option<[ShapeStyle; 2]>,
    /// Tengen: `CAPTION` with the weight of `BODY`.
    pub header_font: Font,
    /// Tengen: `header_font` at `TABLE.sorted_weight`, for the sorted column.
    pub sorted_header_font: Font,
    /// Tengen: `(TABLE.sort_arrow, TABLE.sort_arrow_stroke)`.
    pub sort_arrow_size: (f32, f32),
    /// Tengen: `(TABLE.sort_arrow_inset, TABLE.sort_arrow_drop)`: from the right edge of the
    /// header cell, and below its center.
    pub sort_arrow_offset: (f32, f32),
    /// Tengen: `Role(SecondaryLabel)`.
    pub sort_arrow: StateValue<ShapeStyle>,
    /// Tengen: `BODY`.
    pub font: Font,
    pub icon_size: f32,
    pub icon_spacing: f32,
    /// Tengen: `Role(SecondaryLabel)`, the icon of a row; `Accent` in `source_list`.
    pub icon: StateValue<ShapeStyle>,
    /// Tengen: `Role(SecondaryLabel)`, `Role(OnSelectedContent)` while the table has focus;
    /// `Accent` in `source_list`.
    pub selected_icon: StateValue<ShapeStyle>,
    /// Tengen: `Custom { duration_ms: DURATION_LIST_ROW_MS, curve: ease_default }`, SwiftUI's rows inserted, removed or moved inside `with_animation`, whatever its animation.
    pub animation: Animation,
}

fn stripe() -> StateValue<ShapeStyle> {
    let [light, dark] = TABLE.zebra_contrast;
    let resolved = crate::theme::resolved();
    let contrast = |alpha| Rgba {
        a: alpha,
        ..Palette::current().label
    };
    StateValue::new(ShapeStyle::Color(
        match (resolved.contrast, resolved.scheme) {
            (false, _) => per_scheme([
                TABLE_STRIPE_LIGHT,
                TABLE_STRIPE_DARK,
                TABLE_STRIPE_DARK_TINT,
            ]),
            (true, ctappearance::ColorScheme::Light) => contrast(light),
            (true, _) => contrast(dark),
        },
    ))
}

impl ControlStyle for TableStyle {
    fn tengen() -> Self {
        Self {
            header_height: TABLE.header_height,
            row_height: TABLE.row_height,
            padding_x: TABLE.padding_x,
            header_spacing: SPACE_1,
            header_padding_x: TABLE.header_padding_x,
            column_shift: TABLE.column_shift,
            header_column_shift: TABLE.header_column_shift,
            row_inset: TABLE.row_inset,
            row_radius: TABLE.row_radius,
            body_inset: TABLE.body_inset,
            header_label: StateValue::new(ShapeStyle::Role(Role::Label)),
            header_background: StateValue::new(
                match crate::theme::window_material_here() || crate::glass::native_glass() {
                    true if !crate::glass::transparency_reduced() => {
                        ShapeStyle::Color(TITLEBAR_SYSTEM_VEIL)
                    }
                    _ => ShapeStyle::Clear,
                },
            ),
            sorted_header_label: StateValue::new(ShapeStyle::Color(per_scheme([
                TABLE_HEADER_SORTED_LIGHT,
                TABLE_HEADER_SORTED_DARK,
                TABLE_HEADER_SORTED_DARK_TINT,
            ]))),
            background: crate::styles::content_background(),
            row_background: StateValue::new(ShapeStyle::Clear),
            alternate_row_background: stripe(),
            selected_row_background: StateValue::new(ShapeStyle::Role(
                Role::SelectedContentInactive,
            ))
            .focused(ShapeStyle::Role(Role::SelectedContent)),
            band_background: ShapeStyle::Color(ctdesign::Rgba {
                a: ctdesign::COLLECTION.selection,
                ..Palette::current().label
            }),
            band_border: Some((ShapeStyle::Role(Role::SecondaryLabel), ctdesign::HAIRLINE)),
            label: StateValue::new(ShapeStyle::Role(Role::Label)),
            selected_label: StateValue::new(ShapeStyle::Role(Role::Label))
                .focused(ShapeStyle::Role(Role::OnSelectedContent)),
            row_separator: None,
            separator_margin: (0.0, 0.0),
            border: None,
            header_border: Some([
                ShapeStyle::Role(Role::Separator),
                ShapeStyle::Color(per_scheme([
                    TABLE_HEADER_LINE_LIGHT,
                    TABLE_HEADER_LINE_DARK,
                    TABLE_HEADER_LINE_DARK_TINT,
                ])),
            ]),
            header_separator: Some((
                ShapeStyle::Role(Role::SeparatorStrong),
                TABLE.header_separator,
            )),
            header_font: Font {
                weight: BODY.weight,
                ..CAPTION
            },
            sorted_header_font: Font {
                weight: TABLE.sorted_weight as u16,
                ..CAPTION
            },
            sort_arrow_size: (TABLE.sort_arrow, TABLE.sort_arrow_stroke),
            sort_arrow_offset: (TABLE.sort_arrow_inset, TABLE.sort_arrow_drop),
            sort_arrow: StateValue::new(ShapeStyle::Role(Role::SecondaryLabel)),
            font: BODY,
            icon_size: TABLE.row_size_icon[1],
            icon_spacing: TABLE.icon_gap,
            icon: StateValue::new(ShapeStyle::Role(Role::SecondaryLabel)),
            selected_icon: StateValue::new(ShapeStyle::Role(Role::SecondaryLabel))
                .focused(ShapeStyle::Role(Role::OnSelectedContent)),
            animation: Animation::Custom {
                duration_ms: DURATION_LIST_ROW_MS,
                curve: ctdesign::ease_default,
            },
        }
    }
}

impl TableStyle {
    /// `NSTableView.Style.fullWidth`: rows and stripes from edge to edge, with square selection.
    pub fn full_width() -> Self {
        Self {
            row_inset: 0.0,
            body_inset: 0.0,
            row_radius: 0.0,
            ..Self::tengen()
        }
    }

    /// `NSTableView.Style.plain`: `full_width` with 17 high rows, the cell 8 in and no extra inset
    /// in later columns.
    pub fn plain() -> Self {
        Self {
            row_height: TABLE.plain_row_height,
            padding_x: TABLE.plain_padding_x,
            column_shift: 0.0,
            ..Self::full_width()
        }
    }

    /// `NSTableView.Style.sourceList`: no header, the rows 10 in from each side and from the top, and
    /// the icons in the accent. The sidebar material behind it is the compositor's.
    pub fn source_list() -> Self {
        Self {
            header_height: 0.0,
            header_border: None,
            header_separator: None,
            body_inset: TABLE.source_list_inset,
            background: StateValue::new(ShapeStyle::Clear),
            row_height: TABLE.source_list_row_height[1],
            alternate_row_background: StateValue::new(ShapeStyle::Clear),
            icon: StateValue::new(ShapeStyle::Accent),
            selected_icon: StateValue::new(ShapeStyle::Accent)
                .focused(ShapeStyle::Role(Role::OnSelectedContent)),
            ..Self::tengen()
        }
    }

    pub fn striped(self) -> Self {
        Self {
            alternate_row_background: stripe(),
            row_separator: None,
            ..self
        }
    }

    pub fn inset_list() -> Self {
        Self {
            header_height: 0.0,
            header_border: None,
            header_separator: None,
            body_inset: TABLE.row_inset,
            alternate_row_background: StateValue::new(ShapeStyle::Clear),
            row_separator: Some(ShapeStyle::Role(Role::Separator)),
            separator_margin: (TABLE.padding_x, TABLE.padding_x),
            ..Self::tengen()
        }
    }

    pub fn plain_list() -> Self {
        Self {
            row_inset: 0.0,
            body_inset: 0.0,
            padding_x: TABLE.plain_padding_x,
            row_radius: 0.0,
            separator_margin: (TABLE.plain_padding_x, 0.0),
            ..Self::inset_list()
        }
    }

    pub fn bordered_list() -> Self {
        Self {
            row_inset: HAIRLINE,
            body_inset: HAIRLINE,
            row_radius: 0.0,
            border: Some((ShapeStyle::Role(Role::Separator), HAIRLINE)),
            ..Self::inset_list()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stripes_over_the_content_background_are_the_systems_alternating_colors() {
        let over = |ink: Rgba, ground: u8| {
            [ink.r, ink.g, ink.b].map(|channel| {
                (channel * 255.0 * ink.a + f32::from(ground) * (1.0 - ink.a)).round() as u8
            })
        };
        assert_eq!(over(TABLE_STRIPE_LIGHT, 0xff), [0xf4, 0xf5, 0xf5]);
        assert_eq!(over(TABLE_STRIPE_DARK, 0x1e), [0x29; 3]);
    }
}
