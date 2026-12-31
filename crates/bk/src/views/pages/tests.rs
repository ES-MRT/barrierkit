use super::*;

#[test]
fn a_swipe_turns_one_page_unless_long_swipes_are_on() {
    assert_eq!(landing(0.0, 0.4, 2.0, false), 0);
    assert_eq!(landing(0.0, 0.6, 2.0, false), 1);
    assert_eq!(landing(0.0, 2.2, 2.0, false), 1);
    assert_eq!(landing(0.0, 2.2, 2.0, true), 2);
    assert_eq!(landing(2.0, -5.0, 2.0, true), 0);
    assert_eq!(landing(2.0, 1.0, 2.0, false), 2);
}
