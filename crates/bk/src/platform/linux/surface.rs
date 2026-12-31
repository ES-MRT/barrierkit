use std::{fmt::Debug, rc::Rc};

use sctk::reexports::protocols::xdg::shell::client::xdg_popup::XdgPopup;

use freya_core::{integration::PlatformEvent, prelude::Color};

use crate::platform::RunError;
use sctk::{
    compositor::{CompositorHandler, CompositorState, Region},
    reexports::{
        client::{
            Connection, Dispatch, Proxy, QueueHandle,
            backend::ObjectId,
            protocol::{wl_callback::WlCallback, wl_output, wl_surface::WlSurface},
        },
        protocols::wp::fractional_scale::v1::client::{
            wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1,
            wp_fractional_scale_v1::{Event as FractionalScaleEvent, WpFractionalScaleV1},
        },
        protocols::wp::viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter},
    },
    shell::{
        wlr_layer::LayerSurface,
        xdg::{
            XdgSurface,
            popup::Popup,
            window::{Window, WindowConfigure},
        },
    },
};
use torin::prelude::CursorPoint;
use wayland_protocols::wp::keyboard_shortcuts_inhibit::zv1::client::zwp_keyboard_shortcuts_inhibitor_v1::ZwpKeyboardShortcutsInhibitorV1;
use wayland_protocols::xdg::dialog::v1::client::xdg_dialog_v1::XdgDialogV1;
use wayland_protocols::xdg::foreign::zv2::client::zxdg_exported_v2::ZxdgExportedV2;
use wayland_protocols::xdg::foreign::zv2::client::zxdg_imported_v2::ZxdgImportedV2;
use wayland_protocols_plasma::appmenu::client::org_kde_kwin_appmenu::OrgKdeKwinAppmenu;

use super::{
    chrome_surface::{ChromeHost, ChromeSurface},
    runtime::{Runtime, WindowContext},
    vulkan::{Graphics, GraphicsShared},
};
use crate::platform::{
    app::AppInstance, backdrop::Pass, glass::Rects, linux::popup::PopupInfo, tab_group::TabGroup,
};

/// What makes a window a sheet. A `SurfaceWindow` drops it after its role: without it before the toplevel goes, the
/// compositor closes the sheet as a window on its own, with its parent out of focus.
pub(crate) struct Sheet {
    pub(crate) dialog: XdgDialogV1,
    pub(crate) imported: Option<ZxdgImportedV2>,
}

impl Drop for Sheet {
    fn drop(&mut self) {
        self.dialog.destroy();
        if let Some(imported) = &self.imported {
            imported.destroy();
        }
    }
}

pub struct SurfaceWindow {
    pub surface: WlSurface,
    pub role: SurfaceRole,
    pub(crate) popup: Option<PopupInfo>,
    pub(crate) shared: Rc<GraphicsShared>,
    pub(crate) graphics: Option<Graphics>,
    pub(crate) app: ShownApp,
    pub logical_size: (u32, u32),
    pub(crate) buffer_size: (u32, u32),
    pub scale: f64,
    pub output: Option<ObjectId>,
    pub needs_redraw: bool,
    pub(crate) frame_pending: bool,
    pub(crate) pending_motion: Option<PlatformEvent>,
    pub(crate) draw_count: u64,
    failing: bool,
    pub(crate) opaque_region: Option<((u32, u32), Rects)>,
    pub(crate) glass_holes: Rects,
    pub(crate) knobs_style: Option<crate::platform::linux::window_style::LimitlessWindowStyleV1>,
    pub(crate) effects: Option<crate::platform::linux::effects::Effects>,
    pub(crate) behind_window: Option<crate::platform::linux::effects::LimitlessVisualEffectV1>,
    pub(crate) glass: Option<crate::platform::linux::effects::LimitlessGlassEffectV1>,
    pub(crate) pending_configure: Option<(WindowConfigure, u32)>,
    pub(crate) sized_by_compositor: bool,
    pub(crate) appmenu: Option<OrgKdeKwinAppmenu>,
    pub(crate) menu_handle: Option<crate::main_menu::MenuHandle>,
    pub(crate) status_handle: Option<crate::main_menu::MenuHandle>,
    pub(crate) fractional: Option<WpFractionalScaleV1>,
    pub(crate) viewport: Option<WpViewport>,
    pub(crate) context: Option<WindowContext>,
    pub(crate) glass_notice: Option<super::focus::LimitlessFocusSurfaceV1>,
    pub(crate) sheet: Option<Sheet>,
    pub(crate) exported: Option<ZxdgExportedV2>,
    pub(crate) shortcuts_inhibitor: Option<ZwpKeyboardShortcutsInhibitorV1>,
    pub(crate) chrome_host: Option<ChromeHost>,
    pub(crate) chromes: Vec<ChromeSurface>,
    pub(crate) leaving: Vec<ChromeSurface>,
    pub(crate) closing: Vec<ChromeSurface>,
    pub(crate) tabs: Option<TabGroup<ObjectId>>,
    pub(crate) parked: Vec<ParkedTab>,
    pub(crate) tab_bar_shown: bool,
}

