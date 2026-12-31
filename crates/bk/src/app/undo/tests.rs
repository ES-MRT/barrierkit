use super::*;

#[test]
fn the_stack_keeps_only_the_last_hundred_records() {
    let mut stack = UndoStack::default();
    for step in 0..150 {
        stack.record(step);
    }
    let mut value = 150;
    let mut undone = 0;
    while let Some(previous) = stack.undo(value) {
        value = previous;
        undone += 1;
    }
    assert_eq!((value, undone), (50, 100));
    stack.record(0);
    assert!(stack.redo.is_empty());
    assert_eq!(stack.undo(1), Some(0));
}
