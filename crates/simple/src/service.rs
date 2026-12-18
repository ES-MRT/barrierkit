//! `bk-thumbnail-service`: the freedesktop thumbnailer on the session bus, as tumbler serves it:
//! `org.freedesktop.thumbnails.Thumbnailer1` and `Cache1` over `thumbnailing::queue` and `thumbnailing::cache`. It
//! renders its built-in types with the `bk-thumbnailer` beside it
//! (docs/barrierkit/15-backdrops-and-media.md#thumbnails).

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, SystemTime};

use simple::thumbnailing::cache;
use simple::thumbnailing::queue::{Event, Failure, Generator, Priority, Queue, Request};
use zbus::blocking::Connection;
use zbus::fdo;
use zbus::names::BusName;

const THUMBNAILER: &str = "org.freedesktop.thumbnails.Thumbnailer1";
const THUMBNAILER_PATH: &str = "/org/freedesktop/thumbnails/Thumbnailer1";
const CACHE: &str = "org.freedesktop.thumbnails.Cache1";
const CACHE_PATH: &str = "/org/freedesktop/thumbnails/Cache1";
const FLAVORS: [&str; 4] = ["normal", "large", "x-large", "xx-large"];
const MAX_WORKERS: usize = 4;

struct Thumbnailer1 {
    queue: Queue,
    supported: Vec<String>,
}

#[zbus::interface(name = "org.freedesktop.thumbnails.Thumbnailer1")]
impl Thumbnailer1 {
    fn queue(
        &self,
        uris: Vec<String>,
        mime_types: Vec<String>,
        flavor: String,
        scheduler: String,
        handle_to_unqueue: u32,
    ) -> fdo::Result<u32> {
        let pixels = FLAVORS
            .iter()
            .position(|name| *name == flavor)
            .map(|index| 128 << index)
            .ok_or_else(|| fdo::Error::InvalidArgs(format!("no flavor {flavor}")))?;
        if uris.len() != mime_types.len() {
            return Err(fdo::Error::InvalidArgs("one MIME type per URI".to_owned()));
        }
        if handle_to_unqueue != 0 {
            self.queue.dequeue(handle_to_unqueue);
        }
        let priority = match scheduler.as_str() {
            "background" => Priority::Background,
            _ => Priority::Visible,
        };
        let requests: Vec<Request> = uris
            .into_iter()
            .zip(mime_types)
            .map(|(uri, mime)| Request { uri, mime })
            .collect();
        Ok(self.queue.push(&requests, pixels, priority))
    }

    fn dequeue(&self, handle: u32) {
        self.queue.dequeue(handle);
    }

    fn get_supported(&self) -> (Vec<String>, Vec<String>) {
        let schemes = vec!["file".to_owned(); self.supported.len()];
        (schemes, self.supported.clone())
    }

    fn get_schedulers(&self) -> Vec<String> {
        ["default", "foreground", "background"]
            .map(str::to_owned)
            .to_vec()
    }

    fn get_flavors(&self) -> Vec<String> {
        FLAVORS.map(str::to_owned).to_vec()
    }
}

struct Cache1 {
    cache: PathBuf,
}

#[zbus::interface(name = "org.freedesktop.thumbnails.Cache1")]
impl Cache1 {
    fn r#move(&self, from_uris: Vec<String>, to_uris: Vec<String>) {
        for (from, to) in from_uris.iter().zip(&to_uris) {
            cache::rename(&self.cache, from, to);
        }
    }

    fn copy(&self, from_uris: Vec<String>, to_uris: Vec<String>) {
        for (from, to) in from_uris.iter().zip(&to_uris) {
            cache::copy(&self.cache, from, to);
        }
    }

    fn delete(&self, uris: Vec<String>) {
        for uri in &uris {
            cache::delete(&self.cache, uri);
        }
    }

    /// `since`, seconds since the epoch, also drops what was not read since then; 0 drops only what is gone.
    fn cleanup(&self, base_uris: Vec<String>, since: u32) {
        let unused_since =
            (since != 0).then(|| SystemTime::UNIX_EPOCH + Duration::from_secs(since.into()));
        cache::cleanup(&self.cache, &base_uris, unused_since);
    }
}

// tumbler's TumblerErrorEnum: UNSUPPORTED 0, INVALID_FORMAT 2, SAVE_FAILED 4.
fn error_code(failure: Failure) -> i32 {
    match failure {
        Failure::Unsupported => 0,
        Failure::Failed => 2,
        Failure::NotSaved => 4,
    }
}

fn emit(connection: &Connection, event: Event) -> zbus::Result<()> {
    let (to, path, interface) = (None::<BusName>, THUMBNAILER_PATH, THUMBNAILER);
    match event {
        Event::Started(handle) => {
            connection.emit_signal(to, path, interface, "Started", &(handle,))
        }
        Event::Finished(handle) => {
            connection.emit_signal(to, path, interface, "Finished", &(handle,))
        }
        Event::Ready(handle, uri, _) => {
            connection.emit_signal(to, path, interface, "Ready", &(handle, vec![uri]))
        }
        Event::Failed(handle, uri, failure) => {
            let body = (
                handle,
                vec![uri],
                error_code(failure),
                format!("{failure:?}"),
            );
            connection.emit_signal(to, path, interface, "Error", &body)
        }
    }
}

fn serve() -> Result<(), String> {
    let program = std::env::current_exe()
        .map_err(|error| error.to_string())?
        .with_file_name("bk-thumbnailer");
    let generator = Generator::new(program).ok_or("no cache dir")?;
    let supported = generator.supported();
    let connection: Arc<OnceLock<Connection>> = Arc::default();
    let signals = connection.clone();
    let workers =
        std::thread::available_parallelism().map_or(1, |count| count.get().min(MAX_WORKERS));
    let queue = Queue::new(
        workers,
        move |uri, mime, pixels| generator.make(uri, mime, pixels),
        move |event| {
            if let Some(connection) = signals.get() {
                let _ = emit(connection, event);
            }
        },
    );
    let cache = ctappearance::xdg::cache_home().ok_or("no cache dir")?;
    let built = zbus::blocking::connection::Builder::session()
        .and_then(|builder| builder.serve_at(THUMBNAILER_PATH, Thumbnailer1 { queue, supported }))
        .and_then(|builder| builder.serve_at(CACHE_PATH, Cache1 { cache }))
        .and_then(|builder| builder.name(THUMBNAILER))
        .and_then(|builder| builder.name(CACHE))
        .and_then(|builder| builder.build())
        .map_err(|error| error.to_string())?;
    let _ = connection.set(built);
    loop {
        std::thread::park();
    }
}

fn main() -> ExitCode {
    match serve() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("bk-thumbnail-service: {error}");
            ExitCode::FAILURE
        }
    }
}
