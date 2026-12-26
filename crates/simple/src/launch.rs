//! Starts an installed app as a desktop does (Desktop Entry spec, "The Exec key" and "D-Bus Activation")
//! (docs/barrierkit/13-app.md#starting-another-app).

use std::collections::HashMap;
use std::io::{self, Write};
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::{Child, Command};
use std::time::Duration;

use ctappearance::desktop_entry::{DesktopAction, DesktopEntry};
use ctappearance::file_uri;
use zbus::blocking::Connection;
use zbus::zvariant::Value;

const APPLICATION: &str = "org.freedesktop.Application";
const JOURNAL_STREAM: &str = "JOURNAL_STREAM";

/// Starts `entry`, or one of its `action`s, on `files`: over D-Bus when it is `DBusActivatable`, else, or when that
/// fails, by its `Exec` ([`spawn`]). `token` is the xdg-activation token that lets it take the focus. Gives the
/// processes it started, for the caller to wait for: none when D-Bus started the app. Blocks until the app answers.
pub fn launch(
    entry: &DesktopEntry,
    action: Option<&DesktopAction>,
    files: &[PathBuf],
    token: Option<&str>,
) -> io::Result<Vec<Child>> {
    let mut refused = io::Error::from(io::ErrorKind::InvalidData);
    if entry.dbus_activatable {
        match activate(app_id(entry), action, files, token) {
            Ok(()) => return Ok(Vec::new()),
            // It got the call and is slow: its Exec would open the files twice.
            Err(zbus::Error::InputOutput(error)) if error.kind() == io::ErrorKind::TimedOut => {
                return Err(error.kind().into());
            }
            Err(error) => refused = io::Error::other(error),
        }
    }
    let argvs = match action {
        Some(action) => DesktopEntry {
            exec: action.exec.clone(),
            ..entry.clone()
        }
        .command_lines(files),
        None => entry.command_lines(files),
    };
    let mut started = Vec::new();
    for argv in argvs {
        let mut command = Command::new(&argv[0]);
        command.args(&argv[1..]);
        if let Some(dir) = &entry.working_directory {
            command.current_dir(dir);
        }
        match spawn(&mut command, app_id(entry), token) {
            Ok(child) => started.push(child),
            Err(error) => {
                tracing::warn!("{} did not start: {error}", entry.id);
                refused = error;
            }
        }
    }
    match started.is_empty() {
        true => Err(refused),
        false => Ok(started),
    }
}

/// Spawns a program of the app `app_id` with its focus `token`, in a systemd scope of its own: left in the caller's
/// unit, it would end with the caller. When the caller writes to the journal, the program does too, under its own app
/// id.
pub fn spawn(command: &mut Command, app_id: &str, token: Option<&str>) -> io::Result<Child> {
    // GLib's launch context sets both; the caller's own token, if it was started with one, is spent.
    for variable in ["XDG_ACTIVATION_TOKEN", "DESKTOP_STARTUP_ID"] {
        match token {
            Some(token) => command.env(variable, token),
            None => command.env_remove(variable),
        };
    }
    if let Some(output) = journal(app_id) {
        command
            .env_remove(JOURNAL_STREAM)
            .stdout(output.try_clone()?)
            .stderr(output);
    }
    let child = command.spawn()?;
    if let Err(error) = own_scope(app_id, child.id()) {
        tracing::warn!("{app_id} stays in the unit that started it: {error}");
    }
    Ok(child)
}

// systemd's native stream: identifier, unit, priority, and four flags, one a line (sd_journal_stream_fd(3)).
fn journal(app_id: &str) -> Option<OwnedFd> {
    std::env::var_os(JOURNAL_STREAM)?;
    let mut journal = UnixStream::connect("/run/systemd/journal/stdout").ok()?;
    writeln!(journal, "{app_id}\n\n6\n1\n0\n0\n0").ok()?;
    Some(journal.into())
}

fn app_id(entry: &DesktopEntry) -> &str {
    entry.id.strip_suffix(".desktop").unwrap_or(&entry.id)
}

fn activate(
    app_id: &str,
    action: Option<&DesktopAction>,
    files: &[PathBuf],
    token: Option<&str>,
) -> zbus::Result<()> {
    let path = format!("/{}", app_id.replace('.', "/").replace('-', "_"));
    let platform_data: HashMap<&str, Value> = token
        .into_iter()
        .flat_map(|token| [("activation-token", token), ("desktop-startup-id", token)])
        .map(|(key, token)| (key, Value::from(token)))
        .collect();
    let bus = session()?;
    let (name, interface) = (Some(app_id), Some(APPLICATION));
    let path = path.as_str();
    if let Some(action) = action {
        let body = (&action.id, Vec::<Value>::new(), platform_data);
        bus.call_method(name, path, interface, "ActivateAction", &body)?;
    } else if files.is_empty() {
        bus.call_method(name, path, interface, "Activate", &(platform_data,))?;
    } else {
        let uris: Vec<String> = files.iter().map(|file| file_uri(file)).collect();
        bus.call_method(name, path, interface, "Open", &(uris, platform_data))?;
    }
    Ok(())
}

// zbus waits for ever by default; 25 s is libdbus's own limit.
fn session() -> zbus::Result<Connection> {
    zbus::blocking::connection::Builder::session()?
        .method_timeout(Duration::from_secs(25))
        .build()
}

// systemd's "Desktop Environment Integration": an app runs in `app[-<launcher>]-<ApplicationID>-<RANDOM>.scope`.
fn own_scope(app_id: &str, pid: u32) -> zbus::Result<()> {
    let unit = format!("app-malaysia-{}-{pid}.scope", unit_name_escape(app_id));
    let properties = vec![("PIDs", Value::from(vec![pid]))];
    let auxiliary: Vec<(&str, Vec<(&str, Value)>)> = Vec::new();
    session()?
        .call_method(
            Some("org.freedesktop.systemd1"),
            "/org/freedesktop/systemd1",
            Some("org.freedesktop.systemd1.Manager"),
            "StartTransientUnit",
            &(unit, "fail", properties, auxiliary),
        )
        .map(drop)
}

fn unit_name_escape(id: &str) -> String {
    id.bytes()
        .map(|byte| match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'.' | b'_' | b':' => {
                (byte as char).to_string()
            }
            _ => format!("\\x{byte:02x}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_gets_the_token_or_none_and_a_bad_exec_is_refused() {
        let out = std::env::temp_dir().join(format!("bk-launch-{}", std::process::id()));
        let entry = DesktopEntry {
            id: "org.example.App.desktop".into(),
            exec: format!(
                "sh -c \"echo \\$XDG_ACTIVATION_TOKEN >'{}'\"",
                out.display()
            ),
            ..DesktopEntry::default()
        };
        for (token, written) in [(Some("abc"), "abc\n"), (None, "\n")] {
            for mut child in launch(&entry, None, &[], token).unwrap() {
                child.wait().unwrap();
            }
            assert_eq!(std::fs::read_to_string(&out).unwrap(), written);
        }
        let _ = std::fs::remove_file(&out);
        let bad = DesktopEntry {
            exec: "viewer \"%f and more\"".into(),
            ..entry
        };
        let refused = launch(&bad, None, &[], None).unwrap_err();
        assert_eq!(refused.kind(), io::ErrorKind::InvalidData);
    }
}
