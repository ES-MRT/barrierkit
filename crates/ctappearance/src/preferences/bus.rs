use std::collections::HashMap;
use std::io;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use ctdesign::Rgba;
use zbus::blocking::{Proxy, connection::Builder};
use zbus::zvariant::{Array, OwnedValue, Value};

use crate::{
    config::{opaque, parse_or_default},
    preferences::{Change, SystemAppearance},
};

pub const BUS_NAME: &str = "org.malaysia.Preferences1";
pub const OBJECT_PATH: &str = "/org/malaysia/Preferences1";
// libdbus and GDBus give up on a method reply after 25 s (DBUS_TIMEOUT_USE_DEFAULT); zbus waits forever.
pub const METHOD_TIMEOUT: Duration = Duration::from_secs(25);

pub(crate) struct Bus {
    proxy: Proxy<'static>,
}

impl Bus {
    /// The daemon, started by D-Bus activation on first use; `None` where it cannot run, so the files serve.
    pub(crate) fn get() -> Option<&'static Bus> {
        static BUS: OnceLock<Option<Bus>> = OnceLock::new();
        BUS.get_or_init(|| {
            Self::connect()
                .inspect_err(
                    |error| tracing::debug!(%error, "no preferences daemon; using the files"),
                )
                .ok()
        })
        .as_ref()
    }

    fn connect() -> zbus::Result<Bus> {
        let session = Builder::session()?.method_timeout(METHOD_TIMEOUT).build()?;
        let proxy = Proxy::new(&session, BUS_NAME, OBJECT_PATH, BUS_NAME)?;
        let _: Vec<String> = proxy.call("Domains", &())?;
        Ok(Bus { proxy })
    }

    pub(crate) fn write(&self, domain: &str, key: &str, value: &toml::Value) -> zbus::Result<()> {
        self.proxy.call("Write", &(domain, key, value.to_string()))
    }

    pub(crate) fn delete(&self, domain: &str, key: &str) -> zbus::Result<()> {
        self.proxy.call("Delete", &(domain, key))
    }

    /// Sends `publish` the daemon's changes from three threads; false when its appearance cannot be read. When the
    /// daemon goes and cannot start again, its changes stop and `fall_back` runs once.
    pub(crate) fn watch(&'static self, publish: fn(Change), fall_back: fn()) -> bool {
        static ON_FILES: AtomicBool = AtomicBool::new(false);
        let (Ok(keys), Ok(owners)) = (
            self.proxy.receive_signal("Changed"),
            self.proxy.receive_owner_changed(),
        ) else {
            return false;
        };
        let publish = move |change| {
            if !ON_FILES.load(Ordering::Relaxed) {
                publish(change);
            }
        };
        let appearances = self
            .proxy
            .receive_property_changed::<HashMap<String, OwnedValue>>("Appearance");
        let Some(current) = self
            .proxy
            .get_property::<HashMap<String, OwnedValue>>("Appearance")
            .ok()
            .and_then(|dict| from_dict(&dict))
        else {
            return false;
        };
        publish(Change::Appearance(current));
        let on_keys = move || {
            for message in keys {
                match message.body().deserialize::<(String, Vec<String>)>() {
                    Ok((domain, keys)) => publish(Change::Keys { domain, keys }),
                    Err(error) => tracing::warn!(%error, "unreadable preferences change"),
                }
            }
        };
        let on_appearance = move || {
            for changed in appearances {
                if let Some(appearance) = changed.get().ok().and_then(|dict| from_dict(&dict)) {
                    publish(Change::Appearance(appearance));
                }
            }
        };
        let on_owner = move || {
            for owner in owners {
                if owner.is_none()
                    && self
                        .proxy
                        .call::<_, _, Vec<String>>("Domains", &())
                        .is_err()
                {
                    ON_FILES.store(true, Ordering::Relaxed);
                    tracing::warn!("the preferences daemon is gone; watching the files");
                    return fall_back();
                }
            }
        };
        [
            spawn("preferences-keys", Box::new(on_keys)),
            spawn("preferences-appearance", Box::new(on_appearance)),
            spawn("preferences-owner", Box::new(on_owner)),
        ]
        .into_iter()
        .all(|spawned| spawned)
    }
}

