use super::History;

#[test]
fn lists_and_jumps_through_the_pages() {
    let mut history = History::new("a");
    for page in ["b", "c", "d"] {
        history.push(page);
    }
    history.back();
    assert_eq!(history.back_list(), ["a", "b"]);
    assert_eq!(history.forward_list(), ["d"]);
    history.go(-2);
    assert_eq!(*history.current(), "a");
    history.go(-1);
    assert_eq!(*history.current(), "a");
    history.go(3);
    assert_eq!(*history.current(), "d");
    history.go(1);
    assert_eq!(*history.current(), "d");
}

#[test]
fn a_replaced_page_leaves_the_history_with_the_pages_ahead_of_it() {
    let mut history = History::new("a");
    for page in ["b", "c", "d"] {
        history.push(page);
    }
    history.back();
    history.replace("b");
    assert_eq!(*history.current(), "b");
    assert_eq!(history.back_list(), ["a"]);
    assert!(!history.can_go_forward());
    history.replace("e");
    assert_eq!(*history.current(), "e");
    assert_eq!(history.back_list(), ["a"]);
    history.back();
    history.replace("f");
    assert_eq!(*history.current(), "f");
    assert!(!history.can_go_back() && !history.can_go_forward());
}