pub(crate) struct ShownApp(Option<AppInstance>);

impl ShownApp {
    pub(crate) fn take(&mut self) -> Option<AppInstance> {
        self.0.take()
    }
}

impl std::ops::Deref for ShownApp {
    type Target = AppInstance;

    fn deref(&self) -> &AppInstance {
        self.0
            .as_ref()
            .expect("a window shows its view until it drops")
    }
}

impl std::ops::DerefMut for ShownApp {
    fn deref_mut(&mut self) -> &mut AppInstance {
        self.0
            .as_mut()
            .expect("a window shows its view until it drops")
    }
}

pub(crate) struct ParkedTab {
    pub(crate) app: AppInstance,
    pub(crate) context: Option<WindowContext>,
    pub(crate) menu_handle: Option<crate::main_menu::MenuHandle>,
}

impl ParkedTab {
    pub(crate) fn id(&self) -> Option<&ObjectId> {
        self.context
            .as_ref()
            .map(|context| &context.controls.surface_id)
    }
}

#[cfg(feature = "shell")]
pub trait ExtensionRole: Debug {
    fn as_any(&self) -> &dyn std::any::Any;

    fn parent_popup(&self, _popup: &XdgPopup) -> bool {
        false
    }

    /// True for a surface that takes the clicks itself while a popup is open, as a menu bar that switches menus.
    fn keeps_popups_on_click(&self) -> bool {
        false
    }
}

#[derive(Debug)]
pub enum SurfaceRole {
    #[cfg(feature = "shell")]
    Extension(Box<dyn ExtensionRole>),
    Window(Window),
    Popup(Popup),
    Desktop(LayerSurface),
}

impl SurfaceRole {
    // xdg_popup: a popup of a layer surface gets its parent from zwlr_layer_surface_v1.get_popup.
    pub(crate) fn parent_popup(&self, popup: &XdgPopup) -> bool {
        match self {
            #[cfg(feature = "shell")]
            SurfaceRole::Extension(role) => role.parent_popup(popup),
            SurfaceRole::Desktop(layer) => {
                layer.get_popup(popup);
                true
            }
            _ => false,
        }
    }

    pub(crate) fn closes_popups_on_click(&self) -> bool {
        match self {
            #[cfg(feature = "shell")]
            SurfaceRole::Extension(role) => !role.keeps_popups_on_click(),
            SurfaceRole::Popup(_) => false,
            _ => true,
        }
    }
}

#[cfg(feature = "shell")]
impl SurfaceRole {
    pub fn as_extension_role<T: 'static>(&self) -> Option<&T> {
        match self {
            SurfaceRole::Extension(role) => role.as_any().downcast_ref::<T>(),
            _ => None,
        }
    }
}

#[cfg(debug_assertions)]
fn simulated_device_loss(draw_count: u64) -> bool {
    static LOSE_AT: std::sync::LazyLock<Option<u64>> = std::sync::LazyLock::new(|| {
        std::env::var("BARRIERKIT_LOSE_DEVICE_AT")
            .ok()?
            .parse()
            .ok()
    });
    static FIRED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    LOSE_AT.is_some_and(|at| draw_count >= at)
        && !FIRED.swap(true, std::sync::atomic::Ordering::Relaxed)
}

