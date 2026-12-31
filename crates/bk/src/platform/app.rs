use accesskit::Role;

use crate::app::DefaultsRevision;
use crate::platform::sys::Bridge;
use crate::styles::Theme;
use ctappearance::Resolved;
use freya_components::{cache::AssetCacher, integration::integration};
use freya_core::events::{emittable::EmmitableEvent, modifiers::ModifiersExt};
use freya_core::prelude::{Code, CursorIcon, Key, Modifiers, NamedKey};
use freya_core::{
    accessibility::tree::{ACCESSIBILITY_ROOT_ID, AccessibilityTree},
    element::IntoElement,
    integration::{
        AccentColor, AnimationClock, AppComponent, CurrentWindowId, EventName, EventsChunk,
        EventsExecutorAdapter, EventsMeasurerAdapter, FxHashMap, FxHashSet, ImeEventName,
        KeyboardEventName, MouseEventName, NavigationMode, New, NodeId, Platform, PlatformEvent,
        PlatformWindow, PreferredTheme, RenderingTicker, RenderingTickerSender, Runner,
        ScreenReader, Tree, UserEvent, WritableUtils, default_fonts,
    },
    prelude::{
        AccessibilityFocusStrategy, AccessibilityId, EventType, State, TouchPhase, WheelEventData,
        WheelSource,
    },
};
use freya_engine::prelude::{FontCollection, FontMgr};
use ragnarok::{EventsExecutorRunner, EventsMeasurerRunner, NodesState};
use std::{
    borrow::Cow,
    cell::{Cell, RefCell},
    ops::Range,
    pin::pin,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    task::{Context, Waker},
};
use torin::prelude::{Area, CursorPoint, Size2D};

use super::{
    ObjectId, Sent,
    calloop::ping::Ping,
    popup::{PopupCommand, PopupHandle, PopupId, Popups},
    timer::{PingWake, TimerQueue, Timers, Wake},
    window::WindowControls,
};

const MAX_SETTLE_PASSES: usize = 4;

#[derive(Clone)]
pub struct KitSender(pub(crate) std::rc::Rc<dyn Fn(Sent)>);

impl KitSender {
    // Without the kit's runner (freya-testing) these events have nowhere to go.
    pub fn get() -> Self {
        freya_core::prelude::try_consume_root_context()
            .unwrap_or_else(|| Self(std::rc::Rc::new(|_| {})))
    }

    pub fn send(&self, event: impl std::any::Any) {
        (self.0)(Sent::Kit(Box::new(event)));
    }
}

static NEXT_WINDOW_ID: AtomicU64 = AtomicU64::new(0);

// What an instance reads from the runner that owns it, so each backend fills one and the driver knows none.
pub struct Host {
    pub(crate) resolved: State<Resolved>,
    pub(crate) ping: Ping,
    pub(crate) queue: Rc<RefCell<Vec<(ObjectId, Sent)>>>,
    pub(crate) popup_commands: Rc<RefCell<Vec<PopupCommand>>>,
    pub(crate) popup_next_id: Rc<Cell<u64>>,
    pub(crate) last_input_serial: Rc<Cell<u32>>,
    pub(crate) timers: TimerQueue,
    pub(crate) wake: Wake,
    pub(crate) font_collection: FontCollection,
    pub(crate) font_manager: FontMgr,
    pub(crate) defaults_revision: State<u64>,
    pub(crate) glass: bool,
    pub(crate) backdrop: bool,
    pub(crate) native_glass: bool,
    pub(crate) native_sheets: bool,
    pub(crate) native_popovers: bool,
    pub(crate) popup_frames: bool,
    pub(crate) popup_materials: bool,
    pub(crate) window_background: bool,
    pub(crate) knobs: bool,
}

#[cfg(test)]
impl Host {
    /// A host with no runner behind it: what an instance asks of it stays in its queues.
    fn detached() -> Self {
        let (ping, source) = super::calloop::ping::make_ping().expect("a ping for the test");
        std::mem::forget(source);
        Self {
            resolved: State::create_global(crate::theme::resolved()),
            ping: ping.clone(),
            queue: Rc::default(),
            popup_commands: Rc::default(),
            popup_next_id: Rc::default(),
            last_input_serial: Rc::default(),
            timers: Rc::default(),
            wake: Wake {
                ping,
                callbacks: Rc::default(),
            },
            font_collection: crate::fonts::collection(),
            font_manager: crate::fonts::manager(),
            defaults_revision: State::create_global(0),
            glass: false,
            backdrop: false,
            native_glass: false,
            native_sheets: false,
            native_popovers: false,
            popup_frames: false,
            popup_materials: false,
            window_background: false,
            knobs: false,
        }
    }
}

