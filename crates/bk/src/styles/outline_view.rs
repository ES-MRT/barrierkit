use ctdesign::{
    BODY, COLUMN_DIVIDER_DARK, COLUMN_DIVIDER_DARK_TINT, COLUMN_DIVIDER_LIGHT, COLUMN_GRIP_DARK,
    COLUMN_GRIP_DARK_TINT, COLUMN_GRIP_LIGHT, COLUMN_GRIP_SHADE_DARK, COLUMN_GRIP_SHADE_DARK_TINT,
    COLUMN_GRIP_SHADE_LIGHT, DISCLOSURE, DURATION_OUTLINE_EXPAND_MS, Font, SPACE_1,
    ease_out_appkit,
};

use crate::styles::{
    Animation, ControlStyle, CornerStyle, Role, Shape, ShapeStyle, StateValue, per_scheme,
};

/// `OutlineViewStyle` is one style for `OutlineView` and `Browser`, which draw
/// the same rows; the rows of the font panel of `FontPicker` take it too.
///
/// States: only `normal`; selection has its own fields.
#[derive(Clone, Debug)]
pub struct OutlineViewStyle {
    /// Tengen: `DISCLOSURE.row_height`.
    pub row_height: f32,
    /// Tengen: `DISCLOSURE.tall_icon_room`, added to a row of `OutlineView` whose symbol is as tall as its title's line.
    pub tall_icon_room: f32,
    /// Tengen: `DISCLOSURE.indent` per level of an `OutlineView`.
    pub indent: f32,
    /// Tengen: `DISCLOSURE.inset` between the view and its rows, on each side and above the first.
    pub inset: f32,
    /// Tengen: `DISCLOSURE.lead`, the column of the disclosure chevron.
    pub lead_width: f32,
    /// Tengen: `DISCLOSURE.label_gap` between an icon and its title.
    pub spacing: f32,
    /// Tengen: `Some(Role(Separator))`, the line under a row from its title to the end of the row.
    pub row_separator: Option<ShapeStyle>,
    /// Tengen: `DISCLOSURE.separator_margin` between the end of the line and the end of the row.
    pub separator_margin: f32,
    /// Tengen: `DISCLOSURE.icon`.
    pub icon_size: f32,
    /// Tengen: `DISCLOSURE.chevron`, the chevron of a `Browser` row.
    pub chevron_size: f32,
    /// Tengen: `(DISCLOSURE.list_chevron, DISCLOSURE.list_chevron_stroke)`, the disclosure chevron.
    pub triangle_size: (f32, f32),
    /// Tengen: `(DISCLOSURE.list_chevron_x, 0)`, where the closed chevron sits from the center of its column.
    pub chevron_offset: (f32, f32),
    /// Tengen: `(DISCLOSURE.list_chevron_open_x, DISCLOSURE.list_chevron_open_y)`, the same for the open chevron.
    pub open_chevron_offset: (f32, f32),
    /// Tengen: `DISCLOSURE.column_width`.
    pub column_width: f32,
    /// Tengen: `(SPACE_1, SPACE_1)`, before the icon and after the chevron inside a row's band. `Browser` only.
    pub column_padding: (f32, f32),
    /// Tengen: `(DISCLOSURE.inset, DISCLOSURE.inset + DISCLOSURE.column_divider_inset)`, between the column and a row's band on the leading and trailing side, as Finder's 13 pt from each divider. `Browser` only.
    pub column_margin: (f32, f32),
    /// Tengen: `RoundedRectangle { radius: DISCLOSURE.row_radius, style: Continuous }`.
    pub row_shape: Shape,
    /// Tengen: `Role(ContentBackground)`, behind the whole view; `Clear` over a `Backdrop` and where it is the window's color.
    pub background: StateValue<ShapeStyle>,
    /// Tengen: `Clear`.
    pub row_background: StateValue<ShapeStyle>,
    /// Tengen: `Role(SelectedContentInactive)`, `Role(SelectedContent)` while the view has focus.
    pub selected_row_background: StateValue<ShapeStyle>,
    /// Tengen: `Role(Label)`.
    pub label: StateValue<ShapeStyle>,
    /// Tengen: `Role(Label)`, `Role(OnSelectedContent)` while the view has focus.
    pub selected_label: StateValue<ShapeStyle>,
    /// Tengen: `Accent`.
    pub icon: StateValue<ShapeStyle>,
    /// Tengen: `Accent`, `Role(OnSelectedContent)` while the view has focus.
    pub selected_icon: StateValue<ShapeStyle>,
    /// Tengen: `Role(SecondaryLabel)`, the disclosure chevron of `OutlineView`.
    pub disclosure: StateValue<ShapeStyle>,
    /// Tengen: `Role(SecondaryLabel)`, the chevron of a `Browser` row with children.
    pub column_chevron: StateValue<ShapeStyle>,
    /// Tengen: `Role(SecondaryLabel)`, `Role(OnSelectedContent)` on a selected row while the view has focus.
    pub selected_chevron: StateValue<ShapeStyle>,
    /// Tengen: `COLUMN_DIVIDER`, `DISCLOSURE.column_divider` (11): the rounded strip at a `Browser` column's trailing edge that drags its width, as Finder's (docs/barrierkit/11-views.md#browser).
    pub column_divider: (ShapeStyle, f32),
    /// Tengen: `COLUMN_GRIP` and `COLUMN_GRIP_SHADE`, the two lines of each bar of the grip at the divider's foot.
    pub column_grip: (ShapeStyle, ShapeStyle),
    /// Tengen: `Custom { duration_ms: DURATION_OUTLINE_EXPAND_MS, curve: ease_out_appkit }`, `NSOutlineView`'s `animator().expandItem`: only an expansion animates; the chevron and a collapse are instant. `None` makes the expansion jump.
    pub animation: Animation,
    /// Tengen: `BODY`.
    pub font: Font,
}

