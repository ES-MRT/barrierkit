use std::any::{Any, TypeId};
use std::borrow::Cow;
use std::cell::Cell;
use std::rc::Rc;

use freya_core::integration::AppComponent;
use freya_core::prelude::*;
use torin::prelude::{Gaps, Position, Size};

use crate::app::commands::{
    ABOUT, BRING_ALL_TO_FRONT, CLOSE_WINDOW, CYCLE_THROUGH_WINDOWS, Commands, Layout,
    MERGE_ALL_WINDOWS, MINIMIZE, MOVE_TAB_TO_NEW_WINDOW, NEW_TAB, NEW_WINDOW, QUIT, SETTINGS,
    SHOW_ALL_TABS, SHOW_NEXT_TAB, SHOW_PREVIOUS_TAB, TOGGLE_FULL_SCREEN, TOGGLE_TAB_BAR,
    WINDOW_ACTIVATE, WINDOW_OPEN, ZOOM,
};
use crate::app::use_menu_action;
use crate::document::first_edited;
use crate::i18n::text;
use crate::main_menu::{MenuHandle, use_menu_enabled, use_menu_label};
use crate::patterns::about::AboutView;
use crate::platform::{
    WindowControls, WindowLevel, WindowOptions, WindowResizability, WindowStatus, WindowStyle,
};
use crate::titlebar::{Titlebar, use_window_drag};
use crate::traffic::TrafficLights;

pub const MAIN_WINDOW: &str = "main";
pub const SETTINGS_WINDOW: &str = "settings";
pub const ABOUT_WINDOW: &str = "about";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Group,
    Window,
    Settings,
    About,
    Desktop,
}

#[derive(Clone, Copy)]
struct ValueType {
    id: TypeId,
    same: fn(&dyn Any, &dyn Any) -> bool,
}

type Build = Rc<dyn Fn(Option<&dyn Any>) -> AppComponent>;

pub struct Scene {
    id: &'static str,
    kind: Kind,
    value: Option<ValueType>,
    pub(super) options: WindowOptions,
    build: Build,
}

fn plain<E: IntoElement>(content: impl Fn() -> E + 'static) -> Build {
    let content = AppComponent::from(content);
    Rc::new(move |_| content.clone())
}

impl Scene {
    fn new(kind: Kind, id: &'static str, title: Cow<'static, str>, build: Build) -> Self {
        Self {
            id,
            kind,
            value: None,
            options: WindowOptions::new(title, ""),
            build,
        }
    }

    pub(crate) fn about(app: &str) -> Self {
        let name = app.to_owned();
        Self::new(
            Kind::About,
            ABOUT_WINDOW,
            text!("about-app", app = app).into(),
            plain(move || AboutView::new(rect(), name.clone(), "")),
        )
        .with_options(|window| {
            window
                .size(ctdesign::WINDOW_MIN_SIZE)
                .min_size(Some(ctdesign::WINDOW_MIN_SIZE))
                .max_size(Some(ctdesign::WINDOW_MIN_SIZE))
        })
    }

    fn with_options(mut self, configure: impl FnOnce(WindowOptions) -> WindowOptions) -> Self {
        self.options = configure(self.options);
        self
    }
}

pub struct WindowGroup(Scene);

impl WindowGroup {
    pub fn new<E: IntoElement>(
        id: &'static str,
        title: impl Into<Cow<'static, str>>,
        content: impl Fn() -> E + 'static,
    ) -> Self {
        Self(Scene::new(Kind::Group, id, title.into(), plain(content)))
    }

    pub fn for_value<T: Clone + PartialEq + 'static, E: IntoElement>(
        id: &'static str,
        title: impl Into<Cow<'static, str>>,
        content: impl Fn(T) -> E + 'static,
    ) -> Self {
        let content = Rc::new(content);
        let build: Build = Rc::new(move |value| {
            let value = value
                .and_then(|value| value.downcast_ref::<T>())
                .expect("a window of a value group opens with its value")
                .clone();
            let content = content.clone();
            AppComponent::from(move || content(value.clone()))
        });
        let mut scene = Scene::new(Kind::Group, id, title.into(), build);
        scene.value = Some(ValueType {
            id: TypeId::of::<T>(),
            same: |a, b| a.downcast_ref::<T>() == b.downcast_ref::<T>(),
        });
        Self(scene)
    }

    pub fn options(self, configure: impl FnOnce(WindowOptions) -> WindowOptions) -> Self {
        Self(self.0.with_options(configure))
    }
}