pub struct AppInstance {
    pub(crate) runner: Runner,
    pub(crate) tree: Tree,
    nodes_state: NodesState<NodeId>,
    events_sender: futures_channel::mpsc::UnboundedSender<EventsChunk>,
    events_receiver: futures_channel::mpsc::UnboundedReceiver<EventsChunk>,
    pub(crate) platform: PlatformWindow,
    _animation_clock: AnimationClock,
    pub(crate) ticker_sender: RenderingTickerSender,
    pub(crate) font_collection: FontCollection,
    pub(crate) font_manager: FontMgr,
    fallback_fonts: Vec<Cow<'static, str>>,
    scale_factor: f64,
    size: Size2D,
    needs_layout: bool,
    pub(crate) waker: Waker,
    pub(crate) menu_actions: crate::app::MenuActions,
    pub(crate) resolved: State<Resolved>,
    #[allow(dead_code, reason = "only the Linux compositor reports it")]
    pub(crate) glass_luma: State<Option<f32>>,
    pub(crate) accessibility: AccessibilityTree,
    pub(crate) accessibility_initialized: bool,
    pub(crate) bridge: Option<Bridge>,
    pub(crate) marked: bool,
    pub(crate) requested_focus: Option<AccessibilityFocusStrategy>,
    pub(crate) pending_shortcuts: Vec<Key>,
    inputs: crate::spelling::InputParagraphs,
    pub(crate) glass: super::GlassOutbox,
    pub(crate) knobs: super::KnobOutbox,
    backdrop: bool,
    pub(crate) chromes: Vec<super::backdrop::Chrome>,
    controls: Option<WindowControls>,
    // Where the input method shows its candidates: AppKit's `firstRect` and text-input-v3's cursor rectangle.
    pub(crate) ime_area: Option<(i32, i32, i32, i32)>,
    composing: bool,
}

pub enum InstanceRole {
    Window {
        controls: Box<WindowControls>,
        menu: Option<crate::main_menu::MenuHandle>,
        theme: Theme,
        resolved: State<Resolved>,
    },
    Popup {
        id: PopupId,
        placed: Rc<Cell<(i32, i32)>>,
        frame: Option<super::popup::PopupFrame>,
        speaks: bool,
    },
    #[cfg(feature = "shell")]
    #[allow(dead_code, reason = "only the Linux shell extension builds it")]
    Surface,
}

