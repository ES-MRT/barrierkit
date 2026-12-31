use accesskit::Role;
use freya_core::{
    integration::{
        KeyboardEventName, MouseEventName, PlatformEvent, TouchEventName, WheelEventName,
        WheelSource,
    },
    prelude::{CursorIcon, Key, Modifiers, NamedKey, TouchPhase},
};
use sctk::{
    delegate_keyboard, delegate_pointer, delegate_seat, delegate_touch,
    reexports::{
        calloop::{
            LoopHandle,
            timer::{TimeoutAction, Timer},
        },
        client::{
            Connection, Dispatch, Proxy, QueueHandle,
            backend::ObjectId,
            protocol::{
                wl_callback::{self, WlCallback},
                wl_keyboard,
                wl_pointer::{self, AxisSource},
                wl_seat,
                wl_surface::WlSurface,
                wl_touch,
            },
        },
        protocols::wp::cursor_shape::v1::client::wp_cursor_shape_device_v1::Shape as CursorShape,
    },
    seat::{
        Capability, SeatHandler, SeatState,
        keyboard::{
            KeyEvent, KeyboardHandler, Keysym, Modifiers as SctkModifiers, RawModifiers, RepeatInfo,
        },
        pointer::{AxisScroll, BTN_LEFT, PointerEvent, PointerEventKind, PointerHandler},
        touch::TouchHandler,
    },
};
use std::time::{Duration, Instant};
use torin::prelude::CursorPoint;

use crate::main_menu::MainMenu;
use crate::menu::{MenuItem, shortcut_matches};
use crate::platform::{
    WindowEdge,
    app::AppInstance,
    input::store_modifier_flags,
    linux::input::{code, command_key, map_key, modifiers, mouse_button},
    runtime::Runtime,
    surface::{SurfaceRole, physical_point},
    window::WindowControls,
};

impl AppInstance {
    pub(crate) fn text_field_at(&self, (x, y): (f64, f64)) -> bool {
        let (x, y) = (x as f32, y as f32);
        self.tree.elements.iter().any(|(node, element)| {
            matches!(
                element.accessibility().builder.role(),
                Role::TextInput
                    | Role::MultilineTextInput
                    | Role::SearchInput
                    | Role::PasswordInput
            ) && self.tree.layout.get(node).is_some_and(|layout| {
                let area = layout.visible_area();
                (area.min_x()..area.max_x()).contains(&x)
                    && (area.min_y()..area.max_y()).contains(&y)
            })
        })
    }
}

pub(crate) struct RepeatState {
    pub(in crate::platform) event: KeyEvent,
    pub(in crate::platform) rate: Duration,
    pub(in crate::platform) deadline: Instant,
    pub(in crate::platform) pending: bool,
    pub(in crate::platform) due: bool,
    pub(in crate::platform) generation: u64,
    pub(in crate::platform) connection: Connection,
}

pub(in crate::platform) struct RepeatSync(u64);

// Asked before each repeat, as GTK does: a compositor that was busy may still owe the key's release.
impl Dispatch<WlCallback, RepeatSync> for Runtime {
    fn event(
        shell: &mut Self,
        _: &WlCallback,
        _: wl_callback::Event,
        &RepeatSync(generation): &RepeatSync,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let Some(state) = &mut shell.repeat
            && state.generation == generation
        {
            // The repeat waits for the ping: the release may come later in this same batch of events.
            state.due = true;
            shell.ping.ping();
        }
    }
}

pub(in crate::platform) fn stop_repeat(repeat: &mut Option<RepeatState>, generation: &mut u64) {
    *repeat = None;
    *generation = generation.wrapping_add(1);
}

fn edge_shape(edge: Option<WindowEdge>) -> CursorShape {
    match edge {
        None => CursorShape::Default,
        Some(WindowEdge::Top) => CursorShape::NResize,
        Some(WindowEdge::Bottom) => CursorShape::SResize,
        Some(WindowEdge::Left) => CursorShape::WResize,
        Some(WindowEdge::Right) => CursorShape::EResize,
        Some(WindowEdge::TopLeft) => CursorShape::NwResize,
        Some(WindowEdge::TopRight) => CursorShape::NeResize,
        Some(WindowEdge::BottomLeft) => CursorShape::SwResize,
        Some(WindowEdge::BottomRight) => CursorShape::SeResize,
    }
}

