use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use ctappearance::file_path;
use futures_util::StreamExt;
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

static NEXT_REQUEST: AtomicU64 = AtomicU64::new(0);

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";

pub async fn open_files(title: &str, multiple: bool, directory: bool) -> Option<Vec<PathBuf>> {
    let options = HashMap::from([
        ("multiple", Value::from(multiple)),
        ("directory", Value::from(directory)),
    ]);
    choose("OpenFile", title, options).await
}

pub async fn save_file(title: &str, current_name: &str) -> Option<PathBuf> {
    let options = HashMap::from([("current_name", Value::from(current_name))]);
    choose("SaveFile", title, options).await?.into_iter().next()
}

pub async fn open_uri(uri: &str, ask: bool) {
    let result = async {
        let connection = crate::platform::linux::session_bus::connection().await?;
        let proxy = zbus::Proxy::new(
            &connection,
            PORTAL,
            PORTAL_PATH,
            "org.freedesktop.portal.OpenURI",
        )
        .await?;
        let options = HashMap::from([("ask", Value::from(ask))]);
        let _: OwnedObjectPath = proxy.call("OpenURI", &("", uri, options)).await?;
        zbus::Result::Ok(())
    }
    .await;
    if let Err(error) = result {
        tracing::warn!(%error, "BarrierKit: the open URI portal failed");
    }
}

/// `OpenURI.OpenFile` with the file's descriptor, so a sandbox lets it through; `ask` shows the desktop's app chooser.
pub async fn open_file(path: PathBuf, ask: bool) {
    let result = async {
        let file =
            std::fs::File::open(&path).map_err(|error| zbus::Error::Failure(error.to_string()))?;
        let connection = crate::platform::linux::session_bus::connection().await?;
        let proxy = zbus::Proxy::new(
            &connection,
            PORTAL,
            PORTAL_PATH,
            "org.freedesktop.portal.OpenURI",
        )
        .await?;
        let options = HashMap::from([("ask", Value::from(ask))]);
        let fd = zbus::zvariant::Fd::from(&file);
        let _: OwnedObjectPath = proxy.call("OpenFile", &("", fd, options)).await?;
        zbus::Result::Ok(())
    }
    .await;
    if let Err(error) = result {
        tracing::warn!(%error, "BarrierKit: the open file portal failed");
    }
}

/// `org.freedesktop.portal.Print`: the desktop's print dialog (`PreparePrint`), then the file's descriptor goes to the
/// printer chosen there (`Print`); Cancel prints nothing.
pub async fn print_file(path: PathBuf, title: String) {
    let result = async {
        let file =
            std::fs::File::open(&path).map_err(|error| zbus::Error::Failure(error.to_string()))?;
        let connection = crate::platform::linux::session_bus::connection().await?;
        let print = portal(&connection, "org.freedesktop.portal.Print").await?;
        let (token, responses) = subscribe(&connection).await?;
        let empty: HashMap<&str, Value> = HashMap::new();
        let options = HashMap::from([("handle_token", Value::from(token.as_str()))]);
        let _: OwnedObjectPath = print
            .call(
                "PreparePrint",
                &("", title.as_str(), &empty, &empty, options),
            )
            .await?;
        let Some(chosen) = answer(responses)
            .await?
            .and_then(|results| u32::try_from(results.get("token")?.clone()).ok())
        else {
            return zbus::Result::Ok(());
        };
        let (token, responses) = subscribe(&connection).await?;
        let options = HashMap::from([
            ("handle_token", Value::from(token.as_str())),
            ("token", Value::from(chosen)),
        ]);
        let fd = zbus::zvariant::Fd::from(&file);
        let _: OwnedObjectPath = print
            .call("Print", &("", title.as_str(), fd, options))
            .await?;
        answer(responses).await.map(|_| ())
    }
    .await;
    if let Err(error) = result {
        tracing::warn!(%error, "BarrierKit: the print portal failed");
    }
}

/// `org.freedesktop.portal.Wallpaper.SetWallpaperFile` with the file's descriptor: the desktop only, with no
/// preview, as Finder's Set Desktop Picture.
pub async fn set_desktop_image(path: PathBuf) {
    let result = async {
        let file =
            std::fs::File::open(&path).map_err(|error| zbus::Error::Failure(error.to_string()))?;
        let connection = crate::platform::linux::session_bus::connection().await?;
        let wallpaper = portal(&connection, "org.freedesktop.portal.Wallpaper").await?;
        let (token, responses) = subscribe(&connection).await?;
        let options = HashMap::from([
            ("handle_token", Value::from(token.as_str())),
            ("show-preview", Value::from(false)),
            ("set-on", Value::from("background")),
        ]);
        let fd = zbus::zvariant::Fd::from(&file);
        let _: OwnedObjectPath = wallpaper
            .call("SetWallpaperFile", &("", fd, options))
            .await?;
        answer(responses).await.map(|_| ())
    }
    .await;
    if let Err(error) = result {
        tracing::warn!(%error, "BarrierKit: the wallpaper portal failed");
    }
}

/// `org.freedesktop.portal.Email.ComposeEmail`: a new message in the user's mail app with `paths` attached.
pub async fn compose_email(paths: Vec<PathBuf>) {
    let result = async {
        let files = paths
            .iter()
            .map(std::fs::File::open)
            .collect::<std::io::Result<Vec<_>>>()
            .map_err(|error| zbus::Error::Failure(error.to_string()))?;
        let fds: Vec<zbus::zvariant::Fd> = files.iter().map(zbus::zvariant::Fd::from).collect();
        let connection = crate::platform::linux::session_bus::connection().await?;
        let email = portal(&connection, "org.freedesktop.portal.Email").await?;
        let options = HashMap::from([(
            "attachment_fds",
            Value::from(zbus::zvariant::Array::from(fds)),
        )]);
        let _: OwnedObjectPath = email.call("ComposeEmail", &("", options)).await?;
        zbus::Result::Ok(())
    }
    .await;
    if let Err(error) = result {
        tracing::warn!(%error, "BarrierKit: the email portal failed");
    }
}

