use std::sync::Mutex;

use futures_channel::oneshot;
use sctk::reexports::client::backend::ObjectId;
use sctk::reexports::client::{Connection, Dispatch, Proxy, QueueHandle};
use wayland_protocols::xdg::foreign::zv2::client::zxdg_exported_v2::{self, ZxdgExportedV2};
use wayland_protocols::xdg::foreign::zv2::client::zxdg_exporter_v2::{self, ZxdgExporterV2};
use wayland_protocols::xdg::foreign::zv2::client::zxdg_imported_v2::{self, ZxdgImportedV2};
use wayland_protocols::xdg::foreign::zv2::client::zxdg_importer_v2::{self, ZxdgImporterV2};

use super::runtime::Runtime;

type Reply = Mutex<Option<oneshot::Sender<String>>>;

impl Dispatch<ZxdgExportedV2, Reply, Runtime> for Runtime {
    fn event(
        _: &mut Runtime,
        _: &ZxdgExportedV2,
        event: zxdg_exported_v2::Event,
        reply: &Reply,
        _: &Connection,
        _: &QueueHandle<Runtime>,
    ) {
        let reply = reply.lock().ok().and_then(|mut reply| reply.take());
        if let (zxdg_exported_v2::Event::Handle { handle }, Some(reply)) = (event, reply) {
            let _ = reply.send(format!("wayland:{handle}"));
        }
    }
}

impl Dispatch<ZxdgImportedV2, ObjectId, Runtime> for Runtime {
    fn event(
        runtime: &mut Runtime,
        _: &ZxdgImportedV2,
        event: zxdg_imported_v2::Event,
        window: &ObjectId,
        _: &Connection,
        _: &QueueHandle<Runtime>,
    ) {
        if let zxdg_imported_v2::Event::Destroyed = event
            && let Some(surface) =
                (runtime.surfaces.iter_mut()).find(|surface| surface.surface.id() == *window)
        {
            surface.sheet = None;
        }
    }
}

impl Dispatch<ZxdgExporterV2, (), Runtime> for Runtime {
    fn event(
        _: &mut Runtime,
        _: &ZxdgExporterV2,
        _: zxdg_exporter_v2::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Runtime>,
    ) {
    }
}

impl Dispatch<ZxdgImporterV2, (), Runtime> for Runtime {
    fn event(
        _: &mut Runtime,
        _: &ZxdgImporterV2,
        _: zxdg_importer_v2::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Runtime>,
    ) {
    }
}
