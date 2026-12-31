use std::collections::HashMap;
use std::io::{Read, Write};
use std::os::fd::AsFd;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use freya_clipboard::copypasta::ClipboardProvider;
use freya_engine::prelude::{AlphaType, ColorType, ImageInfo};
use nix::poll::{PollFd, PollFlags, PollTimeout, poll};
use sctk::compositor::CompositorState;
use sctk::data_device_manager::data_device::{DataDevice, DataDeviceHandler};
use sctk::data_device_manager::data_offer::{DataOfferHandler, DragOffer};
use sctk::data_device_manager::data_source::{CopyPasteSource, DataSourceHandler, DragSource};
use sctk::data_device_manager::{DataDeviceManagerState, ReadPipe, WritePipe};
use sctk::reexports::calloop::ping::Ping;
use sctk::reexports::client::protocol::wl_data_device::WlDataDevice;
use sctk::reexports::client::protocol::wl_data_device_manager::DndAction;
use sctk::reexports::client::protocol::wl_data_source::WlDataSource;
use sctk::reexports::client::protocol::wl_shm::Format;
use sctk::reexports::client::protocol::wl_surface::WlSurface;
use sctk::reexports::client::{Connection, QueueHandle};
use sctk::shm::slot::{Buffer, SlotPool};
use sctk::shm::{Shm, ShmHandler};

use std::path::PathBuf;

use freya_core::integration::{FileEventName, PlatformEvent};
use sctk::reexports::client::Proxy;
use sctk::reexports::client::backend::ObjectId;
use torin::prelude::CursorPoint;

use super::runtime::Runtime;
use super::surface::physical_point;
use crate::drag::{DragEnd, DragEnding, DragPayload, DragPicture, URI_LIST};
use crate::portal::file_uri;

const HTML: &str = "text/html";
const PNG: &str = "image/png";
// GNOME's clipboard type for files: "copy" or "cut", then one URI per line (Nautilus, Thunar and Caja read it).
const GNOME_COPIED_FILES: &str = "x-special/gnome-copied-files";
const FILE_MIMES: [&str; 2] = [URI_LIST, GNOME_COPIED_FILES];
// A reference drag (a sidebar row) carries its URI list under a type of the kit's own: no other app takes it, so a drop
// outside ends cancelled, as AppKit's source that offers nothing outside the app.
const REFERENCE: &str = "application/x-barrierkit-reference";
const DROPPED_MIMES: [&str; 2] = [URI_LIST, REFERENCE];
pub(super) const TEXT_MIMES: [&str; 3] = ["text/plain;charset=utf-8", "text/plain", "UTF8_STRING"];
const MAX_RECEIVED: usize = 16 << 20;
const RECEIVE_TIMEOUT: Duration = Duration::from_secs(1);

/// Reads another app's selection in the first of the given types it offers.
pub(crate) type Foreign = Arc<dyn Fn(&[&str]) -> Option<String> + Send + Sync>;

pub(crate) struct PendingDrop {
    target: (ObjectId, CursorPoint),
    offer: DragOffer,
    uris: Arc<OnceLock<String>>,
}

pub(crate) fn uri_list_paths(list: &str) -> Vec<PathBuf> {
    list.lines()
        .map(str::trim)
        .filter(|line| !line.starts_with('#'))
        .filter_map(crate::portal::file_path)
        .collect()
}

impl Runtime {
    fn drag_offer(&self) -> Option<DragOffer> {
        self.clipboard_device
            .as_ref()
            .and_then(|data| data.device.as_ref())
            .and_then(|device| device.data().drag_offer())
    }

    fn push_file(&mut self, name: FileEventName, file_paths: Vec<PathBuf>) {
        let Some((surface, cursor)) = self.drag_target.clone() else {
            return;
        };
        if let Some(index) = self.surface_index_by_id(&surface) {
            self.surfaces[index].app.push(PlatformEvent::File {
                name,
                cursor,
                file_paths,
            });
            self.surfaces[index].needs_redraw = true;
        }
    }

