use std::cell::Cell;
use std::time::Duration;

use freya_core::elements::label::Label;
use freya_testing::TestingRunner;

use super::*;
use crate::elements::Text;

#[test]
fn a_subview_that_does_not_fit_starts_a_line() {
    let lines = |widths: &[f32]| -> Vec<usize> {
        let sizes: Vec<_> = widths
            .iter()
            .map(|width| Size2D::new(*width, 10.0))
            .collect();
        let flow = FlowLayout::new(5.0);
        flow.lines(&sizes, 100.0)
            .iter()
            .map(|line| line.len())
            .collect()
    };
    assert!(lines(&[]).is_empty());
    assert_eq!(lines(&[45.0, 50.0]), [2]);
    assert_eq!(lines(&[45.0, 51.0]), [1, 1]);
    assert_eq!(lines(&[200.0, 10.0, 10.0]), [1, 2]);
    assert_eq!(lines(&[10.0, 200.0, 10.0]), [1, 1, 1]);
}

#[test]
fn a_lower_subview_is_centred_in_its_line() {
    let sizes = [Size2D::new(40.0, 24.0), Size2D::new(20.0, 20.0)];
    let flow = FlowLayout::new(6.0);
    let wide = flow.place_subviews(Size2D::new(100.0, 0.0), &sizes);
    assert_eq!(wide.origins, [(0.0, 0.0), (46.0, 2.0)]);
    assert_eq!(wide.size, Size2D::new(66.0, 24.0));
    let narrow = flow.place_subviews(Size2D::new(50.0, 0.0), &sizes);
    assert_eq!(narrow.size, Size2D::new(40.0, 50.0));
}

thread_local!(static WORDS: Cell<Option<State<Vec<&'static str>>>> = const { Cell::new(None) });

#[test]
fn a_subview_leaves_in_place_and_the_next_takes_its_place() {
    let (mut window, _) = TestingRunner::new(
        || {
            let words = use_state(|| vec!["one", "two"]);
            WORDS.set(Some(words));
            let animation = Animation::Ease { duration_ms: 40 };
            AnimatedLayout::new(FlowLayout::new(4.0), animation).children(
                words
                    .read()
                    .iter()
                    .map(|word| rect().key(*word).child(Text::new(*word)))
                    .collect::<Vec<_>>(),
            )
        },
        Size2D::new(300.0, 200.0),
        |_| {},
        1.0,
    );
    let left = |window: &TestingRunner, word: &str| {
        window.find(|node, element| {
            let text = Label::try_downcast(element)?;
            (text.text == word).then(|| node.layout().area.min_x())
        })
    };
    let settle = |window: &mut TestingRunner| {
        window.poll_n(Duration::from_millis(5), 60);
        window.sync_and_update();
    };
    settle(&mut window);
    assert_eq!(left(&window, "one"), Some(0.0));
    assert!(left(&window, "two").is_some_and(|x| x > 4.0));
    let mut words = WORDS.get().expect("the words");
    window.run_in(|| words.set(vec!["two", "three"]));
    window.sync_and_update();
    assert_eq!(left(&window, "one"), Some(0.0));
    settle(&mut window);
    assert_eq!(left(&window, "one"), None);
    assert_eq!(left(&window, "two"), Some(0.0));
    assert!(left(&window, "three").is_some_and(|x| x > 4.0));
}