impl AppInstance {
    pub fn new(
        host: &Host,
        owner: ObjectId,
        app: AppComponent,
        scale_factor: f64,
        size: (u32, u32),
        role: InstanceRole,
        extend: impl FnOnce(&mut Runner),
    ) -> Self {
        let published = match &role {
            InstanceRole::Popup { speaks, .. } => *speaks,
            _ => true,
        };
        let (window, popup, menu_handle, theme, resolved) = match role {
            InstanceRole::Window {
                controls,
                menu,
                theme,
                resolved,
            } => (Some(*controls), None, menu, theme, resolved),
            InstanceRole::Popup {
                id, placed, frame, ..
            } => (
                None,
                Some((id, placed, frame)),
                None,
                Theme::tengen(),
                host.resolved,
            ),
            #[cfg(feature = "shell")]
            InstanceRole::Surface => (None, None, None, Theme::tengen(), host.resolved),
        };
        let waker = futures_util::task::waker(Arc::new(PingWake(host.ping.clone())));
        let send: Rc<dyn Fn(Sent)> = {
            let (queue, ping, owner) = (host.queue.clone(), host.ping.clone(), owner.clone());
            Rc::new(move |event| {
                queue.borrow_mut().push((owner.clone(), event));
                ping.ping();
            })
        };
        let mut runner = Runner::new(move || {
            crate::chrome::themed_root(theme.clone(), integration(app.clone())).into_element()
        });
        let glass_luma = runner.run_in(|| State::create(None));
        let popups = Popups {
            queue: host.popup_commands.clone(),
            ping: host.ping.clone(),
            next_id: host.popup_next_id.clone(),
            last_serial: host.last_input_serial.clone(),
            owner,
            current: popup.as_ref().map(|(id, ..)| *id),
            placed: popup
                .as_ref()
                .map_or_else(Rc::default, |(_, placed, _)| placed.clone()),
            scroll_shift: Rc::default(),
            glass_luma,
        };
        let frame = popup.as_ref().and_then(|(.., frame)| *frame);
        let popup_handle = popup.map(|(id, ..)| PopupHandle {
            id,
            popups: popups.clone(),
        });
        let timers = Timers {
            queue: host.timers.clone(),
            ping: host.ping.clone(),
            wake: host.wake.clone(),
        };
        let font_collection = host.font_collection.clone();
        let font_manager = host.font_manager.clone();
        let defaults_revision = host.defaults_revision;
        let (events_sender, events_receiver) = futures_channel::mpsc::unbounded();

        runner.provide_root_context(ScreenReader::new);
        runner.provide_root_context(move || resolved);
        runner.provide_root_context(move || popups.clone());
        let menu_actions = runner.provide_root_context(crate::app::MenuActions::default);
        let (ticker_sender, ticker) = RenderingTicker::new();
        runner.provide_root_context(|| ticker);
        let animation_clock = runner.provide_root_context(AnimationClock::new);
        runner.provide_root_context(AssetCacher::create);
        let scroll_frames =
            runner.run_in(|| crate::titlebar::ScrollFrames(State::create(Vec::new())));
        runner.provide_root_context(move || scroll_frames);

        let mut tree = Tree::default();

        let platform = runner.run_in(|| PlatformWindow {
            id: NEXT_WINDOW_ID.fetch_add(1, Ordering::Relaxed),
            focused_accessibility_id: State::create(ACCESSIBILITY_ROOT_ID),
            focused_accessibility_node: State::create(accesskit::Node::new(Role::Window)),
            root_size: State::create(logical_size(size, scale_factor)),
            scale_factor: State::create(scale_factor),
            custom_scale_factor: State::create(1.0),
            navigation_mode: State::create(NavigationMode::NotKeyboard),
            preferred_theme: State::create(PreferredTheme::Light),
            is_app_focused: State::create(true),
            accent_color: State::create(AccentColor::default()),
            sender: {
                let send = send.clone();
                Rc::new(move |event: UserEvent| send(Sent::User(event)))
            },
        });
        Platform::get().register_window(platform.clone());
        runner.provide_root_context(|| CurrentWindowId(platform.id));
        runner.provide_root_context(move || KitSender(send));
        let glass = window.is_some() && host.glass;
        runner.provide_root_context(move || super::GlassSupport(glass));
        let glass_outbox = runner.provide_root_context(super::GlassOutbox::default);
        let backdrop = window.is_some() && host.backdrop;
        runner.provide_root_context(move || super::backdrop::BackdropSupport(backdrop));
        let native_glass = backdrop && host.native_glass;
        runner.provide_root_context(move || super::backdrop::NativeGlass(native_glass));
        runner.provide_root_context(move || super::backdrop::NativeSheets(host.native_sheets));
        runner.provide_root_context(move || super::backdrop::NativePopovers(host.native_popovers));
        runner.provide_root_context(move || super::popup::SystemPopupFrames(host.popup_frames));
        runner.provide_root_context(move || super::popup::PopupMaterials(host.popup_materials));
        if let Some(frame) = frame {
            runner.provide_root_context(move || frame);
        }
        let window_background = window.is_some() && host.window_background;
        runner.provide_root_context(move || {
            super::backdrop::SystemWindowBackground(window_background)
        });
        runner.provide_root_context(move || super::KnobSupport(host.knobs));
        let knob_outbox = runner.provide_root_context(super::KnobOutbox::default);
        let inputs = runner.provide_root_context(crate::spelling::InputParagraphs::default);

        if let Some(handle) = menu_handle {
            runner.provide_root_context(move || handle);
        }
        extend(&mut runner);
        let controls = window.clone();
        if let Some(window) = window {
            runner.provide_root_context(move || window);
        }
        if let Some(handle) = popup_handle {
            runner.provide_root_context(move || handle);
        }
        runner.provide_root_context(move || timers);
        runner.provide_root_context(move || DefaultsRevision(defaults_revision));
        runner.provide_root_context(|| super::backdrop::OpenSheets(State::create(0)));
        runner.provide_root_context(|| tree.accessibility_generator.clone());
        runner.provide_root_context(|| font_collection.clone());

        let mutations = runner.sync_and_update();
        let requested_focus = runner
            .run_in(|| tree.apply_mutations(mutations, scale_factor as f32))
            .auto_focus;

        let accessibility = AccessibilityTree::default();
        let bridge = Bridge::for_instance(published, &waker);

        Self {
            runner,
            tree,
            nodes_state: NodesState::default(),
            events_sender,
            events_receiver,
            platform,
            _animation_clock: animation_clock,
            ticker_sender,
            font_collection,
            font_manager,
            fallback_fonts: default_fonts(),
            scale_factor,
            size: Size2D::new(size.0 as f32, size.1 as f32),
            needs_layout: true,
            waker,
            menu_actions,
            resolved,
            glass_luma,
            accessibility,
            accessibility_initialized: false,
            bridge,
            marked: false,
            requested_focus,
            pending_shortcuts: Vec::new(),
            inputs,
            glass: glass_outbox,
            knobs: knob_outbox,
            backdrop,
            chromes: Vec::new(),
            controls,
            ime_area: None,
            composing: false,
        }
    }

    pub(crate) fn cursor_icon(&self) -> CursorIcon {
        self.tree.cursor_icon(&self.nodes_state)
    }

    pub(crate) fn focused_role(&self) -> Role {
        self.platform.focused_accessibility_node.peek().role()
    }

    pub(crate) fn edit_focused_field(&mut self, id: &str) -> bool {
        let key = crate::main_menu::field_edit_key(id).filter(|_| self.text_field_focused());
        if let Some(key) = key {
            self.pending_shortcuts.push(Key::Character(key.into()));
        }
        key.is_some()
    }

    pub(crate) fn text_field_focused(&self) -> bool {
        matches!(
            self.focused_role(),
            Role::TextInput
                | Role::MultilineTextInput
                | Role::SearchInput
                | Role::PasswordInput
                | Role::Label
        )
    }