    fn hover(&mut self, surface: &WlSurface, x: f64, y: f64) {
        let Some(index) = self.surface_for(surface) else {
            return;
        };
        let cursor = physical_point((x, y), self.surfaces[index].scale);
        self.drag_target = Some((surface.id(), cursor));
        self.push_file(FileEventName::FileHover, self.hover_paths.clone());
    }

    /// The files over the app, once their list has arrived: the hover is told again with them.
    pub(crate) fn deliver_hover(&mut self) {
        let Some(list) = self.hover_uris.as_ref().and_then(|uris| uris.get()) else {
            return;
        };
        self.hover_paths = uri_list_paths(list);
        self.hover_uris = None;
        self.push_file(FileEventName::FileHover, self.hover_paths.clone());
    }

    // The offer's file list, read apart: the app itself may be the one that writes it.
    fn read_uris(&self, offer: &DragOffer, mime: &str) -> Option<Arc<OnceLock<String>>> {
        let pipe = offer.receive(mime.to_owned()).ok()?;
        let uris = Arc::new(OnceLock::new());
        let (slot, ping) = (uris.clone(), self.ping.clone());
        std::thread::spawn(move || {
            let _ = slot.set(read_capped(pipe).unwrap_or_default());
            ping.ping();
        });
        Some(uris)
    }

    pub(crate) fn start_drag(
        &mut self,
        surface: &ObjectId,
        payload: DragPayload,
        picture: Option<DragPicture>,
        reference: bool,
        on_end: Option<DragEnding>,
    ) {
        let Some(index) = self.surface_index_by_id(surface) else {
            return;
        };
        let serial = self.last_press_serial;
        let origin = self.surfaces[index].surface.clone();
        let scale = self.surfaces[index].scale;
        let Some(data) = self.clipboard_device.as_mut() else {
            return;
        };
        let Some(device) = data.device.as_ref() else {
            return;
        };
        let icon = picture
            .zip(self.shm.as_ref())
            .and_then(|(picture, shm)| drag_icon(&picture, scale, &self.compositor, shm, &self.qh));
        let mimes = match reference {
            true => vec![REFERENCE],
            false => payload.mimes(),
        };
        let source = data
            .manager
            .create_drag_and_drop_source(&self.qh, mimes, DndAction::Copy);
        source.start_drag(device, &origin, icon.as_ref().map(|(icon, _)| icon), serial);
        // The icon's buffer and offset are committed once it holds the drag icon role.
        if let Some((icon, _)) = &icon {
            icon.commit();
        }
        data.drag = Some(Drag {
            source,
            payload,
            icon,
            on_end,
            action: DndAction::empty(),
            dropped: false,
        });
    }

    // While a drag lasts the compositor keeps the pointer, so a button that reaches the app tells that it refused the
    // drag (its press had ended by then); the source hears nothing of that.
    pub(crate) fn end_refused_drag(&mut self) {
        let drag = (self.clipboard_device.as_ref()).and_then(|data| data.drag.as_ref());
        if let Some(refused) = drag.filter(|drag| !drag.dropped) {
            let source = refused.source.inner().clone();
            self.end_drag(&source, false);
        }
    }

    fn own_drag(&mut self, source: &WlDataSource) -> Option<&mut Drag> {
        (self.clipboard_device.as_mut()?.drag.as_mut()).filter(|drag| drag.source.inner() == source)
    }

    fn end_drag(&mut self, source: &WlDataSource, finished: bool) {
        if self.own_drag(source).is_none() {
            return;
        }
        let Some(drag) = (self.clipboard_device.as_mut()).and_then(|data| data.drag.take()) else {
            return;
        };
        if let Some((icon, _)) = drag.icon {
            icon.destroy();
        }
        if let Some(on_end) = drag.on_end {
            // The source offers a copy alone, so no other action comes back.
            let copied = finished && drag.action.contains(DndAction::Copy);
            // Wayland tells a drag's source no place for the drop.
            on_end(DragEnd {
                operation: crate::drag::operation_of(copied, false, false),
                location: None,
            });
        }
    }

