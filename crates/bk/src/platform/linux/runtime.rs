use super::{
    clipboard::{Clipboard, ClipboardDevice, PendingDrop},
    effects::{
        LimitlessEffectsV1, LimitlessGlassContainerV1, LimitlessGlassEffectV1,
        LimitlessScrollEdgeEffectV1, LimitlessVisualEffectV1,
    },
    extension::Extension,
    focus::LimitlessFocusManagerV1,
    surface::SurfaceWindow,
    system,
    vulkan::GraphicsShared,
    window_style::LimitlessWindowStyleV1,
};
use crate::platform::{
    EditShortcut, IDLE_RESOURCE_RELEASE, ObjectId, RunError, Sent, WindowFactory,
    linux::activation::TokenRequest,
    linux::seat::{RepeatState, stop_repeat},
    main_menu_export::MainMenuAddress,
    popup::{PopupCommand, closing},
    timer::{PingWake, TimerQueue, Wake},
    window::WindowControls,
};
use freya_core::prelude::{AccessibilityFocusStrategy, CursorIcon, GlobalTasks, State};
use torin::prelude::CursorPoint;

use std::{
    cell::{Cell, RefCell},
    ffi::c_void,
    path::PathBuf,
    rc::Rc,
    sync::{Arc, Mutex, OnceLock},
};

use ctappearance::Resolved;
use freya_core::integration::{GlobalContexts, Platform, UserEvent, WritableUtils};
use sctk::reexports::client::delegate_noop;
use sctk::{
    compositor::CompositorState,
    data_device_manager::DataDeviceManagerState,
    delegate_compositor, delegate_output, delegate_registry, delegate_subcompositor,
    delegate_xdg_shell, delegate_xdg_window,
    output::{OutputHandler, OutputState},
    reexports::{
        calloop::{
            self, EventLoop, LoopHandle, LoopSignal,
            ping::{Ping, PingSource},
            timer::{TimeoutAction, Timer},
        },
        calloop_wayland_source::WaylandSource,
        client::{
            Connection, Proxy, QueueHandle,
            globals::registry_queue_init,
            protocol::{wl_keyboard, wl_output, wl_seat, wl_surface::WlSurface, wl_touch},
        },
        protocols::xdg::activation::v1::client::xdg_activation_v1::XdgActivationV1,
    },
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    seat::{
        SeatState,
        keyboard::{Modifiers as SctkModifiers, RepeatInfo},
        pointer::ThemedPointer,
    },
    shell::{wlr_layer::LayerShell, xdg::XdgShell},
    subcompositor::SubcompositorState,
};
use wayland_protocols::wp::{
    fractional_scale::v1::client::wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1,
    keyboard_shortcuts_inhibit::zv1::client::{
        zwp_keyboard_shortcuts_inhibit_manager_v1::ZwpKeyboardShortcutsInhibitManagerV1,
        zwp_keyboard_shortcuts_inhibitor_v1::ZwpKeyboardShortcutsInhibitorV1,
    },
    text_input::zv3::client::zwp_text_input_manager_v3::ZwpTextInputManagerV3,
    viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter},
};
use wayland_protocols::xdg::{
    dialog::v1::client::{xdg_dialog_v1::XdgDialogV1, xdg_wm_dialog_v1::XdgWmDialogV1},
    foreign::zv2::client::{zxdg_exporter_v2::ZxdgExporterV2, zxdg_importer_v2::ZxdgImporterV2},
};
use wayland_protocols_plasma::appmenu::client::{
    org_kde_kwin_appmenu::OrgKdeKwinAppmenu, org_kde_kwin_appmenu_manager::OrgKdeKwinAppmenuManager,
};

pub struct Connected {
    pub conn: Connection,
    pub event_queue: sctk::reexports::client::EventQueue<Runtime>,
    pub runtime: Runtime,
    #[cfg(feature = "shell")]
    pub globals: sctk::reexports::client::globals::GlobalList,
}

