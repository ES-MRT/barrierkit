use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ctappearance::Resolved;
use freya_core::{
    integration::AppComponent,
    prelude::{State, WritableUtils},
};
use sctk::{
    compositor::Region,
    reexports::{
        client::{Connection, Proxy, QueueHandle, protocol::wl_surface::WlSurface},
        csd_frame::WindowState,
        protocols::xdg::shell::client::xdg_toplevel,
    },
    shell::{
        WaylandSurface,
        xdg::window::{DecorationMode, Window, WindowConfigure, WindowDecorations, WindowHandler},
    },
};

use crate::app::Requests;
use crate::platform::{
    ObjectId, PanelBehavior, RunError, WindowFactory,
    app::{AppInstance, InstanceRole},
    linux::{dbusmenu::server::AddressCallback, window_style::wire},
    runtime::{Connected, Runtime, WindowContext},
    surface::{ParkedTab, Sheet, SurfaceRole, SurfaceWindow},
    tab_group::TabGroup,
    timer::WakeHandle,
    window::{
        DecorationResponse, WindowCommand, WindowControls, WindowEdge, WindowOptions, WindowStatus,
        WindowStyle, below_bar,
    },
};

pub(super) fn resize_edge(edge: WindowEdge) -> xdg_toplevel::ResizeEdge {
    match edge {
        WindowEdge::Top => xdg_toplevel::ResizeEdge::Top,
        WindowEdge::Bottom => xdg_toplevel::ResizeEdge::Bottom,
        WindowEdge::Left => xdg_toplevel::ResizeEdge::Left,
        WindowEdge::Right => xdg_toplevel::ResizeEdge::Right,
        WindowEdge::TopLeft => xdg_toplevel::ResizeEdge::TopLeft,
        WindowEdge::TopRight => xdg_toplevel::ResizeEdge::TopRight,
        WindowEdge::BottomLeft => xdg_toplevel::ResizeEdge::BottomLeft,
        WindowEdge::BottomRight => xdg_toplevel::ResizeEdge::BottomRight,
    }
}
pub(super) fn clamp_toplevel_size_dimension(value: u32) -> u32 {
    if value > i32::MAX as u32 { 0 } else { value }
}
pub(super) fn resize_edge_at(
    (x, y): (f64, f64),
    (width, height): (u32, u32),
) -> Option<WindowEdge> {
    let (width, height) = (f64::from(width), f64::from(height));
    let edge = f64::from(ctdesign::WINDOW_RESIZE.edge);
    let corner = f64::from(ctdesign::WINDOW_RESIZE.corner);
    let near = |value: f64, end: f64, band: f64| (value < band, value >= end - band);
    let (left, right) = near(x, width, edge);
    let (top, bottom) = near(y, height, edge);
    let (left_corner, right_corner) = near(x, width, corner);
    let (top_corner, bottom_corner) = near(y, height, corner);
    match () {
        _ if (top && left_corner) || (left && top_corner) => Some(WindowEdge::TopLeft),
        _ if (top && right_corner) || (right && top_corner) => Some(WindowEdge::TopRight),
        _ if (bottom && left_corner) || (left && bottom_corner) => Some(WindowEdge::BottomLeft),
        _ if (bottom && right_corner) || (right && bottom_corner) => Some(WindowEdge::BottomRight),
        _ if top => Some(WindowEdge::Top),
        _ if bottom => Some(WindowEdge::Bottom),
        _ if left => Some(WindowEdge::Left),
        _ if right => Some(WindowEdge::Right),
        _ => None,
    }
}

