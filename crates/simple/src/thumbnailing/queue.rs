//! Thumbnails made in the background as `ThumbnailsAgent` makes them: what is on screen first, one job per URI and
//! size, a few sandboxed runs at a time, and the freedesktop cache written and checked
//! (docs/barrierkit/15-backdrops-and-media.md#thumbnails).

use std::collections::{HashMap, VecDeque};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

use ctappearance::{file_path, xdg};

use crate::mime::{self, Database};
use crate::thumbnailing::sandbox::{self, Kind};
use crate::thumbnailing::thumbnailer::{self, Thumbnailer};
use crate::thumbnailing::{cache, image};

pub type Handle = u32;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Priority {
    Visible,
    Background,
}

/// Why a URI got no thumbnail: no renderer reads it, its renderer failed (recorded in `fail/`), or the cache
/// refused the write.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Failure {
    Unsupported,
    Failed,
    NotSaved,
}

/// What the queue tells its caller, from a worker thread. Each URI of a handle gets `Ready` or `Failed`, then the
/// handle gets `Finished`.
#[derive(Debug, PartialEq)]
pub enum Event {
    Started(Handle),
    Ready(Handle, String, PathBuf),
    Failed(Handle, String, Failure),
    Finished(Handle),
}

/// A file to thumbnail: its URI and MIME type, or an empty type to read it from the file.
pub struct Request {
    pub uri: String,
    pub mime: String,
}

type Key = (String, u32);
type Make = dyn Fn(&str, &str, u32) -> Result<PathBuf, Failure> + Send + Sync;
type Events = dyn Fn(Event) + Send + Sync;
type Render = dyn Fn(&Path, &str, u32) -> Option<Option<Vec<u8>>> + Send + Sync;

struct Job {
    mime: String,
    handles: Vec<Handle>,
    running: bool,
}

#[derive(Default)]
struct State {
    visible: VecDeque<Key>,
    background: VecDeque<Key>,
    jobs: HashMap<Key, Job>,
    // Each handle's URIs still to answer, and whether it was told it started.
    waiting: HashMap<Handle, (usize, bool)>,
    last: Handle,
    stopped: bool,
}

#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    wake: Condvar,
}

/// The queue and its worker threads; dropping it lets each worker end after its current run.
pub struct Queue {
    shared: Arc<Shared>,
    events: Arc<Events>,
}

impl Queue {
    /// Starts `workers` threads, so at most that many sandboxed runs at once, each calling `make(uri, mime, pixels)`
    /// ([`Generator::make`]) and sending its outcome to `events`.
    pub fn new(
        workers: usize,
        make: impl Fn(&str, &str, u32) -> Result<PathBuf, Failure> + Send + Sync + 'static,
        events: impl Fn(Event) + Send + Sync + 'static,
    ) -> Self {
        let shared = Arc::new(Shared::default());
        let make: Arc<Make> = Arc::new(make);
        let events: Arc<Events> = Arc::new(events);
        for _ in 0..workers.max(1) {
            let (shared, make, events) = (shared.clone(), make.clone(), events.clone());
            // bwrap runs with --die-with-parent, which follows the thread that spawns it: a worker lives as long as the queue.
            std::thread::spawn(move || work(&shared, &*make, &*events));
        }
        Self { shared, events }
    }

    /// Queues `requests` at the flavor that covers `pixels`. A URI already queued at that size joins its job, and
    /// moves ahead for a `Visible` request.
    pub fn push(&self, requests: &[Request], pixels: u32, priority: Priority) -> Handle {
        let pixels = cache::flavor(pixels).1;
        let mut state = lock(&self.shared);
        state.last = state.last.wrapping_add(1).max(1);
        let handle = state.last;
        let State {
            visible,
            background,
            jobs,
            waiting,
            ..
        } = &mut *state;
        let mut count = 0;
        for request in requests {
            let key = (request.uri.clone(), pixels);
            match jobs.get_mut(&key) {
                Some(job) if job.handles.contains(&handle) => continue,
                Some(job) => {
                    job.handles.push(handle);
                    if let (Priority::Visible, Some(at)) = (
                        priority,
                        background.iter().position(|queued| *queued == key),
                    ) {
                        background.remove(at);
                        visible.push_back(key);
                    }
                }
                None => {
                    jobs.insert(
                        key.clone(),
                        Job {
                            mime: request.mime.clone(),
                            handles: vec![handle],
                            running: false,
                        },
                    );
                    match priority {
                        Priority::Visible => visible.push_back(key),
                        Priority::Background => background.push_back(key),
                    }
                }
            }
            count += 1;
        }
        if count == 0 {
            drop(state);
            (self.events)(Event::Finished(handle));
            return handle;
        }
        waiting.insert(handle, (count, false));
        drop(state);
        self.shared.wake.notify_all();
        handle
    }

