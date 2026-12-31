use std::borrow::Cow;
use std::rc::Rc;

use freya_core::data::LayoutData;
use freya_core::element::{ElementExt, RenderContext};
use freya_core::elements::paragraph::ParagraphCursorExt;
use freya_core::prelude::*;
use freya_core::tree::DiffModifies;
use freya_engine::prelude::{Paint, Rect as SkRect};

use crate::interaction::window_shows_focus;
use crate::styles::{ControlState, Paints, Role, ShapeStyle};

/// The color behind selected text: gray in a window that is not key, as AppKit's.
pub(crate) fn highlight_color() -> Color {
    crate::theme::color(if window_shows_focus() {
        crate::theme::resolved().text_highlight
    } else {
        Paints::current(ControlState::default())
            .color(&ShapeStyle::Role(Role::SelectedContentInactive))
    })
}

/// What a selection of several lines covers past their text, up to the trailing edge, under the paragraph of `holder`
/// in a sibling that covers the same parent and has a lower layer. Freya highlights only the letters (freya-core 0.5.4, paragraph.rs).
#[derive(PartialEq)]
pub(crate) struct SelectedLineEnds {
    pub holder: ParagraphHolder,
    pub text: Rc<String>,
    pub range: (usize, usize),
    pub offset: (f32, f32),
    pub color: Color,
}

type Edges = (f32, f32, f32, f32);

// `from` and `to` are the left, top and bottom of the carets at both ends of the selection.
fn line_ends(
    from: (f32, f32, f32),
    to: (f32, f32, f32),
    (leading, trailing): (f32, f32),
) -> Option<[Edges; 2]> {
    (to.1 > from.1).then_some([
        (from.0, from.1, trailing, from.2),
        (leading, from.2, trailing, to.1),
    ])
}

impl ElementExt for SelectedLineEnds {
    fn changed(&self, other: &Rc<dyn ElementExt>) -> bool {
        !crate::style_diff(self, other).is_empty()
    }

    fn diff(&self, other: &Rc<dyn ElementExt>) -> DiffModifies {
        crate::style_diff(self, other)
    }

    fn layout(&'_ self) -> Cow<'_, LayoutData> {
        Cow::Owned(crate::glass::whole_content())
    }

    fn render(&self, context: RenderContext) {
        let holder = self.holder.0.borrow();
        let Some(inner) = holder.as_ref() else {
            return;
        };
        let scale = context.scale_factor as f32;
        let area = context.layout_node.visible_area();
        // freya-core 0.5.4 lays a paragraph out 1 px wider than its box.
        let trailing = inner.paragraph.max_width() - 1.0;
        let (x, y) = (self.offset.0 * scale, self.offset.1 * scale);
        let caret = |index| {
            let at = inner
                .paragraph
                .cursor_rect(&self.text, index, TextAlign::Start);
            (at.left, at.top, at.bottom)
        };
        let (from, to) = self.range;
        let ends = line_ends(caret(from.min(to)), caret(from.max(to)), (0.0, trailing));
        let mut paint = Paint::default();
        paint.set_color(self.color);
        for (left, top, right, bottom) in ends.into_iter().flatten() {
            context.canvas.draw_rect(
                SkRect::new(left, top, right, bottom)
                    .with_offset((area.min_x() + x, area.min_y() + y)),
                &paint,
            );
        }
    }
}

#[cfg(test)]
mod tests;
