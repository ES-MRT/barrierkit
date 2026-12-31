use super::*;

#[test]
fn appended_tab_goes_last_and_is_shown_whichever_was_shown() {
    let mut group = TabGroup::new('a');
    group.append('b');
    group.select(&'a');
    group.append('c');
    assert_eq!(group.tabs(), ['a', 'b', 'c']);
    assert_eq!(*group.selected(), 'c');
}

#[test]
fn next_and_previous_wrap_around() {
    let mut group = TabGroup::new('a');
    group.append('b');
    group.append('c');
    assert_eq!(*group.next(), 'a');
    assert_eq!(*group.previous(), 'b');
    group.select(&'a');
    assert_eq!(*group.previous(), 'c');
}

#[test]
fn removing_the_shown_tab_shows_its_right_neighbor_or_the_left_one_at_the_end() {
    let mut group = TabGroup::new('a');
    group.append('b');
    group.append('c');
    group.select(&'b');
    assert!(group.remove(&'b'));
    assert_eq!(*group.selected(), 'c');
    assert!(group.remove(&'c'));
    assert_eq!(*group.selected(), 'a');
}

#[test]
fn removing_a_tab_before_the_shown_one_keeps_it_shown() {
    let mut group = TabGroup::new('a');
    group.append('b');
    group.append('c');
    assert!(group.remove(&'a'));
    assert_eq!(*group.selected(), 'c');
    assert_eq!(group.tabs(), ['b', 'c']);
}

#[test]
fn the_last_tab_and_unknown_tabs_are_not_removed() {
    let mut group = TabGroup::new('a');
    assert!(!group.remove(&'a'));
    assert!(!group.remove(&'z'));
    assert_eq!(group.tabs(), ['a']);
}
