use std::collections::HashMap;
use std::ffi::OsString;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, UNIX_EPOCH};

use ctappearance::query::MAX_LENGTH;
use zbus::blocking::{Connection, MessageIterator, connection::Builder, fdo::DBusProxy};
use zbus::message::Type;
use zbus::names::BusName;
use zbus::zvariant::{OwnedObjectPath, Value};

use crate::lock;
use crate::search::{FolderSize, Kind, Listener, Match, MetadataItem, Query, Update};

const NAME: &str = "org.malaysia.Haibara1";
const PATH: &str = "/org/malaysia/Haibara1";
const QUERY: &str = "org.malaysia.Haibara1.Query";
// D-Bus activation starts the service on the first call; a caller falls back rather than wait on it.
const TIMEOUT: Duration = Duration::from_secs(2);
// Signals can come before CreateQuery's reply, when nothing reads them yet, and zbus stops reading at a full queue.
const QUEUED: usize = 4096;

type Row = (Vec<u8>, String, u64, i64);

/// A running query; its updates come on a thread of its own until it drops, which stops it.
pub struct MetadataQuery {
    listener: Listener,
    running: Arc<Mutex<Option<(Connection, OwnedObjectPath)>>>,
}

impl MetadataQuery {
    pub fn start(query: &Query, on_update: impl FnMut(Update) + Send + 'static) -> Self {
        let listener = Listener::new(on_update);
        let running = Arc::new(Mutex::new(None));
        let (options, heard, slot) = (options(query), listener.clone(), running.clone());
        std::thread::spawn(move || {
            let listened = options.and_then(|options| {
                listen(options, &heard, &slot).map_err(|error| error.to_string())
            });
            if let Err(reason) = listened {
                heard.deliver(Update::Failed(reason));
            }
        });
        Self { listener, running }
    }
}

impl Drop for MetadataQuery {
    fn drop(&mut self) {
        self.listener.close();
        if let Some((connection, path)) = lock(&self.running).take() {
            stop(connection, &path);
        }
    }
}

// Closing the private connection also ends the listening thread, and tells the service its caller left.
fn stop(connection: Connection, path: &OwnedObjectPath) {
    let call = zbus::Message::method_call(path.as_str(), "Stop")
        .and_then(|call| call.destination(NAME))
        .and_then(|call| call.interface(QUERY))
        .and_then(|call| call.build(&()));
    if let Ok(call) = call {
        let _ = connection.send(&call);
    }
    let _ = connection.close();
}

fn connect() -> zbus::Result<Connection> {
    Builder::session()?
        .method_timeout(TIMEOUT)
        .max_queued(QUEUED)
        .build()
}

fn shared() -> zbus::Result<&'static Connection> {
    static SHARED: OnceLock<Connection> = OnceLock::new();
    match SHARED.get() {
        Some(connection) => Ok(connection),
        None => connect().map(|connection| SHARED.get_or_init(|| connection)),
    }
}

fn listen(
    options: HashMap<&'static str, Value<'static>>,
    listener: &Listener,
    running: &Mutex<Option<(Connection, OwnedObjectPath)>>,
) -> zbus::Result<()> {
    let connection = connect()?;
    let messages = MessageIterator::from(&connection);
    let path: OwnedObjectPath = connection
        .call_method(Some(NAME), PATH, Some(NAME), "CreateQuery", &(options,))?
        .body()
        .deserialize()?;
    *lock(running) = Some((connection, path.clone()));
    for message in messages {
        let message = message?;
        let header = message.header();
        if header.message_type() != Type::Signal
            || header.path() != Some(&path)
            || header.interface().map(|name| name.as_str()) != Some(QUERY)
        {
            continue;
        }
        let body = message.body();
        let update = match header.member().map(|name| name.as_str()) {
            Some("Added") => Update::Added(items(body.deserialize()?)),
            Some("Changed") => Update::Changed(items(body.deserialize()?)),
            Some("Removed") => {
                let paths: Vec<Vec<u8>> = body.deserialize()?;
                Update::Removed(paths.into_iter().map(path_of).collect())
            }
            Some("Gathered") => {
                let (_, complete): (u64, bool) = body.deserialize()?;
                Update::Gathered { complete }
            }
            Some("Failed") => {
                let (_, reason): (String, String) = body.deserialize()?;
                Update::Failed(reason)
            }
            _ => continue,
        };
        // A query dropped before CreateQuery answered had no connection to close: it stops at its first update.
        if !listener.deliver(update) {
            if let Some((connection, path)) = lock(running).take() {
                stop(connection, &path);
            }
            break;
        }
    }
    Ok(())
}