pub(in crate::platform) fn cursor_shape_from_icon(icon: CursorIcon) -> CursorShape {
    match icon {
        CursorIcon::Text => CursorShape::Text,
        CursorIcon::Pointer => CursorShape::Pointer,
        CursorIcon::Grab => CursorShape::Grab,
        CursorIcon::Grabbing => CursorShape::Grabbing,
        CursorIcon::NotAllowed => CursorShape::NotAllowed,
        CursorIcon::NResize => CursorShape::NResize,
        CursorIcon::EResize => CursorShape::EResize,
        CursorIcon::SResize => CursorShape::SResize,
        CursorIcon::WResize => CursorShape::WResize,
        CursorIcon::NeResize => CursorShape::NeResize,
        CursorIcon::NwResize => CursorShape::NwResize,
        CursorIcon::SeResize => CursorShape::SeResize,
        CursorIcon::SwResize => CursorShape::SwResize,
        CursorIcon::EwResize => CursorShape::EwResize,
        CursorIcon::NsResize => CursorShape::NsResize,
        CursorIcon::NeswResize => CursorShape::NeswResize,
        CursorIcon::NwseResize => CursorShape::NwseResize,
        CursorIcon::ColResize => CursorShape::ColResize,
        CursorIcon::RowResize => CursorShape::RowResize,
        CursorIcon::Move => CursorShape::Move,
        CursorIcon::Copy => CursorShape::Copy,
        CursorIcon::Alias => CursorShape::Alias,
        CursorIcon::NoDrop => CursorShape::NoDrop,
        CursorIcon::ContextMenu => CursorShape::ContextMenu,
        CursorIcon::Help => CursorShape::Help,
        CursorIcon::Progress => CursorShape::Progress,
        CursorIcon::Wait => CursorShape::Wait,
        CursorIcon::Cell => CursorShape::Cell,
        CursorIcon::Crosshair => CursorShape::Crosshair,
        CursorIcon::VerticalText => CursorShape::VerticalText,
        CursorIcon::AllScroll => CursorShape::AllScroll,
        CursorIcon::ZoomIn => CursorShape::ZoomIn,
        CursorIcon::ZoomOut => CursorShape::ZoomOut,
        CursorIcon::DndAsk => CursorShape::DndAsk,
        CursorIcon::AllResize => CursorShape::AllResize,
        _ => CursorShape::Default,
    }
}

impl SeatHandler for Runtime {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seat
    }

    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, seat: wl_seat::WlSeat) {
        self.seat_handle = Some(seat.clone());
        self.attach_text_input(&seat);
        self.attach_clipboard(&seat);
        if let Some(hooks) = self.extension_hooks() {
            (hooks.new_seat)(self, &seat);
        }
    }

    fn new_capability(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        seat: wl_seat::WlSeat,
        capability: Capability,
    ) {
        match capability {
            Capability::Pointer => {
                if let Ok(pointer) = self.seat.get_pointer::<Self>(qh, &seat) {
                    if let Some(manager) = &self.cursor_shape {
                        self.cursor_shape_device = Some(manager.get_shape_device(&pointer, qh));
                    }
                    self.pointer = Some(pointer);
                }
            }
            Capability::Keyboard => {
                if let Ok(keyboard) = self.seat.get_keyboard::<Self, Self>(qh, &seat, None) {
                    self.keyboard = Some(keyboard);
                }
            }
            Capability::Touch => {
                if let Ok(touch) = self.seat.get_touch::<Self>(qh, &seat) {
                    self.touch = Some(touch);
                }
            }
            _ => {}
        }
    }

    fn remove_capability(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: wl_seat::WlSeat,
        capability: Capability,
    ) {
        match capability {
            Capability::Pointer => {
                if let Some(device) = self.cursor_shape_device.take() {
                    device.destroy();
                }
                if let Some(pointer) = self.pointer.take()
                    && pointer.version() >= 3
                {
                    pointer.release();
                }
            }
            Capability::Keyboard => {
                if let Some(keyboard) = self.keyboard.take()
                    && keyboard.version() >= 3
                {
                    keyboard.release();
                }
                // A keyboard that goes away sends no leave; a held key would repeat forever.
                stop_repeat(&mut self.repeat, &mut self.repeat_generation);
                if let Some(index) = self
                    .keyboard_focus
                    .take()
                    .and_then(|surface| self.surface_for(&surface))
                {
                    self.surfaces[index].app.set_focused(false);
                }
            }
            Capability::Touch => {
                if let Some(touch) = self.touch.take()
                    && touch.version() >= 3
                {
                    touch.release();
                }
            }
            _ => {}
        }
    }

    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
}