pub struct Runtime {
    pub(crate) registry: RegistryState,
    pub compositor: CompositorState,
    pub(crate) subcompositor: Option<Rc<SubcompositorState>>,
    pub output: OutputState,
    pub(crate) xdg_shell: Option<XdgShell>,
    pub(crate) layer_shell: Option<LayerShell>,
    pub(crate) desktop: Option<WindowFactory>,
    pub surfaces: Vec<SurfaceWindow>,
    pub(crate) graphics: Rc<GraphicsShared>,
    // SAFETY: this pointer is the live wl_display of the connection that owns this Runtime;
    // it must outlive every surface and every GraphicsShared recreated from it.
    pub(crate) display: *mut c_void,
    pub(crate) conn: Connection,
    pub(crate) seat: SeatState,
    pub(crate) pointer: Option<ThemedPointer>,
    pub(crate) keyboard: Option<wl_keyboard::WlKeyboard>,
    pub(crate) touch: Option<wl_touch::WlTouch>,
    pub(crate) keyboard_focus: Option<WlSurface>,
    pub(crate) repeat: Option<RepeatState>,
    pub(crate) repeat_info: Option<RepeatInfo>,
    pub(crate) repeat_generation: u64,
    pub(crate) modifiers: SctkModifiers,
    pub needs_exit: bool,
    pub(crate) service: Option<crate::platform::linux::window::Service>,
    pub request_redraw_all: bool,
    pub(crate) queue: Rc<RefCell<Vec<(ObjectId, crate::platform::Sent)>>>,
    pub ping: Ping,
    pub(crate) ping_source: Option<PingSource>,
    pub(crate) wake: Wake,
    pub(crate) wake_source: Option<PingSource>,
    pub(crate) settings_source: Option<PingSource>,
    pub qh: QueueHandle<Runtime>,
    pub extension: Option<Extension>,
    pub(crate) appmenu_manager: Option<OrgKdeKwinAppmenuManager>,
    pub(crate) focus_manager: Option<LimitlessFocusManagerV1>,
    pub(crate) dialog_manager: Option<XdgWmDialogV1>,
    pub(crate) foreign_exporter: Option<ZxdgExporterV2>,
    pub(crate) foreign_importer: Option<ZxdgImporterV2>,
    pub(crate) shortcuts_inhibit: Option<ZwpKeyboardShortcutsInhibitManagerV1>,
    pub window_style: Option<LimitlessWindowStyleV1>,
    pub(crate) effects: Option<crate::platform::linux::effects::Effects>,
    pub(crate) fractional_manager: Option<WpFractionalScaleManagerV1>,
    pub(crate) viewporter: Option<WpViewporter>,
    pub(crate) timers: TimerQueue,
    pub seat_handle: Option<wl_seat::WlSeat>,
    pub last_input_serial: Rc<Cell<u32>>,
    // A drag starts from the press that holds the pointer; a key pressed since then has a serial of its own.
    pub(crate) last_press_serial: u32,
    pub(crate) resize_hover: Option<crate::platform::WindowEdge>,
    pub(crate) pointer_pressed: bool,
    pub(crate) press_dismissed: bool,
    pub(crate) press_position: (f64, f64),
    pub(crate) pending_move: Option<(usize, u32, (f64, f64))>,
    pub(crate) pointer_surface: Option<WlSurface>,
    pub(crate) cursor_icon: CursorIcon,
    pub(crate) touchpad_scrolling: bool,
    pub(crate) touch_surfaces: std::collections::HashMap<i32, (ObjectId, (f64, f64))>,
    pub(crate) popup_commands: Rc<RefCell<Vec<PopupCommand>>>,
    pub(crate) fading_popups: Vec<crate::platform::linux::popup::FadingPopup>,
    pub(crate) popup_fades_ticking: bool,
    pub(crate) idle_release_ticking: bool,
    pub(crate) popup_next_id: Rc<Cell<u64>>,
    pub(crate) resolved: State<Resolved>,
    // The appearance before any wallpaper tints it, which each window tints with its own wallpaper.
    pub(crate) appearance: Resolved,
    pub(crate) pending_menu_addresses: Arc<Mutex<Vec<(ObjectId, MainMenuAddress)>>>,
    pub(crate) clipboard: Clipboard,
    pub(crate) text_input_manager: Option<ZwpTextInputManagerV3>,
    pub(crate) ime: super::ime::Ime,
    pub activation: Option<XdgActivationV1>,
    pub(crate) defaults_revision: State<u64>,
    pub(crate) clipboard_device: Option<ClipboardDevice>,
    pub(crate) shm: sctk::shm::Shm,
    pub(crate) drag_target: Option<(ObjectId, CursorPoint)>,
    pub(crate) pending_drop: Option<PendingDrop>,
    /// The list of the files over the app while it is on its way, and those files once it is here.
    pub(crate) hover_uris: Option<Arc<OnceLock<String>>>,
    pub(crate) hover_paths: Vec<PathBuf>,
}

