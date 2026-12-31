//! UDisks2 on the system bus: the file systems a user mounts, unmounts and ejects
//! (https://storaged.org/doc/udisks2-api/latest/, docs/barrierkit/13-app.md#disks).

use std::collections::HashMap;
use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt;
use std::path::PathBuf;

use zbus::blocking::Connection;
use zbus::blocking::fdo::ObjectManagerProxy;
use zbus::fdo::ManagedObjects;
use zbus::names::OwnedInterfaceName;
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

const BUS: &str = "org.freedesktop.UDisks2";
const BLOCK: &str = "org.freedesktop.UDisks2.Block";
const FILESYSTEM: &str = "org.freedesktop.UDisks2.Filesystem";
const DRIVE: &str = "org.freedesktop.UDisks2.Drive";

type Interfaces = HashMap<OwnedInterfaceName, HashMap<String, OwnedValue>>;

/// A block device with a file system.
#[derive(Clone, Debug, PartialEq)]
pub struct Disk {
    /// UDisks2's object path, which the calls below take.
    pub id: String,
    pub device: String,
    /// The name an administrator gave it (`HintName`), else the file system's label; it can be empty.
    pub label: String,
    /// The file system's own UUID (`IdUUID`), which survives a new cable or port; it can be empty.
    pub uuid: String,
    pub filesystem: String,
    pub size: u64,
    pub mount_points: Vec<PathBuf>,
    /// An internal disk (`HintSystem`), not one the user plugged in.
    pub system: bool,
    /// Whether [`eject`] takes the drive out: it ejects a disc or powers a USB stick off.
    pub ejectable: bool,
}

fn get<T: TryFrom<OwnedValue>>(interfaces: &Interfaces, interface: &str, key: &str) -> Option<T> {
    let (_, properties) = interfaces
        .iter()
        .find(|(name, _)| name.as_str() == interface)?;
    T::try_from(properties.get(key)?.try_clone().ok()?).ok()
}

fn objects(bus: &Connection) -> zbus::Result<ManagedObjects> {
    let manager = ObjectManagerProxy::builder(bus)
        .destination(BUS)?
        .path("/org/freedesktop/UDisks2")?
        .build()?;
    Ok(manager.get_managed_objects()?)
}

// The daemon ends each path (`ay`) with a NUL.
fn path(mut bytes: Vec<u8>) -> OsString {
    if bytes.last() == Some(&0) {
        bytes.pop();
    }
    OsString::from_vec(bytes)
}

fn mount_points(interfaces: &Interfaces) -> Option<Vec<PathBuf>> {
    let points: Vec<Vec<u8>> = get(interfaces, FILESYSTEM, "MountPoints")?;
    Some(points.into_iter().map(path).map(PathBuf::from).collect())
}

fn mounted(interfaces: &Interfaces) -> bool {
    mount_points(interfaces).is_some_and(|points| !points.is_empty())
}

fn drive_of(interfaces: &Interfaces) -> Option<OwnedObjectPath> {
    get::<OwnedObjectPath>(interfaces, BLOCK, "Drive").filter(|drive| drive.as_str() != "/")
}

/// The disks UDisks2 does not say to hide (`HintIgnore`), by device.
pub fn disks(bus: &Connection) -> zbus::Result<Vec<Disk>> {
    let objects = objects(bus)?;
    let mut disks: Vec<Disk> = objects
        .iter()
        .filter_map(|(object, interfaces)| {
            let mount_points = mount_points(interfaces)?;
            let flag = |key| get(interfaces, BLOCK, key).unwrap_or(false);
            if flag("HintIgnore") {
                return None;
            }
            let drive = drive_of(interfaces).and_then(|drive| objects.get(&drive));
            let drive_flag = |key| {
                drive
                    .and_then(|drive| get(drive, DRIVE, key))
                    .unwrap_or(false)
            };
            let text = |key| get::<String>(interfaces, BLOCK, key).unwrap_or_default();
            let device = path(get(interfaces, BLOCK, "PreferredDevice").unwrap_or_default());
            Some(Disk {
                id: object.to_string(),
                device: device.to_string_lossy().into_owned(),
                label: Some(text("HintName"))
                    .filter(|name| !name.is_empty())
                    .unwrap_or_else(|| text("IdLabel")),
                uuid: text("IdUUID"),
                filesystem: text("IdType"),
                size: get(interfaces, BLOCK, "Size").unwrap_or(0),
                mount_points,
                system: flag("HintSystem"),
                ejectable: drive_flag("Ejectable") || drive_flag("CanPowerOff"),
            })
        })
        .collect();
    disks.sort_by(|one, other| (&one.device, &one.id).cmp(&(&other.device, &other.id)));
    Ok(disks)
}

