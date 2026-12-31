use std::os::unix::fs::PermissionsExt;
use std::sync::mpsc;
use std::time::Duration;

use super::*;

fn request(uri: &str) -> Request {
    Request {
        uri: uri.to_owned(),
        mime: String::new(),
    }
}

type Made = Arc<Mutex<Vec<String>>>;

// One worker held on its first job, so the order of the rest shows.
fn held_queue() -> (Queue, mpsc::Sender<()>, mpsc::Receiver<Event>, Made) {
    let (release, held) = mpsc::channel::<()>();
    let held = Mutex::new(held);
    let (sender, events) = mpsc::channel();
    let made = Arc::new(Mutex::new(Vec::new()));
    let log = made.clone();
    let queue = Queue::new(
        1,
        move |uri, _, pixels| {
            let _ = held.lock().unwrap().recv_timeout(Duration::from_secs(5));
            log.lock().unwrap().push(uri.to_owned());
            match uri {
                "file:///bad" => Err(Failure::Failed),
                _ => Ok(PathBuf::from(format!("{uri}@{pixels}"))),
            }
        },
        move |event| {
            let _ = sender.send(event);
        },
    );
    (queue, release, events, made)
}

#[test]
fn thumbnails_and_files_nobody_may_read_leave_no_trace_in_the_cache() {
    let home = std::env::temp_dir().join(format!("bk-generator-{}", std::process::id()));
    let generator = Generator {
        program: PathBuf::new(),
        cache: home.join("cache"),
        mime: Database::load(&[]),
        thumbnailers: Vec::new(),
        own: Box::new(|_, _, _| Some(Some(cache::failure("", "")))),
    };
    let thumbnail = home.join("cache/thumbnails/normal/a.png");
    let locked = home.join("locked.png");
    fs::create_dir_all(thumbnail.parent().unwrap()).unwrap();
    fs::write(&thumbnail, b"").unwrap();
    fs::write(&locked, b"").unwrap();
    let make = |file: &Path| generator.make(&ctappearance::file_uri(file), "image/png", 128);
    assert!(make(&locked).is_ok());
    assert_eq!(make(&thumbnail), Err(Failure::Unsupported));
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o0)).unwrap();
    // Root reads any file.
    if fs::File::open(&locked).is_err() {
        assert_eq!(make(&locked), Err(Failure::NotSaved));
    }
    assert!(!home.join("cache/thumbnails/fail").exists());
    fs::remove_dir_all(home).unwrap();
}

#[test]
fn visible_requests_go_first_and_a_uri_runs_once_per_size() {
    let (queue, release, events, made) = held_queue();
    let first = queue.push(&[request("file:///first")], 128, Priority::Background);
    assert_eq!(events.recv().unwrap(), Event::Started(first));
    let background = queue.push(
        &[
            request("file:///a"),
            request("file:///b"),
            request("file:///a"),
        ],
        100,
        Priority::Background,
    );
    let visible = queue.push(
        &[request("file:///b"), request("file:///bad")],
        128,
        Priority::Visible,
    );
    for _ in 0..4 {
        release.send(()).unwrap();
    }
    let events: Vec<Event> = events.iter().take(10).collect();
    assert_eq!(
        *made.lock().unwrap(),
        ["file:///first", "file:///b", "file:///bad", "file:///a"]
    );
    assert!(events.contains(&Event::Ready(
        background,
        "file:///b".into(),
        "file:///b@128".into()
    )));
    assert!(events.contains(&Event::Ready(
        visible,
        "file:///b".into(),
        "file:///b@128".into()
    )));
    assert!(events.contains(&Event::Failed(
        visible,
        "file:///bad".into(),
        Failure::Failed
    )));
    let finished: Vec<&Event> = events
        .iter()
        .filter(|event| matches!(event, Event::Finished(_)))
        .collect();
    assert_eq!(
        finished,
        [
            &Event::Finished(first),
            &Event::Finished(visible),
            &Event::Finished(background)
        ]
    );
}
