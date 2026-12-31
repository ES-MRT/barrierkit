use freya_core::{integration::AppComponent, prelude::State};
use std::borrow::Cow;
use std::sync::{Arc, Mutex};
use std::{cell::RefCell, rc::Rc};

use crate::app::Requests;
use crate::platform::{ObjectId, RunError, calloop::ping::Ping, window_style::Bar};
use crate::titlebar::WindowToolbarStyle;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowEdge {
    Top,
    Bottom,
    Left,
    Right,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecorationResponse {
    Client,
    Server,
    Hybrid,
}

/// SwiftUI's `WindowToolbarFullScreenVisibility`: whether the bar stays pinned in full screen or comes down with the menu bar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WindowToolbarFullScreenVisibility {
    #[default]
    Automatic,
    OnHover,
}

/// SwiftUI's `WindowResizability`: `ContentSize` sizes the window to its content and keeps it there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WindowResizability {
    #[default]
    Automatic,
    ContentSize,
}

/// AppKit's `NSWindow.Level`: `DesktopIcon` puts a scene over the wallpaper and under every window, as Finder's desktop.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WindowLevel {
    #[default]
    Normal,
    DesktopIcon,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WindowStyle {
    #[default]
    TitleBar,
    HiddenTitleBar,
    Plain,
    Borderless,
}

impl WindowStyle {
    pub(crate) fn inner_bar_height(self, system_title_bar: bool) -> u32 {
        match self {
            Self::TitleBar if system_title_bar => 0,
            Self::TitleBar => ctdesign::TITLEBAR_CLIENT_HEIGHT,
            Self::HiddenTitleBar => ctdesign::SETTINGS.toolbar_height,
            Self::Plain | Self::Borderless => 0,
        }
    }
}

pub(crate) fn app_name(app_id: &str) -> &str {
    app_id.rsplit_once('.').map_or(app_id, |(_, name)| name)
}

// The limits count the content below the bar drawn inside the window, as SwiftUI's `frame(minHeight:)` sits under the toolbar (docs/barrierkit/08-windows.md#window-options).
// Over the scene's minimum and never past its maximum: a toplevel whose minimum passes its maximum is an xdg-shell protocol error.
fn min_width_within(needed: u32, min: Option<(u32, u32)>, max: Option<(u32, u32)>) -> u32 {
    let width = needed.max(min.map_or(0, |(width, _)| width));
    match max {
        Some((limit, _)) if limit > 0 => width.min(limit),
        _ => width,
    }
}

pub(crate) fn below_bar(limit: Option<(u32, u32)>, bar: u32) -> Option<(u32, u32)> {
    limit.map(|(width, height)| (width, if height == 0 { 0 } else { height + bar }))
}

#[derive(Clone, Debug)]
pub struct WindowOptions {
    pub title: Cow<'static, str>,
    pub app_name: String,
    pub app_id: String,
    pub size: (u32, u32),
    pub min_size: Option<(u32, u32)>,
    pub max_size: Option<(u32, u32)>,
    pub menu: Option<crate::main_menu::MainMenu>,
    pub hud: bool,
    pub status_item: Option<crate::status_item::StatusItem>,
    pub panel: Option<PanelBehavior>,
    pub(crate) modal: bool,
    pub(crate) tabbed: bool,
    pub theme: crate::styles::Theme,
    pub scene: Option<&'static str>,
    pub window_style: WindowStyle,
    pub window_toolbar_full_screen_visibility: WindowToolbarFullScreenVisibility,
    pub window_resizability: WindowResizability,
    pub tabbing_identifier: Option<&'static str>,
    pub standard_window_buttons_hidden: bool,
    pub level: WindowLevel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PanelBehavior {
    pub hides_on_deactivate: bool,
    pub floating: bool,
    pub key_only_if_needed: bool,
    /// AppKit's `.utilityWindow` mask: the short bar with the small close button.
    pub utility_bar: bool,
    /// A toolbar joined to the bar, as `NSColorPanel`'s mode row: no separator, and minimize (greyed) and zoom beside close.
    pub toolbar: bool,
}

impl PanelBehavior {
    pub const UTILITY: Self = Self {
        hides_on_deactivate: true,
        floating: true,
        key_only_if_needed: true,
        utility_bar: true,
        toolbar: false,
    };