impl Runtime {
    pub(super) fn resize_edge(&self, index: usize, position: (f64, f64)) -> Option<WindowEdge> {
        let surface = &self.surfaces[index];
        let status = *surface.context.as_ref()?.controls.status.peek();
        let resizable = matches!(surface.role, SurfaceRole::Window(_))
            && status.decoration == DecorationResponse::Client
            && !status.maximized
            && !status.fullscreen
            && !status.fixed;
        resizable
            .then(|| resize_edge_at(position, surface.logical_size))
            .flatten()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(default)]
struct SavedSize {
    width: u32,
    height: u32,
    maximized: bool,
}

fn window_state(app_id: &str, scene: Option<&str>) -> String {
    match scene {
        Some(scene) => format!("{app_id}.window.{scene}"),
        None => format!("{app_id}.window"),
    }
}

fn within(size: (u32, u32), min: Option<(u32, u32)>, max: Option<(u32, u32)>) -> (u32, u32) {
    let (low_w, low_h) = min.unwrap_or((1, 1));
    let unbounded = |limit: u32| if limit == 0 { u32::MAX } else { limit };
    let (high_w, high_h) = max.map_or((u32::MAX, u32::MAX), |(w, h)| (unbounded(w), unbounded(h)));
    (
        size.0.clamp(low_w, high_w.max(low_w)),
        size.1.clamp(low_h, high_h.max(low_h)),
    )
}

type Limits = (Option<(u32, u32)>, Option<(u32, u32)>);

// xdg_toplevel.configure: a zero side is the window's to choose; its first choice stays between its own minimum and
// the bounds the compositor suggests.
fn configured_size(asked: (u32, u32), own: (u32, u32), first: Option<Limits>) -> (u32, u32) {
    let own = first.map_or(own, |(min, bounds)| within(own, min, bounds));
    let side = |asked: u32, own: u32| if asked == 0 { own } else { asked };
    (side(asked.0, own.0), side(asked.1, own.1))
}

// A window in full screen leaves its last size as it was, and a maximized one also keeps it to come back to.
fn saved_size(
    shown: WindowStatus,
    (width, height): (u32, u32),
    last: impl FnOnce() -> SavedSize,
) -> Option<SavedSize> {
    match (shown.fullscreen, shown.maximized) {
        (true, _) => None,
        (false, true) => Some(SavedSize {
            maximized: true,
            ..last()
        }),
        (false, false) => Some(SavedSize {
            width,
            height,
            maximized: false,
        }),
    }
}

pub(crate) fn run_window(app: AppComponent, options: WindowOptions) -> Result<(), RunError> {
    run(app, options, None)
}

fn run(
    app: AppComponent,
    options: WindowOptions,
    desktop: Option<WindowFactory>,
) -> Result<(), RunError> {
    let Connected {
        conn,
        event_queue,
        runtime: mut shell,
        ..
    } = Runtime::connect()?;
    shell.set_desktop(desktop);
    shell
        .create_window(app, options, None)
        .ok_or(RunError::MissingGlobal("xdg_wm_base"))?;

    shell.run(conn, event_queue, |_, _| {})
}

const SERVICE_IDLE: Duration = Duration::from_secs(10);

pub(crate) struct Service {
    window: WindowFactory,
    requests: Arc<Mutex<Requests>>,
    stays_open: bool,
    menu: Option<crate::main_menu::MenuHandle>,
    idle_since: Option<Instant>,
    opened: Option<ObjectId>,
}

// Without a menu bar to reach it, a Linux app ends with its last window (13-app.md#quit).
pub(crate) fn run_application(
    window: WindowFactory,
    desktop: Option<WindowFactory>,
) -> Result<(), RunError> {
    let (options, app) = window();
    run(app, options, desktop)
}

pub(crate) fn run_service(
    window: WindowFactory,
    desktop: Option<WindowFactory>,
    requests: Arc<Mutex<Requests>>,
    stays_open: bool,
    windowless_items: Vec<String>,
) -> Result<(), RunError> {
    let Connected {
        conn,
        event_queue,
        runtime: mut shell,
        ..
    } = Runtime::connect()?;
    // Its windows open later, where nobody hears that they cannot.
    if shell.xdg_shell.is_none() {
        return Err(RunError::MissingGlobal("xdg_wm_base"));
    }
    shell.set_desktop(desktop);
    if let Ok(mut pending) = requests.lock() {
        pending.service = Some(shell.wake.ping.clone());
    }
    shell.service = Some(Service {
        window,
        requests,
        stays_open,
        menu: None,
        idle_since: None,
        opened: None,
    });
    if stays_open {
        shell.export_windowless_menu(&windowless_items);
    }
    shell.start_service_idle();
    shell.wake.ping.ping();
    shell.run(conn, event_queue, |_, _| {})
}

fn only_actions(pending: &Requests) -> bool {
    pending.tokens.is_empty() && pending.uris.is_empty()
}

fn asks(pending: &Requests) -> bool {
    !(only_actions(pending) && pending.actions.is_empty())
}

fn heard(pending: &Requests) -> bool {
    pending.listeners.iter().any(WakeHandle::is_live)
}

// A child window (sheet, alert, panel) is its opener's app to the compositor, whatever id its options carry.
fn child_app_id(parent: Option<&str>, own: &str) -> String {
    parent.unwrap_or(own).to_owned()
}

fn main_window(surface: &SurfaceWindow) -> bool {
    matches!(surface.role, SurfaceRole::Window(_))
        && surface
            .context
            .as_ref()
            .is_none_or(|context| context.parent.is_none())
}

// The desktop keeps a service from idling out as a main window does, but is none: Activate still opens a window.
pub(super) fn keeps_running(surface: &SurfaceWindow) -> bool {
    main_window(surface) || matches!(surface.role, SurfaceRole::Desktop(_))
}

impl Runtime {
    fn export_windowless_menu(&mut self, enabled: &[String]) {
        let wake = WakeHandle::from_ping(self.wake.ping.clone());
        let Some(service) = &mut self.service else {
            return;
        };
        let Some(menu) = (service.window)().0.menu else {
            return;
        };
        let handle = crate::main_menu::MenuHandle::new(
            crate::platform::linux::dbusmenu::layout::windowless(menu, enabled),
            Some(wake),
        );
        crate::platform::linux::dbusmenu::server::register_app(handle.clone());
        service.menu = Some(handle);
    }

    pub(crate) fn process_windowless_menu(&mut self) {
        let Some(service) = &self.service else {
            return;
        };
        let Some(menu) = &service.menu else {
            return;
        };
        let chosen = menu.drain_actions();
        if chosen.is_empty() {
            return;
        }
        if let Ok(mut pending) = service.requests.lock() {
            pending
                .actions
                .extend(chosen.into_iter().map(|id| (id, None)));
            pending.notify();
        }
    }

    pub(super) fn start_service_idle(&mut self) {
        if let Some(service) = self.service.as_mut().filter(|service| !service.stays_open) {
            service.idle_since = Some(Instant::now());
            self.timers
                .borrow_mut()
                .push((SERVICE_IDLE, Rc::new(|| {})));
            self.ping.ping();
        }
    }

    // Quit ends a service at once, as `g_application_quit` does, instead of waiting out the idle time.
    pub(crate) fn service_expired(&self) -> bool {
        self.service.as_ref().is_some_and(|service| {
            let quit = service.requests.lock().is_ok_and(|pending| pending.quit);
            let idle = service
                .idle_since
                .is_some_and(|since| since.elapsed() >= SERVICE_IDLE);
            quit && !self.surfaces.iter().any(main_window)
                || idle && !self.surfaces.iter().any(keeps_running)
        })
    }

    // A request a live `Instance::listen` took is gone by now; one left has no window to take it, unless the window
    // opened for an earlier one has not rendered its `listen` yet.
    pub(crate) fn open_requested_window(&mut self) {
        let Some(service) = &self.service else {
            return;
        };
        let requests = service.requests.clone();
        let unheard = requests.lock().is_ok_and(|pending| {
            let heard = heard(&pending);
            // It was for a window that closed before it took it: the one used before that one is woken.
            if asks(&pending) && heard {
                pending.notify();
            }
            asks(&pending) && !heard
        });
        let opening = service
            .opened
            .as_ref()
            .is_some_and(|id| self.surface_index_by_id(id).is_some());
        if !unheard || opening {
            return;
        }
        if self.has_desktop() && requests.lock().is_ok_and(|pending| only_actions(&pending)) {
            self.run_on_desktop(&requests);
            return;
        }
        if let Ok(mut pending) = requests.lock() {
            // The window that opens is the one New Window asked for.
            let new_window = crate::app::NEW_WINDOW.id;
            if let Some(index) = pending.actions.iter().position(|(id, _)| id == new_window) {
                let (_, token) = pending.actions.remove(index);
                pending.tokens.extend(token.map(Some));
            }
        }
        let (options, root) = (service.window)();
        if let Some(controls) = self.create_window(root, options, None)
            && let Some(service) = &mut self.service
        {
            service.idle_since = None;
            service.opened = Some(controls.surface_id.clone());
        }
    }