impl SurfaceWindow {
    pub(crate) fn request_frame_callback(&mut self, qh: &QueueHandle<Runtime>) {
        // ext-session-lock-v1: a commit without a buffer is a protocol error (null_buffer).
        if !self.frame_pending && self.draw_count > 0 {
            self.frame_pending = true;
            let _callback: WlCallback = self.surface.frame(qh, self.surface.clone());
            self.surface.commit();
        }
    }

    pub(crate) fn request_redraw(&mut self, qh: &QueueHandle<Runtime>) {
        self.needs_redraw = true;
        self.request_frame_callback(qh);
    }

    pub(crate) fn draw_with_callback(
        &mut self,
        compositor: &CompositorState,
        qh: &QueueHandle<Runtime>,
    ) {
        // Mutter answers a frame request that follows the buffer's commit a refresh late: it rides that commit.
        self.frame_pending = true;
        let _callback: WlCallback = self.surface.frame(qh, self.surface.clone());
        if !self.draw(compositor) {
            self.surface.commit();
        }
    }

    pub fn draw_after_configure(
        &mut self,
        compositor: &CompositorState,
        qh: &QueueHandle<Runtime>,
    ) {
        // An acked size must arrive with a buffer: an empty commit would apply it to the old one
        // (wl_surface.invalid_size, ext_session_lock_surface_v1.dimensions_mismatch).
        // A first draw that fails gets no frame callback to retry it; one swapchain recreation is free.
        if (self.draw_count == 0 || self.needs_redraw)
            && !self.draw(compositor)
            && self.draw_count == 0
        {
            let _ = self.draw(compositor);
        }
        // The ticker fires in the frame callback, so every draw asks for one.
        self.request_frame_callback(qh);
    }

    pub fn configure(&mut self, size: (u32, u32), scale: f64) {
        if size.0 == 0 || size.1 == 0 {
            return;
        }
        let buffer_size = buffer_size(size, scale);

        if self.graphics.is_none() {
            self.graphics = Some(Graphics::new(self.shared.clone()));
        }
        let Some(graphics) = self.graphics.as_mut() else {
            return;
        };
        if let Err(error) = graphics.configure(&self.surface, buffer_size) {
            tracing::error!("BarrierKit: {error}");
            if self.buffer_size.0 > 0 && self.buffer_size.1 > 0 {
                self.app.resize(self.buffer_size, self.scale);
            }
            self.needs_redraw = true;
            return;
        }
        self.logical_size = size;
        self.scale = scale;
        self.buffer_size = buffer_size;
        if self.fractional.is_some() && self.viewport.is_some() {
            self.surface.set_buffer_scale(1);
            if let Some(viewport) = &self.viewport {
                viewport.set_destination(size.0 as i32, size.1 as i32);
            }
        } else {
            self.surface.set_buffer_scale(scale.round().max(1.0) as i32);
        }
        self.app.resize(self.buffer_size, scale);
        if let SurfaceRole::Window(window) = &self.role {
            window
                .xdg_surface()
                .set_window_geometry(0, 0, size.0 as i32, size.1 as i32);
        }
        if let (SurfaceRole::Popup(popup), Some(margin)) = (
            &self.role,
            self.popup
                .as_ref()
                .map(|info| info.margin)
                .filter(|margin| *margin > 0),
        ) {
            popup.xdg_surface().set_window_geometry(
                margin as i32,
                margin as i32,
                size.0.saturating_sub(2 * margin) as i32,
                size.1.saturating_sub(2 * margin) as i32,
            );
        }
        self.needs_redraw = true;
    }