pub(crate) struct WindowContext {
    pub(crate) controls: WindowControls,
    pub(crate) app_id: String,
    pub(crate) state: String,
    pub(crate) focus_notice: Option<super::focus::LimitlessFocusSurfaceV1>,
    pub(crate) resolved: State<Resolved>,
    pub(crate) wallpaper: Option<ctdesign::Rgba>,
    pub(crate) parent: Option<ObjectId>,
    pub(crate) key_only_if_needed: bool,
    pub(crate) modal: bool,
    pub(crate) menu_address: Option<crate::platform::MainMenuAddress>,
}

impl WindowContext {
    pub(crate) fn new(
        app_id: String,
        state: String,
        controls: WindowControls,
        resolved: State<Resolved>,
        focus_notice: Option<super::focus::LimitlessFocusSurfaceV1>,
    ) -> Self {
        Self {
            controls,
            app_id,
            state,
            focus_notice,
            resolved,
            wallpaper: None,
            parent: None,
            key_only_if_needed: false,
            modal: false,
            menu_address: None,
        }
    }

    pub(crate) fn restyle(&mut self, resolved: Resolved) {
        let window = self
            .wallpaper
            .map_or(resolved, |wallpaper| resolved.behind_window(wallpaper));
        if *self.resolved.peek() != window {
            self.resolved.set(window);
        }
    }
}

impl Runtime {
    pub fn run(
        mut self,
        conn: Connection,
        event_queue: sctk::reexports::client::EventQueue<Self>,
        on_signal: impl FnOnce(&mut Self, LoopSignal),
    ) -> Result<(), RunError> {
        let mut event_loop: EventLoop<Self> = EventLoop::try_new()
            .map_err(|_| RunError::EventLoop("calloop EventLoop::try_new failed"))?;
        insert_ping(&mut event_loop, &mut self)?;
        WaylandSource::new(conn, event_queue)
            .insert(event_loop.handle())
            .map_err(|_| RunError::EventLoop("inserting the Wayland source"))?;
        let signal = event_loop.get_signal();
        on_signal(&mut self, signal.clone());
        let handle = event_loop.handle();
        let ran = event_loop.run(None, &mut self, |runtime| {
            runtime.install_idle_release(&handle);
            if runtime.needs_exit || runtime.service_expired() {
                signal.stop();
            } else if runtime.graphics.lost.get() {
                while runtime.graphics.lost.get() {
                    if !runtime.recover_graphics() {
                        signal.stop();
                        break;
                    }
                }
            }
        });
        // The swapchains hold the wl_display that the event loop's Connection frees when it drops.
        self.surfaces.clear();
        self.fading_popups.clear();
        // Global effects free their storage as they drop; the thread's own destructors may have freed it already.
        if let Some(contexts) = GlobalContexts::try_get() {
            contexts.unregister();
        }
        ran.map_err(|error| {
            // The socket's error says only that it broke; the compositor's own names the request it refused.
            let refused = self.conn.protocol_error();
            RunError::Disconnected(refused.map_or_else(|| error.to_string(), |it| it.to_string()))
        })?;
        if self.graphics.lost.get() {
            return Err(RunError::DeviceLost);
        }
        Ok(())
    }

