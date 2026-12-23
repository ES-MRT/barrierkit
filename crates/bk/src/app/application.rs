use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use freya_core::prelude::{Effect, provide_context, try_consume_root_context};

use crate::app::{MenuActions, NEW_WINDOW};
use crate::document::{OpenedUrl, deliver_open};
use crate::platform::calloop::ping::Ping;
use crate::platform::{Timers, WakeHandle, WindowControls, instance};
use crate::portal::{file_path, file_uri};

pub enum Launch {
    Primary(Instance),
    Forwarded,
}

#[derive(Default)]
pub(crate) struct Requests {
    pub(crate) tokens: Vec<Option<String>>,
    /// Menu actions by id, each with the activation token its caller sent.
    pub(crate) actions: Vec<(String, Option<String>)>,
    pub(crate) uris: Vec<String>,
    /// One per window, the one used last at the end: it takes the requests.
    pub(crate) listeners: Vec<WakeHandle>,
    pub(crate) service: Option<Ping>,
    pub(crate) quit: bool,
}

impl Requests {
    pub(crate) fn notify(&self) {
        if let Some(front) = self.listeners.iter().rev().find(|wake| wake.is_live()) {
            front.wake();
        }
        if let Some(service) = &self.service {
            service.ping();
        }
    }

    fn bring_front(&mut self, wake: &WakeHandle) {
        self.listeners
            .retain(|other| other.is_live() && !other.is(wake));
        self.listeners.push(wake.clone());
    }
}

#[derive(Clone)]
pub struct Instance {
    requests: Arc<Mutex<Requests>>,
    service: bool,
}

static SERVICE: OnceLock<Arc<Mutex<Requests>>> = OnceLock::new();
static PRIMARY: OnceLock<Arc<Mutex<Requests>>> = OnceLock::new();

pub(crate) fn service_requests() -> Option<Arc<Mutex<Requests>>> {
    SERVICE.get().cloned()
}

/// The primary instance's requests, whatever started it; None when the app never called `launch`.
pub(crate) fn primary_requests() -> Option<Arc<Mutex<Requests>>> {
    PRIMARY.get().cloned()
}

pub(crate) fn request_quit() {
    if let Some(Ok(mut pending)) = PRIMARY.get().map(|requests| requests.lock()) {
        pending.quit = true;
    }
}

impl Instance {
    /// Whether D-Bus activation started the process (`--gapplication-service`): `run` then opens no window until
    /// `Activate`, `Open` or `ActivateAction` asks for one.
    pub fn service(&self) -> bool {
        self.service
    }

    /// Does what a forwarded `Open` does, from any thread: queues `uris` for `on_open_url` and activates, so a start
    /// by D-Bus activation opens its first window for them. For the app's own D-Bus services (FileManager1).
    pub fn open(&self, uris: Vec<String>, activation_token: Option<String>) {
        if let Ok(mut pending) = self.requests.lock() {
            pending.uris.extend(uris);
        }
        present(&self.requests, activation_token);
    }

    /// Takes the first file or address the app was asked to open that `accept` answers, so that its first window starts
    /// on it; the others still reach `on_open_url`. Call it before `listen`.
    pub fn take_open<T>(&self, accept: impl Fn(OpenedUrl) -> Option<T>) -> Option<T> {
        let mut pending = self.requests.lock().ok()?;
        let (index, taken) = pending
            .uris
            .iter()
            .enumerate()
            .find_map(|(index, uri)| Some((index, accept(opened_url(uri.clone()))?)))?;
        pending.uris.remove(index);
        Some(taken)
    }

    pub fn listen(&self) {
        let requests = self.requests.clone();
        let controls = WindowControls::get();
        let menu_actions = try_consume_root_context::<MenuActions>();
        let (wake, registration) = Timers::get().wakeup_until_dropped(move || {
            let (tokens, actions, uris) = requests
                .lock()
                .map(|mut pending| {
                    (
                        std::mem::take(&mut pending.tokens),
                        std::mem::take(&mut pending.actions),
                        std::mem::take(&mut pending.uris),
                    )
                })
                .unwrap_or_default();
            for uri in uris {
                deliver_open(opened_url(uri));
            }
            for token in tokens {
                match token {
                    Some(token) => controls.present(token),
                    None => controls.present_without_token(),
                }
            }
            if let Some(menu_actions) = &menu_actions {
                for (action, token) in actions {
                    // New Window shows a window of its own; anything else shows in this one.
                    if let Some(token) = token.filter(|_| action != NEW_WINDOW.id) {
                        controls.present(token);
                    }
                    menu_actions.dispatch(&action);
                }
            }
        });
        // The calling component's scope holds it, so a closed window stops taking requests.
        provide_context(registration);
        wake.wake();
        if let Ok(mut pending) = self.requests.lock() {
            pending.bring_front(&wake);
        }
        let (requests, status) = (self.requests.clone(), WindowControls::get().status);
        Effect::create(move || {
            if status.read().activated
                && let Ok(mut pending) = requests.lock()
            {
                pending.bring_front(&wake);
            }
        });
    }
}

fn opened_url(uri: String) -> OpenedUrl {
    match file_path(&uri) {
        Some(path) => OpenedUrl::File(path),
        None => OpenedUrl::Other(uri),
    }
}

pub(crate) fn present(requests: &Mutex<Requests>, token: Option<String>) {
    if let Ok(mut pending) = requests.lock() {
        pending.tokens.push(token);
        pending.notify();
    }
}

/// The files of the command line go to the running instance as `Open`, or wait in this one for `listen`.
pub fn launch(app_id: &str) -> Result<Launch, instance::Error> {
    let cwd = std::env::current_dir().unwrap_or_default();
    let (uris, service) = arguments(std::env::args_os().skip(1), &cwd);
    let requests = Arc::new(Mutex::new(Requests {
        uris,
        ..Requests::default()
    }));
    if !instance::claim(app_id, requests.clone())? {
        return Ok(Launch::Forwarded);
    }
    let _ = PRIMARY.set(requests.clone());
    if service {
        let _ = SERVICE.set(requests.clone());
    }
    Ok(Launch::Primary(Instance { requests, service }))
}

// GApplication's `G_APPLICATION_HANDLES_OPEN`: each argument that does not start with `-` is a file.
fn arguments(args: impl Iterator<Item = OsString>, cwd: &Path) -> (Vec<String>, bool) {
    let mut service = false;
    let uris = args
        .filter_map(|arg| {
            if arg == "--gapplication-service" {
                service = true;
            }
            if arg.as_encoded_bytes().starts_with(b"-") {
                return None;
            }
            match arg.to_str().filter(|text| has_scheme(text)) {
                Some(uri) => Some(uri.to_owned()),
                None => Some(file_uri(&cwd.join(&arg).components().collect::<PathBuf>())),
            }
        })
        .collect();
    (uris, service)
}

// GLib's `g_file_new_for_commandline_arg`: a letter, then letters, digits, `+`, `-` or `.`, then `:`.
fn has_scheme(text: &str) -> bool {
    text.split_once(':').is_some_and(|(scheme, _)| {
        let mut chars = scheme.chars();
        chars
            .next()
            .is_some_and(|first| first.is_ascii_alphabetic())
            && chars.all(|char| char.is_ascii_alphanumeric() || "+-.".contains(char))
    })
}

#[cfg(test)]
mod tests {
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
        let (uris, service) =
            arguments(args.into_iter().map(OsString::from), Path::new("/home/ana"));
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
}
