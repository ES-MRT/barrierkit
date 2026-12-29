use ctdesign::TEXT_EDITOR;

use crate::styles::{ControlStyle, Role, ShapeStyle, StateValue};

/// States: focused while the view edits. The `ink` of `TextView::new` and
/// `.cursor(color)` are instance overrides of `text` and `cursor`, applied
/// before `.style`; the font stays an argument of `new`, because it can be any
/// family.
#[derive(Clone, Debug)]
pub struct TextViewStyle {
    pub text: StateValue<ShapeStyle>,
    /// Tengen: `Accent`, as the insertion point of an `NSTextView`.
    pub cursor: StateValue<ShapeStyle>,
    /// Tengen: `TEXT_EDITOR.line_fragment_padding`, at both sides of the text.
    pub padding_x: f32,
}

impl ControlStyle for TextViewStyle {
    fn tengen() -> Self {
        Self {
            text: StateValue::new(ShapeStyle::Role(Role::Label)),
            cursor: StateValue::new(ShapeStyle::Accent),
            padding_x: TEXT_EDITOR.line_fragment_padding,
        }
    }
}
