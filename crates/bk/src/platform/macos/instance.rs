use std::fs::File;
use std::io::{self, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use dispatch2::DispatchQueue;

use crate::app::{Requests, present};
use crate::platform::macos::reopen;

// Launch Services already keeps a bundled app to one process; this also holds a bare binary and `open -n`. The user's
// temporary directory is per user, so each user has an instance of their own.
pub type Error = io::Error;

// More than the command line's `ARG_MAX` never comes from a second run.
const MAX_REQUEST: u64 = 1 << 20;

pub(crate) fn claim(app_id: &str, requests: Arc<Mutex<Requests>>) -> io::Result<bool> {
    let uris = requests
        .lock()
        .map(|pending| pending.uris.clone())
        .unwrap_or_default();
    claim_in(&std::env::temp_dir(), app_id, &uris, move |received| {
        if let Ok(mut pending) = requests.lock() {
            pending.uris.extend(received);
        }
        present(&requests, None);
        // With no window left nothing listens to the requests: the first window opens and takes them.
        DispatchQueue::main().exec_async(|| {
            reopen();
        });
    })
}

// A connection to the socket is the activation and carries the second run's URIs, one per line; the lock is
// released by the system when the process ends.
fn claim_in(
    dir: &Path,
    app_id: &str,
    uris: &[String],
    activated: impl Fn(Vec<String>) + Send + 'static,
) -> io::Result<bool> {
    let lock = File::create(dir.join(format!("{app_id}.lock")))?;
    let socket = dir.join(format!("{app_id}.sock"));
    match lock.try_lock() {
        Ok(()) => {}
        Err(std::fs::TryLockError::WouldBlock) => {
            connect(&socket)?.write_all(uris.join("\n").as_bytes())?;
            return Ok(false);
        }
        Err(std::fs::TryLockError::Error(error)) => return Err(error),
    }
    let _ = std::fs::remove_file(&socket);
    let listener = UnixListener::bind(&socket)?;
    thread::spawn(move || {
        let _lock = lock;
        for stream in listener.incoming().flatten() {
            let mut received = String::new();
            // A client that connects and never closes must not stall every later activation.
            let _ = stream.set_read_timeout(Some(Duration::from_secs(1)));
            let _ = stream.take(MAX_REQUEST).read_to_string(&mut received);
            activated(received.lines().map(str::to_owned).collect());
        }
    });
    Ok(true)
}

// The first instance holds the lock a moment before it binds the socket.
fn connect(socket: &Path) -> io::Result<UnixStream> {
    let mut attempt = 0;
    loop {
        match UnixStream::connect(socket) {
            Err(error)
                if attempt < 20
                    && matches!(
                        error.kind(),
                        io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
                    ) =>
            {
                attempt += 1;
                thread::sleep(Duration::from_millis(50));
            }
            other => return other,
        }
    }
}

#[cfg(test)]
mod tests;