// libinput turns a wheel click 15 degrees (value120 120); a click moves three lines, as in Qt and Firefox.
fn wheel_points(axis: &AxisScroll) -> f64 {
    let clicks = if axis.value120 != 0 {
        f64::from(axis.value120) / 120.0
    } else {
        axis.absolute / 15.0
    };
    clicks * 3.0 * f64::from(ctdesign::SCROLL_PHYSICS.line_step)
}

impl Runtime {
    // Freya 0.5 flings a touchpad scroll (WheelSource::Pixel) from Started to Ended.
    fn wheel_gesture(
        &mut self,
        source: Option<AxisSource>,
        horizontal: &AxisScroll,
        vertical: &AxisScroll,
    ) -> (WheelSource, TouchPhase) {
        let stepped = |axis: &AxisScroll| axis.value120 != 0 || axis.discrete != 0;
        let continuous = match source {
            Some(AxisSource::Finger | AxisSource::Continuous) => true,
            Some(_) => false,
            None => !stepped(horizontal) && !stepped(vertical),
        };
        crate::platform::SCROLLED_WITH_A_MOUSE
            .store(!continuous, std::sync::atomic::Ordering::Relaxed);
        if !continuous {
            return (WheelSource::Line, TouchPhase::Moved);
        }
        let phase = if horizontal.stop || vertical.stop {
            self.touchpad_scrolling = false;
            TouchPhase::Ended
        } else if std::mem::replace(&mut self.touchpad_scrolling, true) {
            TouchPhase::Moved
        } else {
            TouchPhase::Started
        };
        (WheelSource::Pixel, phase)
    }

    fn resize_from_edge(&mut self, index: usize, event: &PointerEvent) -> bool {
        let edge = if self.pointer_pressed {
            None
        } else {
            self.resize_edge(index, event.position)
        };
        match event.kind {
            PointerEventKind::Enter { .. } | PointerEventKind::Motion { .. } => {
                if edge != self.resize_hover {
                    self.resize_hover = edge;
                    self.cursor_icon = CursorIcon::Default;
                    if let Some(device) = &self.cursor_shape_device {
                        device.set_shape(self.last_pointer_serial.get(), edge_shape(edge));
                    }
                }
                edge.is_some()
            }
            PointerEventKind::Leave { .. } => {
                self.resize_hover = None;
                // A compositor grab (xdg_toplevel.move, drag) takes the pointer and its release.
                self.pointer_pressed = false;
                false
            }
            PointerEventKind::Press {
                button: BTN_LEFT,
                serial,
                ..
            } if let Some(edge) = edge => {
                if let Some(controls) = self.record_press_serial(index, serial) {
                    controls.resize(edge);
                }
                true
            }
            PointerEventKind::Press { .. } => {
                self.pointer_pressed = true;
                false
            }
            PointerEventKind::Release { .. } => {
                self.pointer_pressed = false;
                false
            }
            _ => false,
        }
    }
}

