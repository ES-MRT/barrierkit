use ctdesign::{Font, RULE_EDITOR, SUBHEADLINE};

use crate::styles::{ControlStyle, Role, ShapeStyle, StateValue};

/// The rows hold `PopUpButton`s, `TextField`s and `Button`s of `ControlSize::Small`, which take
/// their own styles.
///
/// States: only `normal`.
#[derive(Clone, Debug)]
pub struct RuleEditorStyle {
    /// Tengen: `0.0`, between the rows.
    pub spacing: f32,
    /// Tengen: `RULE_EDITOR.gap`, between the menus and the field of a row.
    pub row_spacing: f32,
    /// Tengen: `RULE_EDITOR.row_height`, with the line along its bottom.
    pub row_height: f32,
    /// Tengen: `(RULE_EDITOR.leading, RULE_EDITOR.trailing)`; the line crosses it.
    pub row_padding: (f32, f32),
    /// Tengen: `RULE_EDITOR.indent` per level: the rules sit one level inside the header.
    pub indent: f32,
    /// Tengen: `Role(Separator)`, the line under each row.
    pub separator: StateValue<ShapeStyle>,
    /// Tengen: `Role(Label)`, the text "of the following".
    pub label: StateValue<ShapeStyle>,
    /// Tengen: `SUBHEADLINE`.
    pub font: Font,
}

impl ControlStyle for RuleEditorStyle {
    fn tengen() -> Self {
        Self {
            spacing: 0.0,
            row_spacing: RULE_EDITOR.gap,
            row_height: RULE_EDITOR.row_height,
            row_padding: (RULE_EDITOR.leading, RULE_EDITOR.trailing),
            indent: RULE_EDITOR.indent,
            separator: StateValue::new(ShapeStyle::Role(Role::Separator)),
            label: StateValue::new(ShapeStyle::Role(Role::Label)),
            font: SUBHEADLINE,
        }
    }
}