fn options(query: &Query) -> Result<HashMap<&'static str, Value<'static>>, String> {
    let mut options = HashMap::from([
        ("text", Value::from(query.text.clone())),
        (
            "mode",
            Value::from(match query.mode {
                Match::Contains => "contains",
                Match::Prefix => "prefix",
            }),
        ),
    ]);
    if !query.kinds.is_empty() {
        let kinds: Vec<&str> = query
            .kinds
            .iter()
            .map(|kind| match kind {
                Kind::File => "file",
                Kind::Folder => "folder",
                Kind::Link => "link",
                Kind::Other => "other",
            })
            .collect();
        options.insert("kinds", Value::from(kinds));
    }
    if let Some(tag) = &query.tag {
        options.insert("tag", Value::from(tag.clone()));
    }
    if let Some(predicate) = &query.predicate {
        let text = predicate.to_string();
        if text.len() > MAX_LENGTH {
            return Err(format!("the predicate is longer than {MAX_LENGTH} bytes"));
        }
        options.insert("predicate", Value::from(text));
    }
    if let Some(scope) = &query.scope {
        options.insert("scope", Value::from(bytes(scope)));
    }
    Ok(options)
}

fn bytes(path: &Path) -> Vec<u8> {
    path.as_os_str().as_bytes().to_vec()
}

fn path_of(bytes: Vec<u8>) -> PathBuf {
    PathBuf::from(OsString::from_vec(bytes))
}

// The service stamps a file with its mtime in nanoseconds, and a folder with its ctime, which is no modification date.
fn items(rows: Vec<Row>) -> Vec<MetadataItem> {
    rows.into_iter()
        .map(|(path, kind, size, stamp)| {
            let kind = match kind.as_str() {
                "file" => Kind::File,
                "folder" => Kind::Folder,
                "link" => Kind::Link,
                _ => Kind::Other,
            };
            let modified = u64::try_from(stamp)
                .ok()
                .filter(|&stamp| stamp > 0 && kind == Kind::File)
                .map(|stamp| UNIX_EPOCH + Duration::from_nanos(stamp));
            MetadataItem {
                path: path_of(path),
                kind,
                size,
                modified,
            }
        })
        .collect()
}

/// Whether Haibara, Malaysia's search service, owns its bus name or the bus can start it; false within a bounded wait.
pub fn available() -> bool {
    let Ok(connection) = shared() else {
        return false;
    };
    let Ok(bus) = DBusProxy::new(connection) else {
        return false;
    };
    BusName::try_from(NAME).is_ok_and(|name| bus.name_has_owner(name).unwrap_or(false))
        || bus
            .list_activatable_names()
            .is_ok_and(|names| names.iter().any(|name| name.as_str() == NAME))
}

/// The tags in use under `scope` (anywhere indexed for `None`); `None` when the service cannot answer for all of it.
pub fn tags(scope: Option<&Path>) -> Option<Vec<String>> {
    let scope = scope.map(bytes).unwrap_or_default();
    let (covered, tags): (bool, Vec<String>) = shared()
        .ok()?
        .call_method(Some(NAME), PATH, Some(NAME), "Tags", &(scope,))
        .ok()?
        .body()
        .deserialize()
        .ok()?;
    covered.then_some(tags)
}

/// Each folder's total size, size on disk and item count, in the order asked; `None` where the index does not
/// cover it.
pub fn folder_sizes(folders: &[PathBuf]) -> Vec<Option<FolderSize>> {
    let asked: Vec<Vec<u8>> = folders.iter().map(|folder| bytes(folder)).collect();
    let answered: Vec<(Vec<u8>, u64, u64, u64)> = shared()
        .and_then(|connection| {
            connection
                .call_method(Some(NAME), PATH, Some(NAME), "FolderSizes", &(asked,))?
                .body()
                .deserialize()
        })
        .unwrap_or_default();
    let sizes: HashMap<PathBuf, FolderSize> = answered
        .into_iter()
        .map(|(path, size, disk_size, items)| {
            let size = FolderSize {
                size,
                disk_size,
                items,
            };
            (path_of(path), size)
        })
        .collect();
    folders
        .iter()
        .map(|folder| sizes.get(folder).copied())
        .collect()
}
