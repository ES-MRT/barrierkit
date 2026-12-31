use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{SyncSender, sync_channel};
use std::time::Duration;

use ctappearance::{AppearanceConfig, ColorScheme, load_appearance, set_system_scheme};
use sctk::reexports::calloop::ping::Ping;
use zbus::blocking::Proxy;
use zbus::zvariant::OwnedValue;

use crate::platform::linux::blocking_session_bus;

const NAMESPACE: &str = "org.freedesktop.appearance";
const SCHEME: &str = "color-scheme";
const FIRST_READ: Duration = Duration::from_millis(250);

static HIGHER_CONTRAST: AtomicBool = AtomicBool::new(false);
static REDUCED_MOTION: AtomicBool = AtomicBool::new(false);

// https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.Settings.html
fn scheme(value: u32) -> Option<ColorScheme> {
    match value {
        1 => Some(ColorScheme::Dark),
        2 => Some(ColorScheme::Light),
        _ => None,
    }
}

fn record(key: &str, value: OwnedValue) {
    let store: fn(u32) = match key {
        SCHEME => |value| set_system_scheme(scheme(value)),
        "contrast" => |value| HIGHER_CONTRAST.store(value == 1, Ordering::Relaxed),
        "reduced-motion" => |value| REDUCED_MOTION.store(value == 1, Ordering::Relaxed),
        _ => return,
    };
    match u32::try_from(value) {
        Ok(value) => store(value),
        Err(error) => tracing::debug!(%error, key, "BarrierKit: a setting that is no number"),
    }
}

fn follow(changed: &Ping, first_read: SyncSender<()>) -> zbus::Result<()> {
    let portal = Proxy::new(
        &blocking_session_bus()?,
        "org.freedesktop.portal.Desktop",
        "/org/freedesktop/portal/desktop",
        "org.freedesktop.portal.Settings",
    )?;
    // Listened to before the read, so no change falls between the two.
    let changes = portal.receive_signal("SettingChanged")?;
    let read: zbus::Result<HashMap<String, HashMap<String, OwnedValue>>> =
        portal.call("ReadAll", &([NAMESPACE],));
    match read {
        Ok(mut all) => {
            for (key, value) in all.remove(NAMESPACE).unwrap_or_default() {
                record(&key, value);
            }
            changed.ping();
        }
        Err(error) => tracing::debug!(%error, "BarrierKit: no values from the settings portal"),
    }
    let _ = first_read.send(());
    for message in changes {
        let (namespace, key, value): (String, String, OwnedValue) = message.body().deserialize()?;
        if namespace == NAMESPACE {
            record(&key, value);
            changed.ping();
        }
    }
    Ok(())
}

/// Follows the settings portal from a thread of its own, which pings `changed` at each change. The first frame waits
/// for the first answer, but not for a portal that hangs: its answer restyles the windows when it comes.
pub(crate) fn follow_settings(changed: Ping) {
    let (first_read, read) = sync_channel(1);
    let spawned = std::thread::Builder::new()
        .name("bk-settings".into())
        .spawn(move || {
            if let Err(error) = follow(&changed, first_read) {
                tracing::debug!(%error, "BarrierKit: not following the settings portal");
            }
        });
    match spawned {
        Ok(_) => {
            let _ = read.recv_timeout(FIRST_READ);
        }
        Err(error) => tracing::warn!(%error, "BarrierKit: could not follow the settings portal"),
    }
}

// The portal's accessibility settings add to the file's, as macOS's do (macos/system.rs).
pub(crate) fn appearance() -> AppearanceConfig {
    let config = load_appearance();
    AppearanceConfig {
        contrast: config.contrast || HIGHER_CONTRAST.load(Ordering::Relaxed),
        reduced_motion: config.reduced_motion || REDUCED_MOTION.load(Ordering::Relaxed),
        ..config
    }
}
