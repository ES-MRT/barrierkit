use std::any::Any;
use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use freya_core::data::LayoutData;
use freya_core::element::{ElementExt, RenderContext};
use freya_core::prelude::*;
use freya_core::tree::DiffModifies;
use freya_engine::prelude::{Canvas as SkCanvas, FontCollection, Rect as SkRect};
use torin::prelude::{Position, Size};

use crate::app::use_animation_timeline;
use crate::elements::forward_key;
use crate::glass::{layout, leaf};
use crate::platform::Timers;

mod text;

pub use text::{FontDesign, Glyph, ResolvedText, SystemFont};

pub struct CanvasContext<'a> {
    pub canvas: &'a SkCanvas,
    pub width: f32,
    pub height: f32,
    pub scale: f32,
    pub fonts: &'a mut FontCollection,
}

type Painter = Rc<dyn Fn(&mut CanvasContext)>;

struct CanvasElement {
    revision: u64,
    painter: Painter,
    layout: LayoutData,
}

pub struct Canvas {
    revision: u64,
    painter: Painter,
}

impl Canvas {
    pub fn new(revision: u64, painter: impl Fn(&mut CanvasContext) + 'static) -> Self {
        Self {
            revision,
            painter: Rc::new(painter),
        }
    }
}

impl From<Canvas> for Element {
    fn from(canvas: Canvas) -> Self {
        leaf(CanvasElement {
            revision: canvas.revision,
            painter: canvas.painter,
            layout: layout(Size::fill(), Size::fill(), Position::default()),
        })
    }
}

impl ElementExt for CanvasElement {
    fn changed(&self, other: &Rc<dyn ElementExt>) -> bool {
        !self.diff(other).is_empty()
    }

    fn diff(&self, other: &Rc<dyn ElementExt>) -> DiffModifies {
        match (other.as_ref() as &dyn Any).downcast_ref::<CanvasElement>() {
            Some(other) if other.revision == self.revision => DiffModifies::empty(),
            Some(_) => DiffModifies::STYLE,
            None => DiffModifies::all(),
        }
    }

    fn layout(&'_ self) -> Cow<'_, LayoutData> {
        Cow::Borrowed(&self.layout)
    }

    fn render(&self, context: RenderContext) {
        let area = context.layout_node.visible_area();
        let scale = context.scale_factor as f32;
        let canvas = context.canvas;
        canvas.save();
        canvas.clip_rect(
            SkRect::new(area.min_x(), area.min_y(), area.max_x(), area.max_y()),
            None,
            Some(true),
        );
        canvas.translate((area.min_x(), area.min_y()));
        canvas.scale((scale, scale));
        (self.painter)(&mut CanvasContext {
            canvas,
            width: area.width() / scale,
            height: area.height() / scale,
            scale,
            fonts: context.font_collection,
        });
        canvas.restore();
    }
}

/// Something that draws itself every frame. The view keeps it in an `Rc<RefCell<_>>` and changes it directly.
pub trait Drawing: 'static {
    /// Draws one frame in points. `delta` is the time since the last one, at most 1/20 s (or the minimum interval, when
    /// longer), and 0 while paused.
    fn draw(&mut self, context: &mut CanvasContext, delta: f32);
}

const MAX_DELTA: f32 = 1.0 / 20.0;

/// Draws a [`Drawing`] every frame for as long as it is on screen and not paused.
pub struct AnimatedCanvas<D: Drawing> {
    drawing: Rc<RefCell<D>>,
    is_paused: bool,
    minimum_interval: Option<Duration>,
    key: DiffKey,
}

impl<D: Drawing> AnimatedCanvas<D> {
    pub fn new(drawing: Rc<RefCell<D>>) -> Self {
        Self {
            drawing,
            is_paused: false,
            minimum_interval: None,
            key: DiffKey::None,
        }
    }

    pub fn paused(mut self, is_paused: bool) -> Self {
        self.is_paused = is_paused;
        self
    }