    /// Shows `text` in the focused field as an input method's text under composition; an empty one ends it.
    pub(crate) fn compose(&mut self, text: String) {
        if text.is_empty() && !self.composing {
            return;
        }
        self.composing = !text.is_empty();
        if let Some(controls) = &self.controls {
            let mut preedit = controls.ime_preedit;
            preedit.set_if_modified(text.clone());
        }
        self.push(PlatformEvent::ImePreedit {
            name: ImeEventName::Preedit,
            text,
            cursor: None,
        });
    }

    /// An input method's committed text reaches the field as the key that types it, once `replaced` characters before
    /// the caret are gone.
    pub(crate) fn commit_text(&mut self, text: String, replaced: usize) {
        self.compose(String::new());
        for _ in 0..replaced {
            self.press(
                Key::Named(NamedKey::Backspace),
                Code::Backspace,
                Modifiers::empty(),
            );
        }
        self.press(Key::Character(text), Code::Unidentified, Modifiers::empty());
    }

    pub(crate) fn set_focused(&mut self, focused: bool) {
        self.platform.is_app_focused.set(focused);
        if let Some(bridge) = &mut self.bridge {
            bridge.set_focused(focused);
        }
        self.waker.wake_by_ref();
    }

    pub(crate) fn resize(&mut self, size: (u32, u32), scale_factor: f64) {
        let physical = Size2D::new(size.0 as f32, size.1 as f32);
        let rescaled = scale_factor != self.scale_factor;
        if physical == self.size && !rescaled {
            return;
        }
        self.size = physical;
        self.scale_factor = scale_factor;
        self.platform
            .root_size
            .set(logical_size(size, scale_factor));
        self.platform.scale_factor.set(scale_factor);
        if rescaled {
            self.tree.set_scale_factor(scale_factor as f32);
        }
        self.tree.layout.reset();
        // Cached paragraphs are keyed by style and width, not by scale.
        if rescaled {
            self.tree.text_cache.reset();
        }
        self.needs_layout = true;
    }

    pub(crate) fn poll(&mut self) -> bool {
        let mut cx = Context::from_waker(&self.waker);
        let ready = {
            let future = pin!(self.runner.handle_events());
            future.poll(&mut cx).is_ready()
        };

        ready | self.run_pending_events()
    }

    fn run_pending_events(&mut self) -> bool {
        let mut dirty = false;
        while let Ok(chunk) = self.events_receiver.try_recv() {
            match chunk {
                EventsChunk::Processed(events) => {
                    EventsExecutorAdapter {
                        runner: &mut self.runner,
                    }
                    .run(&mut self.nodes_state, events);
                    dirty = true;
                }
                EventsChunk::Batch(events) => {
                    dirty |= !events.is_empty();
                    for event in events {
                        self.runner.handle_event(
                            event.node_id,
                            event.name,
                            event.data,
                            event.bubbles,
                        );
                    }
                }
            }
        }
        dirty
    }

    pub(crate) fn accessibility_pending(&self) -> bool {
        if self.bridge.as_ref().is_some_and(|bridge| bridge.pending()) {
            return true;
        }
        self.requested_focus.is_some() || !self.tree.accessibility_diff.added_or_updated.is_empty()
    }

    fn has_screen_reader(&self) -> bool {
        self.bridge.as_ref().is_some_and(|bridge| bridge.engaged())
    }

    fn next_typing_control(&mut self, strategy: AccessibilityFocusStrategy) -> AccessibilityId {
        let start = self.accessibility.focused_id;
        let typing: FxHashSet<AccessibilityId> = (self.tree.accessibility_state.iter())
            .filter(|(node, _)| {
                (self.tree.elements.get(node))
                    .is_some_and(|element| takes_typing(element.accessibility().builder.role()))
            })
            .map(|(_, state)| state.a11y_id)
            .collect();
        let steps = self.tree.accessibility_state.len();
        let found = std::iter::repeat_with(|| {
            (self.accessibility).focus_node_with_strategy(strategy.clone(), &mut self.tree);
            self.accessibility.focused_id
        })
        .take(steps)
        .find(|reached| *reached == start || typing.contains(reached))
        .unwrap_or(start);
        self.accessibility.focused_id = start;
        found
    }