    pub(super) fn create_window(
        &mut self,
        app: AppComponent,
        mut options: WindowOptions,
        parent: Option<&ObjectId>,
    ) -> Option<WindowControls> {
        let parent_id = parent.cloned();
        let parent = parent
            .and_then(|id| self.surface_index_by_id(id))
            .and_then(|index| {
                let toplevel = match &self.surfaces[index].role {
                    SurfaceRole::Window(window) => Some(window.clone()),
                    _ => None,
                };
                Some((
                    toplevel,
                    self.surfaces[index].context.as_ref()?.app_id.clone(),
                ))
            });
        let xdg_shell = self.xdg_shell.as_ref()?;
        let qh = &self.qh;
        let surface = self.compositor.create_surface(qh);
        let app_id = child_app_id(parent.as_ref().map(|(_, id)| id.as_str()), &options.app_id);
        let utility = parent.is_some();
        // A sheet is not a panel: it takes the keyboard, and its parent stays activated, as AppKit keeps a window main under its sheet.
        let panel = utility && !options.modal || options.panel.is_some();
        let behavior = options.panel.unwrap_or(PanelBehavior::UTILITY);
        // Before the toplevel exists: a compositor that stacks and focuses a new toplevel on creation must see it is a panel.
        if let Some(style) = self
            .window_style
            .as_ref()
            .filter(|style| style.version() >= 3)
            && panel
        {
            style.set_panel(&surface, behavior.flags());
        }
        let window = xdg_shell.create_window(surface.clone(), WindowDecorations::RequestClient, qh);
        let toplevel = parent.as_ref().and_then(|(toplevel, _)| toplevel.as_ref());
        window.set_parent(toplevel);
        // The xdg_dialog_v1 object lives as long as the toplevel; destroying it would drop the hint.
        let dialog = self
            .dialog_manager
            .as_ref()
            .filter(|_| options.modal && toplevel.is_some())
            .map(|manager| {
                let dialog = manager.get_xdg_dialog(window.xdg_toplevel(), qh, ());
                dialog.set_modal();
                dialog
            });
        let bar = options.window_style.inner_bar_height(false);
        options.min_size = below_bar(options.min_size, bar);
        options.max_size = below_bar(options.max_size, bar);
        let state = window_state(&app_id, options.scene);
        let saved: SavedSize = if utility {
            SavedSize::default()
        } else {
            crate::app::read_toml(&crate::app::defaults::restoration_file(&app_id, &state))
        };
        if saved.width > 0 && saved.height > 0 {
            options.size = within(
                (saved.width, saved.height),
                options.min_size,
                options.max_size,
            );
        }
        window.set_app_id(app_id.clone());
        window.set_title(options.title.clone());
        if saved.maximized {
            window.set_maximized();
        }
        if let Some(min) = options.min_size {
            window.set_min_size(Some((
                clamp_toplevel_size_dimension(min.0),
                clamp_toplevel_size_dimension(min.1),
            )));
        }
        if let Some(max) = options.max_size {
            window.set_max_size(Some((
                clamp_toplevel_size_dimension(max.0),
                clamp_toplevel_size_dimension(max.1),
            )));
        }
        window.commit();

        // A tab keeps its id wherever it moves, so a tabbable window's view never takes its toplevel's id.
        let tabbing = options.tabbing_identifier.is_some() && !utility;
        let id = tabbing
            .then(|| self.tab_id())
            .flatten()
            .unwrap_or_else(|| surface.id());
        let (app_instance, controls, menu_handle, window_resolved) =
            self.tab_parts(id.clone(), app, &options, utility);
        let focus_notice = self.focus_notice(&surface, &controls);
        let mut window = self.surface_window(surface, SurfaceRole::Window(window), app_instance);
        window.logical_size = options.size;
        window.sheet = dialog.map(|dialog| Sheet {
            dialog,
            imported: None,
        });
        window.menu_handle = menu_handle;
        window.tabs = tabbing.then(|| TabGroup::new(id));
        window.status_handle = options.status_item.map(|item| {
            let menu = crate::main_menu::MainMenu::new(vec![crate::main_menu::Menu::new(
                "",
                item.items.clone(),
            )]);
            let handle = crate::main_menu::MenuHandle::new(
                menu,
                Some(WakeHandle::from_ping(self.wake.ping.clone())),
            );
            crate::platform::linux::dbusmenu::server::register_status_item(handle.clone(), item);
            handle
        });
        window.context = Some(WindowContext {
            controls: controls.clone(),
            app_id,
            state,
            focus_notice,
            resolved: window_resolved,
            wallpaper: None,
            parent: parent_id.filter(|_| utility),
            key_only_if_needed: panel && behavior.key_only_if_needed,
            modal: utility && options.modal,
            menu_address: None,
        });
        self.surfaces.push(window);
        Some(controls)
    }

    pub(super) fn tab_parts(
        &mut self,
        id: ObjectId,
        app: AppComponent,
        options: &WindowOptions,
        utility: bool,
    ) -> (
        AppInstance,
        WindowControls,
        Option<crate::main_menu::MenuHandle>,
        State<Resolved>,
    ) {
        let menu_handle = options.menu.clone().map(|menu| {
            let handle = crate::main_menu::MenuHandle::new(
                menu,
                Some(WakeHandle::from_ping(self.wake.ping.clone())),
            );
            let on_address = self.appmenu_manager.is_some().then(|| {
                let surface_id = id.clone();
                let pending_addresses = self.pending_menu_addresses.clone();
                let wake = self.wake.ping.clone();
                Box::new(move |address| {
                    if let Ok(mut pending) = pending_addresses.lock() {
                        pending.push((surface_id.clone(), address));
                    }
                    wake.ping();
                }) as AddressCallback
            });
            crate::platform::linux::dbusmenu::server::register(handle.clone(), on_address);
            handle
        });
        let edge_reveal = self.focus_manager.is_none();
        let controls = WindowControls {
            focus_overlay: self
                .focus_manager
                .as_ref()
                .is_none_or(|manager| manager.version() >= 2),
            edge_reveal,
            kit_framed: self.window_style.is_none()
                && options.window_style != WindowStyle::Borderless
                && !options.hud,
            ..WindowControls::new(
                options,
                DecorationResponse::Client,
                utility || options.panel.is_some_and(|behavior| behavior.utility_bar),
                id.clone(),
                self.ping.clone(),
            )
        };
        if edge_reveal {
            let mut height = controls.focus_bar_height;
            height.set(0.0);
        }
        let resolved = State::create_global(self.appearance);
        let app_instance = AppInstance::new(
            &self.host(),
            id,
            app,
            1.0,
            options.size,
            InstanceRole::Window {
                controls: Box::new(controls.clone()),
                menu: menu_handle.clone(),
                theme: options.theme.clone(),
                resolved,
            },
            |runner| self.provide_extension_contexts(runner),
        );
        (app_instance, controls, menu_handle, resolved)
    }