    pub(crate) fn draw(&mut self, compositor: &CompositorState) -> bool {
        let _draw = tracing::trace_span!("draw").entered();
        #[cfg(debug_assertions)]
        if simulated_device_loss(self.draw_count) {
            return self.draw_failed(RunError::DeviceLost);
        }
        let hud = self
            .context
            .as_ref()
            .is_some_and(|context| context.controls.hud);
        let background = if hud {
            crate::theme::color(ctdesign::HUD_BACKGROUND)
        } else if self
            .context
            .as_ref()
            .is_some_and(|context| context.controls.draws_frame())
        {
            Color::TRANSPARENT
        } else if matches!(&self.role, SurfaceRole::Window(_)) {
            let resolved = *self.app.resolved.read();
            crate::theme::color(crate::theme::surface_background(&resolved))
        } else {
            Color::TRANSPARENT
        };
        let Some(graphics) = self.graphics.as_mut() else {
            return false;
        };
        if let Err(error) = tracing::trace_span!("acquire").in_scope(|| graphics.acquire()) {
            return self.draw_failed(error);
        }
        tracing::debug!(
            target: "bk::resize",
            surface = ?self.surface.id(),
            draws = self.draw_count + 1,
            role = ?self.role,
            "draw start"
        );
        {
            let _layout = tracing::trace_span!("layout").entered();
            self.app.layout();
            self.send_bar_top();
            self.app.pump();
        }
        self.flush_glass();
        self.flush_knobs();
        self.sync_chromes();
        self.declare_opaque(compositor, background);
        for chrome in &mut self.chromes {
            let Some(chrome) = chrome.graphics.as_mut() else {
                continue;
            };
            if let Err(error) = chrome.acquire() {
                self.chromes.clear();
                return self.draw_failed(error);
            }
        }
        {
            let _render = tracing::trace_span!("render").entered();
            let scale = self.scale;
            let nodes: Vec<_> = self
                .chromes
                .iter()
                .map(|chrome| chrome.nodes.clone())
                .collect();
            let app: &mut AppInstance = &mut self.app;
            let chromes = &mut self.chromes;
            let Some(content) = self
                .graphics
                .as_mut()
                .and_then(|graphics| graphics.skia.as_mut())
            else {
                return false;
            };
            crate::platform::backdrop::render_passes(&mut app.tree, &nodes, |pass, tree| {
                let (canvas, background, origin) = match pass {
                    Pass::Content => (content.canvas(), background, (0, 0)),
                    Pass::Chrome(index) => {
                        let chrome = &mut chromes[index];
                        let Some(skia) = chrome.graphics.as_mut().and_then(|g| g.skia.as_mut())
                        else {
                            return;
                        };
                        (skia.canvas(), Color::TRANSPARENT, chrome.placement.origin)
                    }
                };
                crate::platform::backdrop::render_pass(
                    &mut app.font_collection,
                    &app.font_manager,
                    tree,
                    canvas,
                    scale,
                    origin,
                    background,
                );
            });
        }
        let Some(graphics) = self.graphics.as_mut() else {
            return false;
        };
        let swap_start = std::time::Instant::now();
        let chrome_failure = self
            .chromes
            .iter_mut()
            .filter_map(|chrome| chrome.graphics.as_mut()?.present().err())
            .last();
        if let Err(error) = tracing::trace_span!("present").in_scope(|| graphics.present()) {
            return self.draw_failed(error);
        }
        if let Some(error) = chrome_failure {
            self.chromes.clear();
            return self.draw_failed(error);
        }
        self.draw_count += 1;
        #[cfg(feature = "tracy")]
        frame_mark();
        let swap_us = swap_start.elapsed().as_micros() as u64;
        tracing::debug!(
            target: "bk::resize",
            surface = ?self.surface.id(),
            draws = self.draw_count,
            swap_us,
            "swap done (buffer committed)"
        );
        self.needs_redraw = false;
        self.failing = false;
        true
    }

    // Vulkan: a lost surface needs a new VkSurfaceKHR and swapchain; a lost device ends the run.
    fn draw_failed(&mut self, error: RunError) -> bool {
        match error {
            RunError::SurfaceLost => {
                self.graphics = None;
                let (size, scale) = (self.logical_size, self.scale);
                self.configure(size, scale);
            }
            RunError::DeviceLost => self.shared.lost.set(true),
            _ => {}
        }
        if !self.failing && !matches!(error, RunError::Vulkan(super::vulkan::OUT_OF_DATE)) {
            tracing::warn!(%error, surface = ?self.surface.id(), "BarrierKit: drawing failed");
        }
        self.failing = true;
        false
    }
}

impl SurfaceWindow {
    fn declare_opaque(&mut self, compositor: &CompositorState, background: Color) {
        let opaque =
            (background.a() == u8::MAX).then(|| (self.logical_size, self.glass_holes.clone()));
        if opaque == self.opaque_region {
            return;
        }
        let region = opaque.as_ref().and_then(|((width, height), holes)| {
            let region = Region::new(compositor).ok()?;
            region.add(0, 0, *width as i32, *height as i32);
            for &(x, y, hole_width, hole_height) in holes {
                region.subtract(x, y, hole_width, hole_height);
            }
            Some(region)
        });
        self.surface
            .set_opaque_region(region.as_ref().map(Region::wl_region));
        self.opaque_region = opaque;
    }
}