    // The ticks last until one finds that nothing was drawn since the one before, so an app at rest never wakes.
    fn install_idle_release(&mut self, handle: &LoopHandle<'static, Self>) {
        if !self.graphics.drawn.get() || std::mem::replace(&mut self.idle_release_ticking, true) {
            return;
        }
        let tick = Timer::from_duration(IDLE_RESOURCE_RELEASE);
        let _ = handle.insert_source(tick, |_, _, shell: &mut Runtime| {
            shell.graphics.release_idle_resources();
            if shell.graphics.drawn.replace(false) {
                TimeoutAction::ToDuration(IDLE_RESOURCE_RELEASE)
            } else {
                shell.idle_release_ticking = false;
                TimeoutAction::Drop
            }
        });
    }

    fn recover_graphics(&mut self) -> bool {
        if self.graphics.recoveries.get() >= 2 {
            return false;
        }
        let Ok(shared) = GraphicsShared::new(self.display) else {
            return false;
        };
        let shared = Rc::new(shared);
        shared.recoveries.set(self.graphics.recoveries.get() + 1);
        for surface in &mut self.surfaces {
            surface.graphics = None;
            surface.close_chromes();
        }
        for surface in &mut self.surfaces {
            surface.shared = shared.clone();
            surface.configure(surface.logical_size, surface.scale);
        }
        self.graphics = shared;
        let qh = self.qh.clone();
        self.apply_pending_window_configures();
        for surface in &mut self.surfaces {
            if surface.logical_size.0 > 0 && surface.logical_size.1 > 0 {
                surface.draw_after_configure(&self.compositor, &qh);
            }
        }
        tracing::warn!("Vulkan device lost; the device and the surfaces were recreated");
        true
    }
}

fn insert_ping(event_loop: &mut EventLoop<Runtime>, shell: &mut Runtime) -> Result<(), RunError> {
    let source = shell.ping_source.take().ok_or(RunError::EventLoop(
        "the Freya ping source is already installed",
    ))?;
    let handle = event_loop.handle();
    event_loop
        .handle()
        .insert_source(source, move |_, _, shell: &mut Runtime| {
            shell.send_launch_tokens();
            let events = std::mem::take(&mut *shell.queue.borrow_mut());
            for (surface_id, event) in events {
                match event {
                    // An animation asks for this at each step, also when the step changed nothing: what changed draws by itself.
                    Sent::User(UserEvent::RequestRedraw) => {
                        if let Some(index) = shell.surface_index_by_id(&surface_id) {
                            shell.surfaces[index].request_frame_callback(&shell.qh);
                        }
                    }
                    Sent::User(UserEvent::FocusAccessibilityNode(strategy)) => {
                        if let Some(index) = shell.surface_index_by_id(&surface_id) {
                            shell.surfaces[index].app.requested_focus = Some(strategy);
                            shell.surfaces[index].needs_redraw = true;
                        }
                    }
                    Sent::User(UserEvent::SetCustomScaleFactor(_)) => {}
                    Sent::Kit(event) if event.is::<crate::platform::window::OpenUtility>() => {
                        if let Ok(open) = event.downcast::<crate::platform::window::OpenUtility>() {
                            let open = *open;
                            shell.create_window(open.app, open.options, Some(&surface_id));
                        }
                    }
                    Sent::Kit(event) if event.is::<crate::drag::StartDrag>() => {
                        if let Ok(drag) = event.downcast::<crate::drag::StartDrag>() {
                            let crate::drag::StartDrag {
                                payload,
                                picture,
                                reference,
                                on_end,
                            } = *drag;
                            shell.start_drag(&surface_id, payload, picture, reference, on_end);
                        }
                    }
                    Sent::Kit(event) if !event.is::<EditShortcut>() => {
                        if let Some(hooks) = shell.extension_hooks() {
                            (hooks.kit_event)(shell, &surface_id, event);
                        }
                    }
                    Sent::Kit(event) => {
                        if let Ok(shortcut) = event.downcast::<EditShortcut>()
                            && let Some(index) = shell.surface_index_by_id(&surface_id)
                        {
                            let app = &mut shell.surfaces[index].app;
                            app.requested_focus =
                                Some(AccessibilityFocusStrategy::Node(shortcut.field));
                            app.pending_shortcuts.push(shortcut.key);
                            shell.surfaces[index].needs_redraw = true;
                        }
                    }
                }
            }
            shell.publish_clipboard();
            shell.deliver_hover();
            shell.deliver_drop();
            shell.poll_all();
            shell.process_popup_commands();
            shell.install_popup_fades(&handle);
            shell.install_timers(&handle);
            shell.install_repeat(&handle);
            shell.redraw_all();
        })
        .map_err(|_| RunError::EventLoop("inserting the Freya ping source"))?;

    let wake_source = shell.wake_source.take().ok_or(RunError::EventLoop(
        "the wake ping source is already installed",
    ))?;
    let wake = shell.wake.clone();
    event_loop
        .handle()
        .insert_source(wake_source, move |_, _, shell: &mut Runtime| {
            for callback in wake.woken_callbacks() {
                callback();
            }
            shell.open_requested_window();
            shell.process_pending_menu_addresses();
            shell.process_menu_actions();
            shell.process_windowless_menu();
            GlobalTasks::get().poll();
            shell.poll_all();
            shell.redraw_all();
        })
        .map_err(|_| RunError::EventLoop("inserting the wake ping source"))?;

    event_loop
        .handle()
        .insert_source(
            crate::app::defaults::changes(),
            |event, _, shell: &mut Runtime| {
                let calloop::channel::Event::Msg(change) = event else {
                    return;
                };
                if crate::app::DefaultsRevision::concerns(&change) {
                    *shell.defaults_revision.write() += 1;
                    shell.request_redraw_all = true;
                    shell.ping.ping();
                }
                if let ctappearance::preferences::Change::Appearance(_) = change {
                    restyle(shell);
                }
            },
        )
        .map_err(|_| RunError::EventLoop("inserting the preferences source"))?;

    if let Some(settings_source) = shell.settings_source.take() {
        event_loop
            .handle()
            .insert_source(settings_source, |_, _, shell: &mut Runtime| restyle(shell))
            .map_err(|_| RunError::EventLoop("inserting the settings source"))?;
    }
    Ok(())
}

