use std::sync::OnceLock;

use ctappearance::preferences::METHOD_TIMEOUT;
use futures_util::StreamExt;
use futures_util::future::{Either, select};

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

/// The one signal that answers a request in which a person takes part, such as a dialog or a prompt; it may take any
/// time, so only the service that leaves the bus ends the wait.
pub(crate) struct Answer {
    signal: zbus::proxy::SignalStream<'static>,
    owner: zbus::proxy::OwnerChangedStream<'static>,
}

impl Answer {
    pub(crate) async fn of(
        request: &zbus::Proxy<'static>,
        signal: &'static str,
    ) -> zbus::Result<Self> {
        Ok(Self {
            signal: request.receive_signal(signal).await?,
            owner: request.receive_owner_changed().await?,
        })
    }

    pub(crate) async fn wait(mut self) -> Option<zbus::Message> {
        loop {
            match select(self.signal.next(), self.owner.next()).await {
                Either::Left((answer, _)) => return answer,
                // The first owner is the service that the bus starts for the request.
                Either::Right((Some(Some(_)), _)) => {}
                Either::Right(_) => return None,
            }
        }
    }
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
