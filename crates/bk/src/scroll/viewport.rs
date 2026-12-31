use std::ops::Range;

use ctdesign::SCROLL_PHYSICS;
use freya_components::scrollviews::{ItemSize, ScrollController as Inner, VirtualItem};
use freya_core::prelude::*;
use torin::prelude::{Direction, Point2D, Size2D, Vector2D};

use super::{Elastic, ScrollController};
use crate::gesture::{Priority, attach};

const LINES_PER_PAGE: f32 = 5.0;

fn clamped(at: Point2D, content: Size2D, viewport: Size2D) -> Point2D {
    let along =
        |at: f32, content: f32, viewport: f32| at.clamp(-(content - viewport).max(0.0), 0.0);
    Point2D::new(
        along(at.x, content.width, viewport.width),
        along(at.y, content.height, viewport.height),
    )
}

fn shown(controller: Inner, content: Size2D, viewport: Size2D) -> Point2D {
    let target = clamped(controller.position(), content, viewport);
    clamped(controller.animated_position(target), content, viewport)
}

// The axis a key scrolls and how far; positive moves back towards the start.
fn key_step(key: &Key, page: Size2D, direction: Direction) -> Option<(Direction, f32)> {
    let Key::Named(key) = key else {
        return None;
    };
    let line = page / LINES_PER_PAGE;
    let screen = (page.height - SCROLL_PHYSICS.page_overlap).max(line.height);
    Some(match key {
        NamedKey::ArrowUp => (Direction::Vertical, line.height),
        NamedKey::ArrowDown => (Direction::Vertical, -line.height),
        NamedKey::PageUp => (Direction::Vertical, screen),
        NamedKey::PageDown => (Direction::Vertical, -screen),
        NamedKey::ArrowLeft => (Direction::Horizontal, line.width),
        NamedKey::ArrowRight => (Direction::Horizontal, -line.width),
        NamedKey::Home => (direction, f32::INFINITY),
        NamedKey::End => (direction, f32::NEG_INFINITY),
        _ => return None,
    })
}

// Freya's own scroll views also run a timer every 800 ms, for bars the kit does not show, and it wakes a window at rest.
fn use_frame(
    outer: ScrollController,
    elastic: &Elastic,
    direction: Direction,
    (content, viewport): (Size2D, Size2D),
    offset: Point2D,
) -> Rect {
    let controller = outer.inner;
    let at = shown(controller, content, viewport);
    let room = content - viewport;
    let wheel = elastic.wheel(outer, direction == Direction::Horizontal);
    let scroll_to = move |to: Point2D| {
        let (mut controller, to) = (controller, clamped(to, content, viewport));
        let (x, y) = (
            controller.scroll_to_x(to.x as i32),
            controller.scroll_to_y(to.y as i32),
        );
        x || y
    };
    rect()
        .direction(direction)
        .expanded()
        .offset_x(offset.x)
        .offset_y(offset.y)
        .overflow(Overflow::Clip)
        .a11y_id(use_a11y())
        .a11y_role(AccessibilityRole::ScrollView)
        .a11y_builder(move |node| {
            node.set_scroll_x((-at.x).into());
            node.set_scroll_x_min(0.0);
            node.set_scroll_x_max(room.width.max(0.0).into());
            node.set_scroll_y((-at.y).into());
            node.set_scroll_y_min(0.0);
            node.set_scroll_y_max(room.height.max(0.0).into());
        })
        .scrollable(true)
        .on_wheel(move |event: Event<WheelEventData>| {
            // Freya's own, which brings the focused view on screen.
            if event.source != WheelSource::Custom {
                return wheel(event);
            }
            let mut controller = controller;
            controller.stop();
            let moved = Point2D::new(event.delta_x as f32, event.delta_y as f32);
            if scroll_to(at + moved.to_vector()) {
                event.stop_propagation();
            }
        })
        .on_key_down(move |event: Event<KeyboardEventData>| {
            let Some((axis, step)) = key_step(&event.key, viewport, direction) else {
                return;
            };
            let (step, room) = match axis {
                Direction::Horizontal => (Vector2D::new(step, 0.0), room.width),
                Direction::Vertical => (Vector2D::new(0.0, step), room.height),
            };
            if room <= 0.0 {
                return;
            }
            let from = clamped(controller.position(), content, viewport);
            let mut controller = controller;
            controller.animate_from(at);
            scroll_to(from + step);
            event.stop_propagation();
        })
}

#[derive(PartialEq)]
pub(super) struct Viewport {
    pub(super) controller: ScrollController,
    pub(super) elastic: Elastic,
    pub(super) direction: Direction,
    pub(super) child: Element,
}

impl Component for Viewport {
    fn render(&self) -> impl IntoElement {
        let mut controller = self.controller.inner;
        let (content, viewport) = controller.bounds.read().unwrap_or_default();
        let offset = shown(controller, content, viewport);
        let frame = (content, viewport);
        use_frame(
            self.controller,
            &self.elastic,
            self.direction,
            frame,
            offset,
        )
        .on_sized(move |event: Event<SizedEventData>| {
            controller.apply_layout(event.inner_sizes, event.area.size);
        })
        .child(self.child.clone())
    }
}

pub(crate) struct VirtualRows<D, B> {
    pub(crate) controller: ScrollController,
    pub(crate) elastic: Elastic,
    pub(crate) data: D,
    pub(crate) build: B,
    pub(crate) length: usize,
    pub(crate) item_size: ItemSize,
    // The rows' whole height, for a view of rows of several heights that knows it.
    pub(crate) height: Option<f32>,
    // Rows built past each edge of the view.
    pub(crate) overscan: usize,
}

