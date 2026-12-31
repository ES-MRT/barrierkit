use freya_testing::TestingRunner;
use torin::prelude::Size2D;

use super::*;

thread_local!(static DATE: std::cell::Cell<Option<State<CivilDateTime>>> = const { std::cell::Cell::new(None) });

#[test]
fn the_keys_of_the_month_calendar_move_over_its_days_and_choose_one() {
    for disabled in [false, true] {
        let (mut window, ()) = TestingRunner::new(
            move || {
                let day = use_state(|| CivilDateTime::new(CivilDate::new(2026, 1, 31), 9, 30));
                DATE.set(Some(day));
                DatePicker::new("Date", day).graphical().disabled(disabled)
            },
            Size2D::new(300.0, 300.0),
            |_| {},
            1.0,
        );
        window.sync_and_update();
        let mut picked = |keys: &[NamedKey]| {
            for key in keys {
                window.press_key(Key::Named(*key));
                window.sync_and_update();
                window.sync_and_update();
            }
            window.press_key(Key::Named(NamedKey::Enter));
            window.sync_and_update();
            let day = DATE.get().expect("the date").peek().date;
            (day.year, day.month, day.day)
        };
        use NamedKey::*;
        let start = (2026, 1, 31);
        let at = |day| if disabled { start } else { day };
        assert_eq!(picked(&[Tab, ArrowRight]), at((2026, 2, 1)));
        assert_eq!(picked(&[ArrowUp, ArrowLeft]), at((2026, 1, 24)));
        assert_eq!(picked(&[PageDown, PageDown, PageUp]), at((2026, 2, 24)));
    }
}

#[test]
fn home_and_end_go_to_the_ends_of_the_week_and_shift_turns_years() {
    let day = CivilDate::new(2024, 2, 29);
    let to = |key, shift, monday| day_after(day, &Key::Named(key), shift, monday);
    let date = |year, month, day| Some(CivilDate::new(year, month, day));
    assert_eq!(to(NamedKey::Home, false, true), date(2024, 2, 26));
    assert_eq!(to(NamedKey::End, false, true), date(2024, 3, 3));
    assert_eq!(to(NamedKey::Home, false, false), date(2024, 2, 25));
    assert_eq!(to(NamedKey::End, false, false), date(2024, 3, 2));
    assert_eq!(to(NamedKey::PageDown, true, true), date(2025, 2, 28));
    assert_eq!(to(NamedKey::Tab, false, true), None);
}

#[test]
fn no_separator_ends_in_a_space_that_takes_no_room() {
    use DatePart::*;
    for after in [Day, Month, Year, Hour, TwelveHour, Minute, Period] {
        assert!(!separator(Day, after).ends_with(' '));
    }
}

#[test]
fn a_year_reaches_the_app_whole_or_when_the_typing_ends() {
    thread_local! {
        static YEARS: std::cell::RefCell<Vec<i32>> = const { std::cell::RefCell::new(Vec::new()) };
    }
    let app = || {
        let day = use_state(|| CivilDateTime::new(CivilDate::new(2026, 11, 6), 9, 30));
        use_side_effect(move || {
            YEARS.with_borrow_mut(|years| years.push(day.read().date.year));
        });
        DatePicker::new("Date", day)
    };
    let size = torin::prelude::Size2D::new(300.0, 60.0);
    let (mut window, ()) = freya_testing::TestingRunner::new(app, size, |_| {}, 1.0);
    window.sync_and_update();
    window.press_key(Key::Named(NamedKey::Tab));
    window.sync_and_update();
    let year = date_order().iter().position(|part| *part == DatePart::Year);
    for _ in 0..year.expect("a date has a year") {
        window.press_key(Key::Named(NamedKey::ArrowRight));
        window.sync_and_update();
    }
    for digit in ["1", "9", "9", "8"] {
        window.press_key(Key::Character(digit.into()));
        window.sync_and_update();
    }
    assert_eq!(YEARS.take(), [2026, 1998]);
    for key in [
        Key::Character("7".into()),
        Key::Character("5".into()),
        Key::Named(NamedKey::Enter),
    ] {
        window.press_key(key);
        window.sync_and_update();
    }
    assert_eq!(YEARS.take(), [75]);
}

#[test]
fn a_year_is_typed_whole_with_shift_as_a_french_layout_types_digits() {
    let app = || {
        let day = use_state(|| CivilDateTime::new(CivilDate::new(2026, 11, 6), 9, 30));
        DATE.set(Some(day));
        DatePicker::new("Date", day)
    };
    let (mut window, ()) = TestingRunner::new(app, Size2D::new(300.0, 60.0), |_| {}, 1.0);
    window.sync_and_update();
    window.press_key(Key::Named(NamedKey::Tab));
    window.sync_and_update();
    let year = date_order().iter().position(|part| *part == DatePart::Year);
    for _ in 0..year.expect("a date has a year") {
        window.press_key(Key::Named(NamedKey::ArrowRight));
        window.sync_and_update();
    }
    for digit in ["1", "9", "9", "8"] {
        window.press_key(Key::Named(NamedKey::Shift));
        window.press_key(Key::Character(digit.into()));
        window.sync_and_update();
    }
    assert_eq!(DATE.get().expect("the date").peek().date.year, 1998);
}

#[test]
fn the_field_is_as_high_as_the_stepper_of_its_size_and_four_points_from_it() {
    let sizes = [
        (ControlSize::Mini, (13.0, 16.0)),
        (ControlSize::Small, (17.0, 20.0)),
        (ControlSize::Regular, (20.0, 24.0)),
        (ControlSize::Large, (23.0, 28.0)),
        (ControlSize::ExtraLarge, (30.0, 36.0)),
    ];
    for (size, arrows) in sizes {
        let (mut window, ()) = freya_testing::TestingRunner::new(
            move || {
                let day = use_state(|| CivilDateTime::new(CivilDate::new(2026, 11, 6), 9, 30));
                DatePicker::new("Date", day).size(size)
            },
            torin::prelude::Size2D::new(300.0, 60.0),
            |_| {},
            1.0,
        );
        window.sync_and_update();
        let area = |role: AccessibilityRole, part: fn(Area) -> bool| {
            window
                .find(|node, element| {
                    let area = node.layout().area;
                    (element.accessibility().builder.role() == role && part(area)).then_some(area)
                })
                .expect("a part of the date picker")
        };
        let field = area(AccessibilityRole::DateInput, |_| true);
        let up = area(AccessibilityRole::Button, |area| area.width() > 0.0);
        assert_eq!(field.height(), arrows.1);
        assert_eq!(up.width(), arrows.0);
        assert_eq!(up.min_x() - field.max_x(), 4.0);
        assert_eq!(up.min_y(), field.min_y());
    }
}