    pub(crate) fn deliver_drop(&mut self) {
        let Some(list) = self
            .pending_drop
            .as_ref()
            .and_then(|pending| pending.uris.get().cloned())
        else {
            return;
        };
        let Some(pending) = self.pending_drop.take() else {
            return;
        };
        self.drag_target = Some(pending.target);
        for path in uri_list_paths(&list) {
            self.push_file(FileEventName::FileDrop, vec![path]);
        }
        self.push_file(FileEventName::FileHoverCancelled, Vec::new());
        pending.offer.finish();
        pending.offer.destroy();
        self.drag_target = None;
    }
}

type DragIcon = (WlSurface, Buffer);

fn drag_icon(
    picture: &DragPicture,
    scale: f64,
    compositor: &CompositorState,
    shm: &Shm,
    qh: &QueueHandle<Runtime>,
) -> Option<DragIcon> {
    let scale = scale.ceil().max(1.0) as i32;
    let icons = vec![None; picture.tiles.len()];
    let (mut raster, (left, top, ..)) = picture.raster(&icons, scale as f32)?;
    // wl_surface: a buffer's size is a multiple of its scale (invalid_size).
    let whole = |side: i32| (side + scale - 1) / scale * scale;
    let (width, height) = (whole(raster.width()), whole(raster.height()));
    let stride = width * 4;
    let mut pool = SlotPool::new((stride * height) as usize, shm).ok()?;
    let (buffer, pixels) = pool
        .create_buffer(width, height, stride, Format::Argb8888)
        .ok()?;
    let info = ImageInfo::new(
        (raster.width(), raster.height()),
        ColorType::BGRA8888,
        AlphaType::Premul,
        None,
    );
    raster
        .read_pixels(&info, pixels, stride as usize, (0, 0))
        .then_some(())?;
    buffer.activate().ok()?;
    let icon = compositor.create_surface(qh);
    icon.set_buffer_scale(scale);
    let offset = (left.round() as i32, top.round() as i32);
    // wl_surface v5 moved the offset from attach to its own request (invalid_offset).
    if icon.version() >= 5 {
        icon.offset(offset.0, offset.1);
        icon.attach(Some(buffer.wl_buffer()), 0, 0);
    } else {
        icon.attach(Some(buffer.wl_buffer()), offset.0, offset.1);
    }
    Some((icon, buffer))
}

#[derive(Default)]
struct Shared {
    own: Option<DragPayload>,
    to_publish: bool,
    foreign: Option<Foreign>,
}

#[derive(Clone)]
pub(crate) struct Clipboard {
    shared: Arc<Mutex<Shared>>,
    ping: Ping,
}

pub(crate) struct ClipboardDevice {
    pub(crate) manager: DataDeviceManagerState,
    pub(crate) device: Option<DataDevice>,
    source: Option<CopyPasteSource>,
    drag: Option<Drag>,
}

struct Drag {
    source: DragSource,
    payload: DragPayload,
    icon: Option<DragIcon>,
    on_end: Option<DragEnding>,
    action: DndAction,
    dropped: bool,
}

fn dropped_mime(offered: &[String]) -> Option<&'static str> {
    DROPPED_MIMES
        .into_iter()
        .find(|mime| offered.iter().any(|offer| offer == mime))
}

impl ClipboardDevice {
    pub(crate) fn new(manager: DataDeviceManagerState) -> Self {
        Self {
            manager,
            device: None,
            source: None,
            drag: None,
        }
    }
}

impl Clipboard {
    pub(crate) fn new(ping: Ping) -> Self {
        Self {
            shared: Arc::new(Mutex::new(Shared::default())),
            ping,
        }
    }

    pub(crate) fn set(&self, payload: DragPayload) {
        if let Ok(mut shared) = self.shared.lock() {
            shared.own = Some(payload);
            shared.to_publish = true;
        }
        self.ping.ping();
    }

    /// What the board holds: this app's own payload, else another app's files, else its text.
    pub(crate) fn payload(&self) -> Option<DragPayload> {
        let shared = self.shared.lock().ok()?;
        if let Some(own) = &shared.own {
            return Some(own.clone());
        }
        let foreign = shared.foreign.clone()?;
        drop(shared);
        let files = foreign(&FILE_MIMES)
            .map(|list| uri_list_paths(&list))
            .filter(|paths| !paths.is_empty());
        files
            .map(DragPayload::Files)
            .or_else(|| foreign(&TEXT_MIMES).map(DragPayload::Text))
    }