impl PointerHandler for Runtime {
    fn pointer_frame(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_pointer::WlPointer,
        events: &[PointerEvent],
    ) {
        for event in events {
            let Some(index) = self.surface_for(&event.surface) else {
                continue;
            };
            if matches!(
                event.kind,
                PointerEventKind::Press { .. } | PointerEventKind::Release { .. }
            ) {
                self.end_refused_drag();
            }
            match event.kind {
                PointerEventKind::Enter { serial } => {
                    self.last_pointer_serial.set(serial);
                    self.pointer_surface = Some(event.surface.clone());
                    self.cursor_icon = CursorIcon::Default;
                    if let Some(device) = &self.cursor_shape_device {
                        device.set_shape(serial, CursorShape::Default);
                    }
                }
                PointerEventKind::Leave { .. } => self.pointer_surface = None,
                _ => {}
            }
            // xdg_popup's grab hands the client its own clicks; like AppKit, a click on the window closes its popups.
            // Its release stays here too: Freya would press the element pressed last.
            let is_press = matches!(event.kind, PointerEventKind::Press { .. });
            if is_press {
                self.press_dismissed = self.surfaces[index].role.closes_popups_on_click()
                    && self.dismiss_grabbed_popups_of(index);
            }
            if self.press_dismissed
                && (is_press || matches!(event.kind, PointerEventKind::Release { .. }))
            {
                continue;
            }
            if self.resize_from_edge(index, event) {
                continue;
            }
            match event.kind {
                PointerEventKind::Press { .. } => self.press_position = event.position,
                PointerEventKind::Release { .. } => self.pending_move = None,
                PointerEventKind::Motion { .. } => self.start_pending_move(index, event.position),
                _ => {}
            }
            let position = physical_point(event.position, self.surfaces[index].scale);
            let platform_event = match event.kind {
                PointerEventKind::Enter { .. } | PointerEventKind::Motion { .. } => {
                    PlatformEvent::Mouse {
                        name: MouseEventName::MouseMove,
                        cursor: position,
                        button: None,
                    }
                }
                PointerEventKind::Leave { .. } => PlatformEvent::Mouse {
                    name: MouseEventName::MouseMove,
                    cursor: CursorPoint::from((-1.0, -1.0)),
                    button: None,
                },
                PointerEventKind::Press { button, serial, .. } => {
                    self.record_press_serial(index, serial);
                    if self.surfaces[index].app.text_field_at(position.into()) {
                        self.request_keyboard(index, serial);
                    }
                    PlatformEvent::Mouse {
                        name: MouseEventName::MouseDown,
                        cursor: position,
                        button: Some(mouse_button(button)),
                    }
                }
                PointerEventKind::Release { button, .. } => PlatformEvent::Mouse {
                    name: MouseEventName::MouseUp,
                    cursor: position,
                    button: Some(mouse_button(button)),
                },
                PointerEventKind::Axis {
                    vertical,
                    horizontal,
                    source,
                    ..
                } => {
                    let (source, phase) = self.wheel_gesture(source, &horizontal, &vertical);
                    let along = |axis: &AxisScroll| match source {
                        WheelSource::Line => wheel_points(axis),
                        _ => axis.absolute,
                    };
                    // Freya takes winit's sign, the opposite of Wayland's: a positive delta moves the content down, towards the start.
                    PlatformEvent::Wheel {
                        name: WheelEventName::Wheel,
                        scroll: CursorPoint::from((-along(&horizontal), -along(&vertical))),
                        cursor: position,
                        source,
                        phase,
                    }
                }
            };
            let surface = &mut self.surfaces[index];
            if matches!(event.kind, PointerEventKind::Motion { .. }) && surface.frame_pending {
                surface.pending_motion = Some(platform_event);
                continue;
            }
            if let Some(motion) = surface.pending_motion.take() {
                surface.app.push(motion);
            }
            surface.app.push(platform_event);
        }
    }
}