impl OutlineViewStyle {
    /// `NSOutlineView` with the default cell views: gray icons, no row lines and the title 19 after the
    /// disclosure column.
    pub fn classic() -> Self {
        Self {
            tall_icon_room: 0.0,
            row_separator: None,
            lead_width: DISCLOSURE.classic_lead,
            spacing: DISCLOSURE.classic_label_gap,
            icon: StateValue::new(ShapeStyle::Role(Role::SecondaryLabel)),
            selected_icon: StateValue::new(ShapeStyle::Role(Role::SecondaryLabel))
                .focused(ShapeStyle::Role(Role::OnSelectedContent)),
            ..Self::tengen()
        }
    }

    /// `NSTableView.Style.fullWidth` for an outline: `classic` with square rows from edge to edge.
    pub fn full_width() -> Self {
        Self {
            inset: 0.0,
            row_shape: Shape::Rectangle,
            ..Self::classic()
        }
    }
}

impl ControlStyle for OutlineViewStyle {
    fn tengen() -> Self {
        Self {
            row_height: DISCLOSURE.row_height,
            tall_icon_room: DISCLOSURE.tall_icon_room,
            indent: DISCLOSURE.indent,
            inset: DISCLOSURE.inset,
            lead_width: DISCLOSURE.lead,
            spacing: DISCLOSURE.label_gap,
            row_separator: Some(ShapeStyle::Role(Role::Separator)),
            separator_margin: DISCLOSURE.separator_margin,
            icon_size: DISCLOSURE.icon,
            chevron_size: DISCLOSURE.chevron,
            triangle_size: (DISCLOSURE.list_chevron, DISCLOSURE.list_chevron_stroke),
            chevron_offset: (DISCLOSURE.list_chevron_x, 0.0),
            open_chevron_offset: (
                DISCLOSURE.list_chevron_open_x,
                DISCLOSURE.list_chevron_open_y,
            ),
            column_width: DISCLOSURE.column_width,
            column_padding: (SPACE_1, SPACE_1),
            column_margin: (
                DISCLOSURE.inset,
                DISCLOSURE.inset + DISCLOSURE.column_divider_inset,
            ),
            row_shape: Shape::RoundedRectangle {
                radius: DISCLOSURE.row_radius,
                style: CornerStyle::Continuous,
            },
            background: crate::styles::content_background(),
            row_background: StateValue::new(ShapeStyle::Clear),
            selected_row_background: StateValue::new(ShapeStyle::Role(
                Role::SelectedContentInactive,
            ))
            .focused(ShapeStyle::Role(Role::SelectedContent)),
            label: StateValue::new(ShapeStyle::Role(Role::Label)),
            selected_label: StateValue::new(ShapeStyle::Role(Role::Label))
                .focused(ShapeStyle::Role(Role::OnSelectedContent)),
            icon: StateValue::new(ShapeStyle::Accent),
            selected_icon: StateValue::new(ShapeStyle::Accent)
                .focused(ShapeStyle::Role(Role::OnSelectedContent)),
            disclosure: StateValue::new(ShapeStyle::Role(Role::SecondaryLabel)),
            column_chevron: StateValue::new(ShapeStyle::Role(Role::SecondaryLabel)),
            selected_chevron: StateValue::new(ShapeStyle::Role(Role::SecondaryLabel))
                .focused(ShapeStyle::Role(Role::OnSelectedContent)),
            column_divider: (
                ShapeStyle::Color(per_scheme([
                    COLUMN_DIVIDER_LIGHT,
                    COLUMN_DIVIDER_DARK,
                    COLUMN_DIVIDER_DARK_TINT,
                ])),
                DISCLOSURE.column_divider,
            ),
            column_grip: (
                ShapeStyle::Color(per_scheme([
                    COLUMN_GRIP_LIGHT,
                    COLUMN_GRIP_DARK,
                    COLUMN_GRIP_DARK_TINT,
                ])),
                ShapeStyle::Color(per_scheme([
                    COLUMN_GRIP_SHADE_LIGHT,
                    COLUMN_GRIP_SHADE_DARK,
                    COLUMN_GRIP_SHADE_DARK_TINT,
                ])),
            ),
            animation: Animation::Custom {
                duration_ms: DURATION_OUTLINE_EXPAND_MS,
                curve: ease_out_appkit,
            },
            font: BODY,
        }
    }
}