    pub(crate) fn set_foreign(&self, foreign: Option<Foreign>) {
        if let Ok(mut shared) = self.shared.lock() {
            shared.foreign = foreign;
        }
    }
}

impl ClipboardProvider for Clipboard {
    fn get_contents(&mut self) -> Result<String, Box<dyn std::error::Error + Send + Sync>> {
        let shared = self.shared.lock().map_err(|_| "clipboard poisoned")?;
        if let Some(own) = &shared.own {
            return Ok(own.text());
        }
        let foreign = shared.foreign.clone();
        drop(shared);
        Ok(foreign
            .and_then(|foreign| foreign(&TEXT_MIMES))
            .ok_or("the clipboard is empty")?)
    }

    fn set_contents(
        &mut self,
        text: String,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let mut shared = self.shared.lock().map_err(|_| "clipboard poisoned")?;
        shared.own = Some(DragPayload::Text(text));
        shared.to_publish = true;
        drop(shared);
        self.ping.ping();
        Ok(())
    }
}

impl Runtime {
    pub(crate) fn attach_clipboard(
        &mut self,
        seat: &sctk::reexports::client::protocol::wl_seat::WlSeat,
    ) {
        if let Some(data) = self.clipboard_device.as_mut() {
            data.device = Some(data.manager.get_data_device(&self.qh, seat));
        }
    }

    pub(crate) fn publish_clipboard(&mut self) {
        let Some(data) = self.clipboard_device.as_mut() else {
            return;
        };
        let Some(device) = &data.device else {
            return;
        };
        let Ok(mut shared) = self.clipboard.shared.lock() else {
            return;
        };
        if !std::mem::take(&mut shared.to_publish) {
            return;
        }
        let Some(mimes) = shared.own.as_ref().map(DragPayload::clipboard_mimes) else {
            return;
        };
        drop(shared);
        let source = data.manager.create_copy_paste_source(&self.qh, mimes);
        source.set_selection(device, self.last_input_serial.get());
        data.source = Some(source);
    }
}

// An offer never changes, so each type is read from its owner once: a render that asks again does not block on a transfer.
// A failed read (the owner was busy past the timeout) is tried again on the next paste.
pub(super) fn read_once(
    mime_of: impl Fn(&[&str]) -> Option<String> + Send + Sync + 'static,
    read: impl Fn(String) -> Option<String> + Send + Sync + 'static,
) -> Foreign {
    let read_mimes = Mutex::new(HashMap::<String, String>::new());
    Arc::new(move |mimes: &[&str]| {
        let mime = mime_of(mimes)?;
        let mut read_mimes = read_mimes.lock().ok()?;
        if let Some(text) = read_mimes.get(&mime) {
            return Some(text.clone());
        }
        let text = read(mime.clone())?;
        read_mimes.insert(mime, text.clone());
        Some(text)
    })
}

pub(super) fn offered_mime(offered: &[String], mimes: &[&str]) -> Option<String> {
    mimes
        .iter()
        .find(|mime| offered.iter().any(|offered| offered == *mime))
        .map(|mime| mime.to_string())
}

// The owner writes only once the compositor forwards the request, so it is flushed before the read waits.
pub(super) fn read_requested(pipe: ReadPipe, connection: &Connection) -> Option<String> {
    connection.flush().ok()?;
    read_capped(pipe)
}

