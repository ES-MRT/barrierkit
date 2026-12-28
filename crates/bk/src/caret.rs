use std::any::Any;
use std::borrow::Cow;
use std::rc::Rc;

use ctdesign::TEXT_FIELD;
use freya_core::data::LayoutData;
use freya_core::element::{ElementExt, LayoutContext, RenderContext};
use freya_core::elements::paragraph::ParagraphCursorExt;
use freya_core::prelude::*;
use freya_core::tree::DiffModifies;
use freya_engine::prelude::{Paint, RRect, Rect as SkRect};
use torin::prelude::{Position, Size, Size2D};

/// The insertion point over the paragraph of `holder`, in a sibling as large as the text. Freya's own is 2
/// physical pixels wide at any scale (freya-core 0.5.4, paragraph.rs).
#[derive(PartialEq)]
pub(crate) struct Caret {
    pub holder: ParagraphHolder,
    pub text: String,
    pub index: usize,
    pub align: TextAlign,
    pub offset: (f32, f32),
    pub color: Color,
}

// AppKit centers the caret on the text's origin; at the edge of a field without padding it stays whole.
fn caret_left(origin: f32, width: f32, (min, max): (f32, f32)) -> f32 {
    (origin - width / 2.0).min(max - width).max(min)
}

impl ElementExt for Caret {
    fn changed(&self, other: &Rc<dyn ElementExt>) -> bool {
        !crate::style_diff(self, other).is_empty()
    }

    fn diff(&self, other: &Rc<dyn ElementExt>) -> DiffModifies {
        crate::style_diff(self, other)
    }

    fn layout(&'_ self) -> Cow<'_, LayoutData> {
        Cow::Owned(
            torin::node::Node {
                minimum_width: Size::percent(100.0),
                position: Position::new_absolute(),
                ..Default::default()
            }
            .into(),
        )
    }

    fn should_hook_measurement(&self) -> bool {
        true
    }

    // `Size::fill` is what the paragraph leaves free, and Freya paints no element whose area is empty.
    fn measure(&self, context: LayoutContext) -> Option<(Size2D, Rc<dyn Any>)> {
        let scale = context.scale_factor as f32;
        let size = self
            .holder
            .0
            .borrow()
            .as_ref()
            .map_or_else(Size2D::zero, |inner| {
                Size2D::new(
                    inner.paragraph.longest_line() + inner.padding.horizontal(),
                    inner.paragraph.height() + inner.padding.vertical(),
                )
            });
        let offset = Size2D::new(self.offset.0, self.offset.1) * scale;
        Some((size + offset, Rc::new(())))
    }

    fn render(&self, context: RenderContext) {
        let holder = self.holder.0.borrow();
        let Some(inner) = holder.as_ref() else {
            return;
        };
        let scale = context.scale_factor as f32;
        let area = context.layout_node.visible_area();
        let at = inner
            .paragraph
            .cursor_rect(&self.text, self.index, self.align);
        let width = TEXT_FIELD.caret * scale;
        let left = caret_left(
            area.min_x() + inner.padding.left() + self.offset.0 * scale + at.left,
            width,
            (area.min_x(), area.max_x()),
        );
        let top = area.min_y() + inner.padding.top() + self.offset.1 * scale + at.top;
        let mut paint = Paint::default();
        paint.set_anti_alias(true);
        paint.set_color(self.color);
        context.canvas.draw_rrect(
            RRect::new_rect_xy(
                SkRect::from_xywh(left, top, width, at.height()),
                width / 2.0,
                width / 2.0,
            ),
            &paint,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::caret_left;

    #[test]
    fn a_caret_is_centered_on_its_origin_and_whole_at_the_edges() {
        assert_eq!(caret_left(12.0, 4.0, (0.0, 100.0)), 10.0);
        assert_eq!(caret_left(0.0, 4.0, (0.0, 100.0)), 0.0);
        assert_eq!(caret_left(100.0, 4.0, (0.0, 100.0)), 96.0);
    }
}
