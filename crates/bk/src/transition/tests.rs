use std::time::Duration;

use freya_testing::TestingRunner;

use super::*;
use crate::animation::with_animation;

#[test]
fn a_drawn_value_leaves_while_the_next_one_comes() {
    type Seen = Rc<RefCell<Vec<Vec<(char, f32)>>>>;
    let seen = Seen::default();
    let shown = seen.clone();
    let (mut runner, mut letter) = TestingRunner::new(
        move || {
            let letter = use_consume::<State<char>>();
            let values = use_content_transition(Some(*letter.read()));
            shown.borrow_mut().push(values);
            rect()
        },
        (100.0, 100.0).into(),
        |runner| runner.provide_root_context(|| State::create('a')),
        1.0,
    );
    runner.sync_and_update();
    letter.set('b');
    runner.sync_and_update();
    assert_eq!(seen.borrow().last(), Some(&vec![('b', 1.0)]));
    seen.borrow_mut().clear();
    let linear = Animation::Custom {
        duration_ms: 400,
        curve: |time| time,
    };
    with_animation(linear, || letter.set('c'));
    runner.poll_n(Duration::from_millis(5), 100);
    let halfway = |values: &Vec<(char, f32)>| match values[..] {
        [('b', leaving), ('c', coming)] => coming > 0.0 && (leaving + coming - 1.0).abs() < 1e-6,
        _ => false,
    };
    assert!(seen.borrow().iter().any(halfway));
    assert_eq!(seen.borrow().last(), Some(&vec![('c', 1.0)]));
}
