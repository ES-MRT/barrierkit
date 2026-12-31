use std::borrow::Cow;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use ctdesign::TEXT_FIELD;
use freya_core::data::LayoutData;
use freya_core::element::{ElementExt, RenderContext};
use freya_core::elements::paragraph::ParagraphCursorExt;
use freya_core::prelude::*;
use freya_core::tree::DiffModifies;
use freya_engine::prelude::{Paint, Paragraph as SkParagraph, RRect, Rect as SkRect};

/// The insertion point over the paragraph of `holder`, in a sibling that fills the same parent. Freya's own is 2
/// physical pixels wide at any scale (freya-core 0.5.4, paragraph.rs).
#[derive(Clone, PartialEq)]
pub(crate) struct Caret {
    pub holder: ParagraphHolder,
    pub text: Rc<String>,
    pub index: usize,
    pub align: TextAlign,
    pub offset: (f32, f32),
    pub color: Color,
    pub place: Place,
}

type Placed = (Rc<SkParagraph>, usize, SkRect);

/// Where the caret stood in the paragraph it was last drawn over: Freya looks for it from the first character
/// (freya-core 0.5.4, paragraph.rs), and a caret that blinks is drawn eight times a second.
#[derive(Clone, Default)]
pub(crate) struct Place(Rc<RefCell<Option<Placed>>>);

impl PartialEq for Place {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Place {
    fn or_find(
        &self,
        paragraph: &Rc<SkParagraph>,
        index: usize,
        find: impl FnOnce() -> SkRect,
    ) -> SkRect {
        let mut place = self.0.borrow_mut();
        match &*place {
            Some((known, at, rect)) if Rc::ptr_eq(known, paragraph) && *at == index => *rect,
            _ => place.insert((paragraph.clone(), index, find())).2,
        }
    }
}

/// A [`Caret`] that blinks from the moment it appears or moves.
#[derive(PartialEq)]
pub(crate) struct BlinkingCaret(pub Caret);

impl Component for BlinkingCaret {
    fn render(&self) -> impl IntoElement {
        let opacity = use_caret_opacity(Some((self.0.index, self.0.text.clone())));
        crate::glass::leaf(Caret {
            color: faded(self.0.color, opacity),
            ..self.0.clone()
        })
    }
}

pub(crate) fn faded(color: Color, opacity: f32) -> Color {
    color.with_a((f32::from(color.a()) * opacity).round() as u8)
}

/// `NSTextInsertionIndicator`'s loop from the moment it is whole: how long each opacity lasts, in milliseconds.
const BLINK: [(f32, f32); 8] = [
    (TEXT_FIELD.caret_lit_ms, 1.0),
    (TEXT_FIELD.caret_step_ms, 0.75),
    (TEXT_FIELD.caret_step_ms, 0.5),
    (TEXT_FIELD.caret_step_ms, 0.25),
    (TEXT_FIELD.caret_dark_ms, 0.0),
    (TEXT_FIELD.caret_step_ms, 0.25),
    (TEXT_FIELD.caret_step_ms, 0.5),
    (TEXT_FIELD.caret_step_ms, 0.75),
];

/// The opacity now of a caret that blinks as the system's. The loop starts again, lit, when `position` changes; with
/// `None` the caret stays lit.
pub fn use_caret_opacity<P: Clone + PartialEq + 'static>(position: Option<P>) -> f32 {
    let steady = crate::theme::resolved().prefer_non_blinking_cursor;
    let mut opacity = use_state(|| 1.0);
    let mut blinking = use_state(|| None::<TaskHandle>);
    use_side_effect_with_deps(&position.filter(|_| !steady), move |position| {
        if let Some(blinking) = blinking.write().take() {
            blinking.cancel();
        }
        opacity.set_if_modified(1.0);
        if position.is_some() {
            blinking.set(Some(spawn(async move {
                let start = Instant::now();
                let mut end = Duration::ZERO;
                for (lasts, shown) in BLINK.into_iter().cycle() {
                    opacity.set_if_modified(shown);
                    end += Duration::from_secs_f32(lasts / 1000.0);
                    timer(end.saturating_sub(start.elapsed())).await;
                }
            })));
        }
    });
    *opacity.read()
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
        Cow::Owned(crate::glass::whole_content())
    }

    // Over the text, which is over its selection: siblings of one layer have no order (freya-core 0.5.4, layers.rs).
    fn layer(&self) -> Layer {
        Layer::Relative(2)
    }

    fn render(&self, context: RenderContext) {
        let holder = self.holder.0.borrow();
        let Some(inner) = holder.as_ref() else {
            return;
        };
        let scale = context.scale_factor as f32;
        let area = context.layout_node.visible_area();
        let at = self.place.or_find(&inner.paragraph, self.index, || {
            inner
                .paragraph
                .cursor_rect(&self.text, self.index, self.align)
        });
        let width = TEXT_FIELD.caret * scale;
        let inset = inner.padding.left() + self.offset.0 * scale;
        let text_width = inner.paragraph.max_width();
        let left =
            area.min_x() + caret_left(inset + at.left, width, (0.0, 2.0 * inset + text_width));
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
mod tests;