// Surfaces without a window's wallpaper span the desktop, so the wallpaper source tints them with its dominant, as it does the menu bar.
fn over_desktop(resolved: Resolved) -> Resolved {
    crate::platform::dominant().map_or(resolved, |dominant| resolved.behind_window(dominant))
}

fn restyle(shell: &mut Runtime) {
    let resolved = crate::theme::apply_appearance();
    if shell.appearance != resolved {
        shell.appearance = resolved;
        shell.resolved.set(over_desktop(resolved));
        for context in shell
            .surfaces
            .iter_mut()
            .filter_map(|surface| surface.context.as_mut())
        {
            context.restyle(resolved);
        }
        shell.request_redraw_all = true;
        shell.ping.ping();
    }
}

impl Runtime {
    pub fn connect() -> Result<Connected, RunError> {
        let no_display = |error: &dyn std::error::Error| {
            RunError::NoDisplay(format!(
                "{error} (WAYLAND_DISPLAY={:?}, XDG_RUNTIME_DIR={:?})",
                std::env::var_os("WAYLAND_DISPLAY"),
                std::env::var_os("XDG_RUNTIME_DIR")
            ))
        };
        let conn = Connection::connect_to_env().map_err(|error| no_display(&error))?;
        let (globals, event_queue) =
            registry_queue_init::<Runtime>(&conn).map_err(|error| no_display(&error))?;
        let qh = event_queue.handle();
        let queue: Rc<RefCell<Vec<(ObjectId, crate::platform::Sent)>>> =
            Rc::new(RefCell::new(Vec::new()));
        let contexts = GlobalContexts::register();
        contexts.insert_context(Platform::new(|event| {
            tracing::debug!(?event, "BarrierKit: Freya's global event has no handler");
        }));
        let (ping, ping_source) =
            calloop::ping::make_ping().map_err(|_| RunError::EventLoop("calloop ping failed"))?;
        let (wake_ping, wake_source) = calloop::ping::make_ping()
            .map_err(|_| RunError::EventLoop("calloop wake ping failed"))?;
        contexts.insert_context(GlobalTasks::new(futures_util::task::waker(Arc::new(
            PingWake(wake_ping.clone()),
        ))));
        let focus_manager = globals
            .bind::<LimitlessFocusManagerV1, _, _>(&qh, 1..=11, ())
            .ok();
        // Malaysia answers the portal from the appearance domain, which its own apps read (ADR 0114); the same build on
        // another desktop follows that one's.
        let on_malaysia = focus_manager.is_some();
        let settings_source = if cfg!(feature = "shell") && on_malaysia {
            None
        } else {
            let (ping, source) = calloop::ping::make_ping()
                .map_err(|_| RunError::EventLoop("calloop settings ping failed"))?;
            system::follow_settings(ping);
            Some(source)
        };
        let appearance = crate::theme::apply_appearance();
        let resolved = State::create_global(over_desktop(appearance));
        let appmenu_manager = globals
            .bind::<OrgKdeKwinAppmenuManager, _, _>(&qh, 1..=1, ())
            .ok();
        if appmenu_manager.is_none() {
            tracing::info!("org_kde_kwin_appmenu_manager unavailable; continuing without it");
        }
        let dialog_manager = globals.bind(&qh, 1..=1, ()).ok();
        // A request newer than the bound version is a protocol error (ADR 0091): bind at what the compositor offers.
        let window_style = globals.bind(&qh, 1..=9, ()).ok();
        let effects = crate::platform::linux::effects::Effects::bind(&globals, &qh);
        let viewporter = globals.bind::<WpViewporter, _, _>(&qh, 1..=1, ()).ok();
        // wp_fractional_scale_v1: a fractional buffer is only valid behind a wp_viewport.
        let fractional_manager = viewporter.as_ref().and_then(|_| {
            globals
                .bind::<WpFractionalScaleManagerV1, _, _>(&qh, 1..=1, ())
                .ok()
        });
        if fractional_manager.is_none() {
            tracing::info!(
                "wp_fractional_scale_manager_v1 unavailable; continuing with integer scales"
            );
        }
        if viewporter.is_none() {
            tracing::info!("wp_viewporter unavailable; continuing with integer scales");
        }
        let seat = SeatState::new(&globals, &qh);
        let seat_handle = seat.seats().next();
        let display_ptr = conn.display().id().as_ptr().cast::<c_void>();
        let compositor = CompositorState::bind(&globals, &qh)
            .map_err(|_| RunError::MissingGlobal("wl_compositor"))?;
        let mut shell = Runtime {
            registry: RegistryState::new(&globals),
            subcompositor: SubcompositorState::bind(
                compositor.wl_compositor().clone(),
                &globals,
                &qh,
            )
            .ok()
            .map(Rc::new),
            compositor,
            output: OutputState::new(&globals, &qh),
            xdg_shell: XdgShell::bind(&globals, &qh).ok(),
            layer_shell: LayerShell::bind(&globals, &qh).ok(),
            desktop: None,
            surfaces: Vec::new(),
            graphics: Rc::new(GraphicsShared::new(display_ptr)?),
            display: display_ptr,
            conn: conn.clone(),
            seat,
            pointer: None,
            keyboard: None,
            touch: None,
            keyboard_focus: None,
            repeat: None,
            repeat_info: None,
            repeat_generation: 0,
            modifiers: SctkModifiers::default(),
            needs_exit: false,
            service: None,
            request_redraw_all: false,
            queue,
            ping: ping.clone(),
            ping_source: Some(ping_source),
            wake: Wake {
                ping: wake_ping,
                callbacks: Rc::new(RefCell::new(Vec::new())),
            },
            wake_source: Some(wake_source),
            settings_source,
            qh: qh.clone(),
            extension: None,
            appmenu_manager,
            focus_manager,
            dialog_manager,
            foreign_exporter: globals.bind(&qh, 1..=1, ()).ok(),
            foreign_importer: globals.bind(&qh, 1..=1, ()).ok(),
            shortcuts_inhibit: globals.bind(&qh, 1..=1, ()).ok(),
            window_style,
            effects,
            fractional_manager,
            viewporter,
            timers: Rc::new(RefCell::new(Vec::new())),
            seat_handle,
            last_input_serial: Rc::new(Cell::new(0)),
            last_press_serial: 0,
            resize_hover: None,
            pointer_pressed: false,
            press_dismissed: false,
            press_position: (0.0, 0.0),
            pending_move: None,
            pointer_surface: None,
            cursor_icon: CursorIcon::Default,
            touchpad_scrolling: false,
            touch_surfaces: std::collections::HashMap::new(),
            popup_commands: Rc::new(RefCell::new(Vec::new())),
            fading_popups: Vec::new(),
            popup_fades_ticking: false,
            idle_release_ticking: false,
            popup_next_id: Rc::new(Cell::new(1)),
            resolved,
            appearance,
            pending_menu_addresses: Arc::new(Mutex::new(Vec::new())),
            clipboard: Clipboard::new(ping.clone()),
            text_input_manager: globals
                .bind::<ZwpTextInputManagerV3, _, _>(&qh, 1..=1, ())
                .ok(),
            ime: super::ime::Ime::default(),
            activation: globals.bind::<XdgActivationV1, _, _>(&qh, 1..=1, ()).ok(),
            defaults_revision: State::create_global(0),
            clipboard_device: DataDeviceManagerState::bind(&globals, &qh)
                .ok()
                .map(ClipboardDevice::new),
            shm: sctk::shm::Shm::bind(&globals, &qh)
                .map_err(|_| RunError::MissingGlobal("wl_shm"))?,
            drag_target: None,
            pending_drop: None,
            hover_uris: None,
            hover_paths: Vec::new(),
        };
        contexts.insert_context(freya_clipboard::prelude::Clipboard::create(Some(Box::new(
            shell.clipboard.clone(),
        ))));
        contexts.insert_context(shell.clipboard.clone());
        if let Some(seat) = shell.seat_handle.clone() {
            shell.attach_clipboard(&seat);
            shell.attach_text_input(&seat);
        }
        Ok(Connected {
            conn,
            event_queue,
            runtime: shell,
            #[cfg(feature = "shell")]
            globals,
        })
    }