    /// `NSColorPanel`: a utility panel whose mode row is its toolbar, key when it is shown.
    pub const COLOR: Self = Self {
        toolbar: true,
        key_only_if_needed: false,
        ..Self::UTILITY
    };
}

impl WindowOptions {
    pub(super) fn fixed(&self) -> bool {
        self.min_size.is_some() && self.min_size == self.max_size
    }

    /// `app_id` is reverse DNS (`com.example.notes`); its last part is the name the menus show.
    pub fn new(title: impl Into<Cow<'static, str>>, app_id: impl Into<String>) -> Self {
        let app_id = app_id.into();
        Self {
            title: title.into(),
            app_name: app_name(&app_id).to_owned(),
            app_id,
            size: ctdesign::WINDOW_DEFAULT_SIZE,
            min_size: None,
            max_size: None,
            menu: None,
            hud: false,
            status_item: None,
            panel: None,
            modal: false,
            tabbed: false,
            theme: crate::styles::Theme::tengen(),
            scene: None,
            window_style: WindowStyle::TitleBar,
            window_toolbar_full_screen_visibility: WindowToolbarFullScreenVisibility::Automatic,
            window_resizability: WindowResizability::Automatic,
            tabbing_identifier: None,
            standard_window_buttons_hidden: false,
            level: WindowLevel::Normal,
        }
    }

    pub fn theme(mut self, theme: crate::styles::Theme) -> Self {
        self.theme = theme;
        self
    }

    pub fn window_style(mut self, window_style: WindowStyle) -> Self {
        self.window_style = window_style;
        self
    }

    pub fn window_resizability(mut self, resizability: WindowResizability) -> Self {
        self.window_resizability = resizability;
        self
    }

    pub fn level(mut self, level: WindowLevel) -> Self {
        self.level = level;
        self
    }

    pub fn standard_window_buttons_hidden(mut self, hidden: bool) -> Self {
        self.standard_window_buttons_hidden = hidden;
        self
    }

    /// Windows with the same identifier can be tabs of one window; a window without one never is.
    pub fn tabbing_identifier(mut self, identifier: &'static str) -> Self {
        self.tabbing_identifier = Some(identifier);
        self
    }

    pub fn window_toolbar_full_screen_visibility(
        mut self,
        visibility: WindowToolbarFullScreenVisibility,
    ) -> Self {
        self.window_toolbar_full_screen_visibility = visibility;
        self
    }

    pub fn size(mut self, size: (u32, u32)) -> Self {
        self.size = size;
        self
    }

    pub fn min_size(mut self, size: Option<(u32, u32)>) -> Self {
        self.min_size = size;
        self
    }

    pub fn max_size(mut self, size: Option<(u32, u32)>) -> Self {
        self.max_size = size;
        self
    }

    pub fn menu(mut self, menu: crate::main_menu::MainMenu) -> Self {
        self.menu = Some(menu);
        self
    }

    pub fn hud(mut self, hud: bool) -> Self {
        self.hud = hud;
        self
    }

    /// Makes the window a panel that behaves as `panel`; a utility window is a `PanelBehavior::UTILITY` panel unless set.
    pub fn panel(mut self, panel: PanelBehavior) -> Self {
        self.panel = Some(panel);
        self
    }

