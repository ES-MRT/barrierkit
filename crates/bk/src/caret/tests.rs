use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use freya_core::prelude::*;

use freya_engine::prelude::{ParagraphBuilder, ParagraphStyle, Rect as SkRect};

use super::{BLINK, Place, caret_left, use_caret_opacity};

#[test]
fn a_caret_that_stays_is_looked_for_once() {
    let paragraph = || {
        let style = ParagraphStyle::default();
        Rc::new(ParagraphBuilder::new(&style, crate::fonts::collection()).build())
    };
    let (first, second) = (paragraph(), paragraph());
    let (place, finds) = (Place::default(), Cell::new(0));
    for (paragraph, index, looked) in [
        (&first, 3, 1),
        (&first, 3, 1),
        (&first, 4, 2),
        (&second, 4, 3),
    ] {
        place.clone().or_find(paragraph, index, || {
            finds.set(finds.get() + 1);
            SkRect::new_empty()
        });
        assert_eq!(finds.get(), looked);
    }
}

#[test]
fn a_caret_blinks_at_a_position_and_stays_lit_without_one() {
    thread_local! {
        static DIMMEST: Cell<f32> = const { Cell::new(1.0) };
    }
    let dimmest = |position: Option<usize>| {
        DIMMEST.set(1.0);
        let caret = move || {
            DIMMEST.set(DIMMEST.get().min(use_caret_opacity(position)));
            rect()
        };
        let size = torin::prelude::Size2D::new(10.0, 10.0);
        let (mut window, ()) = freya_testing::TestingRunner::new(caret, size, |_| {}, 1.0);
        window.poll_n(Duration::from_millis(10), 80);
        DIMMEST.get()
    };
    assert_eq!(dimmest(Some(0)), 0.0);
    assert_eq!(dimmest(None), 1.0);
}

#[test]
fn a_caret_blinks_once_a_second_and_is_lit_most_of_it() {
    let lasting = |shown: fn(f32) -> bool| -> f32 {
        let steps = BLINK.iter().filter(|(_, opacity)| shown(*opacity));
        steps.map(|(lasts, _)| lasts).sum()
    };
    assert_eq!(lasting(|_| true), 1000.0);
    assert!(lasting(|opacity| opacity >= 0.5) > 600.0);
    assert_eq!(BLINK[0].1, 1.0);
}

#[test]
fn a_caret_is_centered_on_its_origin_and_whole_at_the_edges() {
    assert_eq!(caret_left(12.0, 4.0, (0.0, 100.0)), 10.0);
    assert_eq!(caret_left(0.0, 4.0, (0.0, 100.0)), 0.0);
    assert_eq!(caret_left(100.0, 4.0, (0.0, 100.0)), 96.0);
}