    /// Forgets `handle`: its jobs no other handle waits for leave the queue, and it gets no more events. A run
    /// already going ends into the cache.
    pub fn dequeue(&self, handle: Handle) {
        let mut state = lock(&self.shared);
        let State {
            visible,
            background,
            jobs,
            waiting,
            ..
        } = &mut *state;
        waiting.remove(&handle);
        jobs.retain(|_, job| {
            job.handles.retain(|waiter| *waiter != handle);
            job.running || !job.handles.is_empty()
        });
        visible.retain(|key| jobs.contains_key(key));
        background.retain(|key| jobs.contains_key(key));
    }
}

impl Drop for Queue {
    fn drop(&mut self) {
        lock(&self.shared).stopped = true;
        self.shared.wake.notify_all();
    }
}

fn lock(shared: &Shared) -> MutexGuard<'_, State> {
    shared.state.lock().unwrap_or_else(PoisonError::into_inner)
}

fn work(shared: &Shared, make: &Make, events: &Events) {
    while let Some((key, mime, started)) = next(shared) {
        started
            .into_iter()
            .for_each(|handle| events(Event::Started(handle)));
        let made = make(&key.0, &mime, key.1);
        let mut answers = Vec::new();
        let mut state = lock(shared);
        let State { jobs, waiting, .. } = &mut *state;
        for handle in jobs.remove(&key).map(|job| job.handles).unwrap_or_default() {
            let Some(left) = waiting.get_mut(&handle) else {
                continue;
            };
            answers.push(match &made {
                Ok(path) => Event::Ready(handle, key.0.clone(), path.clone()),
                Err(failure) => Event::Failed(handle, key.0.clone(), *failure),
            });
            left.0 -= 1;
            if left.0 == 0 {
                waiting.remove(&handle);
                answers.push(Event::Finished(handle));
            }
        }
        drop(state);
        answers.into_iter().for_each(events);
    }
}

// The next job, visible ones first, with the handles to tell it started; None once the queue drops.
fn next(shared: &Shared) -> Option<(Key, String, Vec<Handle>)> {
    let mut state = lock(shared);
    loop {
        if state.stopped {
            return None;
        }
        let queued = state
            .visible
            .pop_front()
            .or_else(|| state.background.pop_front());
        let Some(key) = queued else {
            state = shared
                .wake
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner);
            continue;
        };
        let State { jobs, waiting, .. } = &mut *state;
        let Some(job) = jobs.get_mut(&key) else {
            continue;
        };
        job.running = true;
        let started = job
            .handles
            .iter()
            .filter(|handle| {
                waiting
                    .get_mut(handle)
                    .is_some_and(|(_, told)| !std::mem::replace(told, true))
            })
            .copied()
            .collect();
        return Some((key, job.mime.clone(), started));
    }
}

/// What makes one thumbnail: the cache, the MIME database and the installed `.thumbnailer` entries.
pub struct Generator {
    program: PathBuf,
    cache: PathBuf,
    mime: Database,
    thumbnailers: Vec<Thumbnailer>,
    own: Box<Render>,
}

impl Generator {
    /// `program` renders the built-in types, PDF, the pictures Skia reads, SVG and text: it hands `RENDER_PDF`'s and
    /// `RENDER`'s arguments to `sandbox::render_pdf` and `sandbox::render`, as `bk-thumbnailer` does. None without a
    /// cache dir.
    pub fn new(program: PathBuf) -> Option<Self> {
        Some(Self {
            program,
            cache: xdg::cache_home()?,
            mime: Database::load(&mime::dirs()),
            thumbnailers: thumbnailer::installed(),
            own: Box::new(|_, _, _| None),
        })
    }

    /// Asks `render(file, mime, pixels)` for a PNG before the built-in types: None leaves the file to them, and
    /// Some(None) is a failure to record.
    pub fn with_renderer(
        mut self,
        render: impl Fn(&Path, &str, u32) -> Option<Option<Vec<u8>>> + Send + Sync + 'static,
    ) -> Self {
        self.own = Box::new(render);
        self
    }