/// How many mounted file systems share the drive of the disk `id`.
pub fn mounted_on_drive(bus: &Connection, id: &str) -> zbus::Result<usize> {
    let objects = objects(bus)?;
    let drive = objects
        .iter()
        .find(|(object, _)| object.as_str() == id)
        .and_then(|(_, interfaces)| drive_of(interfaces));
    Ok(objects
        .values()
        .filter(|interfaces| {
            mounted(interfaces) && drive.is_some() && drive_of(interfaces) == drive
        })
        .count())
}

/// Mounts the disk `id` where UDisks2 chooses, and gives that folder.
pub fn mount(bus: &Connection, id: &str) -> zbus::Result<String> {
    mount_with(bus, id, HashMap::new())
}

/// [`mount`], with nothing written to the disk's files.
pub fn mount_read_only(bus: &Connection, id: &str) -> zbus::Result<String> {
    mount_with(bus, id, HashMap::from([("options", Value::from("ro"))]))
}

fn mount_with(bus: &Connection, id: &str, options: HashMap<&str, Value>) -> zbus::Result<String> {
    bus.call_method(Some(BUS), id, Some(FILESYSTEM), "Mount", &(options,))?
        .body()
        .deserialize()
}

/// Unmounts the disk `id`; `force` unmounts a busy one too.
pub fn unmount(bus: &Connection, id: &str, force: bool) -> zbus::Result<()> {
    bus.call_method(
        Some(BUS),
        id,
        Some(FILESYSTEM),
        "Unmount",
        &(forced(force),),
    )
    .map(drop)
}

fn forced(force: bool) -> HashMap<&'static str, Value<'static>> {
    [("force", Value::from(force))]
        .into_iter()
        .filter(|_| force)
        .collect()
}

/// Unmounts every file system of the drive of the disk `id`, then powers the drive off (a USB stick) or ejects it (a
/// disc). `force` unmounts a busy file system too.
pub fn eject(bus: &Connection, id: &str, force: bool) -> zbus::Result<()> {
    let objects = objects(bus)?;
    let drive = objects
        .iter()
        .find(|(object, _)| object.as_str() == id)
        .and_then(|(_, interfaces)| drive_of(interfaces))
        .ok_or_else(|| zbus::Error::Failure(format!("{id} has no drive")))?;
    for (object, interfaces) in &objects {
        if mounted(interfaces) && drive_of(interfaces).as_ref() == Some(&drive) {
            unmount(bus, object, force)?;
        }
    }
    let flag = |key| {
        objects
            .get(&drive)
            .and_then(|drive| get(drive, DRIVE, key))
            .unwrap_or(false)
    };
    // A USB disc drive can power off too, but it is the disc that has to come out.
    let method = match (flag("CanPowerOff"), flag("Ejectable")) {
        (true, ejectable) if !(ejectable && flag("Optical")) => "PowerOff",
        (_, true) => "Eject",
        _ => return Ok(()),
    };
    bus.call_method(Some(BUS), &drive, Some(DRIVE), method, &(forced(force),))
        .map(drop)
}

/// Mounts each disk UDisks2 adds that asks to be (`HintAuto`, not `HintIgnore`), as a desktop without GVfs must, and
/// calls `changed` after each object UDisks2 adds or removes. Blocks while the bus lives: one thread per app.
pub fn follow(bus: &Connection, changed: impl Fn()) -> zbus::Result<()> {
    let rule = zbus::MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .sender(BUS)?
        .interface("org.freedesktop.DBus.ObjectManager")?
        .build();
    for message in zbus::blocking::MessageIterator::for_match_rule(rule, bus, None)? {
        let added = message.as_ref().ok().filter(|message| {
            message
                .header()
                .member()
                .is_some_and(|member| member.as_str() == "InterfacesAdded")
        });
        if let Some((object, interfaces)) = added.and_then(|message| {
            message
                .body()
                .deserialize::<(OwnedObjectPath, Interfaces)>()
                .ok()
        }) && interfaces.keys().any(|name| name.as_str() == FILESYSTEM)
        {
            mount_if_asked(bus, &object);
        }
        changed();
    }
    Ok(())
}

// The Block hints may come in an earlier signal than the Filesystem interface, so they are read from the daemon.
fn mount_if_asked(bus: &Connection, object: &OwnedObjectPath) {
    let Ok(objects) = objects(bus) else {
        return;
    };
    let Some(interfaces) = objects.get(object) else {
        return;
    };
    let flag = |key| get(interfaces, BLOCK, key).unwrap_or(false);
    let unmounted = mount_points(interfaces).is_some_and(|points| points.is_empty());
    if unmounted && flag("HintAuto") && !flag("HintIgnore") {
        let _ = mount(bus, object);
    }
}

#[cfg(test)]
mod tests;