pub struct Window(Scene);

impl Window {
    pub fn new<E: IntoElement>(
        id: &'static str,
        title: impl Into<Cow<'static, str>>,
        content: impl Fn() -> E + 'static,
    ) -> Self {
        Self(Scene::new(Kind::Window, id, title.into(), plain(content)))
    }

    pub fn options(self, configure: impl FnOnce(WindowOptions) -> WindowOptions) -> Self {
        Self(self.0.with_options(configure))
    }
}

pub struct Settings(Scene);

impl Settings {
    pub fn new<E: IntoElement>(content: impl Fn() -> E + 'static) -> Self {
        Self(Scene::new(
            Kind::Settings,
            SETTINGS_WINDOW,
            text!("settings").into(),
            plain(content),
        ))
    }

    pub fn options(self, configure: impl FnOnce(WindowOptions) -> WindowOptions) -> Self {
        Self(self.0.with_options(configure))
    }
}

impl From<WindowGroup> for Scene {
    fn from(scene: WindowGroup) -> Self {
        scene.0
    }
}

impl From<Window> for Scene {
    fn from(scene: Window) -> Self {
        scene.0
    }
}

impl From<Settings> for Scene {
    fn from(scene: Settings) -> Self {
        scene.0
    }
}

struct Open {
    number: u32,
    scene: usize,
    value: Option<Rc<dyn Any>>,
    controls: WindowControls,
}

struct Inner {
    app: String,
    scenes: Vec<Scene>,
    commands: Commands,
    open: State<Vec<Open>>,
    next: Cell<u32>,
}

#[derive(Clone)]
pub(crate) struct Scenes(Rc<Inner>);

impl Scenes {
    pub(crate) fn new(
        app: String,
        mut scenes: Vec<Scene>,
        commands: Commands,
    ) -> (Self, Option<usize>) {
        // A desktop scene is no window: it neither launches, nor lists in the Window menu, nor opens from New Window.
        for scene in scenes
            .iter_mut()
            .filter(|scene| scene.options.level == WindowLevel::DesktopIcon)
        {
            scene.kind = Kind::Desktop;
            scene.options.window_style = WindowStyle::Borderless;
        }
        let launch = scenes
            .iter()
            .position(|scene| matches!(scene.kind, Kind::Group | Kind::Window));
        let inner = Inner {
            app,
            scenes,
            commands,
            open: State::create_global(Vec::new()),
            next: Cell::new(0),
        };
        (Self(Rc::new(inner)), launch)
    }

    pub(crate) fn window(
        &self,
        index: usize,
        value: Option<Rc<dyn Any>>,
    ) -> (WindowOptions, AppComponent) {
        let scene = &self.0.scenes[index];
        let mut options = scene.options.clone();
        options.scene = Some(scene.id).filter(|id| *id != MAIN_WINDOW);
        options.menu.get_or_insert_with(|| {
            let layout = self.layout(&self.0.open.peek(), None, true);
            self.0.commands.menu_bar(&layout)
        });
        let scenes = self.clone();
        let root = AppComponent::from(move || scene_root(&scenes, index, value.clone()));
        (options, root)
    }

    pub(crate) fn desktop(&self) -> Option<usize> {
        self.0
            .scenes
            .iter()
            .position(|scene| scene.kind == Kind::Desktop)
    }

    fn layout(&self, open: &[Open], active: Option<u32>, zoom: bool) -> Layout {
        let scenes = &self.0.scenes;
        let of_kind = |kind| scenes.iter().filter(move |scene| scene.kind == kind);
        Layout {
            app: self.0.app.clone(),
            settings: of_kind(Kind::Settings).next().is_some(),
            new_window: self.new_window_scene().is_some(),
            window_scenes: of_kind(Kind::Window)
                .map(|scene| (scene.id, scene.options.title.clone()))
                .collect(),
            windows: open
                .iter()
                .filter(|window| scenes[window.scene].kind == Kind::Group)
                .map(|window| (window.number, window.controls.shown_title.read().clone()))
                .collect(),
            active,
            zoom,
        }
    }