    pub(crate) fn update(&mut self) -> bool {
        self.take_bridge_actions();
        let requested_focus = (self.requested_focus.take())
            .or_else(|| self.tree.accessibility_diff.requested_focus.take());
        let focused = AccessibilityFocusStrategy::Node(self.accessibility.focused_id);
        if requested_focus.as_ref().is_some_and(|to| *to != focused) {
            self.compose(String::new());
        }
        let mutations = self.runner.sync_and_update();
        let scale_factor = self.scale_factor as f32;
        let result = self
            .runner
            .run_in(|| self.tree.apply_mutations(mutations, scale_factor));
        if let Some(strategy) = result.auto_focus {
            self.requested_focus.get_or_insert(strategy);
        }
        if result.needs_render {
            self.needs_layout = true;
        }
        self.layout();

        let full_tree = (!self.accessibility_initialized
            || self
                .bridge
                .as_ref()
                .is_some_and(|bridge| bridge.tree_requested()))
        .then(|| self.accessibility.init(&mut self.tree, ""));
        self.accessibility_initialized = true;
        let mut accessibility_update =
            self.accessibility
                .process_updates(&mut self.tree, &self.events_sender, "");
        let mut tabbed = false;
        if let Some(strategy) = requested_focus {
            tabbed = matches!(
                strategy,
                AccessibilityFocusStrategy::Forward(_) | AccessibilityFocusStrategy::Backward(_)
            );
            if tabbed {
                self.platform.navigation_mode.set(NavigationMode::Keyboard);
            }
            let strategy = match tabbed && !crate::platform::full_keyboard_access() {
                true => AccessibilityFocusStrategy::Node(self.next_typing_control(strategy)),
                false => strategy,
            };
            self.accessibility
                .focus_node_with_strategy(strategy, &mut self.tree);
            accessibility_update.focus = self.accessibility.focused_id;
        }
        let focus_moved =
            *self.platform.focused_accessibility_id.peek() != accessibility_update.focus;
        self.platform
            .focused_accessibility_id
            .set_if_modified(accessibility_update.focus);
        self.publish_accessibility(full_tree, accessibility_update, focus_moved);
        if focus_moved && let Some(focused) = self.accessibility.focused_node_id() {
            self.reveal(focused, tabbed);
        }
        if let Some(node_id) = self.accessibility.focused_node_id()
            && let Some(layout_node) = self.tree.layout.get(&node_id)
        {
            let area = layout_node.visible_area();
            self.platform.focused_accessibility_node.set_if_modified(
                AccessibilityTree::create_node(node_id, layout_node, &self.tree, ""),
            );
            if self.text_field_focused() {
                let area = area.scale(
                    1.0 / self.scale_factor as f32,
                    1.0 / self.scale_factor as f32,
                );
                let area = area.round().to_i32();
                self.ime_area = Some((area.min_x(), area.min_y(), area.width(), area.height()));
            }
        }
        for key in std::mem::take(&mut self.pending_shortcuts) {
            self.press(key, Code::Unidentified, Modifiers::ctrl_or_meta());
        }
        result.needs_render
    }

    // Freya 0.5.4 scrolls only to a view with no part in sight, and by device pixels where a scroll view counts points
    // (freya#2672). `whole` also shows the rest of one cut off, as AppKit's Tab does.
    fn reveal(&self, node: NodeId, whole: bool) {
        let Some(effects) = self.tree.effect_state.get(&node) else {
            return;
        };
        let area = |node| self.tree.layout.get(node).map(|layout| layout.area);
        let points = |pixels: f32| {
            let points = f64::from(pixels) / self.scale_factor;
            points.signum() * points.abs().ceil()
        };
        let Some(mut shown) = area(&node) else {
            return;
        };
        let mut scrolls = Vec::new();
        for scrollable in effects.scrollables.iter().rev() {
            let Some(view) = area(scrollable) else {
                continue;
            };
            let x = nearest_shift(shown.x_range(), view.x_range());
            let y = nearest_shift(shown.y_range(), view.y_range());
            if (x, y) == (0.0, 0.0) || !whole && view.intersects(&shown) {
                continue;
            }
            scrolls.push(EmmitableEvent {
                name: EventName::Wheel,
                source_event: EventName::Wheel,
                node_id: *scrollable,
                data: EventType::Wheel(WheelEventData::new(
                    points(x),
                    points(y),
                    WheelSource::Custom,
                    TouchPhase::Moved,
                    CursorPoint::default(),
                    CursorPoint::default(),
                )),
                bubbles: false,
            });
            shown = shown.translate((x, y).into());
        }
        if !scrolls.is_empty() {
            let _ = self
                .events_sender
                .unbounded_send(EventsChunk::Batch(scrolls));
            self.waker.wake_by_ref();
        }
    }

    // A screen reader's action goes to the node it names, as Freya's runner sends it: `on_press` and items take its Click.
    fn take_bridge_actions(&mut self) {
        let Some(bridge) = &self.bridge else {
            return;
        };
        let requests = bridge.take_actions();
        if requests.is_empty() {
            return;
        }
        for request in requests {
            if request.action == accesskit::Action::SetValue {
                if let Some(accesskit::ActionData::Value(text)) = request.data {
                    crate::accessibility::set_value(request.target_node, text.into());
                }
                continue;
            }
            if request.action == accesskit::Action::ScrollIntoView {
                if let Some(node) = self.accessibility.map.get(&request.target_node) {
                    self.reveal(*node, true);
                }
                continue;
            }
            if request.action == accesskit::Action::Click
                && crate::accessibility::confirms(
                    request.target_node,
                    self.accessibility.focused_id,
                )
            {
                self.press(
                    Key::Named(freya_core::prelude::NamedKey::Enter),
                    Code::Enter,
                    Modifiers::empty(),
                );
                continue;
            }
            self.accessibility
                .handle_action(request, &mut self.tree, &self.events_sender);
        }
        self.waker.wake_by_ref();
    }

