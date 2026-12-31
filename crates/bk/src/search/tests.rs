use super::*;

fn item(path: &str, size: u64) -> MetadataItem {
    MetadataItem {
        path: PathBuf::from(path),
        kind: Kind::File,
        size,
        modified: None,
    }
}

#[test]
fn updates_add_change_and_remove_results_by_path() {
    let mut results = Vec::new();
    apply(
        &mut results,
        Update::Added(vec![item("/a", 1), item("/b", 2)]),
    );
    apply(
        &mut results,
        Update::Changed(vec![item("/b", 5), item("/z", 9)]),
    );
    apply(&mut results, Update::Removed(vec![PathBuf::from("/a")]));
    apply(&mut results, Update::Gathered { complete: true });
    assert_eq!(results, [item("/b", 5)]);
}

#[test]
fn a_closed_listener_never_calls_back_again() {
    let calls = Arc::new(Mutex::new(0));
    let counted = calls.clone();
    let listener = Listener::new(move |_| *lock(&counted) += 1);
    assert!(listener.deliver(Update::Gathered { complete: true }));
    listener.close();
    assert!(!listener.deliver(Update::Gathered { complete: true }));
    assert_eq!(*lock(&calls), 1);
}