    fn new_window_scene(&self) -> Option<usize> {
        self.0
            .scenes
            .iter()
            .position(|scene| scene.kind == Kind::Group && scene.value.is_none())
    }

    fn register(&self, scene: usize, value: Option<Rc<dyn Any>>, controls: WindowControls) -> u32 {
        let number = self.0.next.get() + 1;
        self.0.next.set(number);
        let mut open = self.0.open;
        open.write().push(Open {
            number,
            scene,
            value,
            controls,
        });
        number
    }

    fn unregister(&self, number: u32) {
        let mut open = self.0.open;
        open.write().retain(|window| window.number != number);
    }

    fn publish_window_menu(&self, own: u32, zoom: bool) {
        let handle = use_hook(try_consume_root_context::<MenuHandle>);
        if let Some(handle) = handle {
            let layout = self.layout(&self.0.open.read(), Some(own), zoom);
            handle.set_menu_items(text!("menu-window"), self.0.commands.window_items(&layout));
        }
    }

    // Where the kit keeps the tabs (Linux) it enables their items; AppKit validates its own on macOS.
    fn enable_tab_items(&self, own: &WindowControls) {
        let tabs = own.tabs.read().len();
        let others = self
            .0
            .open
            .read()
            .iter()
            .filter(|window| {
                own.tabbing_identifier.is_some()
                    && window.controls.tabbing_identifier == own.tabbing_identifier
            })
            .count()
            > tabs.max(1);
        for action in [SHOW_PREVIOUS_TAB, SHOW_NEXT_TAB, MOVE_TAB_TO_NEW_WINDOW] {
            use_menu_enabled(action.id, tabs > 1);
        }
        use_menu_enabled(
            TOGGLE_TAB_BAR.id,
            own.tabbing_identifier.is_some() && tabs < 2,
        );
        use_menu_label(
            TOGGLE_TAB_BAR.id,
            match tabs {
                0 => text!("show-tab-bar"),
                _ => text!("hide-tab-bar"),
            },
        );
        use_menu_enabled(MERGE_ALL_WINDOWS.id, others);
        use_menu_enabled(SHOW_ALL_TABS.id, false);
    }

    fn open_scene(&self, id: &str, value: Option<Rc<dyn Any>>, from: &WindowControls) {
        let Some(index) = self.0.scenes.iter().position(|scene| scene.id == id) else {
            tracing::warn!(id, "bk: no scene has this id");
            return;
        };
        self.open_index(index, value, from, false);
    }

    fn open_index(
        &self,
        index: usize,
        value: Option<Rc<dyn Any>>,
        from: &WindowControls,
        tabbed: bool,
    ) {
        let scene = &self.0.scenes[index];
        if scene.value.is_some() != value.is_some() {
            tracing::warn!(
                id = scene.id,
                "bk: a window group opens with a value or without, as declared"
            );
            return;
        }
        let open = self.0.open.peek();
        let shown = open.iter().find(|window| {
            window.scene == index
                && match (&scene.value, &window.value, &value) {
                    (Some(kind), Some(shown), Some(wanted)) => (kind.same)(&**shown, &**wanted),
                    _ => scene.kind != Kind::Group,
                }
        });
        match shown {
            Some(window) => window.controls.make_key_and_order_front(),
            None => {
                let (mut options, root) = self.window(index, value);
                options.tabbed = tabbed;
                from.open_window(root, options);
            }
        }
    }

