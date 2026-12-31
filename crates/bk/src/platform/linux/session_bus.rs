use std::sync::OnceLock;

use ctappearance::preferences::METHOD_TIMEOUT;

static SESSION: OnceLock<zbus::Connection> = OnceLock::new();

/// The process's shared session-bus connection, opened on first use.
pub async fn connection() -> zbus::Result<zbus::Connection> {
    if let Some(connection) = SESSION.get() {
        return Ok(connection.clone());
    }
    let connection = private_connection().await?;
    Ok(SESSION.get_or_init(|| connection).clone())
}

pub(crate) async fn private_connection() -> zbus::Result<zbus::Connection> {
    zbus::connection::Builder::session()?
        .method_timeout(METHOD_TIMEOUT)
        .build()
        .await
}

/// Serves `interface` at `path`; false, with a warning, when the path is taken or the bus refuses.
pub async fn export<I: zbus::object_server::Interface>(
    connection: &zbus::Connection,
    path: &str,
    interface: I,
) -> bool {
    match connection.object_server().at(path, interface).await {
        Ok(true) => true,
        Ok(false) => {
            tracing::warn!(
                path,
                "BarrierKit: another D-Bus object already serves this path"
            );
            false
        }
        Err(error) => {
            tracing::warn!(%error, path, "BarrierKit: could not export a D-Bus object");
            false
        }
    }
}
