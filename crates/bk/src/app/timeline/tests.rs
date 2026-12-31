use super::*;

#[test]
fn a_late_tick_shortens_the_next_wait() {
    let every = Duration::from_millis(30);
    assert_eq!(until_next(Duration::ZERO, every), every);
    assert_eq!(
        until_next(Duration::from_millis(41), every),
        Duration::from_millis(19)
    );
}