impl<D: PartialEq, B> PartialEq for VirtualRows<D, B> {
    fn eq(&self, other: &Self) -> bool {
        self.data == other.data
            && self.item_size == other.item_size
            && self.height == other.height
            && self.length == other.length
            && self.overscan == other.overscan
            && self.controller.inner == other.controller.inner
    }
}

impl<D, B> VirtualRows<D, B> {
    fn row_height(&self, index: usize) -> f32 {
        match &self.item_size {
            ItemSize::Fixed(size) => *size,
            ItemSize::Dynamic(size) => size.call(index),
        }
    }
}

impl<D: PartialEq + 'static, B: Fn(VirtualItem, &D) -> Element + 'static> Component
    for VirtualRows<D, B>
{
    fn render(&self) -> impl IntoElement {
        let mut controller = self.controller.inner;
        let (length, item_size, known) = (self.length, self.item_size.clone(), self.height);
        let (laid_out, viewport) = controller.bounds.read().unwrap_or_default();
        let height = move |viewport: Size2D| {
            known.unwrap_or_else(|| {
                total_height(&item_size, viewport.height, controller.position().y, length)
            })
        };
        let content = Size2D::new(laid_out.width, height(viewport));
        let at = shown(controller, content, viewport);
        let (visible, top) = visible_rows(&self.item_size, viewport.height, -at.y, length);
        let first = visible.start.saturating_sub(self.overscan);
        let top = top
            - (first..visible.start)
                .map(|index| self.row_height(index))
                .sum::<f32>();
        use_frame(
            self.controller,
            &self.elastic,
            Direction::Vertical,
            (content, viewport),
            Point2D::new(at.x, top),
        )
        .with(|el| {
            let pan = self.elastic.pan(self.controller, false);
            attach(el, pan, Priority::Normal, true)
        })
        .on_sized(move |event: Event<SizedEventData>| {
            let content = Size2D::new(event.inner_sizes.width, height(event.area.size));
            controller.apply_layout(content, event.area.size);
        })
        .children(
            (first..(visible.end + self.overscan).min(length)).map(|index| {
                let size = self.row_height(index);
                (self.build)(VirtualItem { index, size }, &self.data)
            }),
        )
    }
}

fn visible_rows(
    item_size: &ItemSize,
    viewport: f32,
    scrolled: f32,
    length: usize,
) -> (Range<usize>, f32) {
    match item_size {
        ItemSize::Fixed(size) if *size <= 0.0 => (0..0, 0.0),
        ItemSize::Fixed(size) => {
            let first = (scrolled / size).floor();
            let end = (scrolled / size + viewport / size + 1.0) as usize;
            (
                (first as usize).min(length)..end.min(length),
                first * size - scrolled,
            )
        }
        ItemSize::Dynamic(size) => {
            let (mut start, mut top) = (0, 0.0);
            while start < length {
                let height = size.call(start);
                if top + height > scrolled {
                    break;
                }
                top += height;
                start += 1;
            }
            let (mut end, mut bottom) = (start, top);
            while end < length && bottom < scrolled + viewport {
                bottom += size.call(end);
                end += 1;
            }
            (start..end, top - scrolled)
        }
    }
}

// Rows of several heights are measured down to the bottom of the view; their mean stands for the rest.
fn total_height(item_size: &ItemSize, viewport: f32, position: f32, length: usize) -> f32 {
    match item_size {
        ItemSize::Fixed(size) => size * length as f32,
        ItemSize::Dynamic(_) if length == 0 => 0.0,
        ItemSize::Dynamic(size) => {
            let bottom = (-position).max(0.0) + viewport;
            let (mut measured, mut count) = (size.call(0), 1);
            while count < length && measured < bottom {
                measured += size.call(count);
                count += 1;
            }
            measured / count as f32 * length as f32
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_of_one_height_and_of_several_agree_on_what_shows() {
        let fixed = ItemSize::from(20.0);
        let several = ItemSize::from(|_: usize| 20.0);
        for scrolled in [0.0, 10.0, 25.0, 1950.0] {
            let (rows, top) = visible_rows(&fixed, 50.0, scrolled, 100);
            let (same, same_top) = visible_rows(&several, 50.0, scrolled, 100);
            assert_eq!((rows.start, top), (same.start, same_top));
            assert!(rows.end >= same.end && rows.end <= same.end + 1);
        }
        assert_eq!(visible_rows(&fixed, 50.0, 25.0, 100), (1..4, -5.0));
        assert_eq!(visible_rows(&fixed, 50.0, 25.0, 2).0, 1..2);
        assert_eq!(total_height(&fixed, 50.0, 0.0, 100), 2000.0);
        assert_eq!(total_height(&several, 50.0, -30.0, 100), 2000.0);
    }

    #[test]
    fn arrows_move_a_fifth_of_the_view_page_keys_a_view_and_home_and_end_to_its_ends() {
        let page = Size2D::new(100.0, 200.0);
        let step = |key, direction| key_step(&Key::Named(key), page, direction);
        let (vertical, horizontal) = (Direction::Vertical, Direction::Horizontal);
        assert_eq!(step(NamedKey::ArrowDown, vertical), Some((vertical, -40.0)));
        assert_eq!(
            step(NamedKey::ArrowRight, vertical),
            Some((horizontal, -20.0))
        );
        assert_eq!(step(NamedKey::PageUp, vertical), Some((vertical, 190.0)));
        assert_eq!(step(NamedKey::Enter, vertical), None);
        let (axis, end) = step(NamedKey::End, horizontal).unwrap();
        assert_eq!(axis, horizontal);
        let at = Point2D::new(-30.0 + end, -80.0);
        let end = clamped(at, Size2D::new(400.0, 400.0), page);
        assert_eq!(end, Point2D::new(-300.0, -80.0));
    }
}