    // shortcut: a tree with marks (child behaviors, text fields) is sent whole on every change; send diffs when a screen reader lags on big trees.
    fn publish_accessibility(
        &mut self,
        full_tree: Option<accesskit::TreeUpdate>,
        update: accesskit::TreeUpdate,
        focus_moved: bool,
    ) {
        if !self.has_screen_reader() {
            return;
        }
        let changed = focus_moved || !update.nodes.is_empty();
        let marked = self.marked || crate::accessibility::has_marks(&update);
        let tree = match full_tree {
            Some(tree) => Some(tree),
            None if changed && marked => Some(self.accessibility.init(&mut self.tree, "")),
            None if changed => None,
            None => return,
        };
        let update = match tree {
            Some(mut tree) => {
                self.marked = crate::accessibility::resolve_marks(&mut tree);
                tree
            }
            None => update,
        };
        if let Some(bridge) = &mut self.bridge {
            bridge.update(update);
        }
    }

    // Freya's `handle_events` returns on dirty scopes before it polls the woken tasks or waits on its channel, so it runs again after each update until it waits: stopping earlier leaves those tasks asleep with no waker, and a size read through on_sized misses the frame.
    pub(crate) fn pump(&mut self) -> bool {
        let mut needs_render = false;
        for _ in 0..MAX_SETTLE_PASSES {
            if !(self.poll() || self.accessibility_pending()) {
                return needs_render;
            }
            needs_render |= self.update();
        }
        self.waker.wake_by_ref();
        needs_render
    }

    pub(crate) fn layout(&mut self) {
        if !self.needs_layout {
            return;
        }
        let before = self
            .has_screen_reader()
            .then(|| areas(&self.tree).collect::<FxHashMap<_, _>>());
        self.tree.measure_layout(
            self.size,
            &mut self.font_collection,
            &self.font_manager,
            &self.events_sender,
            &mut self.nodes_state,
            self.scale_factor,
            &self.fallback_fonts,
        );
        for node in self.tree.layout.results.values_mut() {
            node.area = snapped(node.area);
            node.inner_area = snapped(node.inner_area.cast_unit()).cast_unit();
        }
        if let Some(before) = before {
            report_moved(&mut self.tree, &before);
        }
        self.inputs.refresh(&self.tree);
        if self.backdrop {
            self.chromes =
                super::backdrop::collect(&self.tree, self.size, self.scale_factor as f32);
        }
        self.needs_layout = false;
        #[cfg(feature = "mockup")]
        crate::mockup::capture(crate::mockup::Surface {
            id: self.platform.id,
            title: self.controls.as_ref().map(|controls| &*controls.title),
            tree: &self.tree,
            size: self.size,
            scale: self.scale_factor,
            font_collection: &mut self.font_collection,
            font_manager: &self.font_manager,
            background: match self.controls {
                Some(_) => {
                    crate::theme::color(crate::theme::surface_background(&self.resolved.read()))
                }
                None => crate::theme::color(ctdesign::Rgba::TRANSPARENT),
            },
        });
    }

    fn press(&mut self, key: Key, code: Code, modifiers: Modifiers) {
        for name in [KeyboardEventName::KeyDown, KeyboardEventName::KeyUp] {
            self.push(PlatformEvent::Keyboard {
                name,
                key: key.clone(),
                code,
                modifiers,
            });
        }
    }

    pub(crate) fn push(&mut self, event: PlatformEvent) {
        if matches!(
            event,
            PlatformEvent::Mouse {
                name: MouseEventName::MouseDown,
                ..
            }
        ) {
            self.platform
                .navigation_mode
                .set_if_modified(NavigationMode::NotKeyboard);
        }
        // ragnarok marks a node pressed only once its down has run; a release measured before that loses its press.
        self.run_pending_events();
        // ragnarok emits only to nodes with a layout result; a resize clears them, and a key or click then is lost.
        self.layout();
        let mut adapter = EventsMeasurerAdapter {
            scale_factor: self.scale_factor,
            tree: &mut self.tree,
        };
        let focused = self.accessibility.focused_node_id();
        let processed = adapter.run(&mut vec![event], &mut self.nodes_state, focused);
        let _ = self
            .events_sender
            .unbounded_send(EventsChunk::Processed(processed));
        self.waker.wake_by_ref();
    }
}

impl Drop for AppInstance {
    fn drop(&mut self) {
        Platform::get().unregister_window(self.platform.id);
    }
}

// The least that `view` scrolls to show `item`; none for one already whole, or longer than the view and partly in it.
fn nearest_shift(item: Range<f32>, view: Range<f32>) -> f32 {
    let (start, end) = (view.start - item.start, view.end - item.end);
    let longer = item.end - item.start > view.end - view.start;
    if start * end <= 0.0 || longer && item.start < view.end && view.start < item.end {
        0.0
    } else if start.abs() < end.abs() {
        start
    } else {
        end
    }
}

fn areas(tree: &Tree) -> impl Iterator<Item = (NodeId, Area)> {
    (tree.layout.results.iter()).map(|(node, layout)| (*node, layout.area))
}

