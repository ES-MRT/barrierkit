use super::*;

#[test]
fn add_months_clamps_to_the_last_day_of_a_shorter_month() {
    assert_eq!(
        CivilDate::new(2024, 1, 31).add_months(1),
        CivilDate::new(2024, 2, 29)
    );
    assert_eq!(
        CivilDate::new(2023, 3, 31).add_months(-1),
        CivilDate::new(2023, 2, 28)
    );
    assert_eq!(
        CivilDate::new(2023, 12, 15).add_months(1),
        CivilDate::new(2024, 1, 15)
    );
    assert_eq!(
        CivilDate::new(2024, 1, 15).add_months(-13),
        CivilDate::new(2022, 12, 15)
    );
}

#[test]
fn weekday_from_monday_counts_monday_as_zero() {
    assert_eq!(CivilDate::new(1970, 1, 1).weekday_from_monday(), 3);
    assert_eq!(CivilDate::new(2000, 2, 29).weekday_from_monday(), 1);
    assert_eq!(CivilDate::new(2026, 12, 14).weekday_from_monday(), 0);
    assert_eq!(CivilDate::new(1969, 12, 28).weekday_from_monday(), 6);
}

#[test]
fn add_days_crosses_months_and_leap_days() {
    assert_eq!(
        CivilDate::new(2024, 2, 28).add_days(1),
        CivilDate::new(2024, 2, 29)
    );
    assert_eq!(
        CivilDate::new(2024, 3, 1).add_days(-1),
        CivilDate::new(2024, 2, 29)
    );
    assert_eq!(
        CivilDate::new(1970, 1, 1).add_days(-1),
        CivilDate::new(1969, 12, 31)
    );
}

#[test]
fn stepping_the_day_field_wraps_within_its_month() {
    let at = |day| CivilDateTime::new(CivilDate::new(2023, 2, day), 0, 0);
    assert_eq!(at(28).shifted(DatePart::Day, 1), at(1));
    assert_eq!(at(1).shifted(DatePart::Day, -1), at(28));
    assert_eq!(at(10).shifted(DatePart::Day, 1), at(11));
}

#[test]
fn a_typed_twelve_hour_keeps_its_period_and_the_period_moves_it_half_a_day() {
    let at = |hour| CivilDateTime::new(CivilDate::new(2026, 12, 24), hour, 10);
    assert_eq!(at(18).typed(DatePart::TwelveHour, 7), at(19));
    assert_eq!(at(18).typed(DatePart::TwelveHour, 12), at(12));
    assert_eq!(at(6).typed(DatePart::TwelveHour, 12), at(0));
    assert_eq!(at(18).shifted(DatePart::Period, 1), at(6));
    assert_eq!(at(0).shifted(DatePart::Period, -1), at(12));
    assert!(!typing_is_done(DatePart::TwelveHour, "1"));
    assert!(typing_is_done(DatePart::TwelveHour, "2"));
}

#[test]
fn a_letter_chooses_its_period_and_leaves_the_current_one() {
    let at = |hour| CivilDateTime::new(CivilDate::new(2026, 12, 24), hour, 10);
    let typed = |hour, letter| {
        typed_period(letter, ["AM", "PM"]).map(|period| at(hour).typed(DatePart::Period, period))
    };
    assert_eq!(typed(18, "p"), Some(at(18)));
    assert_eq!(typed(18, "A"), Some(at(6)));
    assert_eq!(typed(0, "p"), Some(at(12)));
    assert_eq!(typed(18, "x"), None);
    assert_eq!(typed_period("m", ["matin", "midi"]), None);
}