/// `org.freedesktop.portal.Screenshot.PickColor`: the desktop's loupe, as AppKit's `NSColorSampler`.
/// `None` on cancel or when no backend implements it.
pub async fn pick_color() -> Option<ctdesign::Rgba> {
    let result = async {
        let connection = crate::platform::linux::session_bus::connection().await?;
        let screenshot = portal(&connection, "org.freedesktop.portal.Screenshot").await?;
        let (token, responses) = subscribe(&connection).await?;
        let options = HashMap::from([("handle_token", Value::from(token.as_str()))]);
        let _: OwnedObjectPath = screenshot.call("PickColor", &("", options)).await?;
        let Some(results) = answer(responses).await? else {
            return Ok(None);
        };
        let Some(color) = results.get("color") else {
            return Ok(None);
        };
        let (r, g, b) = <(f64, f64, f64)>::try_from(color.try_clone()?)?;
        zbus::Result::Ok(Some(ctdesign::Rgba {
            r: r as f32,
            g: g as f32,
            b: b as f32,
            a: 1.0,
        }))
    }
    .await;
    result.unwrap_or_else(|error| {
        tracing::warn!(%error, "BarrierKit: the color picking portal failed");
        None
    })
}

pub async fn notify(id: &str, title: &str, body: &str) {
    let result = async {
        let connection = crate::platform::linux::session_bus::connection().await?;
        let proxy = zbus::Proxy::new(
            &connection,
            PORTAL,
            PORTAL_PATH,
            "org.freedesktop.portal.Notification",
        )
        .await?;
        let notification =
            HashMap::from([("title", Value::from(title)), ("body", Value::from(body))]);
        proxy
            .call::<_, _, ()>("AddNotification", &(id, notification))
            .await
    }
    .await;
    if let Err(error) = result {
        tracing::warn!(%error, "BarrierKit: the notification portal failed");
    }
}

/// The chosen paths, empty on cancel; `None` when the FileChooser portal is missing or fails.
pub(super) async fn choose_or_unavailable(
    method: &str,
    title: &str,
    options: HashMap<&str, Value<'_>>,
) -> Option<Vec<PathBuf>> {
    match request(method, title, options).await {
        Ok(paths) => Some(paths.unwrap_or_default()),
        Err(error) => {
            tracing::warn!(%error, "BarrierKit: the file chooser portal failed");
            None
        }
    }
}

pub(super) async fn choose(
    method: &str,
    title: &str,
    options: HashMap<&str, Value<'_>>,
) -> Option<Vec<PathBuf>> {
    match request(method, title, options).await {
        Ok(paths) => paths,
        Err(error) => {
            tracing::warn!(%error, "BarrierKit: the file chooser portal failed");
            None
        }
    }
}

// The Response signal is subscribed before the call so a fast portal cannot answer first
// (https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.Request.html).
async fn subscribe(
    connection: &zbus::Connection,
) -> zbus::Result<(String, zbus::proxy::SignalStream<'static>)> {
    let token = format!("barrierkit{}", NEXT_REQUEST.fetch_add(1, Ordering::Relaxed));
    let sender = connection
        .unique_name()
        .map(|name| name.trim_start_matches(':').replace('.', "_"))
        .unwrap_or_default();
    let handle = format!("{PORTAL_PATH}/request/{sender}/{token}");
    let request = zbus::Proxy::new_owned(
        connection.clone(),
        PORTAL,
        handle,
        "org.freedesktop.portal.Request",
    )
    .await?;
    let responses = request.receive_signal("Response").await?;
    Ok((token, responses))
}

async fn answer(
    mut responses: zbus::proxy::SignalStream<'static>,
) -> zbus::Result<Option<HashMap<String, OwnedValue>>> {
    let Some(message) = responses.next().await else {
        return Ok(None);
    };
    let (code, results): (u32, HashMap<String, OwnedValue>) = message.body().deserialize()?;
    Ok((code == 0).then_some(results))
}

async fn portal(
    connection: &zbus::Connection,
    interface: &str,
) -> zbus::Result<zbus::Proxy<'static>> {
    zbus::Proxy::new_owned(
        connection.clone(),
        PORTAL,
        PORTAL_PATH,
        interface.to_owned(),
    )
    .await
}

async fn request(
    method: &str,
    title: &str,
    mut options: HashMap<&str, Value<'_>>,
) -> zbus::Result<Option<Vec<PathBuf>>> {
    let connection = crate::platform::linux::session_bus::connection().await?;
    let (token, responses) = subscribe(&connection).await?;
    options.insert("handle_token", Value::from(token.as_str()));
    let chooser = portal(&connection, "org.freedesktop.portal.FileChooser").await?;
    let _: OwnedObjectPath = chooser.call(method, &("", title, options)).await?;
    let Some(results) = answer(responses).await? else {
        return Ok(None);
    };
    let uris = results
        .get("uris")
        .and_then(|uris| Vec::<String>::try_from(uris.clone()).ok())
        .unwrap_or_default();
    Ok(Some(uris.iter().filter_map(|uri| file_path(uri)).collect()))
}
