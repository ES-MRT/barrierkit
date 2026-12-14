use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use freya_core::prelude::{provide_context, try_consume_root_context};

use crate::app::MenuActions;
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
    pub(crate) actions: Vec<String>,
    pub(crate) uris: Vec<String>,
    pub(crate) listeners: Vec<WakeHandle>,
    pub(crate) service: Option<Ping>,
    pub(crate) quit: bool,
}

impl Requests {
    pub(crate) fn notify(&self) {
        for wake in &self.listeners {
            wake.wake();
        }
        if let Some(service) = &self.service {
            service.ping();
        }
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
                deliver_open(match file_path(&uri) {
                    Some(path) => OpenedUrl::File(path),
                    None => OpenedUrl::Other(uri),
                });
            }
            for token in tokens {
                match token {
                    Some(token) => controls.present(token),
                    None => controls.present_without_token(),
                }
            }
            if let Some(menu_actions) = &menu_actions {
                for action in actions {
                    menu_actions.dispatch(&action);
                }
            }
        });
        // The calling component's scope holds it, so a closed window stops taking requests.
        provide_context(registration);
        wake.wake();
        if let Ok(mut pending) = self.requests.lock() {
            pending.listeners.retain(WakeHandle::is_live);
            pending.listeners.push(wake);
        }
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