    // A destroyed surface gets no wl_keyboard.leave, so a key held on it would repeat for good.
    pub(crate) fn remove_surface(&mut self, index: usize) -> SurfaceWindow {
        if !matches!(
            self.surfaces[index].role,
            crate::platform::linux::surface::SurfaceRole::Popup(_)
        ) {
            self.fading_popups.clear();
        }
        let removed = self.surfaces.remove(index);
        if self.keyboard_focus.as_ref() == Some(&removed.surface) {
            self.keyboard_focus = None;
            stop_repeat(&mut self.repeat, &mut self.repeat_generation);
        }
        removed
    }

    pub fn surface_for(&self, surface: &WlSurface) -> Option<usize> {
        self.surfaces.iter().position(|s| s.surface == *surface)
    }

    pub fn surface_index_by_id(&self, surface_id: &ObjectId) -> Option<usize> {
        self.surfaces
            .iter()
            .position(|s| s.surface.id() == *surface_id || s.shown_id() == Some(surface_id))
    }
}

impl Runtime {
    fn send_launch_tokens(&self) {
        let asked = |sent: &Sent| matches!(sent, Sent::Kit(event) if event.is::<TokenRequest>());
        let requests: Vec<_> = self
            .queue
            .borrow_mut()
            .extract_if(.., |(_, sent)| asked(sent))
            .collect();
        for (surface_id, sent) in requests {
            if let Sent::Kit(event) = sent
                && let Ok(request) = event.downcast::<TokenRequest>()
            {
                let surface = self
                    .surface_index_by_id(&surface_id)
                    .map(|index| self.surfaces[index].surface.clone());
                self.request_launch_token(surface.as_ref(), *request);
            }
        }
    }