/// `result` as an `io::Result`, or `None` when the daemon is gone or does not answer, so the files serve.
pub(crate) fn answered(result: zbus::Result<()>) -> Option<io::Result<()>> {
    let gone = |name: &str| {
        let name = name.strip_prefix("org.freedesktop.DBus.Error.");
        matches!(
            name,
            Some("ServiceUnknown" | "NameHasNoOwner" | "NoReply" | "Disconnected")
        )
    };
    match result {
        Err(zbus::Error::MethodError(name, ..)) if gone(name.as_str()) => None,
        Err(zbus::Error::InputOutput(_)) => None,
        result => Some(result.map_err(io::Error::other)),
    }
}

fn spawn(name: &str, run: Box<dyn FnOnce() + Send>) -> bool {
    std::thread::Builder::new()
        .name(name.into())
        .spawn(run)
        .inspect_err(|error| tracing::warn!(%error, "not watching the preferences daemon"))
        .is_ok()
}

/// The `Appearance` property `org.malaysia.Preferences1` publishes: the domain's text with the daemon's verdicts.
pub fn appearance_dict(appearance: &SystemAppearance) -> HashMap<String, OwnedValue> {
    let resolved = appearance.resolved(false);
    let [r, g, b, _] = resolved.accent.to_rgba8();
    let config = &appearance.config;
    let flags = [
        ("dark", config.color_scheme.is_dark()),
        ("tint_neutral", resolved.wallpaper_tinting.is_none()),
        ("reduce_transparency", resolved.reduce_transparency),
        ("increase_contrast", config.contrast),
        ("reduce_motion", config.reduced_motion),
    ];
    let texts = [
        ("accent", format!("#{r:02x}{g:02x}{b:02x}")),
        ("domain", appearance.source.clone()),
    ];
    let dominant = appearance
        .dominant
        .map(|Rgba { r, g, b, .. }| [r, g, b].map(f64::from).to_vec());
    let owned =
        |value: Value| OwnedValue::try_from(value).expect("plain values hold no file descriptor");
    flags
        .into_iter()
        .map(|(key, flag)| (key, owned(flag.into())))
        .chain(
            texts
                .into_iter()
                .map(|(key, text)| (key, owned(text.into()))),
        )
        .chain(dominant.map(|channels| ("dominant", owned(channels.into()))))
        .chain(
            appearance
                .bar_luma
                .map(|luma| ("bar_luma", owned(f64::from(luma).into()))),
        )
        .map(|(key, value)| (key.to_owned(), value))
        .collect()
}

fn from_dict(dict: &HashMap<String, OwnedValue>) -> Option<SystemAppearance> {
    let source = <&str>::try_from(dict.get("domain")?).ok()?.to_owned();
    let mut config = parse_or_default(&source);
    config.color_scheme = config.following(bool::try_from(dict.get("dark")?).ok()?);
    let dominant = dict.get("dominant").and_then(|value| {
        let channels = <&Array>::try_from(value).ok()?.iter();
        let channels: Vec<f32> = channels
            .map(|channel| f64::try_from(channel).ok().map(|channel| channel as f32))
            .collect::<Option<_>>()?;
        Some(opaque(<[f32; 3]>::try_from(channels).ok()?))
    });
    let bar_luma = dict
        .get("bar_luma")
        .and_then(|value| f64::try_from(value).ok())
        .map(|luma| (luma as f32).clamp(0.0, 1.0));
    Some(SystemAppearance {
        config,
        dominant,
        bar_luma,
        source,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ColorScheme;

    #[test]
    fn the_daemons_appearance_reads_back_whole() {
        let source =
            "color_scheme = \"dark\"\nreduce_transparency = true\naccent_color = [0.2, 0.4, 0.6]\n";
        let appearance = SystemAppearance {
            config: parse_or_default(source),
            dominant: Some(opaque([0.5, 0.25, 0.125])),
            bar_luma: Some(0.75),
            source: source.into(),
        };
        let dict = appearance_dict(&appearance);
        assert_eq!(bool::try_from(&dict["reduce_transparency"]), Ok(true));
        assert_eq!(from_dict(&dict), Some(appearance.clone()));

        let mut light = dict;
        light.insert("dark".into(), OwnedValue::from(false));
        let light = from_dict(&light).unwrap();
        assert_eq!(light.config.color_scheme, ColorScheme::Light);
        assert_eq!(light.config.accent_color, appearance.config.accent_color);
    }
}