impl SurfaceWindow {
    /// Shows `tab` in this window and gives back the tab it showed; the focus notice stays with the surface.
    pub(crate) fn present(&mut self, mut tab: ParkedTab) -> ParkedTab {
        std::mem::swap(&mut *self.app, &mut tab.app);
        std::mem::swap(&mut self.context, &mut tab.context);
        std::mem::swap(&mut self.menu_handle, &mut tab.menu_handle);
        if let (Some(shown), Some(left)) = (&mut self.context, &mut tab.context) {
            shown.focus_notice = left.focus_notice.take();
        }
        if self.buffer_size.0 > 0 && self.buffer_size.1 > 0 {
            self.app.resize(self.buffer_size, self.scale);
        }
        self.needs_redraw = true;
        tab
    }

    pub(crate) fn shown_id(&self) -> Option<&ObjectId> {
        self.context
            .as_ref()
            .map(|context| &context.controls.surface_id)
    }

    pub(crate) fn holds_tab(&self, id: &ObjectId) -> bool {
        self.shown_id() == Some(id) || self.parked.iter().any(|tab| tab.id() == Some(id))
    }
}

impl Drop for SurfaceWindow {
    fn drop(&mut self) {
        let menus = [self.menu_handle.take(), self.status_handle.take()];
        for path in menus.into_iter().flatten().filter_map(|menu| menu.path()) {
            crate::platform::linux::dbusmenu::server::unregister(&path);
        }
        if let Some(appmenu) = self.appmenu.take() {
            appmenu.release();
        }
        self.close_chromes();
        // The swapchain must go before the role destroys the wl_surface (vkCreateWaylandSurfaceKHR).
        self.graphics = None;
        if let Some(fractional) = self.fractional.take() {
            fractional.destroy();
        }
        if let Some(viewport) = self.viewport.take() {
            viewport.destroy();
        }
        if let Some(notice) = self.context.take().and_then(|context| context.focus_notice) {
            notice.destroy();
        }
        if let Some(notice) = self.glass_notice.take() {
            notice.destroy();
        }
        if let Some(exported) = self.exported.take() {
            exported.destroy();
        }
        if let Some(inhibitor) = self.shortcuts_inhibitor.take() {
            inhibitor.destroy();
        }
        if let Some(material) = self.behind_window.take() {
            material.destroy();
        }
        if let Some(glass) = self.glass.take() {
            glass.destroy();
        }
    }
}

impl Runtime {
    pub fn surface_window(
        &self,
        surface: WlSurface,
        role: SurfaceRole,
        app: AppInstance,
    ) -> SurfaceWindow {
        let fractional = self
            .fractional_manager
            .as_ref()
            .map(|manager| manager.get_fractional_scale(&surface, &self.qh, surface.id()));
        let viewport = self
            .viewporter
            .as_ref()
            .map(|viewporter| viewporter.get_viewport(&surface, &self.qh, surface.id()));
        SurfaceWindow {
            chrome_host: self.chrome_host(&role),
            chromes: Vec::new(),
            leaving: Vec::new(),
            closing: Vec::new(),
            surface,
            role,
            popup: None,
            shared: self.graphics.clone(),
            graphics: None,
            app: ShownApp(Some(app)),
            logical_size: (0, 0),
            buffer_size: (0, 0),
            scale: 1.0,
            output: None,
            needs_redraw: true,
            frame_pending: false,
            pending_motion: None,
            draw_count: 0,
            failing: false,
            opaque_region: None,
            glass_holes: Vec::new(),
            knobs_style: self.knobs_style(),
            effects: self.effects.clone(),
            behind_window: None,
            glass: None,
            pending_configure: None,
            sized_by_compositor: false,
            appmenu: None,
            menu_handle: None,
            status_handle: None,
            fractional,
            viewport,
            context: None,
            glass_notice: None,
            sheet: None,
            exported: None,
            shortcuts_inhibitor: None,
            tabs: None,
            parked: Vec::new(),
            tab_bar_shown: false,
        }
    }
}

