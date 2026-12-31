use ctdesign::{Font, HEADLINE, ICON_PICKER, SWITCH};

use crate::styles::{ControlStyle, Role, ShapeStyle, StateValue};

/// A template image takes `image`, or `selected_image` on the chosen circle; other images are content, unpainted.
///
/// States: each cell is hovered, pressed, focused and disabled on its own.
#[derive(Clone, Debug)]
pub struct IconPickerStyle {
    pub columns: usize,
    /// Tengen: `ICON_PICKER.cell`, the square each image takes.
    pub cell: f32,
    pub image_size: f32,
    /// Tengen: `ICON_PICKER.selection`, the circle behind the chosen image.
    pub selection_size: f32,
    /// Tengen: `ICON_PICKER.ring_gap`, between that circle and its ring.
    pub ring_gap: f32,
    /// Tengen: `ICON_PICKER.inset`, on each side of the grid.
    pub inset: f32,
    /// Tengen: `ICON_PICKER.heading`, the height of a group's heading.
    pub heading_height: f32,
    /// Tengen: `ICON_PICKER.group_gap`, after a group's last row.
    pub group_gap: f32,
    /// Tengen: `Accent`, the circle and ring of the chosen image, as Finder's Customize Folder.
    pub selection: StateValue<ShapeStyle>,
    /// Tengen: `Role(SecondaryLabel)`, the ink of a template image, as Finder's symbols.
    pub image: StateValue<ShapeStyle>,
    /// Tengen: `Role(OnAccent)`, the ink of a template image on the chosen circle.
    pub selected_image: StateValue<ShapeStyle>,
    pub heading: StateValue<ShapeStyle>,
    pub heading_font: Font,
    pub disabled_opacity: f32,
}

impl ControlStyle for IconPickerStyle {
    fn tengen() -> Self {
        Self {
            columns: ICON_PICKER.columns as usize,
            cell: ICON_PICKER.cell,
            image_size: ICON_PICKER.image,
            selection_size: ICON_PICKER.selection,
            ring_gap: ICON_PICKER.ring_gap,
            inset: ICON_PICKER.inset,
            heading_height: ICON_PICKER.heading,
            group_gap: ICON_PICKER.group_gap,
            selection: StateValue::new(ShapeStyle::Accent),
            image: StateValue::new(ShapeStyle::Role(Role::SecondaryLabel)),
            selected_image: StateValue::new(ShapeStyle::Role(Role::OnAccent)),
            heading: StateValue::new(ShapeStyle::Role(Role::Label)),
            heading_font: HEADLINE,
            disabled_opacity: SWITCH.disabled_opacity,
        }
    }
}