impl KeyboardHandler for Runtime {
    fn enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        surface: &WlSurface,
        _: u32,
        _: &[u32],
        _: &[Keysym],
    ) {
        self.keyboard_focus = Some(surface.clone());
        if let Some(index) = self.surface_for(surface) {
            self.surfaces[index].app.set_focused(true);
            self.surfaces[index].activate_desktop(true);
        }
    }

    fn leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        surface: &WlSurface,
        _: u32,
    ) {
        if self.keyboard_focus.as_ref() == Some(surface) {
            self.keyboard_focus = None;
            if let Some(index) = self.surface_for(surface) {
                self.surfaces[index].app.set_focused(false);
                self.surfaces[index].activate_desktop(false);
            }
        }
        stop_repeat(&mut self.repeat, &mut self.repeat_generation);
    }

    fn press_key(
        &mut self,
        connection: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        serial: u32,
        event: KeyEvent,
    ) {
        self.last_input_serial.set(serial);
        self.key_event(event.clone(), KeyboardEventName::KeyDown);
        if !event.keysym.is_modifier_key()
            && self.keyboard_focus.is_some()
            && let Some((delay, rate)) = self.repeat_timing()
        {
            self.repeat_generation = self.repeat_generation.wrapping_add(1);
            self.repeat = Some(RepeatState {
                event,
                rate,
                deadline: Instant::now() + delay,
                pending: false,
                due: false,
                generation: self.repeat_generation,
                connection: connection.clone(),
            });
        }
        self.ping.ping();
    }

    fn repeat_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        serial: u32,
        event: KeyEvent,
    ) {
        self.last_input_serial.set(serial);
        self.key_event(event, KeyboardEventName::KeyDown);
    }

    fn release_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        event: KeyEvent,
    ) {
        self.key_event(event.clone(), KeyboardEventName::KeyUp);
        if self
            .repeat
            .as_ref()
            .is_some_and(|state| state.event.raw_code == event.raw_code)
        {
            stop_repeat(&mut self.repeat, &mut self.repeat_generation);
        }
    }

    fn update_modifiers(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        flags: SctkModifiers,
        _: RawModifiers,
        _: u32,
    ) {
        self.modifiers = flags;
        store_modifier_flags(modifiers(flags));
    }

    fn update_repeat_info(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        info: RepeatInfo,
    ) {
        self.repeat_info = Some(info);
    }
}

// GTK's two keys of a contextual menu.
fn opens_menu(key: &Key, modifiers: Modifiers) -> bool {
    match key {
        Key::Named(NamedKey::ContextMenu) => modifiers.is_empty(),
        Key::Named(NamedKey::F10) => modifiers == Modifiers::SHIFT,
        _ => false,
    }
}

impl Runtime {
    pub(super) fn key_event(&mut self, event: KeyEvent, name: KeyboardEventName) {
        let utf8 = event.utf8.as_deref();
        let code = code(event.keysym, event.raw_code);
        let modifiers = modifiers(self.modifiers);
        let key = command_key(map_key(event.keysym, utf8), code, utf8, modifiers);

        let index = self
            .keyboard_focus
            .as_ref()
            .and_then(|surface| self.surface_for(surface))
            .map(|index| self.alert_over(index).unwrap_or(index));

        let shortcut_action = if name == KeyboardEventName::KeyDown {
            index.and_then(|idx| {
                let surface = &self.surfaces[idx];
                // A focused field deletes by character, word or line with Backspace and Delete under any modifier
                // (GTK, AppKit), so no menu shortcut may take them there.
                let deletes_text =
                    matches!(key, Key::Named(NamedKey::Backspace | NamedKey::Delete));
                if surface.app.text_field_focused()
                    && (deletes_text || crate::main_menu::edits_text(modifiers, &key))
                {
                    return None;
                }
                let context = surface.context.as_ref();
                let owner = match &surface.menu_handle {
                    Some(_) => idx,
                    // A sheet holds the keyboard for itself: as under AppKit, no key equivalent reaches the window it covers.
                    None if context?.modal => return None,
                    None => self.surface_index_by_id(context?.parent.as_ref()?)?,
                };
                let menu = self.surfaces[owner].menu_handle.as_ref()?.snapshot().0;
                find_menu_shortcut(&menu, modifiers, &key).map(|action_id| (owner, action_id))
            })
        } else {
            None
        };

        if let Some((idx, ref action_id)) = shortcut_action {
            self.surfaces[idx].app.menu_actions.dispatch(action_id);
        }

        if name == KeyboardEventName::KeyDown
            && key == Key::Named(NamedKey::Escape)
            && let Some(surface) = index.map(|idx| &self.surfaces[idx])
            && !surface.app.text_field_focused()
            && let Some(context) = surface
                .context
                .as_ref()
                .filter(|context| context.parent.is_some() && !context.modal)
        {
            context.controls.close();
            return;
        }

        if name == KeyboardEventName::KeyDown
            && shortcut_action.is_none()
            && opens_menu(&key, modifiers)
            && let Some(surface) = index.map(|idx| &mut self.surfaces[idx])
            && surface.app.open_focused_menu()
        {
            surface.needs_redraw = true;
            return;
        }

        let platform_event = PlatformEvent::Keyboard {
            name,
            key,
            code,
            modifiers,
        };
        if let Some(idx) = index {
            if shortcut_action.is_some() {
                self.poll_all();
                self.redraw_all();
            } else {
                self.surfaces[idx].app.push(platform_event);
            }
        }
    }