    pub(crate) fn poll_all(&mut self) {
        for window in &mut self.surfaces {
            if window
                .popup
                .as_ref()
                .is_some_and(|popup| closing(&self.popup_commands, popup.id))
            {
                continue;
            }
            window.needs_redraw |= window.app.pump();
            for tab in &mut window.parked {
                tab.app.pump();
            }
            if let Some(handle) = &window.menu_handle {
                handle.set_field_focused(window.app.text_field_focused());
            }
            if self.request_redraw_all {
                window.needs_redraw = true;
            }
        }
        self.request_redraw_all = false;
        // A press may ask for a token and close its popup or window in one turn; the token names that surface.
        self.send_launch_tokens();
        if let Some(hooks) = self.extension_hooks() {
            (hooks.poll)(self);
        }
        self.process_window_commands();
        self.sync_ime();
        self.sync_cursor();
    }

    pub(crate) fn sync_cursor(&mut self) {
        if self.resize_hover.is_some() {
            return;
        }
        let Some(index) = self
            .pointer_surface
            .as_ref()
            .and_then(|surface| self.surface_for(surface))
        else {
            return;
        };
        let icon = self.surfaces[index].app.cursor_icon();
        if icon != self.cursor_icon {
            self.cursor_icon = icon;
            self.show_cursor(icon);
        }
    }

