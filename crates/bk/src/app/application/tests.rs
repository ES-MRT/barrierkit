use super::*;

#[test]
fn the_window_used_last_takes_the_requests() {
    let (ping, _source) = crate::platform::calloop::ping::make_ping().unwrap();
    let [first, second, closed] = [(); 3].map(|()| WakeHandle::from_ping(ping.clone()));
    let mut pending = Requests::default();
    for wake in [&first, &closed, &second, &first] {
        pending.bring_front(wake);
    }
    closed.invalidate();
    pending.bring_front(&second);
    assert_eq!(pending.listeners.len(), 2);
    assert!(pending.listeners[1].is(&second));
}

#[test]
fn the_first_window_takes_one_thing_to_open_and_leaves_the_rest() {
    let instance = Instance {
        requests: Arc::new(Mutex::new(Requests {
            uris: vec!["https://a".into(), "file:///b".into(), "file:///c".into()],
            ..Requests::default()
        })),
        service: true,
    };
    let file = |url| match url {
        OpenedUrl::File(path) => Some(path),
        OpenedUrl::Other(_) => None,
    };
    assert_eq!(instance.take_open(file), Some(PathBuf::from("/b")));
    assert_eq!(
        instance.requests.lock().unwrap().uris,
        ["https://a", "file:///c"]
    );
}

#[test]
fn arguments_are_files_unless_options_and_paths_become_file_uris() {
    let args = [
        "--gapplication-service",
        "-v",
        "Downloads/./a b",
        "/tmp/x",
        "https://example.org/a",
        "mailto:ana@example.org",
        "1:2",
    ];
    let (uris, service) = arguments(args.into_iter().map(OsString::from), Path::new("/home/ana"));
    assert!(service);
    assert_eq!(
        uris,
        [
            "file:///home/ana/Downloads/a%20b",
            "file:///tmp/x",
            "https://example.org/a",
            "mailto:ana@example.org",
            "file:///home/ana/1:2",
        ]
    );
    assert!(!arguments(std::iter::empty(), Path::new("/")).1);
}