    // An id that nothing on screen holds: a region the compositor forgets at once, as wayland-backend keeps a held id
    // unique after its object is gone.
    fn tab_id(&self) -> Option<ObjectId> {
        Region::new(&self.compositor)
            .ok()
            .map(|region| region.wl_region().id())
    }

    pub(super) fn focus_notice(
        &self,
        surface: &WlSurface,
        controls: &WindowControls,
    ) -> Option<super::focus::LimitlessFocusSurfaceV1> {
        self.focus_manager.as_ref().map(|manager| {
            let notice = manager.get_focus_surface(surface, &self.qh, surface.id());
            if controls.focus_overlay && notice.version() >= 2 {
                notice.set_overlay();
            }
            notice
        })
    }

    pub(super) fn process_window_commands(&mut self) {
        self.process_parked_commands();
        let pending: Vec<_> = self
            .surfaces
            .iter()
            .filter_map(|surface| surface.context.as_ref())
            .map(|context| {
                let commands = std::mem::take(&mut *context.controls.queue.borrow_mut());
                (context.controls.clone(), commands)
            })
            .collect();
        for (controls, commands) in pending {
            for command in commands {
                let id = &controls.surface_id;
                match command {
                    WindowCommand::Open(window) if window.1.tabbed => {
                        let (app, options) = *window;
                        self.add_tab(id, app, options);
                    }
                    command @ (WindowCommand::SelectNextTab
                    | WindowCommand::SelectPreviousTab
                    | WindowCommand::ToggleTabBar
                    | WindowCommand::MoveTabToNewWindow
                    | WindowCommand::MergeAllWindows) => self.tab_command(id, command),
                    WindowCommand::CloseAll => self
                        .surfaces
                        .iter()
                        .filter(|surface| main_window(surface))
                        .flat_map(|surface| {
                            let parked =
                                surface.parked.iter().filter_map(|tab| tab.context.as_ref());
                            surface.context.iter().chain(parked)
                        })
                        .for_each(|context| context.controls.close()),
                    WindowCommand::MinimizeAll => self
                        .surfaces
                        .iter()
                        .filter(|surface| main_window(surface))
                        .filter_map(|surface| surface.context.as_ref())
                        .for_each(|context| context.controls.minimize()),
                    WindowCommand::Close => {
                        if !crate::document::intercept_close(id) {
                            self.close_window(id.clone());
                        }
                    }
                    WindowCommand::Open(window) => {
                        let (app, options) = *window;
                        self.create_window(app, options, None);
                    }
                    WindowCommand::Sheet(window) => {
                        let (app, options) = *window;
                        self.create_window(app, options, Some(id));
                    }
                    WindowCommand::Fit(size) => self.fit_window(id, size),
                    WindowCommand::ContentSize(size) => self.size_window(id, size),
                    WindowCommand::Grow(height) => self.grow_window(id, height),
                    WindowCommand::MinWidth(width) => self.require_min_width(id, width),
                    WindowCommand::ClickWallpaper => self.click_wallpaper(id),
                    command => {
                        let Some(index) = self.surface_index_by_id(id) else {
                            continue;
                        };
                        let SurfaceRole::Window(window) = &self.surfaces[index].role else {
                            continue;
                        };
                        match command {
                            WindowCommand::Minimize => window.set_minimized(),
                            WindowCommand::ToggleMaximize => {
                                if controls.status.read().maximized {
                                    window.unset_maximized();
                                } else {
                                    window.set_maximized();
                                }
                            }
                            WindowCommand::ToggleFullscreen => {
                                if controls.status.read().fullscreen {
                                    window.unset_fullscreen();
                                } else {
                                    // A window fitted to its content holds a fixed size; the output sizes it in full
                                    // screen, and its next fit, once it leaves, fixes it again.
                                    if controls.status.read().fixed {
                                        window.set_min_size(None);
                                        window.set_max_size(None);
                                    }
                                    window.set_fullscreen(None);
                                }
                            }
                            // xdg_toplevel.move takes the pointer and its release at once, so a click on a control in
                            // the bar (a Settings tab) would never end: the move waits for motion, as AppKit's drag does.
                            WindowCommand::Move(serial) => {
                                self.pending_move = Some((index, serial, self.press_position));
                                self.request_keyboard(index, serial);
                            }
                            WindowCommand::Resize(serial, edge) => {
                                if let Some(seat) = &self.seat_handle {
                                    window.resize(seat, serial, resize_edge(edge));
                                }
                            }
                            WindowCommand::Present(Some(token)) => {
                                if let Some(activation) = &self.activation {
                                    activation.activate(token, window.wl_surface());
                                }
                            }
                            WindowCommand::Present(None) => {
                                self.request_activation(window.wl_surface())
                            }
                            WindowCommand::MakeKey => {
                                self.request_activation_after_press(window.wl_surface())
                            }
                            // keyboard-shortcuts-inhibit allows one inhibitor per surface and seat.
                            WindowCommand::InhibitShortcuts(inhibit) => {
                                let surface = window.wl_surface().clone();
                                if let Some(inhibitor) =
                                    self.surfaces[index].shortcuts_inhibitor.take()
                                {
                                    inhibitor.destroy();
                                }
                                if let (true, Some(manager), Some(seat)) =
                                    (inhibit, &self.shortcuts_inhibit, &self.seat_handle)
                                {
                                    self.surfaces[index].shortcuts_inhibitor = Some(
                                        manager.inhibit_shortcuts(&surface, seat, &self.qh, ()),
                                    );
                                }
                            }
                            WindowCommand::Export(reply) => {
                                let exported = self.foreign_exporter.as_ref().map(|exporter| {
                                    let reply = std::sync::Mutex::new(Some(reply));
                                    exporter.export_toplevel(window.wl_surface(), &self.qh, reply)
                                });
                                // The name is good only while its object lives.
                                if let Some(last) =
                                    std::mem::replace(&mut self.surfaces[index].exported, exported)
                                {
                                    last.destroy();
                                }
                            }
                            // xdg-dialog allows one object per toplevel, so the last attachment goes first.
                            WindowCommand::AttachTo(handle) => {
                                let window = window.clone();
                                self.surfaces[index].sheet = None;
                                if let (Some(importer), Some(dialogs)) =
                                    (&self.foreign_importer, &self.dialog_manager)
                                {
                                    let surface = window.wl_surface();
                                    let imported =
                                        importer.import_toplevel(handle, &self.qh, surface.id());
                                    imported.set_parent_of(surface);
                                    let dialog =
                                        dialogs.get_xdg_dialog(window.xdg_toplevel(), &self.qh, ());
                                    dialog.set_modal();
                                    self.surfaces[index].sheet = Some(Sheet {
                                        dialog,
                                        imported: Some(imported),
                                    });
                                }
                            }
                            WindowCommand::SetTitle(title) => window.set_title(title),
                            WindowCommand::SetSubtitle(_subtitle) => {}
                            WindowCommand::Bar(bar, _) => {
                                if let Some(style) = &self.window_style {
                                    style.set_bar(window.wl_surface(), wire(bar as u32));
                                }
                            }
                            WindowCommand::Close
                            | WindowCommand::CloseAll
                            | WindowCommand::MinimizeAll
                            | WindowCommand::Open(_)
                            | WindowCommand::Sheet(_)
                            | WindowCommand::SelectNextTab
                            | WindowCommand::SelectPreviousTab
                            | WindowCommand::ToggleTabBar
                            | WindowCommand::MoveTabToNewWindow
                            | WindowCommand::MergeAllWindows
                            | WindowCommand::Fit(_)
                            | WindowCommand::ContentSize(_)
                            | WindowCommand::Grow(_)
                            | WindowCommand::Movable(_)
                            | WindowCommand::MinWidth(_)
                            | WindowCommand::ClickWallpaper => {}
                        }
                        self.surfaces[index].needs_redraw = true;
                    }
                }
            }
        }
    }
}

impl WindowHandler for Runtime {
    fn request_close(&mut self, _: &Connection, _: &QueueHandle<Self>, window: &Window) {
        // AppKit: only its own buttons dismiss a sheet; closed from outside, its parent stays dimmed.
        let sheet = self
            .surface_for(window.wl_surface())
            .and_then(|index| self.surfaces[index].context.as_ref())
            .is_some_and(|context| context.modal);
        // As AppKit's close button, the compositor's close closes the tab the window shows.
        let Some(id) = self
            .surface_for(window.wl_surface())
            .and_then(|index| self.surfaces[index].shown_id().cloned())
        else {
            return;
        };
        if !sheet && !crate::document::intercept_close(&id) {
            self.close_window(id);
        }
    }