// A peer chooses what it sends and when: the read stops at `MAX_RECEIVED` bytes or after `RECEIVE_TIMEOUT`.
fn read_capped(mut pipe: ReadPipe) -> Option<String> {
    let deadline = Instant::now() + RECEIVE_TIMEOUT;
    let (mut bytes, mut chunk) = (Vec::new(), [0; 64 << 10]);
    while bytes.len() < MAX_RECEIVED {
        let left = PollTimeout::try_from(deadline.checked_duration_since(Instant::now())?).ok()?;
        if poll(&mut [PollFd::new(pipe.as_fd(), PollFlags::POLLIN)], left).ok()? == 0 {
            return None;
        }
        match pipe.read(&mut chunk).ok()? {
            0 => break,
            read => bytes.extend_from_slice(&chunk[..read]),
        }
    }
    bytes.truncate(MAX_RECEIVED);
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

impl DataDeviceHandler for Runtime {
    fn enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlDataDevice,
        x: f64,
        y: f64,
        surface: &WlSurface,
    ) {
        let Some(offer) = self.drag_offer() else {
            return;
        };
        let files = offer.with_mime_types(dropped_mime);
        offer.accept_mime_type(offer.serial, files.map(str::to_owned));
        if let Some(mime) = files {
            offer.set_actions(DndAction::Copy, DndAction::Copy);
            self.hover_uris = self.read_uris(&offer, mime);
            self.hover(surface, x, y);
        }
    }

    fn leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) {
        // A compositor leaves right after a drop; views close a drop on the hover's end, so it follows the files.
        if self.pending_drop.is_none() {
            self.push_file(FileEventName::FileHoverCancelled, Vec::new());
        }
        self.drag_target = None;
        (self.hover_uris, self.hover_paths) = (None, Vec::new());
    }

    fn motion(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice, x: f64, y: f64) {
        if self.drag_target.is_some()
            && let Some(offer) = self.drag_offer()
        {
            self.hover(&offer.surface, x, y);
        }
    }

    fn selection(&mut self, connection: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) {
        let offer = self
            .clipboard_device
            .as_ref()
            .and_then(|data| data.device.as_ref())
            .and_then(|device| device.data().selection_offer());
        let connection = connection.clone();
        self.clipboard.set_foreign(offer.map(|offer| {
            let offered = offer.clone();
            read_once(
                move |mimes| offered.with_mime_types(|offered| offered_mime(offered, mimes)),
                move |mime| read_requested(offer.receive(mime).ok()?, &connection),
            )
        }));
    }

    fn drop_performed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) {
        let (Some(offer), Some(target)) = (self.drag_offer(), self.drag_target.clone()) else {
            return;
        };
        let Some(mime) = offer.with_mime_types(dropped_mime) else {
            return;
        };
        let Some(uris) = self.read_uris(&offer, mime) else {
            return;
        };
        self.pending_drop = Some(PendingDrop {
            target,
            offer,
            uris,
        });
    }
}

impl DataOfferHandler for Runtime {
    fn source_actions(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &mut DragOffer,
        _: DndAction,
    ) {
    }

    fn selected_action(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &mut DragOffer,
        _: DndAction,
    ) {
    }
}

impl DataSourceHandler for Runtime {
    fn accept_mime(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlDataSource,
        _: Option<String>,
    ) {
    }

    fn send_request(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        source: &WlDataSource,
        mime: String,
        mut pipe: WritePipe,
    ) {
        let dragged = self
            .clipboard_device
            .as_ref()
            .and_then(|data| data.drag.as_ref())
            .filter(|drag| drag.source.inner() == source)
            .map(|drag| drag.payload.bytes(&mime));
        if let Some(bytes) = dragged {
            std::thread::spawn(move || {
                if let Err(error) = pipe.write_all(&bytes) {
                    tracing::warn!(%error, "BarrierKit: could not send the dragged data");
                }
            });
            return;
        }
        let own = self
            .clipboard
            .shared
            .lock()
            .ok()
            .and_then(|shared| shared.own.as_ref().map(|payload| payload.bytes(&mime)));
        if let Some(bytes) = own {
            std::thread::spawn(move || {
                if let Err(error) = pipe.write_all(&bytes) {
                    tracing::warn!(%error, "clipboard: could not send the data");
                }
            });
        }
    }