// Freya 0.5.4 reports a view that changed, not one that a scroll or a resize moved (freya#2638).
fn report_moved(tree: &mut Tree, before: &FxHashMap<NodeId, Area>) {
    let moved: Vec<NodeId> = areas(tree)
        .filter(|(node, area)| before.get(node) != Some(area))
        .map(|(node, _)| node)
        .collect();
    tree.accessibility_diff.added_or_updated.extend(moved);
}

fn logical_size(size: (u32, u32), scale_factor: f64) -> Size2D {
    Size2D::new(size.0 as f32, size.1 as f32) / scale_factor as f32
}

// SwiftUI lays every view on whole device pixels; torin keeps fractions, which soften edges and move centered views a
// pixel (docs/barrierkit/04-appearance-and-tokens.md#pixel-grid). The layout is in device pixels, so the edges round; a
// view thinner than a pixel keeps one.
fn snapped(area: Area) -> Area {
    let mut rounded = area.round();
    if area.width() > 0.0 && rounded.width() == 0.0 {
        rounded.size.width = 1.0;
    }
    if area.height() > 0.0 && rounded.height() == 0.0 {
        rounded.size.height = 1.0;
    }
    rounded
}

fn takes_typing(role: Role) -> bool {
    matches!(
        role,
        Role::TextInput
            | Role::MultilineTextInput
            | Role::SearchInput
            | Role::PasswordInput
            | Role::List
            | Role::ListBox
            | Role::ListItem
            | Role::Table
            | Role::Row
            | Role::Tree
            | Role::TreeItem
            | Role::Grid
            | Role::MenuItem
    )
}

#[cfg(test)]
mod typing_tests {
    use std::any::Any;

    use freya_core::elements::paragraph::ParagraphElement;
    use freya_core::integration::GlobalContexts;
    use freya_core::prelude::{AccessibilityFocusMovement, ChildrenExt, Element, rect, use_state};

    use super::*;
    use crate::controls::{SecureField, TextField};
    use crate::password::PasswordField;

    // A popup has no `WindowControls`, so this covers a field in a popover as well as one in a window.
    fn popup(app: fn() -> Element) -> AppInstance {
        let platform = Platform::new(|_| {});
        GlobalContexts::register().insert_context(platform);
        let role = InstanceRole::Popup {
            id: PopupId::default(),
            placed: Rc::default(),
            frame: None,
            speaks: true,
        };
        let mut app = AppInstance::new(
            &Host::detached(),
            ObjectId::null(),
            app.into(),
            1.0,
            (300, 60),
            role,
            |_| {},
        );
        settle(&mut app);
        app
    }

    fn settle(app: &mut AppInstance) {
        while app.poll() {
            app.update();
        }
    }

    fn drawn(app: &AppInstance) -> String {
        app.tree
            .elements
            .values()
            .filter_map(|element| (&**element as &dyn Any).downcast_ref::<ParagraphElement>())
            .flat_map(|paragraph| paragraph.spans.iter().map(|span| span.text.to_string()))
            .collect()
    }

    #[test]
    fn a_field_in_a_popup_shows_what_an_input_method_composes_and_keeps_what_it_commits() {
        let field = || {
            let value = use_state(String::new);
            TextField::new(value, "").auto_focus(true).into_element()
        };
        let mut app = popup(field);
        assert!(app.text_field_focused());
        assert!(app.ime_area.is_some());
        app.compose("´".into());
        settle(&mut app);
        assert_eq!(drawn(&app), "´");
        app.commit_text("e".into(), 0);
        settle(&mut app);
        assert_eq!(drawn(&app), "e");
        // The accents a held key offers take the place of its letter.
        app.commit_text("é".into(), 1);
        settle(&mut app);
        assert_eq!(drawn(&app), "é");
    }

    #[test]
    fn a_composition_leaves_with_the_focus() {
        let fields = || {
            let [first, second] = [use_state(String::new), use_state(String::new)];
            rect()
                .child(TextField::new(first, "").auto_focus(true))
                .child(TextField::new(second, ""))
                .into_element()
        };
        let mut app = popup(fields);
        app.compose("´".into());
        settle(&mut app);
        assert_eq!(drawn(&app), "´");
        let next = AccessibilityFocusMovement::OutsideGroup;
        app.requested_focus = Some(AccessibilityFocusStrategy::Forward(next));
        app.update();
        settle(&mut app);
        assert_eq!(drawn(&app), "");
    }

    #[test]
    fn a_password_field_says_it_is_one() {
        let field = || {
            let field = use_state(PasswordField::default);
            SecureField::new(field, "").auto_focus(true).into_element()
        };
        assert_eq!(popup(field).focused_role(), Role::PasswordInput);
    }
}

#[cfg(test)]
mod snap_tests {
    use super::*;

    #[test]
    fn edges_round_to_device_pixels_and_a_hairline_keeps_one() {
        let centered = snapped(Area::new((76.5, 10.25).into(), (12.0, 20.5).into()));
        assert_eq!(
            centered,
            Area::new((77.0, 10.0).into(), (12.0, 21.0).into())
        );
        let hairline = snapped(Area::new((0.0, 52.5).into(), (100.0, 0.5).into()));
        assert_eq!(hairline.height(), 1.0);
    }
}