    fn repeat_timing(&self) -> Option<(Duration, Duration)> {
        match self.repeat_info? {
            RepeatInfo::Repeat { rate, delay } => Some((
                Duration::from_millis(u64::from(delay)),
                Duration::from_micros(1_000_000 / u64::from(rate.get())),
            )),
            RepeatInfo::Disable => None,
        }
    }

    pub(in crate::platform) fn install_repeat(&mut self, handle: &LoopHandle<Runtime>) {
        if let Some(state) = self.repeat.as_mut().filter(|state| state.due) {
            state.due = false;
            state.pending = false;
            state.deadline = (state.deadline + state.rate).max(Instant::now());
            let event = state.event.clone();
            self.key_event(event, KeyboardEventName::KeyDown);
            self.ping.ping();
        }
        let Some(state) = &mut self.repeat else {
            return;
        };
        if state.pending || self.repeat_info.is_none() {
            return;
        }
        state.pending = true;
        let generation = state.generation;
        let _ = handle.insert_source(
            Timer::from_deadline(state.deadline),
            move |_, _, shell: &mut Runtime| {
                if let Some(state) = &shell.repeat
                    && state.generation == generation
                {
                    let display = state.connection.display();
                    display.sync(&shell.qh, RepeatSync(generation));
                }
                TimeoutAction::Drop
            },
        );
    }
}

impl TouchHandler for Runtime {
    fn down(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_touch::WlTouch,
        serial: u32,
        _: u32,
        surface: WlSurface,
        id: i32,
        position: (f64, f64),
    ) {
        let surface_id = surface.id();
        if let Some(index) = self.surface_index_by_id(&surface_id) {
            self.record_press_serial(index, serial);
        }
        self.touch_surfaces
            .insert(id, (surface_id.clone(), position));
        self.touch_event(surface_id, id, position, TouchPhase::Started);
    }

    fn up(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_touch::WlTouch,
        _: u32,
        _: u32,
        id: i32,
    ) {
        let Some((surface_id, position)) = self.touch_surfaces.remove(&id) else {
            return;
        };
        self.touch_event(surface_id, id, position, TouchPhase::Ended);
    }

    fn motion(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_touch::WlTouch,
        _: u32,
        id: i32,
        position: (f64, f64),
    ) {
        let Some((surface_id, last_position)) = self.touch_surfaces.get_mut(&id) else {
            return;
        };
        *last_position = position;
        let surface_id = surface_id.clone();
        self.touch_event(surface_id, id, position, TouchPhase::Moved);
    }

    fn shape(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_touch::WlTouch,
        _: i32,
        _: f64,
        _: f64,
    ) {
    }

    fn orientation(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_touch::WlTouch,
        _: i32,
        _: f64,
    ) {
    }