    fn cancelled(&mut self, _: &Connection, _: &QueueHandle<Self>, source: &WlDataSource) {
        self.end_drag(source, false);
        let Some(data) = self.clipboard_device.as_mut() else {
            return;
        };
        if data
            .source
            .as_ref()
            .is_some_and(|current| current.inner() == source)
        {
            data.source = None;
            if let Ok(mut shared) = self.clipboard.shared.lock() {
                shared.own = None;
            }
        }
    }

    fn dnd_dropped(&mut self, _: &Connection, _: &QueueHandle<Self>, source: &WlDataSource) {
        if let Some(drag) = self.own_drag(source) {
            drag.dropped = true;
        }
    }

    fn dnd_finished(&mut self, _: &Connection, _: &QueueHandle<Self>, source: &WlDataSource) {
        self.end_drag(source, true);
    }

    fn action(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        source: &WlDataSource,
        action: DndAction,
    ) {
        if let Some(drag) = self.own_drag(source) {
            drag.action = action;
        }
    }
}

impl DragPayload {
    pub(crate) fn mimes(&self) -> Vec<&'static str> {
        match self {
            DragPayload::Files(_) => std::iter::once(URI_LIST).chain(TEXT_MIMES).collect(),
            DragPayload::Text(_) => TEXT_MIMES.to_vec(),
            DragPayload::Html { .. } => TEXT_MIMES.into_iter().chain([HTML]).collect(),
            DragPayload::Image(_) => vec![PNG],
        }
    }

    fn clipboard_mimes(&self) -> Vec<&'static str> {
        let gnome = matches!(self, DragPayload::Files(_)).then_some(GNOME_COPIED_FILES);
        self.mimes().into_iter().chain(gnome).collect()
    }

    fn text(&self) -> String {
        String::from_utf8_lossy(&self.bytes(TEXT_MIMES[0])).into_owned()
    }

    pub(crate) fn bytes(&self, mime: &str) -> Vec<u8> {
        match self {
            // Finder has no Cut for files, so the board always offers a copy.
            DragPayload::Files(paths) if mime == GNOME_COPIED_FILES => {
                std::iter::once("copy".to_owned())
                    .chain(paths.iter().map(|path| file_uri(path)))
                    .collect::<Vec<_>>()
                    .join("\n")
                    .into_bytes()
            }
            DragPayload::Files(paths) if mime == URI_LIST || mime == REFERENCE => paths
                .iter()
                .map(|path| file_uri(path) + "\r\n")
                .collect::<String>()
                .into_bytes(),
            DragPayload::Files(paths) => paths
                .iter()
                .map(|path| path.to_string_lossy())
                .collect::<Vec<_>>()
                .join("\n")
                .into_bytes(),
            DragPayload::Html { html, .. } if mime == HTML => html.clone().into_bytes(),
            DragPayload::Text(text) | DragPayload::Html { text, .. } => text.clone().into_bytes(),
            DragPayload::Image(bytes) => bytes.clone(),
        }
    }
}

sctk::delegate_data_device!(Runtime);

impl ShmHandler for Runtime {
    fn shm_state(&mut self) -> &mut Shm {
        self.shm
            .as_mut()
            .expect("wl_shm sends events only once it is bound")
    }
}

sctk::delegate_shm!(Runtime);

#[cfg(test)]
mod drag_tests {
    use std::os::fd::OwnedFd;

    use super::*;

    #[test]
    fn a_reference_drag_drops_its_files_only_into_the_kit() {
        let offered = |mimes: &[&str]| {
            mimes
                .iter()
                .map(|mime| mime.to_string())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            dropped_mime(&offered(&[URI_LIST, "text/plain"])),
            Some(URI_LIST)
        );
        assert_eq!(dropped_mime(&offered(&[REFERENCE])), Some(REFERENCE));
        assert_eq!(dropped_mime(&offered(&["text/plain"])), None);
        let payload = DragPayload::Files(vec![PathBuf::from("/tmp/a b")]);
        assert_eq!(payload.bytes(REFERENCE), payload.bytes(URI_LIST));
    }

    #[test]
    fn a_peer_that_never_writes_times_out() {
        let (reader, _writer) = std::io::pipe().unwrap();
        assert_eq!(read_capped(ReadPipe::from(OwnedFd::from(reader))), None);
    }
}