    /// The MIME types it makes thumbnails of.
    pub fn supported(&self) -> Vec<String> {
        let mut types: Vec<String> = ["application/pdf", "image/svg+xml", "text/plain"]
            .into_iter()
            .chain(image::TYPES)
            .map(str::to_owned)
            .chain(
                self.thumbnailers
                    .iter()
                    .flat_map(|entry| entry.mime_types.clone()),
            )
            .collect();
        types.sort();
        types.dedup();
        types
    }

    /// The cached thumbnail of the local file `uri` at the flavor that covers `pixels`, made now if the cache has
    /// none current. A renderer that fails records it in `fail/`, which stops the next try until the file changes;
    /// without a working sandbox nothing is recorded, since the cache is shared with other apps.
    pub fn make(&self, uri: &str, mime: &str, pixels: u32) -> Result<PathBuf, Failure> {
        let file = file_path(uri).ok_or(Failure::Unsupported)?;
        let mtime = cache::mtime(&file).ok_or(Failure::Unsupported)?;
        if let Some(found) = cache::current(&self.cache, uri, &mtime, pixels) {
            return Ok(found);
        }
        if cache::failed(&self.cache, uri, &mtime) {
            return Err(Failure::Failed);
        }
        let mime = match mime {
            "" => self.mime.of_path(&file),
            mime => mime.to_owned(),
        };
        let rendered = self
            .render(&file, &mime, cache::flavor(pixels).1)
            .ok_or(Failure::Unsupported)?;
        let written = rendered
            .ok_or(io::ErrorKind::InvalidData.into())
            .and_then(|png| cache::write(&self.cache, uri, &mtime, pixels, &png));
        match written {
            Ok(path) => Ok(path),
            Err(error) if error.kind() == io::ErrorKind::InvalidData => {
                if sandbox::available() {
                    let _ = cache::write_failure(&self.cache, uri, &mtime);
                }
                Err(Failure::Failed)
            }
            Err(_) => Err(Failure::NotSaved),
        }
    }

    // None when nothing reads `mime`, Some(None) when its renderer fails. Text comes last, so an entry for a kind
    // of text (a script, a subtitle) wins over its first lines.
    fn render(&self, file: &Path, mime: &str, pixels: u32) -> Option<Option<Vec<u8>>> {
        if let Some(own) = (self.own)(file, mime, pixels) {
            return Some(own);
        }
        let drawn = |kind| Some(sandbox::render_file(&self.program, file, kind, pixels));
        if self.mime.is_a(mime, "application/pdf") {
            return Some(
                sandbox::render_pdf_page(&self.program, file, 0, pixels).map(|(png, _)| png),
            );
        }
        if image::TYPES
            .iter()
            .any(|picture| self.mime.is_a(mime, picture))
        {
            return drawn(Kind::Picture);
        }
        if self.mime.is_a(mime, "image/svg+xml") {
            return drawn(Kind::Svg);
        }
        if let Some(entry) = thumbnailer::find(&self.thumbnailers, &self.mime, mime) {
            return Some(entry.run(file, pixels));
        }
        self.mime
            .is_a(mime, "text/plain")
            .then(|| drawn(Kind::Text))
            .flatten()
    }
}

#[cfg(test)]
mod tests {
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

    #[test]
    fn a_dequeued_handle_drops_its_jobs_and_hears_nothing() {
        let (queue, release, events, made) = held_queue();
        let first = queue.push(&[request("file:///first")], 128, Priority::Visible);
        assert_eq!(events.recv().unwrap(), Event::Started(first));
        let dropped = queue.push(
            &[request("file:///a"), request("file:///shared")],
            128,
            Priority::Background,
        );
        let kept = queue.push(&[request("file:///shared")], 128, Priority::Background);
        queue.dequeue(dropped);
        queue.dequeue(first);
        for _ in 0..2 {
            release.send(()).unwrap();
        }
        let events: Vec<Event> = events.iter().take(3).collect();
        assert_eq!(*made.lock().unwrap(), ["file:///first", "file:///shared"]);
        assert_eq!(
            events,
            [
                Event::Started(kept),
                Event::Ready(kept, "file:///shared".into(), "file:///shared@128".into()),
                Event::Finished(kept)
            ]
        );
        assert_eq!(queue.push(&[], 128, Priority::Visible), kept + 1);
    }
}
