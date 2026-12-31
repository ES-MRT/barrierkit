use super::*;

#[test]
fn the_bar_is_nine_tenths_down_at_100_ms_as_on_macos() {
    let Animation::Spring {
        duration_ms,
        bounce,
    } = reveal()
    else {
        panic!("the bar's animation is a spring");
    };
    let down =
        super::super::unit_spring(duration_ms, bounce).value(std::time::Duration::from_millis(100));
    assert!((0.88..0.92).contains(&down), "{down}");
}