    fn open_value<T: Clone + PartialEq + 'static>(
        &self,
        value: T,
        from: &WindowControls,
        tabbed: bool,
    ) {
        let wanted = TypeId::of::<T>();
        match self
            .0
            .scenes
            .iter()
            .position(|scene| scene.value.is_some_and(|kind| kind.id == wanted))
        {
            Some(index) => self.open_index(index, Some(Rc::new(value)), from, tabbed),
            None => tracing::warn!("bk: no window group takes this value type"),
        }
    }

    fn dismiss(&self, id: &str) {
        for window in self.0.open.peek().iter() {
            if self.0.scenes[window.scene].id == id {
                window.controls.close();
            }
        }
    }

    fn perform(&self, action: &str, own: &WindowControls) {
        let front = |number: u32| {
            if let Some(window) = self.0.open.peek().iter().find(|w| w.number == number) {
                window.controls.make_key_and_order_front();
            }
        };
        if action == NEW_WINDOW.id || action == NEW_TAB.id {
            if let Some(index) = self.new_window_scene() {
                self.open_index(index, None, own, action == NEW_TAB.id);
            }
        } else if action == ABOUT.id {
            self.open_scene(ABOUT_WINDOW, None, own);
        } else if action == SETTINGS.id {
            self.open_scene(SETTINGS_WINDOW, None, own);
        } else if action == CLOSE_WINDOW.id {
            own.close();
        } else if action == QUIT.id {
            // A document with unsaved changes asks first; the user quits again after answering, as on macOS.
            let open = self.0.open.peek();
            match first_edited().and_then(|id| open.iter().find(|w| w.controls.id() == id)) {
                Some(edited) => edited.controls.close(),
                None => {
                    crate::app::request_quit();
                    open.iter().for_each(|window| window.controls.close());
                }
            }
        } else if action == MINIMIZE.id {
            own.minimize();
        } else if action == ZOOM.id {
            own.toggle_maximize();
        } else if action == TOGGLE_FULL_SCREEN.id {
            own.toggle_fullscreen();
        } else if action == BRING_ALL_TO_FRONT.id {
            // A tab that is not shown comes forward with its window and leaves the shown tab shown.
            for window in self.0.open.peek().iter() {
                window.controls.present_without_token();
            }
        } else if action == CYCLE_THROUGH_WINDOWS.id {
            let open = self.0.open.peek();
            let listed: Vec<&Open> = open
                .iter()
                .filter(|window| self.0.scenes[window.scene].kind == Kind::Group)
                .collect();
            let at = listed
                .iter()
                .position(|window| window.controls.id() == own.id());
            if let Some(next) = at.map(|at| listed[(at + 1) % listed.len()]) {
                next.controls.make_key_and_order_front();
            }
        } else if action == SHOW_NEXT_TAB.id {
            own.select_next_tab();
        } else if action == SHOW_PREVIOUS_TAB.id {
            own.select_previous_tab();
        } else if action == TOGGLE_TAB_BAR.id {
            own.toggle_tab_bar();
        } else if action == MOVE_TAB_TO_NEW_WINDOW.id {
            own.move_tab_to_new_window();
        } else if action == MERGE_ALL_WINDOWS.id {
            own.merge_all_windows();
        } else if let Some(number) = action.strip_prefix(WINDOW_ACTIVATE) {
            front(number.parse().unwrap_or_default());
        } else if let Some(id) = action.strip_prefix(WINDOW_OPEN) {
            self.open_scene(id, None, own);
        }
    }
}

fn scene_root(scenes: &Scenes, index: usize, value: Option<Rc<dyn Any>>) -> Element {
    let controls = WindowControls::get();
    let number = use_hook({
        let (scenes, controls, value) = (scenes.clone(), controls.clone(), value.clone());
        move || scenes.register(index, value, controls)
    });
    use_drop({
        let scenes = scenes.clone();
        move || scenes.unregister(number)
    });
    use_provide_context({
        let scenes = scenes.clone();
        move || scenes
    });
    use_menu_action({
        let (scenes, controls) = (scenes.clone(), controls.clone());
        move |action| scenes.perform(action, &controls)
    });
    scenes.publish_window_menu(number, !controls.fixed);
    scenes.enable_tab_items(&controls);
    use_menu_label(
        TOGGLE_FULL_SCREEN.id,
        full_screen_title(controls.status.read().fullscreen),
    );

    let scene = &scenes.0.scenes[index];
    let content = (scene.build)(value.as_deref());
    match scene.kind {
        // SwiftUI sizes a settings window to each tab's page when its resizability is `.contentSize`.
        Kind::Settings if scene.options.window_resizability == WindowResizability::ContentSize => {
            fitted(&scene.options, 0.0, content)
        }
        Kind::Settings | Kind::Desktop => content.into_element(),
        Kind::Group | Kind::Window | Kind::About => window_root(&scene.options, content),
    }
}