impl CompositorHandler for Runtime {
    fn scale_factor_changed(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        surface: &WlSurface,
        scale_factor: i32,
    ) {
        let Some(index) = self.surface_for(surface) else {
            return;
        };
        if self.surfaces[index].fractional.is_some() {
            return;
        }
        let scale = scale_factor.max(1) as f64;
        let window = &mut self.surfaces[index];
        if window.scale != scale {
            window.scale = scale;
            if window.logical_size.0 > 0 {
                let size = window.logical_size;
                window.configure(size, scale);
                // xdg_surface: a buffer before the first configure is an error (unconfigured_buffer).
                if window.draw_count > 0 {
                    window.draw_after_configure(&self.compositor, qh);
                }
            }
        }
    }

    fn transform_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlSurface,
        _: wl_output::Transform,
    ) {
    }

    fn frame(&mut self, _: &Connection, qh: &QueueHandle<Self>, surface: &WlSurface, _: u32) {
        let Some(index) = self.surface_for(surface) else {
            return;
        };
        let window = &mut self.surfaces[index];
        window.frame_pending = false;
        window.close_left_chromes();
        // Animations step at the start of each refresh, so each frame shows them at its own time.
        window.app.ticker_sender.notify();
        let moved = window.pending_motion.take();
        let hover_changed = moved.is_some();
        if let Some(motion) = moved {
            window.app.push(motion);
        }
        window.needs_redraw |= window.app.pump();
        let drawn = window.draw_count;
        self.apply_pending_window_configures();
        if hover_changed {
            self.sync_cursor();
        }
        let window = &mut self.surfaces[index];
        if window.needs_redraw {
            window.draw_with_callback(&self.compositor, qh);
        }
        // The ticker fires in the frame callback, so every draw asks for one.
        if window.needs_redraw || window.draw_count != drawn || !window.closing.is_empty() {
            window.request_frame_callback(qh);
        }
    }

    fn surface_enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }

    fn surface_leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }
}

pub(crate) fn buffer_size(logical: (u32, u32), scale: f64) -> (u32, u32) {
    (
        (logical.0 as f64 * scale).round().max(1.0) as u32,
        (logical.1 as f64 * scale).round().max(1.0) as u32,
    )
}

pub(crate) fn physical_point(position: (f64, f64), scale: f64) -> CursorPoint {
    CursorPoint::from((position.0 * scale, position.1 * scale))
}
impl Dispatch<WpFractionalScaleManagerV1, (), Runtime> for Runtime {
    fn event(
        _: &mut Runtime,
        _: &WpFractionalScaleManagerV1,
        _: <WpFractionalScaleManagerV1 as Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Runtime>,
    ) {
    }
}

impl Dispatch<WpFractionalScaleV1, ObjectId, Runtime> for Runtime {
    fn event(
        state: &mut Runtime,
        _: &WpFractionalScaleV1,
        event: FractionalScaleEvent,
        surface_id: &ObjectId,
        _: &Connection,
        qh: &QueueHandle<Runtime>,
    ) {
        let FractionalScaleEvent::PreferredScale { scale } = event else {
            return;
        };
        let scale = f64::from(scale) / 120.0;
        let Some(index) = state.surface_index_by_id(surface_id) else {
            return;
        };
        let window = &mut state.surfaces[index];
        window.scale = scale;
        if window.logical_size.0 > 0 {
            let size = window.logical_size;
            window.configure(size, scale);
        }
        window.request_redraw(qh);
    }
}

impl Dispatch<WpViewporter, (), Runtime> for Runtime {
    fn event(
        _: &mut Runtime,
        _: &WpViewporter,
        _: <WpViewporter as Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Runtime>,
    ) {
    }
}

impl Dispatch<WpViewport, ObjectId, Runtime> for Runtime {
    fn event(
        _: &mut Runtime,
        _: &WpViewport,
        _: <WpViewport as Proxy>::Event,
        _: &ObjectId,
        _: &Connection,
        _: &QueueHandle<Runtime>,
    ) {
    }
}

#[cfg(feature = "tracy")]
fn frame_mark() {
    if let Some(client) = tracing_tracy::client::Client::running() {
        client.frame_mark();
    }
}
