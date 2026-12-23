use std::sync::Mutex;

use freya_core::prelude::WritableUtils;
use sctk::{
    compositor::Surface,
    delegate_layer,
    reexports::client::{Connection, Proxy, QueueHandle, protocol::wl_output::WlOutput},
    shell::{
        WaylandSurface,
        wlr_layer::{
            Anchor, KeyboardInteractivity, Layer, LayerShellHandler, LayerSurface,
            LayerSurfaceConfigure, SurfaceKind,
        },
    },
};

use crate::app::Requests;
use crate::platform::{
    WindowFactory, WindowStatus,
    linux::{
        dbusmenu::server::unregister,
        runtime::{Runtime, WindowContext},
        surface::{SurfaceRole, SurfaceWindow},
        window::keeps_running,
    },
};

// zwlr_layer_surface_v1: keyboard_interactivity on_demand is new in version 4.
const ON_DEMAND_SINCE: u32 = 4;

impl Runtime {
    pub(super) fn set_desktop(&mut self, desktop: Option<WindowFactory>) {
        if desktop.is_some() && self.layer_shell.is_none() {
            tracing::warn!("zwlr_layer_shell_v1 unavailable; the desktop does not open");
        }
        self.desktop = desktop;
    }

    pub(super) fn has_desktop(&self) -> bool {
        self.desktop.is_some() && self.layer_shell.is_some()
    }

    // With no window open Finder's desktop runs its Dock menu's items; before the first output they wait.
    pub(super) fn run_on_desktop(&self, requests: &Mutex<Requests>) {
        let desktops = || {
            self.surfaces
                .iter()
                .filter(|surface| matches!(surface.role, SurfaceRole::Desktop(_)))
        };
        let active = |surface: &&SurfaceWindow| {
            surface
                .context
                .as_ref()
                .is_some_and(|context| context.controls.status.peek().activated)
        };
        let Some(desktop) = desktops().find(active).or_else(|| desktops().next()) else {
            return;
        };
        let actions = requests
            .lock()
            .map(|mut pending| std::mem::take(&mut pending.actions))
            .unwrap_or_default();
        // shortcut: the activation token is dropped, as an action's window does not say it is that action's; keep it
        // when a compositor with layer-shell and focus-stealing prevention needs it.
        for (action, _) in actions {
            desktop.app.menu_actions.dispatch(&action);
        }
    }

    // One layer surface per output, on Bottom, as xfdesktop and COSMIC; it reaches under the Dock as Finder's desktop
    // window does, and stops at the menu bar (fushi docs/desktop.md §6).
    pub(super) fn open_desktop(&mut self, output: &WlOutput) {
        let (Some(desktop), Some(layer_shell)) = (&self.desktop, &self.layer_shell) else {
            return;
        };
        let surface = match Surface::new(&self.compositor, &self.qh) {
            Ok(surface) => surface,
            Err(error) => {
                tracing::error!(%error, "BarrierKit: could not create the desktop's surface");
                return;
            }
        };
        let wl_surface = surface.wl_surface().clone();
        let (options, app) = desktop();
        let layer = layer_shell.create_layer_surface(
            &self.qh,
            surface,
            Layer::Bottom,
            Some("desktop"),
            Some(output),
        );
        layer.set_anchor(Anchor::all());
        layer.set_exclusive_zone(-1);
        layer.set_margin(ctdesign::MENUBAR_HEIGHT, 0, 0, 0);
        if let SurfaceKind::Wlr(wlr) = layer.kind()
            && wlr.version() >= ON_DEMAND_SINCE
        {
            layer.set_keyboard_interactivity(KeyboardInteractivity::OnDemand);
        }
        layer.commit();
        let (app, controls, menu_handle, resolved) =
            self.tab_parts(wl_surface.id(), app, &options, false);
        let focus_notice = self.focus_notice(&wl_surface, &controls);
        let mut window = self.surface_window(wl_surface, SurfaceRole::Desktop(layer), app);
        window.output = Some(output.id());
        window.menu_handle = menu_handle;
        window.context = Some(WindowContext {
            controls,
            app_id: options.app_id,
            state: String::new(),
            focus_notice,
            resolved,
            wallpaper: None,
            parent: None,
            key_only_if_needed: false,
            modal: false,
            menu_address: None,
        });
        self.surfaces.push(window);
        self.wake.ping.ping();
    }

    pub(super) fn close_surface(&mut self, index: usize) {
        let id = self.surfaces[index].surface.id();
        self.close_popups_of(&id, crate::platform::popup::PopupClose::Instant);
        let Some(index) = self.surface_index_by_id(&id) else {
            return;
        };
        let closed = self.remove_surface(index);
        if let Some(path) = closed.menu_handle.as_ref().and_then(|handle| handle.path()) {
            unregister(&path);
        }
        if let Some(appmenu) = &closed.appmenu {
            appmenu.release();
        }
        if matches!(closed.role, SurfaceRole::Desktop(_))
            && !self.surfaces.iter().any(keeps_running)
        {
            self.start_service_idle();
        }
    }
}

impl SurfaceWindow {
    // A layer surface has no activated state: the desktop is active while it has the keyboard.
    pub(super) fn activate_desktop(&self, activated: bool) {
        let (SurfaceRole::Desktop(_), Some(context)) = (&self.role, &self.context) else {
            return;
        };
        let mut status = context.controls.status;
        let shown = *status.peek();
        if shown.activated != activated {
            status.set(WindowStatus { activated, ..shown });
        }
    }
}

impl LayerShellHandler for Runtime {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, layer: &LayerSurface) {
        if let Some(index) = self.surface_for(layer.wl_surface()) {
            self.close_surface(index);
        }
    }

    fn configure(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        layer: &LayerSurface,
        configure: LayerSurfaceConfigure,
        _: u32,
    ) {
        let Some(index) = self.surface_for(layer.wl_surface()) else {
            return;
        };
        let desktop = &mut self.surfaces[index];
        let scale = desktop.scale;
        desktop.configure(configure.new_size, scale);
        desktop.draw_after_configure(&self.compositor, qh);
    }
}

delegate_layer!(Runtime);