// A window with a hidden title bar or a plain frame draws its own bar, as SwiftUI's `.hiddenTitleBar`.
pub(crate) fn window_root(options: &WindowOptions, content: AppComponent) -> Element {
    let top = safe_area_top(options);
    // With no bar the kit draws, AppKit keeps the lights and a drag area over the free strip; the kit does elsewhere.
    let bare_lights = options.window_style == WindowStyle::HiddenTitleBar
        && top > 0.0
        && WindowControls::get().draws_traffic_lights();
    rect()
        .expanded()
        .background(crate::theme::color(
            if crate::theme::window_material_here()
                || options.window_style == WindowStyle::Borderless
            {
                ctdesign::Rgba::TRANSPARENT
            } else {
                crate::style::Palette::current().window_background
            },
        ))
        .maybe_child(
            // The bar shows the window's own title, which the content may change (`WindowControls::set_title`); it lies
            // over the content, which `safe_area_top` moves below it.
            (options.window_style == WindowStyle::TitleBar).then(|| {
                rect()
                    .position(Position::new_absolute().top(0.0).left(0.0))
                    .width(Size::fill())
                    .child(Titlebar::new())
            }),
        )
        .child(
            rect()
                .expanded()
                .center()
                .child(fitted(options, top, content)),
        )
        .maybe_child(bare_lights.then_some(HiddenTitleBarLights))
        .into_element()
}

#[derive(PartialEq)]
struct HiddenTitleBarLights;

impl Component for HiddenTitleBarLights {
    fn render(&self) -> impl IntoElement {
        let controls = WindowControls::get();
        let drag = use_window_drag(controls.fixed);
        let (x, y, _) = ctappearance::traffic::button_rect(0);
        rect()
            .position(Position::new_absolute().top(0.0).left(0.0))
            .width(Size::fill())
            .height(Size::px(ctdesign::TITLEBAR.thickness as f32))
            .padding(Gaps::new(y as f32, 0.0, 0.0, x as f32))
            .on_mouse_down(drag)
            .maybe_child(controls.traffic_lights_shown().then(|| {
                TrafficLights::for_window(controls.status.read().activated, controls.fixed)
            }))
    }
}

fn safe_area_top(options: &WindowOptions) -> f32 {
    let controls = WindowControls::get();
    content_top(
        options.window_style,
        *controls.titlebar_height.read(),
        controls.sidebar_span.read().1,
        controls.draws_traffic_lights(),
    )
}

// Under a hidden title bar with no toolbar and no sidebar, SwiftUI keeps the title bar's height free above the content;
// a titled window's bar that the kit draws (its traffic lights too, framed by the kit or the compositor) lies over it.
fn content_top(
    style: WindowStyle,
    bar_height: f32,
    sidebar_width: f32,
    kit_draws_bar: bool,
) -> f32 {
    match style {
        WindowStyle::HiddenTitleBar if bar_height == 0.0 && sidebar_width == 0.0 => {
            ctdesign::TITLEBAR.thickness as f32
        }
        WindowStyle::TitleBar if kit_draws_bar => bar_height,
        _ => 0.0,
    }
}

// `ContentSize` fits the window to the content's own size and keeps it there, as SwiftUI's `.windowResizability(.contentSize)`.
fn fitted(options: &WindowOptions, top: f32, content: AppComponent) -> Element {
    let inset = rect().padding(Gaps::new(top, 0.0, 0.0, 0.0));
    if options.window_resizability != WindowResizability::ContentSize {
        return inset
            .expanded()
            .center()
            .child(Growth)
            .child(content)
            .into_element();
    }
    let controls = WindowControls::get();
    inset
        .on_sized(move |event: Event<SizedEventData>| {
            // In full screen the system sizes the window; it fits its content again once it leaves.
            if controls.status.peek().fullscreen {
                return;
            }
            let size = event.area.size;
            controls.fit((size.width.ceil() as u32, size.height.ceil() as u32));
        })
        .child(content)
        .into_element()
}