#[cfg(test)]
mod input_tests {
    use std::{cell::RefCell, collections::HashMap, rc::Rc};

    use freya_core::prelude::*;
    use freya_testing::TestingRunner;
    use torin::prelude::Size2D;

    use crate::controls::SearchField;

    #[test]
    fn a_key_after_a_resize_reaches_the_field_once_the_window_is_laid_out_again() {
        let shown = Rc::new(RefCell::new(String::new()));
        let mirror = shown.clone();
        let field = move || {
            let value = use_state(String::new);
            mirror.replace(value.read().clone());
            SearchField::new(value, "").auto_focus(true)
        };
        let (mut window, ()) = TestingRunner::new(field, Size2D::new(300.0, 60.0), |_| {}, 1.0);
        window.sync_and_update();
        window.write_text("a");
        assert_eq!(*shown.borrow(), "a");
        window.set_fonts(HashMap::new());
        window.write_text("b");
        assert_eq!(*shown.borrow(), "a");
        window.set_fonts(HashMap::new());
        window.process_events_and_layout();
        window.write_text("c");
        assert_eq!(*shown.borrow(), "ac");
    }
}

#[cfg(test)]
pub(crate) mod instance_tests {
    use accesskit::Role;
    use freya_core::{integration::GlobalContexts, prelude::*};
    use torin::prelude::{Area, Size};

    use super::*;
    use crate::scroll::ScrollView;

    pub(crate) fn instance(app: fn() -> Element, size: (u32, u32), scale: f64) -> AppInstance {
        GlobalContexts::register();
        GlobalContexts::get().insert_context(Platform::new(|_| {}));
        let role = InstanceRole::Popup {
            id: PopupId::default(),
            placed: Rc::default(),
            frame: None,
            speaks: true,
        };
        let mut app = AppInstance::new(
            &Host::detached(),
            ObjectId::null(),
            app.into(),
            scale,
            size,
            role,
            |_| {},
        );
        app.settle();
        app
    }

    impl AppInstance {
        pub(crate) fn settle(&mut self) {
            while self.poll() || self.accessibility_pending() {
                self.update();
            }
        }
    }

    fn button(app: &AppInstance, index: usize) -> Area {
        let mut areas = Vec::new();
        app.tree.traverse_depth(|node| {
            if app.tree.elements[&node].accessibility().builder.role() == Role::Button {
                areas.push(app.tree.layout.get(&node).expect("laid out").area);
            }
        });
        areas[index]
    }

    fn buttons() -> Element {
        let button = |_| {
            rect()
                .width(Size::px(50.0))
                .height(Size::px(40.0))
                .a11y_focusable(true)
                .a11y_role(Role::Button)
                .into_element()
        };
        ScrollView::new()
            .children((0..6).map(button))
            .into_element()
    }

    #[test]
    fn tab_brings_the_whole_control_into_view_at_any_scale() {
        for scale in [1.0, 1.5, 2.0] {
            let side = (100.0 * scale) as u32;
            let mut app = instance(buttons, (side, side), scale);
            let window = Area::from_size((side as f32, side as f32).into());
            for index in [0, 1, 2, 3, 4, 5, 0] {
                app.requested_focus = Some(AccessibilityFocusStrategy::Forward(
                    AccessibilityFocusMovement::OutsideGroup,
                ));
                app.settle();
                let area = button(&app, index);
                assert!(window.contains_rect(&area), "{index} at {scale}: {area:?}");
            }
        }
    }

    #[test]
    fn a_scroll_view_moves_the_least_that_shows_an_item() {
        assert_eq!(nearest_shift(20.0..40.0, 0.0..100.0), 0.0);
        assert_eq!(nearest_shift(80.0..120.0, 0.0..100.0), -20.0);
        assert_eq!(nearest_shift(-30.0..10.0, 0.0..100.0), 30.0);
        assert_eq!(nearest_shift(-30.0..130.0, 0.0..100.0), 0.0);
        assert_eq!(nearest_shift(5.0..305.0, 0.0..100.0), 0.0);
        assert_eq!(nearest_shift(150.0..350.0, 0.0..100.0), -150.0);
    }

    #[test]
    fn a_screen_reader_hears_of_the_views_a_resize_moves() {
        fn centered() -> Element {
            let button = rect()
                .width(Size::px(50.0))
                .height(Size::px(40.0))
                .a11y_role(Role::Button);
            rect().expanded().center().child(button).into_element()
        }
        let mut app = instance(centered, (100, 100), 1.0);
        let before: FxHashMap<_, _> = areas(&app.tree).collect();
        app.resize((200, 200), 1.0);
        app.layout();
        assert!(app.tree.accessibility_diff.added_or_updated.is_empty());
        report_moved(&mut app.tree, &before);
        let moved = &app.tree.accessibility_diff.added_or_updated;
        assert!(
            moved
                .iter()
                .any(|node| app.tree.layout.get(node).expect("laid out").area == button(&app, 0))
        );
    }
}
