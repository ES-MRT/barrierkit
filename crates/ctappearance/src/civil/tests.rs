use super::*;

#[test]
fn every_day_of_eight_centuries_follows_the_last_and_comes_back() {
    assert_eq!((date(0), days(2000, 2, 29)), ((1970, 1, 1), 11_016));
    let first = days(1600, 1, 1);
    let last = days(2400, 1, 1);
    assert_eq!(last - first, 2 * 146_097);
    for day in first..last {
        let (year, month, of_month) = date(day);
        assert_eq!(days(year, month, of_month), day);
        assert!((1..=12).contains(&month) && (1..=31).contains(&of_month));
    }
}