// Follows `WindowControls::grow_height` frame by frame, so the window's foot moves on Finder's status bar curve.
#[derive(PartialEq)]
struct Growth;

impl Component for Growth {
    fn render(&self) -> impl IntoElement {
        let controls = WindowControls::get();
        let shown = crate::animation::use_animated(
            *controls.growth.read(),
            crate::styles::Animation::Custom {
                duration_ms: u64::from(ctdesign::GLASS_STATUS_BAR_RESIZE_MS),
                curve: status_bar_resize,
            },
        );
        let applied = use_hook(|| Rc::new(Cell::new(shown.round() as i32)));
        let step = growth_step(shown, applied.get(), &controls.status.read());
        if step != 0 {
            applied.set(applied.get() + step);
            controls.grow(step);
        }
        rect().position(Position::new_absolute())
    }
}

// The system sizes a full-screen, maximized or tiled window and drops a grow, so the step waits until it gives the size back.
fn growth_step(shown: f32, applied: i32, status: &WindowStatus) -> i32 {
    match status.fullscreen || status.sized_by_system {
        true => 0,
        false => shown.round() as i32 - applied,
    }
}

fn status_bar_resize(progress: f32) -> f32 {
    let [x1, y1, x2, y2] = ctdesign::GLASS_STATUS_BAR_RESIZE_CURVE;
    ctdesign::cubic_bezier(x1, y1, x2, y2, progress)
}

#[derive(Clone)]
pub struct OpenWindowAction {
    scenes: Scenes,
    controls: WindowControls,
}

impl OpenWindowAction {
    pub fn open(&self, id: &str) {
        self.scenes.open_scene(id, None, &self.controls);
    }

    pub fn open_value<T: Clone + PartialEq + 'static>(&self, value: T) {
        self.scenes.open_value(value, &self.controls, false);
    }

    /// As `open_value`, but a new window joins this window's tabs, last and selected.
    pub fn open_value_in_tab<T: Clone + PartialEq + 'static>(&self, value: T) {
        self.scenes.open_value(value, &self.controls, true);
    }
}

pub fn use_open_window() -> OpenWindowAction {
    OpenWindowAction {
        scenes: use_consume::<Scenes>(),
        controls: WindowControls::get(),
    }
}

#[derive(Clone)]
pub struct DismissWindowAction {
    scenes: Scenes,
    controls: WindowControls,
}

impl DismissWindowAction {
    pub fn dismiss(&self) {
        self.controls.close();
    }

    pub fn dismiss_id(&self, id: &str) {
        self.scenes.dismiss(id);
    }
}

pub fn use_dismiss_window() -> DismissWindowAction {
    DismissWindowAction {
        scenes: use_consume::<Scenes>(),
        controls: WindowControls::get(),
    }
}

fn full_screen_title(full_screen: bool) -> &'static str {
    if full_screen {
        text!("exit-full-screen")
    } else {
        text!("enter-full-screen")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_full_screen_item_names_what_it_does_next() {
        assert_ne!(full_screen_title(true), full_screen_title(false));
        assert!(!full_screen_title(true).contains("exit-full-screen"));
    }

    #[test]
    fn a_growth_step_waits_while_the_system_sizes_the_window() {
        let floating = WindowStatus::default();
        let tiled = WindowStatus {
            sized_by_system: true,
            ..floating
        };
        assert_eq!(growth_step(22.4, 10, &tiled), 0);
        assert_eq!(growth_step(22.4, 10, &floating), 12);
    }

    #[test]
    fn a_titled_window_starts_below_the_bar_the_kit_draws_whoever_frames_it() {
        assert_eq!(content_top(WindowStyle::TitleBar, 28.0, 0.0, true), 28.0);
        assert_eq!(content_top(WindowStyle::TitleBar, 28.0, 0.0, false), 0.0);
        assert_eq!(
            content_top(WindowStyle::HiddenTitleBar, 0.0, 0.0, true),
            ctdesign::TITLEBAR.thickness as f32
        );
        assert_eq!(
            content_top(WindowStyle::HiddenTitleBar, 52.0, 0.0, true),
            0.0
        );
    }
}