    /// Draws no more often than every `interval`, and sleeps in between: enough for a small or slow drawing.
    pub fn minimum_interval(mut self, interval: Duration) -> Self {
        self.minimum_interval = Some(interval);
        self
    }
}

impl<D: Drawing> KeyExt for AnimatedCanvas<D> {
    fn key_mut(&mut self) -> &mut DiffKey {
        &mut self.key
    }
}

// Never equal: a view that renders again has changed its drawing, and a paused canvas shows it only by drawing.
impl<D: Drawing> PartialEq for AnimatedCanvas<D> {
    fn eq(&self, _: &Self) -> bool {
        false
    }
}

impl<D: Drawing> Component for AnimatedCanvas<D> {
    fn render(&self) -> impl IntoElement {
        use_animation_timeline(!self.is_paused && self.minimum_interval.is_none());
        let steps = use_state(|| 0u64);
        let _ = *steps.read();
        let due = use_hook(|| Rc::new(Cell::new(None::<Instant>)));
        let pace = self
            .minimum_interval
            .filter(|_| !self.is_paused)
            .map(|every| (every, Timers::get()));
        let longest = MAX_DELTA.max(self.minimum_interval.unwrap_or_default().as_secs_f32());
        let frame = use_hook(|| Rc::new(Cell::new(0u64)));
        let last = use_hook(|| Rc::new(Cell::new(None::<Instant>)));
        frame.set(frame.get() + 1);
        let (drawing, is_paused) = (self.drawing.clone(), self.is_paused);
        rect().expanded().child(Canvas::new(
            frame.get(),
            move |context: &mut CanvasContext| {
                let now = Instant::now();
                let delta = last
                    .replace(Some(now))
                    .filter(|_| !is_paused)
                    .map_or(0.0, |last| (now - last).as_secs_f32().min(longest));
                drawing.borrow_mut().draw(context, delta);
                // Set by the draw, so a hidden window stops; counted from the step before, so the display's refresh adds no delay.
                if let Some((every, timers)) = &pace
                    && due.get().is_none_or(|due| due <= now)
                {
                    let next = due
                        .get()
                        .map_or(now + *every, |due| (due + *every).max(now));
                    due.set(Some(next));
                    timers.after(next - now, move || {
                        let mut steps = steps;
                        if let Some(mut steps) = steps.try_write() {
                            *steps += 1;
                        }
                    });
                }
            },
        ))
    }

    forward_key!();
}

/// A drawing that lives as long as the view.
pub fn use_drawing<D: Drawing>(make: impl FnOnce() -> D) -> Rc<RefCell<D>> {
    use_hook(|| Rc::new(RefCell::new(make())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use freya_testing::TestingRunner;

    struct Counted(Rc<Cell<u32>>);

    impl Drawing for Counted {
        fn draw(&mut self, _: &mut CanvasContext, _: f32) {
            self.0.set(self.0.get() + 1);
        }
    }

    #[test]
    fn a_canvas_with_a_minimum_interval_waits_for_a_timer_that_only_a_draw_sets() {
        let draws = Rc::new(Cell::new(0));
        let every = Duration::from_millis(5);
        let (timers, queue) = Timers::for_tests();
        let counted = draws.clone();
        let (mut window, _) = TestingRunner::new(
            move || {
                let drawing = use_drawing(|| Counted(counted.clone()));
                AnimatedCanvas::new(drawing).minimum_interval(every)
            },
            torin::prelude::Size2D::new(20.0, 20.0),
            move |runner| {
                runner.provide_root_context(move || timers);
            },
            1.0,
        );
        window.sync_and_update();
        assert!(queue.borrow().is_empty());

        window.render();
        window.render();
        let (delay, step) = queue
            .borrow_mut()
            .pop()
            .expect("the timer of the next step");
        assert!(delay <= every && queue.borrow().is_empty());

        std::thread::sleep(every);
        window.run_in(|| step());
        window.sync_and_update();
        assert!(queue.borrow().is_empty());
        let before = draws.get();
        window.render();
        assert_eq!(draws.get(), before + 1);
        assert_eq!(queue.borrow().len(), 1);
    }
}
