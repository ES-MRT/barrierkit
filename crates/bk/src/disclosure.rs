use freya_core::prelude::*;
use torin::prelude::{Direction, Size};

use crate::animation::pixel_aligned;

// A right chevron that turns to point down as `progress` goes from 0 to 1, and moves from `closed` to `open`.
pub(crate) fn turning_chevron(
    chevron: impl IntoElement,
    progress: f32,
    closed: (f32, f32),
    open: (f32, f32),
) -> Rect {
    let at = |from: f32, to: f32| from + (to - from) * progress;
    rect()
        .offset_x(at(closed.0, open.0))
        .offset_y(at(closed.1, open.1))
        .child(rect().rotate(90.0 * progress).child(chevron))
}

// The rows of a disclosure unrolling from under their header: `progress` 1 is the natural height, which `measured` keeps from the last layout.
pub(crate) fn drawer(
    progress: f32,
    mut measured: State<f32>,
    children: impl IntoIterator<Item = Element>,
) -> Rect {
    let height = *measured.read();
    let unrolled = pixel_aligned(progress * height);
    rect()
        .width(Size::fill())
        .height(if progress < 1.0 {
            Size::px(unrolled)
        } else {
            Size::auto()
        })
        .offset_y(unrolled - height)
        .maybe(progress < 1.0, |el| el.overflow(Overflow::Clip))
        .direction(Direction::Vertical)
        .child(
            rect()
                .width(Size::fill())
                .direction(Direction::Vertical)
                .on_sized(move |event: Event<SizedEventData>| {
                    measured.set_if_modified(event.data().area.size.height);
                })
                .children(children),
        )
}