    fn configure(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        window: &Window,
        configure: WindowConfigure,
        serial: u32,
    ) {
        let Some(index) = self.surface_for(window.wl_surface()) else {
            return;
        };
        let size = (
            configure.new_size.0.map_or(0, |v| v.get()),
            configure.new_size.1.map_or(0, |v| v.get()),
        );
        tracing::debug!(
            target: "bk::resize",
            surface = ?self.surfaces[index].surface.id(),
            serial,
            width = size.0,
            height = size.1,
            resizing = configure.is_resizing(),
            "configure received"
        );
        self.surfaces[index].pending_configure = Some((configure, serial));
        self.surfaces[index].needs_redraw = true;
        // xdg-shell: SCTK has acked, so the next commit must carry this configure's geometry.
        if self.surfaces[index].draw_count == 0 || !self.surfaces[index].frame_pending {
            self.apply_pending_window_configures();
        }
        if self.surfaces[index].pending_configure.is_none() {
            self.surfaces[index].draw_after_configure(&self.compositor, qh);
        }
    }
}
impl Runtime {
    pub(super) fn apply_pending_window_configures(&mut self) {
        for index in 0..self.surfaces.len() {
            let Some((configure, serial)) = self.surfaces[index].pending_configure.take() else {
                continue;
            };
            let scale = self.surfaces[index].scale;
            let size = (
                configure.new_size.0.map_or(0, |value| value.get()),
                configure.new_size.1.map_or(0, |value| value.get()),
            );
            tracing::debug!(
                target: "bk::resize",
                surface = ?self.surfaces[index].surface.id(),
                serial,
                width = size.0,
                height = size.1,
                "apply pending configure"
            );
            let surface = &self.surfaces[index];
            let min = (surface.context.as_ref()).and_then(|context| context.controls.min_size);
            let bounds = configure.suggested_bounds;
            let first = surface.draw_count == 0;
            let size = configured_size(size, surface.logical_size, first.then_some((min, bounds)));
            let size_changed = size != self.surfaces[index].logical_size;
            self.surfaces[index].sized_by_compositor = sized_by_compositor(configure.state);
            self.surfaces[index].configure(size, scale);
            let decoration = match configure.decoration_mode {
                DecorationMode::Server => DecorationResponse::Server,
                DecorationMode::Client => DecorationResponse::Client,
            };
            if let Some(context) = &self.surfaces[index].context {
                let mut status = context.controls.status;
                let fixed = status.peek().fixed;
                // A resize sends one configure per step: the bar and the sidebar draw again only when the status changes.
                status.set_if_modified(WindowStatus {
                    activated: configure.is_activated(),
                    maximized: configure.is_maximized(),
                    fullscreen: configure.is_fullscreen(),
                    decoration,
                    fixed,
                    sized_by_system: self.surfaces[index].sized_by_compositor,
                });
            }
            if !size_changed && let SurfaceRole::Window(window) = &self.surfaces[index].role {
                window.commit();
            }
            let _ = self.surfaces[index].draw(&self.compositor);
        }
    }
}

// xdg-shell: a fullscreen, maximized or tiled toplevel is the size its configure gives, whatever its content asks.
fn sized_by_compositor(state: WindowState) -> bool {
    state.intersects(
        WindowState::FULLSCREEN
            | WindowState::MAXIMIZED
            | WindowState::TILED_LEFT
            | WindowState::TILED_RIGHT
            | WindowState::TILED_TOP
            | WindowState::TILED_BOTTOM,
    )
}

impl Runtime {
    fn fit_window(&mut self, surface_id: &ObjectId, size: (u32, u32)) {
        let Some(index) = self.surface_index_by_id(surface_id) else {
            return;
        };
        // shortcut: a fit asked while the compositor sizes the window is dropped, and the window comes back at its
        // size from before; keep the fitted size if a panel must come back fitted to content that changed meanwhile.
        if self.surfaces[index].sized_by_compositor {
            return;
        }
        if let SurfaceRole::Window(window) = &self.surfaces[index].role {
            let fixed = Some((
                clamp_toplevel_size_dimension(size.0),
                clamp_toplevel_size_dimension(size.1),
            ));
            window.set_min_size(fixed);
            window.set_max_size(fixed);
            if let Some(context) = &self.surfaces[index].context {
                let mut status = context.controls.status;
                let shown = *status.peek();
                if !shown.fixed {
                    status.set(WindowStatus {
                        fixed: true,
                        ..shown
                    });
                }
            }
        }
        self.apply_size(index, size);
    }