    pub fn status_item(mut self, item: crate::status_item::StatusItem) -> Self {
        self.status_item = Some(item);
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindowStatus {
    pub activated: bool,
    pub maximized: bool,
    pub fullscreen: bool,
    pub decoration: DecorationResponse,
    pub fixed: bool,
    // Linux: full screen, maximized or tiled, so the compositor's configure sets the size (xdg-shell).
    pub(crate) sized_by_system: bool,
}

impl Default for WindowStatus {
    fn default() -> Self {
        Self {
            activated: true,
            maximized: false,
            fullscreen: false,
            decoration: DecorationResponse::Client,
            fixed: false,
            sized_by_system: false,
        }
    }
}

#[derive(Clone)]
pub struct WindowControls {
    pub(super) queue: Rc<RefCell<Vec<WindowCommand>>>,
    pub(super) ping: Ping,
    pub(super) pointer_serial: Rc<std::cell::Cell<u32>>,
    pub status: State<WindowStatus>,
    pub title: Cow<'static, str>,
    pub fixed: bool,
    pub fixed_width: bool,
    pub(super) surface_id: ObjectId,
    pub focus_bar: State<bool>,
    pub focus_bar_progress: State<f32>,
    pub focus_overlay: bool,
    // No compositor brings the bar down in full screen, so the kit does from the pointer at the window's top.
    pub(crate) edge_reveal: bool,
    pub(crate) kit_framed: bool,
    pub focus_bar_height: State<f32>,
    // On macOS, how far AppKit's revealed full-screen bar reaches from the top; zero at rest.
    pub(crate) system_bar_reach: State<f32>,
    pub(crate) titlebar_height: State<f32>,
    // The tab bar's band under the bar row, the kit's or the system's; zero while no tab bar shows.
    pub(crate) tab_bar_height: State<f32>,
    // The kit's bar row as drawn, also while overlaid with `OnHover`, where `titlebar_height` is 0.
    pub(crate) bar_height: State<f32>,
    pub(crate) subtitle: State<String>,
    pub(crate) shown_title: State<Cow<'static, str>>,
    // Where the sidebar spans the window, left and width: on macOS the full-screen bar leaves a soft edge over it.
    pub(crate) sidebar_span: State<(f32, f32)>,
    pub(crate) tabbing_identifier: Option<&'static str>,
    pub(crate) tab_bar_inset: State<f32>,
    pub(crate) tabs: State<Vec<WindowControls>>,
    // The scene's own minimum, under what a split view asks for; on Linux it already holds the title bar.
    pub(crate) min_size: Option<(u32, u32)>,
    pub(crate) max_size: Option<(u32, u32)>,
    pub hud: bool,
    pub panel: bool,
    pub(crate) desktop: bool,
    pub(crate) panel_behavior: Option<PanelBehavior>,
    pub toolbar_on_hover: bool,
    pub(crate) standard_window_buttons_hidden: bool,
    pub ime_preedit: State<String>,
    pub(crate) growth: State<f32>,
}

pub(crate) fn window_activated() -> bool {
    freya_core::prelude::try_consume_root_context::<WindowControls>()
        .is_none_or(|controls| controls.status.read().activated)
}

impl WindowControls {
    pub(super) fn new(
        options: &WindowOptions,
        decoration: DecorationResponse,
        panel: bool,
        surface_id: ObjectId,
        ping: Ping,
    ) -> Self {
        let fixed = options.fixed();
        Self {
            queue: Rc::default(),
            ping,
            pointer_serial: Rc::default(),
            status: State::create_global(WindowStatus {
                decoration,
                fixed,
                ..WindowStatus::default()
            }),
            title: options.title.clone(),
            fixed,
            fixed_width: matches!(
                (options.min_size, options.max_size),
                (Some((min, _)), Some((max, _))) if min > 0 && min == max
            ),
            surface_id,
            focus_bar: State::create_global(false),
            focus_bar_progress: State::create_global(0.0),
            focus_overlay: false,
            edge_reveal: false,
            kit_framed: false,
            focus_bar_height: State::create_global(ctdesign::MENUBAR_HEIGHT as f32),
            system_bar_reach: State::create_global(0.0),
            titlebar_height: State::create_global(0.0),
            tab_bar_height: State::create_global(0.0),
            bar_height: State::create_global(0.0),
            subtitle: State::create_global(String::new()),
            shown_title: State::create_global(options.title.clone()),
            sidebar_span: State::create_global((0.0, 0.0)),
            tabbing_identifier: options.tabbing_identifier,
            tab_bar_inset: State::create_global(0.0),
            tabs: State::create_global(Vec::new()),
            min_size: options.min_size,
            max_size: options.max_size,
            hud: options.hud,
            panel,
            desktop: options.level == WindowLevel::DesktopIcon,
            panel_behavior: options.panel,
            toolbar_on_hover: options.window_toolbar_full_screen_visibility
                == WindowToolbarFullScreenVisibility::OnHover,
            standard_window_buttons_hidden: options.standard_window_buttons_hidden,
            ime_preedit: State::create_global(String::new()),
            growth: State::create_global(0.0),
        }
    }

    /// The controls and timers of a window no system window backs, for a test runner: what they ask goes nowhere, and
    /// no timer fires.
    #[cfg(any(test, feature = "testing"))]
    pub(crate) fn detached(options: &WindowOptions) -> (Self, super::Timers) {
        let (ping, source) =
            super::calloop::ping::make_ping().expect("a test window gets a pipe for its ping");
        // Nothing reads the ping in a test; its reading end stays open so a write never fails.
        std::mem::forget(source);
        let timers = super::Timers {
            queue: Default::default(),
            ping: ping.clone(),
            wake: super::timer::Wake {
                ping: ping.clone(),
                callbacks: Default::default(),
            },
        };
        let controls = Self::new(
            options,
            DecorationResponse::Client,
            false,
            ObjectId::null(),
            ping,
        );
        (controls, timers)
    }

    /// How many times a detached window was asked to move since the last call.
    #[cfg(test)]
    pub(crate) fn asked_moves(&self) -> usize {
        std::mem::take(&mut *self.queue.borrow_mut())
            .iter()
            .filter(|command| matches!(command, WindowCommand::Move(_)))
            .count()
    }

    pub fn traffic_lights_shown(&self) -> bool {
        let status = *self.status.read();
        match status.decoration {
            _ if self.standard_window_buttons_hidden => false,
            DecorationResponse::Server => false,
            // AppKit keeps a hybrid window's toolbar row in full screen and reveals its lights there, unless the row slides over the content.
            DecorationResponse::Hybrid => !self.toolbar_slides_over(),
            DecorationResponse::Client => {
                !status.fullscreen || *self.focus_bar_progress.read() > 0.0
            }
        }
    }

    // With `OnHover` in full screen AppKit's bar slides over the content, which keeps the whole screen.
    pub(crate) fn toolbar_slides_over(&self) -> bool {
        let status = *self.status.read();
        self.toolbar_on_hover
            && status.fullscreen
            && status.decoration == DecorationResponse::Hybrid
    }

    pub(crate) fn draws_frame(&self) -> bool {
        let status = *self.status.read();
        self.kit_framed
            && status.decoration == DecorationResponse::Client
            && !status.maximized
            && !status.fullscreen
    }

    pub(crate) fn draws_traffic_lights(&self) -> bool {
        self.status.read().decoration == DecorationResponse::Client
    }

    pub fn titlebar_overlaid(&self) -> bool {
        self.focus_overlay && self.status.read().fullscreen
    }

    // Unless `OnHover`, the bar stays pinned at rest and slides down with the compositor's bar, as Finder's toolbar.
    pub fn titlebar_overlay_top(&self) -> Option<f32> {
        let progress = *self.focus_bar_progress.read();
        let hidden_by = match self.toolbar_on_hover {
            true => ctdesign::TITLEBAR_CLIENT_HEIGHT as f32 * (1.0 - progress),
            false => 0.0,
        };
        (self.titlebar_overlaid() && (progress > 0.0 || !self.toolbar_on_hover))
            .then(|| *self.focus_bar_height.read() * progress - hidden_by)
    }

    pub fn get() -> Self {
        freya_core::prelude::consume_root_context()
    }

    pub(crate) fn id(&self) -> ObjectId {
        self.surface_id.clone()
    }

    fn send(&self, command: WindowCommand) {
        self.queue.borrow_mut().push(command);
        self.ping.ping();
    }

    pub fn present(&self, activation_token: String) {
        self.send(WindowCommand::Present(Some(activation_token)));
    }

    pub(crate) fn present_without_token(&self) {
        self.send(WindowCommand::Present(None));
    }

    /// Tells the compositor that a click on the desktop hit no item; Malaysia then shows the desktop, or brings the
    /// windows back. Any other compositor, and macOS, does nothing.
    pub fn click_wallpaper(&self) {
        self.send(WindowCommand::ClickWallpaper);
    }

    pub fn make_key_and_order_front(&self) {
        self.send(WindowCommand::MakeKey);
    }

    pub fn close(&self) {
        self.send(WindowCommand::Close);
    }

    pub(crate) fn close_all(&self) {
        self.send(WindowCommand::CloseAll);
    }

    pub fn set_bar(&self, bar: Bar) {
        self.send(WindowCommand::Bar(bar, None));
    }

    // `Bar` names no `.preference` toolbar, so a `Titlebar` sends its style beside it for AppKit.
    pub(crate) fn set_titlebar(&self, bar: Bar, style: Option<WindowToolbarStyle>) {
        self.send(WindowCommand::Bar(bar, style));
    }

    pub fn set_title(&self, title: impl Into<Cow<'static, str>>) {
        let title = title.into();
        if *self.shown_title.peek() != title {
            let mut shown = self.shown_title;
            *shown.write() = title.clone();
            self.send(WindowCommand::SetTitle(title));
        }
    }

    // Where the system draws the title row, its subtitle; sent only when it changes.
    pub(crate) fn set_subtitle(&self, subtitle: &str) {
        if *self.subtitle.peek() != subtitle {
            let mut current = self.subtitle;
            *current.write() = subtitle.to_owned();
            self.send(WindowCommand::SetSubtitle(subtitle.to_owned().into()));
        }
    }

    // While it is on, the desktop's own shortcuts reach this window as key presses, for a field that records one.
    pub fn inhibit_system_shortcuts(&self, inhibit: bool) {
        self.send(WindowCommand::InhibitShortcuts(inhibit));
    }

    /// The name another app gives this window as the parent of its dialog, as the desktop portals write it; `None`
    /// without xdg-foreign.
    #[allow(dead_code, reason = "AppKit's panels are sheets of the window itself")]
    pub(crate) async fn export(&self) -> Option<String> {
        let (reply, name) = futures_channel::oneshot::channel();
        self.send(WindowCommand::Export(reply));
        name.await.ok()
    }

    /// Makes this window a sheet of another app's window, named as the desktop portals do (`wayland:<handle>`): a
    /// portal's dialog calls it as its view is first built, so it opens in place. A name that is no window's leaves
    /// it on its own; macOS does nothing.
    pub fn attach_to(&self, parent_window: &str) {
        if let Some(handle) = parent_window.strip_prefix("wayland:") {
            self.send(WindowCommand::AttachTo(handle.to_owned()));
        }
    }

    pub(crate) fn open_sheet(&self, app: AppComponent, mut options: WindowOptions) {
        options.modal = true;
        self.send(WindowCommand::Sheet(Box::new((app, options))));
    }

    pub(crate) fn fit(&self, size: (u32, u32)) {
        self.send(WindowCommand::Fit(size));
    }

    /// AppKit's `setContentSize(_:)`, top edge kept: sizes the window without fixing it, so the user can still resize
    /// it; ignored in full screen, and on Linux while maximized or tiled.
    pub fn set_content_size(&self, size: (u32, u32)) {
        self.send(WindowCommand::ContentSize(size));
    }

    /// AppKit's `setFrame(_:display:animate:)` for a bar the window adds at its foot, as Finder's status bar: the
    /// window grows by `height` points (shrinks when negative) with its top edge fixed, on Finder's measured curve.
    pub fn grow_height(&self, height: f32) {
        let mut growth = self.growth;
        *growth.write() += height;
    }

    pub(crate) fn grow(&self, height: i32) {
        self.send(WindowCommand::Grow(height));
    }

    // A split view needs `width` for its sidebar, detail and inspector, so the window keeps at least that and its scene's minimum, as Finder's.
    pub(crate) fn require_min_width(&self, width: u32) {
        if self.fixed || self.status.peek().fixed {
            return;
        }
        self.send(WindowCommand::MinWidth(min_width_within(
            width,
            self.min_size,
            self.max_size,
        )));
    }

    pub(crate) fn select_next_tab(&self) {
        self.send(WindowCommand::SelectNextTab);
    }

    pub(crate) fn select_previous_tab(&self) {
        self.send(WindowCommand::SelectPreviousTab);
    }

    pub(crate) fn toggle_tab_bar(&self) {
        self.send(WindowCommand::ToggleTabBar);
    }

    pub(crate) fn move_tab_to_new_window(&self) {
        self.send(WindowCommand::MoveTabToNewWindow);
    }

    pub(crate) fn merge_all_windows(&self) {
        self.send(WindowCommand::MergeAllWindows);
    }

    pub fn open_window(&self, app: AppComponent, options: WindowOptions) {
        self.send(WindowCommand::Open(Box::new((app, options))));
    }

    pub fn minimize(&self) {
        self.send(WindowCommand::Minimize);
    }

    pub(crate) fn minimize_all(&self) {
        self.send(WindowCommand::MinimizeAll);
    }

    pub fn toggle_maximize(&self) {
        self.send(WindowCommand::ToggleMaximize);
    }

    pub fn toggle_fullscreen(&self) {
        self.send(WindowCommand::ToggleFullscreen);
    }

    pub fn move_window(&self) {
        self.send(WindowCommand::Move(self.pointer_serial.get()));
    }

    pub(crate) fn set_movable(&self, movable: bool) {
        self.send(WindowCommand::Movable(movable));
    }

    pub fn resize(&self, edge: WindowEdge) {
        self.send(WindowCommand::Resize(self.pointer_serial.get(), edge));
    }
}

pub(crate) enum WindowCommand {
    Close,
    CloseAll,
    Minimize,
    MinimizeAll,
    ToggleMaximize,
    ToggleFullscreen,
    #[allow(dead_code, reason = "a Wayland input serial; macOS ignores it")]
    Move(u32),
    // AppKit moves a titled window from a drag on its title bar; Wayland only when the kit asks.
    #[allow(dead_code, reason = "only macOS applies it")]
    Movable(bool),
    #[allow(dead_code, reason = "macOS resizes from the window server's own edges")]
    Resize(u32, WindowEdge),
    #[allow(dead_code, reason = "a Wayland activation token; macOS ignores it")]
    Present(Option<String>),
    MakeKey,
    #[allow(dead_code, reason = "only macOS applies the toolbar style")]
    Bar(Bar, Option<WindowToolbarStyle>),
    SetTitle(Cow<'static, str>),
    SetSubtitle(Cow<'static, str>),
    Open(Box<(AppComponent, WindowOptions)>),
    Sheet(Box<(AppComponent, WindowOptions)>),
    SelectNextTab,
    SelectPreviousTab,
    ToggleTabBar,
    MoveTabToNewWindow,
    MergeAllWindows,
    Fit((u32, u32)),
    ContentSize((u32, u32)),
    Grow(i32),
    MinWidth(u32),
    #[allow(dead_code, reason = "Finder owns the desktop on macOS")]
    ClickWallpaper,
    #[allow(dead_code, reason = "macOS has no shortcut grab an app may take")]
    InhibitShortcuts(bool),
    #[allow(dead_code, reason = "only a portal's dialog asks for it")]
    Export(futures_channel::oneshot::Sender<String>),
    #[allow(dead_code, reason = "an AppKit sheet has its parent in its own app")]
    AttachTo(String),
}

pub(crate) struct OpenUtility {
    pub(crate) app: AppComponent,
    pub(crate) options: WindowOptions,
}

pub(crate) fn open_utility_window(app: AppComponent, options: WindowOptions) {
    super::KitSender::get().send(OpenUtility { app, options });
}

pub fn run_window(app: impl Into<AppComponent>, options: WindowOptions) -> Result<(), RunError> {
    crate::app::record_app_id(&options.app_id);
    super::sys::run_window(app.into(), options)
}

pub(crate) type WindowFactory = Box<dyn Fn() -> (WindowOptions, AppComponent)>;

pub(crate) fn run_application(
    app_id: &str,
    window: impl Fn() -> (WindowOptions, AppComponent) + 'static,
    desktop: Option<WindowFactory>,
) -> Result<(), RunError> {
    crate::app::record_app_id(app_id);
    super::sys::run_application(Box::new(window), desktop)
}

pub(crate) fn run_service(
    app_id: &str,
    window: impl Fn() -> (WindowOptions, AppComponent) + 'static,
    desktop: Option<WindowFactory>,
    requests: Arc<Mutex<Requests>>,
    stays_open: bool,
    windowless_items: Vec<String>,
) -> Result<(), RunError> {
    crate::app::record_app_id(app_id);
    super::sys::run_service(
        Box::new(window),
        desktop,
        requests,
        stays_open,
        windowless_items,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_split_minimum_stays_between_the_scenes_limits() {
        assert_eq!(min_width_within(545, None, None), 545);
        assert_eq!(min_width_within(300, Some((480, 360)), None), 480);
        assert_eq!(min_width_within(795, Some((480, 360)), Some((600, 0))), 600);
        assert_eq!(min_width_within(795, None, Some((0, 900))), 795);
    }
}