    fn cancel(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_touch::WlTouch) {
        for (id, (surface_id, position)) in std::mem::take(&mut self.touch_surfaces) {
            self.touch_event(surface_id, id, position, TouchPhase::Cancelled);
        }
    }
}

impl Runtime {
    fn start_pending_move(&mut self, index: usize, position: (f64, f64)) {
        let Some((window_index, serial, from)) = self.pending_move else {
            return;
        };
        let travelled = (position.0 - from.0).hypot(position.1 - from.1);
        if window_index != index || travelled < f64::from(ctdesign::DRAG.threshold) {
            return;
        }
        self.pending_move = None;
        if let (Some(seat), SurfaceRole::Window(window)) =
            (&self.seat_handle, &self.surfaces[index].role)
        {
            window.move_(seat, serial);
        }
    }

    fn record_press_serial(&mut self, index: usize, serial: u32) -> Option<&WindowControls> {
        self.last_input_serial.set(serial);
        self.last_press_serial = serial;
        let controls = &self.surfaces[index].context.as_ref()?.controls;
        controls.pointer_serial.set(serial);
        Some(controls)
    }

    fn touch_event(
        &mut self,
        surface_id: ObjectId,
        id: i32,
        position: (f64, f64),
        phase: TouchPhase,
    ) {
        let Some(index) = self.surface_index_by_id(&surface_id) else {
            return;
        };
        let platform_event = PlatformEvent::Touch {
            name: match phase {
                TouchPhase::Started => TouchEventName::TouchStart,
                TouchPhase::Moved => TouchEventName::TouchMove,
                TouchPhase::Ended => TouchEventName::TouchEnd,
                TouchPhase::Cancelled => TouchEventName::TouchCancel,
            },
            location: physical_point(position, self.surfaces[index].scale),
            finger_id: id as u64,
            phase,
            force: None,
        };
        self.surfaces[index].app.push(platform_event);
    }
}

delegate_seat!(Runtime);
delegate_pointer!(Runtime);
fn find_menu_shortcut(menu: &MainMenu, modifiers: Modifiers, key: &Key) -> Option<String> {
    menu.menus
        .iter()
        .find_map(|m| find_shortcut_in_items(&m.items, modifiers, key))
}

fn find_shortcut_in_items(items: &[MenuItem], modifiers: Modifiers, key: &Key) -> Option<String> {
    items.iter().find_map(|item| match item {
        MenuItem::Action {
            id,
            shortcut: Some(shortcut),
            enabled: true,
            ..
        } if shortcut_matches(shortcut, modifiers, key) => Some(id.clone()),
        MenuItem::Submenu {
            items: children, ..
        }
        | MenuItem::Palette { items: children } => find_shortcut_in_items(children, modifiers, key),
        _ => None,
    })
}

delegate_keyboard!(Runtime);
delegate_touch!(Runtime);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wheel_click_moves_three_lines_whether_it_carries_value120_or_only_degrees() {
        let three_lines = 3.0 * f64::from(ctdesign::SCROLL_PHYSICS.line_step);
        let high_res = AxisScroll {
            absolute: 15.0,
            value120: 120,
            ..AxisScroll::default()
        };
        let legacy = AxisScroll {
            absolute: 15.0,
            discrete: 1,
            ..AxisScroll::default()
        };
        let half = AxisScroll {
            absolute: 7.5,
            value120: 60,
            ..AxisScroll::default()
        };
        assert_eq!(wheel_points(&high_res), three_lines);
        assert_eq!(wheel_points(&legacy), three_lines);
        assert_eq!(wheel_points(&half), three_lines / 2.0);
    }

    #[test]
    fn the_menu_key_and_shift_f10_ask_for_the_contextual_menu() {
        let opens = |keysym, modifiers| opens_menu(&map_key(keysym, None), modifiers);
        assert!(opens(Keysym::Menu, Modifiers::empty()));
        assert!(opens(Keysym::F10, Modifiers::SHIFT));
        assert!(!opens(Keysym::F10, Modifiers::empty()));
    }
}