    fn size_window(&mut self, surface_id: &ObjectId, size: (u32, u32)) {
        if let Some(index) = self.surface_index_by_id(surface_id)
            && !self.surfaces[index].sized_by_compositor
        {
            self.apply_size(index, size);
        }
    }

    // A floating window sizes itself on Wayland: a bar added at its foot grows it, its top edge staying put.
    fn grow_window(&mut self, surface_id: &ObjectId, height: i32) {
        let Some(index) = self.surface_index_by_id(surface_id) else {
            return;
        };
        if self.surfaces[index].sized_by_compositor {
            return;
        }
        let (width, shown) = self.surfaces[index].logical_size;
        let grown = u32::try_from((i64::from(shown) + i64::from(height)).max(1)).unwrap_or(shown);
        self.apply_size(index, (width, grown));
    }

    fn apply_size(&mut self, index: usize, size: (u32, u32)) {
        if self.surfaces[index].logical_size == size {
            return;
        }
        let scale = self.surfaces[index].scale;
        self.surfaces[index].configure(size, scale);
        if self.surfaces[index].draw_count > 0 && !self.surfaces[index].frame_pending {
            let qh = self.qh.clone();
            self.surfaces[index].draw_after_configure(&self.compositor, &qh);
        }
    }

    // A pane shown in a window too narrow for it widens the window, as Finder's preview does.
    fn require_min_width(&mut self, surface_id: &ObjectId, width: u32) {
        let Some(index) = self.surface_index_by_id(surface_id) else {
            return;
        };
        let Some(context) = &self.surfaces[index].context else {
            return;
        };
        let status = *context.controls.status.peek();
        let height = context.controls.min_size.map_or(0, |(_, min)| min);
        if let SurfaceRole::Window(window) = &self.surfaces[index].role {
            window.set_min_size(Some((
                clamp_toplevel_size_dimension(width),
                clamp_toplevel_size_dimension(height),
            )));
        }
        let (current, current_height) = self.surfaces[index].logical_size;
        if current >= width || status.maximized || status.fullscreen {
            return;
        }
        self.apply_size(index, (width, current_height));
    }

    fn close_window(&mut self, surface_id: ObjectId) {
        // A tab its window does not show is found by its window, which no other lookup sees.
        let Some(index) = self
            .tab_host(&surface_id)
            .or_else(|| self.surface_index_by_id(&surface_id))
        else {
            return;
        };
        // The desktop closes only with its output, as Finder's has no Close.
        if matches!(self.surfaces[index].role, SurfaceRole::Desktop(_)) {
            return;
        }
        if let Some(tab) = self.take_tab(index, &surface_id) {
            self.release_tab(tab, &surface_id);
            return;
        }
        if main_window(&self.surfaces[index])
            && self.surfaces.iter().filter(|s| main_window(s)).count() <= 1
        {
            match self.service.as_ref().map(|service| service.stays_open) {
                None => self.needs_exit = true,
                Some(false) => self.start_service_idle(),
                Some(true) => {}
            }
        }
        if let Some(context) = &self.surfaces[index].context
            && context.parent.is_none()
        {
            let mut status = context.controls.status;
            let shown = *status.peek();
            let state = crate::app::defaults::restoration_file(&context.app_id, &context.state);
            let last = || crate::app::read_toml(&state);
            let saved = saved_size(shown, self.surfaces[index].logical_size, last);
            if let Some(saved) = saved
                && let Err(error) = crate::app::write_toml(&state, &saved)
            {
                tracing::warn!(%error, "bk: window size not saved");
            }
            status.set(WindowStatus {
                activated: false,
                ..shown
            });
        }
        if !self.needs_exit && matches!(self.surfaces[index].role, SurfaceRole::Window(_)) {
            let window = &mut self.surfaces[index];
            for handle in [window.menu_handle.take(), window.status_handle.take()]
                .into_iter()
                .flatten()
            {
                if let Some(path) = handle.path() {
                    crate::platform::linux::dbusmenu::server::unregister(&path);
                }
            }
            if let Some(appmenu) = self.surfaces[index].appmenu.take() {
                appmenu.release();
            }
            let sheets: Vec<ObjectId> = self
                .surfaces
                .iter()
                .filter_map(|surface| surface.context.as_ref())
                .filter(|context| context.parent.as_ref() == Some(&surface_id))
                .map(|context| context.controls.surface_id.clone())
                .collect();
            for sheet in sheets {
                self.close_window(sheet);
            }
            self.close_popups_of(&surface_id, crate::platform::popup::PopupClose::Instant);
            let Some(index) = self.surface_index_by_id(&surface_id) else {
                return;
            };
            self.remove_surface(index);
        }
    }

    pub(super) fn tab_host(&self, id: &ObjectId) -> Option<usize> {
        self.surfaces
            .iter()
            .position(|surface| surface.holds_tab(id))
    }