    pub(crate) fn redraw_all(&mut self) {
        let qh = self.qh.clone();
        for window in &mut self.surfaces {
            // With no callback pending the last draw is a refresh old, and a commit without a buffer has Smithay repaint it.
            if window.needs_redraw && !window.frame_pending && window.draw_count > 0 {
                window.draw_with_callback(&self.compositor, &qh);
            }
        }
    }
}

impl ProvidesRegistryState for Runtime {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }

    // An output plugged in or out after the start reaches `OutputHandler` only through the registry.
    registry_handlers![OutputState];
}

impl OutputHandler for Runtime {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output
    }

    fn new_output(&mut self, _: &Connection, qh: &QueueHandle<Self>, output: wl_output::WlOutput) {
        self.open_desktop(&output);
        if let Some(hooks) = self.extension_hooks() {
            (hooks.new_output)(self, qh, &output);
        }
    }

    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}

    fn output_destroyed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        output: wl_output::WlOutput,
    ) {
        let gone = Some(output.id());
        while let Some(index) = self
            .surfaces
            .iter()
            .position(|surface| surface.output == gone)
        {
            self.close_surface(index);
        }
    }
}

delegate_compositor!(Runtime);
delegate_subcompositor!(Runtime);
delegate_output!(Runtime);
delegate_registry!(Runtime);
delegate_xdg_shell!(Runtime);
delegate_xdg_window!(Runtime);

// Objects that send no events, or none that the kit uses.
delegate_noop!(Runtime: ignore LimitlessEffectsV1);
delegate_noop!(Runtime: ignore LimitlessFocusManagerV1);
delegate_noop!(Runtime: ignore LimitlessGlassContainerV1);
delegate_noop!(Runtime: ignore LimitlessGlassEffectV1);
delegate_noop!(Runtime: ignore LimitlessScrollEdgeEffectV1);
delegate_noop!(Runtime: ignore LimitlessVisualEffectV1);
delegate_noop!(Runtime: ignore LimitlessWindowStyleV1);
delegate_noop!(Runtime: ignore OrgKdeKwinAppmenu);
delegate_noop!(Runtime: ignore OrgKdeKwinAppmenuManager);
delegate_noop!(Runtime: ignore WpFractionalScaleManagerV1);
delegate_noop!(Runtime: ignore WpViewport);
delegate_noop!(Runtime: ignore WpViewporter);
delegate_noop!(Runtime: ignore XdgActivationV1);
delegate_noop!(Runtime: ignore XdgDialogV1);
delegate_noop!(Runtime: ignore XdgWmDialogV1);
delegate_noop!(Runtime: ignore ZwpKeyboardShortcutsInhibitManagerV1);
delegate_noop!(Runtime: ignore ZwpKeyboardShortcutsInhibitorV1);
delegate_noop!(Runtime: ignore ZwpTextInputManagerV3);
delegate_noop!(Runtime: ignore ZxdgExporterV2);
delegate_noop!(Runtime: ignore ZxdgImporterV2);
