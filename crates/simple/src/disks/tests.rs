use std::os::unix::net::UnixStream;
use std::sync::{Arc, Mutex};

use zbus::blocking::connection::Builder;
use zbus::fdo::ObjectManager;

use super::*;

const STICK: &str = "/org/freedesktop/UDisks2/drives/Stick";
type Calls = Arc<Mutex<Vec<String>>>;

struct Block(&'static str);
#[zbus::interface(name = "org.freedesktop.UDisks2.Block")]
impl Block {
    #[zbus(property)]
    fn preferred_device(&self) -> Vec<u8> {
        format!("/dev/{}\0", self.0).into_bytes()
    }
    #[zbus(property)]
    fn id_label(&self) -> &str {
        "FOTOS"
    }
    #[zbus(property, name = "IdUUID")]
    fn id_uuid(&self) -> String {
        format!("uuid-{}", self.0)
    }
    #[zbus(property)]
    fn drive(&self) -> OwnedObjectPath {
        let drive = if self.0 == "sda1" { "/" } else { STICK };
        OwnedObjectPath::try_from(drive).unwrap()
    }
    #[zbus(property)]
    fn hint_system(&self) -> bool {
        self.0 == "sda1"
    }
}

struct Filesystem(&'static str, bool, Calls);
#[zbus::interface(name = "org.freedesktop.UDisks2.Filesystem")]
impl Filesystem {
    #[zbus(property)]
    fn mount_points(&self) -> Vec<Vec<u8>> {
        let point = format!("/media/{}\0", self.0).into_bytes();
        self.1.then_some(point).into_iter().collect()
    }
    fn mount(&mut self, options: HashMap<String, OwnedValue>) -> String {
        let asked = options
            .get("options")
            .map_or_else(String::new, |asked| asked.to_string());
        let call = format!("mount {} {asked}", self.0);
        self.2.lock().unwrap().push(call);
        self.1 = true;
        format!("/media/{}", self.0)
    }
    fn unmount(&mut self, options: HashMap<String, OwnedValue>) {
        let force = options.contains_key("force");
        let call = format!("unmount {} force={force}", self.0);
        self.2.lock().unwrap().push(call);
        self.1 = false;
    }
}

struct Drive(Calls);
#[zbus::interface(name = "org.freedesktop.UDisks2.Drive")]
impl Drive {
    #[zbus(property)]
    fn can_power_off(&self) -> bool {
        true
    }
    fn power_off(&self, _options: HashMap<String, OwnedValue>) {
        self.0.lock().unwrap().push("power off".into());
    }
}

// A stick with two mounted partitions and one that is not, beside an internal disk.
fn daemon(calls: &Calls) -> (Connection, Connection) {
    let (ours, theirs) = UnixStream::pair().unwrap();
    let calls = calls.clone();
    let serve = std::thread::spawn(move || {
        let root = "/org/freedesktop/UDisks2";
        let mut builder = Builder::async_io_unix_stream(theirs)
            .server(zbus::Guid::generate())
            .unwrap()
            .p2p()
            .serve_at(root, ObjectManager)
            .unwrap()
            .serve_at(STICK, Drive(calls.clone()))
            .unwrap();
        for (name, mounted) in [
            ("sda1", true),
            ("sdb1", true),
            ("sdb2", true),
            ("sdb3", false),
        ] {
            let path = format!("{root}/block_devices/{name}");
            builder = builder
                .serve_at(path.clone(), Block(name))
                .unwrap()
                .serve_at(path, Filesystem(name, mounted, calls.clone()))
                .unwrap();
        }
        builder.build().unwrap()
    });
    let client = Builder::async_io_unix_stream(ours).p2p().build().unwrap();
    (client, serve.join().unwrap())
}

#[test]
fn ejecting_a_disk_unmounts_all_of_its_drive_first_and_nothing_else() {
    let calls = Calls::default();
    let (bus, _daemon) = daemon(&calls);
    let listed = disks(&bus).unwrap();
    let devices: Vec<_> = listed.iter().map(|disk| disk.device.as_str()).collect();
    assert_eq!(
        devices,
        ["/dev/sda1", "/dev/sdb1", "/dev/sdb2", "/dev/sdb3"]
    );
    assert!(listed[0].system && !listed[0].ejectable);
    let stick = &listed[1];
    assert!(!stick.system && stick.ejectable);
    assert_eq!(stick.label, "FOTOS");
    assert_eq!(stick.mount_points, [PathBuf::from("/media/sdb1")]);

    assert_eq!(mounted_on_drive(&bus, &stick.id).unwrap(), 2);
    assert_eq!(mounted_on_drive(&bus, &listed[0].id).unwrap(), 0);

    eject(&bus, &stick.id, false).unwrap();
    let mut calls = calls.lock().unwrap();
    assert_eq!(calls.pop().as_deref(), Some("power off"));
    calls.sort();
    assert_eq!(
        *calls,
        ["unmount sdb1 force=false", "unmount sdb2 force=false"]
    );
}

#[test]
fn a_disk_found_by_its_uuid_is_mounted_to_read_only_when_asked() {
    let calls = Calls::default();
    let (bus, _daemon) = daemon(&calls);
    let listed = disks(&bus).unwrap();
    let disk = listed.iter().find(|disk| disk.uuid == "uuid-sdb3").unwrap();
    assert!(disk.mount_points.is_empty());

    assert_eq!(mount_read_only(&bus, &disk.id).unwrap(), "/media/sdb3");
    assert_eq!(mount(&bus, &disk.id).unwrap(), "/media/sdb3");
    assert_eq!(*calls.lock().unwrap(), ["mount sdb3 \"ro\"", "mount sdb3 "]);
}