    fn process_parked_commands(&mut self) {
        let pending: Vec<_> = self
            .surfaces
            .iter()
            .flat_map(|surface| &surface.parked)
            .filter_map(|tab| tab.context.as_ref())
            .map(|context| {
                let commands = std::mem::take(&mut *context.controls.queue.borrow_mut());
                (context.controls.surface_id.clone(), commands)
            })
            .collect();
        for (id, commands) in pending {
            for command in commands {
                let host = self.tab_host(&id);
                match command {
                    WindowCommand::Close if !crate::document::intercept_close(&id) => {
                        self.close_window(id.clone())
                    }
                    WindowCommand::MakeKey => {
                        if let Some(index) = host {
                            self.select_tab(index, &id);
                            self.request_activation(&self.surfaces[index].surface.clone());
                        }
                    }
                    WindowCommand::Present(_) => {
                        if let Some(index) = host {
                            self.request_activation(&self.surfaces[index].surface.clone());
                        }
                    }
                    WindowCommand::Open(window) if window.1.tabbed => {
                        let (app, options) = *window;
                        self.add_tab(&id, app, options);
                    }
                    WindowCommand::Open(window) => {
                        let (app, options) = *window;
                        self.create_window(app, options, None);
                    }
                    // A sheet, such as the question of an edited document, shows over its own tab.
                    WindowCommand::Sheet(window) => {
                        if let Some(index) = host {
                            self.select_tab(index, &id);
                            let (app, options) = *window;
                            self.create_window(app, options, Some(&id));
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    // A tab opens in the sender's window, last and shown, as Finder's New Tab; where it cannot, it opens a window.
    fn add_tab(&mut self, sender: &ObjectId, app: AppComponent, mut options: WindowOptions) {
        let host = self
            .tab_host(sender)
            .filter(|index| self.surfaces[*index].tabs.is_some());
        let (Some(index), Some(id)) = (host, self.tab_id()) else {
            self.create_window(app, options, None);
            return;
        };
        let app_id = self.surfaces[index]
            .context
            .as_ref()
            .map_or_else(|| options.app_id.clone(), |context| context.app_id.clone());
        let state = window_state(&app_id, options.scene);
        let bar = options.window_style.inner_bar_height(false);
        options.min_size = below_bar(options.min_size, bar);
        options.max_size = below_bar(options.max_size, bar);
        let (app, controls, menu_handle, resolved) =
            self.tab_parts(id.clone(), app, &options, false);
        let tab = ParkedTab {
            app,
            context: Some(WindowContext {
                controls,
                app_id,
                state,
                focus_notice: None,
                resolved,
                wallpaper: None,
                parent: None,
                key_only_if_needed: false,
                modal: false,
                menu_address: None,
            }),
            menu_handle,
        };
        if let Some(tabs) = &mut self.surfaces[index].tabs {
            tabs.append(id);
        }
        let left = self.show_tab(index, tab);
        self.surfaces[index].parked.push(left);
        self.publish_tabs(index);
    }

    fn select_tab(&mut self, index: usize, id: &ObjectId) {
        let window = &mut self.surfaces[index];
        let Some(at) = window.parked.iter().position(|tab| tab.id() == Some(id)) else {
            return;
        };
        let tab = window.parked.remove(at);
        if let Some(tabs) = &mut window.tabs {
            tabs.select(id);
        }
        let left = self.show_tab(index, tab);
        self.surfaces[index].parked.push(left);
        self.publish_tabs(index);
    }

    /// Takes `id` out of its window, which shows the neighbor its group picks; None for a window's last tab, which goes
    /// with its window.
    fn take_tab(&mut self, index: usize, id: &ObjectId) -> Option<ParkedTab> {
        let window = &mut self.surfaces[index];
        let tabs = window.tabs.as_mut()?;
        if !tabs.remove(id) {
            return None;
        }
        let next = tabs.selected().clone();
        let gone = if window.shown_id() == Some(id) {
            let at = window
                .parked
                .iter()
                .position(|tab| tab.id() == Some(&next))?;
            let tab = window.parked.remove(at);
            self.show_tab(index, tab)
        } else {
            let at = window.parked.iter().position(|tab| tab.id() == Some(id))?;
            window.parked.remove(at)
        };
        self.publish_tabs(index);
        Some(gone)
    }

    fn release_tab(&mut self, mut tab: ParkedTab, id: &ObjectId) {
        if let Some(path) = tab.menu_handle.take().and_then(|handle| handle.path()) {
            crate::platform::linux::dbusmenu::server::unregister(&path);
        }
        let sheets: Vec<ObjectId> = self
            .surfaces
            .iter()
            .filter_map(|surface| surface.context.as_ref())
            .filter(|context| context.parent.as_ref() == Some(id))
            .map(|context| context.controls.surface_id.clone())
            .collect();
        for sheet in sheets {
            self.close_window(sheet);
        }
        self.close_popups_of(id, crate::platform::popup::PopupClose::Instant);
    }

    fn show_tab(&mut self, index: usize, tab: ParkedTab) -> ParkedTab {
        let mut left = self.surfaces[index].present(tab);
        super::seat::stop_repeat(&mut self.repeat, &mut self.repeat_generation);
        self.restart_ime();
        left.app.compose(String::new());
        left.app.set_focused(false);
        let window = &mut self.surfaces[index];
        if let (Some(shown), Some(gone)) = (&mut window.context, &left.context) {
            let status = *gone.controls.status.peek();
            let mut previous = gone.controls.status;
            previous.set(WindowStatus {
                activated: false,
                ..status
            });
            let mut current = shown.controls.status;
            let own = *current.peek();
            current.set(WindowStatus {
                activated: status.activated,
                maximized: status.maximized,
                fullscreen: status.fullscreen,
                sized_by_system: status.sized_by_system,
                ..own
            });
            let mut bar = shown.controls.focus_bar;
            bar.set_if_modified(*gone.controls.focus_bar.peek());
            let mut height = shown.controls.focus_bar_height;
            height.set_if_modified(*gone.controls.focus_bar_height.peek());
            shown.wallpaper = gone.wallpaper;
            shown.resolved.set(*gone.resolved.peek());
            window.app.set_focused(status.activated);
            if let SurfaceRole::Window(toplevel) = &window.role {
                toplevel.set_title(shown.controls.shown_title.peek().to_string());
            }
            if let (Some(appmenu), Some(address)) = (&window.appmenu, &shown.menu_address) {
                appmenu.set_address(address.service.clone(), address.path.clone());
            }
        }
        let mut luma = window.app.glass_luma;
        luma.set_if_modified(*left.app.glass_luma.peek());
        window.app.glass.resend();
        if let Some(id) = left.id().cloned() {
            self.close_popups_of(&id, crate::platform::popup::PopupClose::Instant);
        }
        left
    }

    fn publish_tabs(&mut self, index: usize) {
        let window = &mut self.surfaces[index];
        let Some(tabs) = &window.tabs else {
            return;
        };
        let contexts: Vec<&WindowContext> = window
            .context
            .iter()
            .chain(window.parked.iter().filter_map(|tab| tab.context.as_ref()))
            .collect();
        let shown = tabs.tabs().len() > 1 || window.tab_bar_shown;
        let group: Vec<WindowControls> = tabs
            .tabs()
            .iter()
            .filter(|_| shown)
            .filter_map(|id| {
                contexts
                    .iter()
                    .find(|context| context.controls.surface_id == *id)
                    .map(|context| context.controls.clone())
            })
            .collect();
        for context in contexts {
            let mut published = context.controls.tabs;
            let same = published
                .peek()
                .iter()
                .map(WindowControls::id)
                .eq(group.iter().map(WindowControls::id));
            if !same {
                published.set(group.clone());
            }
        }
        window.needs_redraw = true;
    }

    fn tab_command(&mut self, id: &ObjectId, command: WindowCommand) {
        let Some(index) = self.tab_host(id) else {
            return;
        };
        let Some(tabs) = self.surfaces[index].tabs.clone() else {
            return;
        };
        match command {
            WindowCommand::SelectNextTab => self.select_tab(index, tabs.next()),
            WindowCommand::SelectPreviousTab => self.select_tab(index, tabs.previous()),
            WindowCommand::ToggleTabBar if tabs.tabs().len() == 1 => {
                self.surfaces[index].tab_bar_shown = !self.surfaces[index].tab_bar_shown;
                self.publish_tabs(index);
            }
            WindowCommand::MoveTabToNewWindow => {
                let size = self.surfaces[index].logical_size;
                if let Some(tab) = self.take_tab(index, id) {
                    self.window_for_tab(tab, size);
                }
            }
            WindowCommand::MergeAllWindows => self.merge_windows(index),
            _ => {}
        }
    }

    fn window_for_tab(&mut self, tab: ParkedTab, size: (u32, u32)) {
        let (Some(xdg_shell), Some(context)) = (self.xdg_shell.as_ref(), tab.context.as_ref())
        else {
            return;
        };
        let surface = self.compositor.create_surface(&self.qh);
        let window =
            xdg_shell.create_window(surface.clone(), WindowDecorations::RequestClient, &self.qh);
        window.set_app_id(context.app_id.clone());
        window.set_title(context.controls.shown_title.peek().to_string());
        if let Some((width, height)) = context.controls.min_size {
            window.set_min_size(Some((
                clamp_toplevel_size_dimension(width),
                clamp_toplevel_size_dimension(height),
            )));
        }
        window.commit();
        let focus_notice = self.focus_notice(&surface, &context.controls);
        let ParkedTab {
            app,
            context: Some(mut context),
            menu_handle,
        } = tab
        else {
            return;
        };
        let id = context.controls.surface_id.clone();
        context.focus_notice = focus_notice;
        if let Some(address) = context.menu_address.clone()
            && let Ok(mut pending) = self.pending_menu_addresses.lock()
        {
            pending.push((id.clone(), address));
        }
        let mut moved = self.surface_window(surface, SurfaceRole::Window(window), app);
        moved.logical_size = size;
        moved.menu_handle = menu_handle;
        moved.tabs = Some(TabGroup::new(id));
        moved.context = Some(context);
        self.surfaces.push(moved);
        let index = self.surfaces.len() - 1;
        self.publish_tabs(index);
    }

    fn merge_windows(&mut self, index: usize) {
        let identifier = |surface: &SurfaceWindow| {
            surface
                .context
                .as_ref()
                .and_then(|context| context.controls.tabbing_identifier)
                .filter(|_| surface.tabs.is_some())
        };
        let Some(own) = identifier(&self.surfaces[index]) else {
            return;
        };
        let Some(target) = self.surfaces[index].shown_id().cloned() else {
            return;
        };
        let others: Vec<usize> = (0..self.surfaces.len())
            .filter(|other| *other != index && identifier(&self.surfaces[*other]) == Some(own))
            .collect();
        let mut joined = Vec::new();
        for other in others.into_iter().rev() {
            let mut window = self.remove_surface(other);
            let order = window
                .tabs
                .take()
                .map(|tabs| tabs.tabs().to_vec())
                .unwrap_or_default();
            let mut tabs = std::mem::take(&mut window.parked);
            if let Some(app) = window.app.take() {
                tabs.push(ParkedTab {
                    app,
                    context: window.context.take(),
                    menu_handle: window.menu_handle.take(),
                });
            }
            if let Some(appmenu) = window.appmenu.take() {
                appmenu.release();
            }
            for tab in &mut tabs {
                if let Some(notice) = tab
                    .context
                    .as_mut()
                    .and_then(|context| context.focus_notice.take())
                {
                    notice.destroy();
                }
                tab.app.set_focused(false);
            }
            tabs.sort_by_key(|tab| order.iter().position(|id| Some(id) == tab.id()));
            joined.splice(0..0, tabs);
        }
        let Some(index) = self.tab_host(&target) else {
            return;
        };
        let window = &mut self.surfaces[index];
        if let Some(group) = &mut window.tabs {
            for id in joined.iter().filter_map(ParkedTab::id) {
                group.append(id.clone());
            }
            group.select(&target);
        }
        window.parked.extend(joined);
        self.publish_tabs(index);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_corner_band_wins_over_an_edge_and_the_middle_resizes_nothing() {
        let size = (800, 600);
        let corner = f64::from(ctdesign::WINDOW_RESIZE.corner);
        let at = |x, y| resize_edge_at((x, y), size);
        assert_eq!(at(1.0, 300.0), Some(WindowEdge::Left));
        assert_eq!(at(1.0, 1.0), Some(WindowEdge::TopLeft));
        assert_eq!(at(corner - 0.5, 1.0), Some(WindowEdge::TopLeft));
        assert_eq!(at(799.5, 599.5), Some(WindowEdge::BottomRight));
        assert_eq!(at(400.0, 300.0), None);
    }

    #[test]
    fn a_saved_size_fits_the_limits_and_a_zero_maximum_is_unbounded() {
        assert_eq!(within((10, 10), Some((100, 50)), Some((0, 40))), (100, 50));
        assert_eq!(within((900, 900), None, Some((800, 0))), (800, 900));
    }

    #[test]
    fn a_configure_sizes_each_side_it_names_and_the_window_the_rest() {
        let own = (900, 600);
        assert_eq!(configured_size((1280, 720), own, None), (1280, 720));
        assert_eq!(configured_size((0, 0), own, None), own);
        assert_eq!(configured_size((0, 720), own, None), (900, 720));
        let first = |min, bounds| configured_size((0, 0), own, Some((min, bounds)));
        assert_eq!(first(None, Some((800, 0))), (800, 600));
        assert_eq!(first(Some((850, 0)), Some((800, 500))), (850, 500));
    }

    #[test]
    fn a_closed_window_saves_the_size_it_would_come_back_to() {
        let last = SavedSize {
            width: 700,
            height: 500,
            maximized: false,
        };
        let shown = |maximized, fullscreen| WindowStatus {
            maximized,
            fullscreen,
            ..WindowStatus::default()
        };
        let saved = |shown| saved_size(shown, (1280, 800), || last);
        assert_eq!(saved(shown(true, true)), None);
        assert_eq!(
            saved(shown(true, false)),
            Some(SavedSize {
                maximized: true,
                ..last
            })
        );
        assert_eq!(
            saved(shown(false, false)),
            Some(SavedSize {
                width: 1280,
                height: 800,
                maximized: false
            })
        );
    }
}
