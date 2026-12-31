use std::time::Duration;

use freya_testing::TestingRunner;

use super::*;

#[test]
fn a_picture_that_cannot_be_read_leaves_the_initials() {
    let broken = || Avatar::named("Ada Berg").picture(Bytes::from_static(b"not a picture"));
    let (mut test, ()) = TestingRunner::new(broken, (100.0, 100.0).into(), |_| {}, 1.0);
    let letters = |test: &TestingRunner| {
        test.find(|_, element| Label::try_downcast(element).map(|label| label.text))
    };
    test.sync_and_update();
    assert_eq!(letters(&test).as_deref(), Some("AB"));
    test.poll_n(Duration::from_millis(5), 40);
    assert_eq!(letters(&test).as_deref(), Some("AB"));
}

#[test]
fn initials_come_from_the_first_and_the_last_word() {
    assert_eq!(initials("Ada Maria  Berg "), "AB");
    assert_eq!(initials("élan"), "É");
    assert_eq!(initials("  "), "");
}

#[test]
fn a_badge_is_a_little_wider_than_tall_and_hugs_its_text() {
    let size = |content: &'static str| {
        let (mut window, ()) = TestingRunner::new(
            move || rect().child(Badge::new(content)),
            (100.0, 100.0).into(),
            |_| {},
            1.0,
        );
        window.sync_and_update();
        window.find(|node, _| {
            let area = node.layout().area;
            (area.height() == 17.0).then_some(area.width())
        })
    };
    assert_eq!(size("1"), Some(18.0));
    assert!(size("128").is_some_and(|width| (24.0..28.0).contains(&width)));
}
