use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use crate::buttons::MenuButton;
use crate::compact::{SearchRoom, SearchSlot};
use crate::controls::ToolGroup;
use crate::drag::{DragPayload, use_drag_source};
use crate::i18n::text;
use crate::menu::MenuItem;
use crate::modifiers::{VerticalEdge, ViewModifiers};
use crate::platform::backdrop::Declared;
use crate::sidebar::{BarOverhang, SidebarToggle};
use crate::symbol::Symbol;
use crate::tab_bar::TabBar;
use crate::toolbar::{
    ToolbarContent, ToolbarDefaultItemKind, ToolbarDisplayMode, ToolbarItem, ToolbarItemPlacement,
    held_from_bar, lay_out, row,
};
use crate::traffic::{TrafficLights, run_action, window_behavior};
use ctappearance::window::double_click_action;
use ctdesign::{
    SIDEBAR, SUBHEADLINE, TAB_BAR, TITLEBAR_DOUBLE_CLICK, TITLEBAR_EXPANDED_TITLE_GAP,
    TITLEBAR_EXPANDED_TITLE_HEIGHT, TITLEBAR_EXPANDED_TOOLBAR_BOTTOM, TITLEBAR_FULLSCREEN_START,
    TITLEBAR_ITEM_OUTSET, TITLEBAR_PREFERENCE_TOOLBAR_HEIGHT, TITLEBAR_TITLE_MIN_WIDTH,
    TITLEBAR_TITLE_RESERVE, TITLEBAR_TOOLBAR_START, TOOLBAR_ICON_AND_LABEL_HEIGHT,
    TOOLBAR_SEARCH_MIN_WIDTH, TOOLBAR_SEARCH_OPEN_WIDTH, TOOLBAR_SEARCH_SHARE,
    TOOLBAR_SEARCH_WIDTH, TOOLBAR_TITLE_SUBTITLED, TOOLGROUP,
};
use freya_core::prelude::*;
use torin::prelude::{Alignment, Area, Content, Direction, Gaps, Position, Size};

use crate::ProbeExt;
use crate::platform::{Bar, DecorationResponse, WindowControls, WindowStatus};
use crate::style::{text_style, with_font};
use crate::styles::{
    ControlState, Paints, Role, ShapeStyle, SidebarStyle, StateValue, Theme, TitlebarStyle,
    TrafficLightsStyle, Visibility, resolve,
};
use crate::theme;

mod customization;

pub use customization::run_customization_palette;
use customization::{CustomizationOverlay, allowed_ids, configured, editable, use_toolbar_host};
pub(crate) use customization::{PalettePicture, ToolbarHost, palette_cell, toolbar_host};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowToolbarStyle {
    Unified,
    UnifiedCompact,
    Expanded,
    /// AppKit's `.preference`: the title centered over a row of `Principal` items, as a settings window's.
    Preference,
}

#[derive(PartialEq)]
pub struct Titlebar {
    preview: Option<Preview>,
    title: Option<Cow<'static, str>>,
    subtitle: Option<Cow<'static, str>>,
    shows_title: bool,
    sidebar: bool,
    toolbar_style: Option<WindowToolbarStyle>,
    left: Option<Element>,
    sidebar_toggle: bool,
    toolbar_id: Option<&'static str>,
    allowed_items: Vec<&'static str>,
    title_menu: Option<(Vec<MenuItem>, Callback<String, ()>)>,
    title_icon: Option<Element>,
    title_drag: Option<Callback<(), DragPayload>>,
    title_drop: Option<Callback<Vec<PathBuf>, ()>>,
    toolbar: Vec<ToolbarContent>,
    probe: Option<&'static str>,
    close_only: bool,
    solid: bool,
    style: Theme,
}

#[derive(Clone, PartialEq)]
struct Preview {
    status: WindowStatus,
    title: Cow<'static, str>,
    fixed: bool,
}

impl Default for Titlebar {
    fn default() -> Self {
        Self::new()
    }
}

impl Titlebar {
    pub fn new() -> Self {
        Self {
            preview: None,
            title: None,
            subtitle: None,
            shows_title: true,
            sidebar: false,
            toolbar_style: None,
            left: None,
            sidebar_toggle: true,
            toolbar_id: None,
            allowed_items: Vec::new(),
            title_menu: None,
            title_icon: None,
            title_drag: None,
            title_drop: None,
            toolbar: Vec::new(),
            probe: None,
            close_only: false,
            solid: false,
            style: Theme::tengen(),
        }
    }

    pub fn preview(status: WindowStatus, title: impl Into<Cow<'static, str>>, fixed: bool) -> Self {
        Self {
            preview: Some(Preview {
                status,
                title: title.into(),
                fixed,
            }),
            ..Self::new()
        }
    }

    pub fn title(mut self, title: impl Into<Cow<'static, str>>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// SwiftUI's `navigationSubtitle`: under the title in a unified bar, after it with a dash in an expanded one.
    pub fn subtitle(mut self, subtitle: impl Into<Cow<'static, str>>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// SwiftUI's `showsTitle:`: without the title, the trailing items follow the traffic lights.
    pub fn shows_title(mut self, shows_title: bool) -> Self {
        self.shows_title = shows_title;
        self
    }

    pub fn with_sidebar(mut self, sidebar: bool) -> Self {
        self.sidebar = sidebar;
        self
    }

    pub fn left(mut self, child: impl IntoElement) -> Self {
        self.left = Some(child.into_element());
        self
    }

    pub fn toolbar(mut self, content: impl Into<ToolbarContent>) -> Self {
        self.toolbar.push(content.into());
        self
    }

    pub fn spacing(self, spacing: f32) -> Self {
        self.style(move |s| TitlebarStyle {
            spacing,
            sidebar_spacing: spacing,
            ..s
        })
    }

    /// SwiftUI's `toolbar(id:)`: the user can change this toolbar from its context menu, and the app keeps the choice
    /// under `id` across launches, as AppKit's `NSToolbar(identifier:)` with `autosavesConfiguration`.
    pub fn toolbar_id(mut self, id: &'static str) -> Self {
        self.toolbar_id = Some(id);
        self
    }

    /// AppKit's `toolbarAllowedItemIdentifiers`: the Customize Toolbar palette's cells in this order, spaces as
    /// `ToolbarSpacer::SPACE` and `FLEXIBLE_SPACE`; without it, each item with an id in the bar's order, then the spaces.
    pub fn toolbar_allowed_items(mut self, ids: &[&'static str]) -> Self {
        self.allowed_items = ids.to_vec();
        self
    }

    /// The menu a secondary click on the title opens, as Finder's folder path menu (`NSWindow`'s document path pop-up).
    pub fn title_menu(
        mut self,
        items: Vec<MenuItem>,
        on_activate: impl Into<Callback<String, ()>>,
    ) -> Self {
        self.title_menu = Some((items, on_activate.into()));
        self
    }

    /// `NSWindow.representedURL`'s proxy icon: `icon` shows before the title while the pointer is over it, as Finder's
    /// folder icon does.
    pub fn title_icon(mut self, icon: impl IntoElement) -> Self {
        self.title_icon = Some(icon.into_element());
        self
    }

    /// The title's icon drags out what `payload` gives instead of moving the window, as Finder's proxy icon drags the
    /// window's folder.
    pub fn title_draggable(mut self, payload: impl Fn() -> DragPayload + 'static) -> Self {
        self.title_drag = Some(Callback::new(move |()| payload()));
        self
    }

    /// Files dropped on the title go to `action`, as Finder's proxy icon takes a drop into the window's folder; the
    /// icon shows while a drag is over the title.
    pub fn title_drop_destination(mut self, action: impl Into<Callback<Vec<PathBuf>, ()>>) -> Self {
        self.title_drop = Some(action.into());
        self
    }

    /// SwiftUI's `toolbar(removing:)`: without the `SidebarToggle` the left slot holds only `.left` and the navigation items, as Finder's bar.
    pub fn toolbar_removing(mut self, kind: ToolbarDefaultItemKind) -> Self {
        match kind {
            ToolbarDefaultItemKind::SidebarToggle => self.sidebar_toggle = false,
        }
        self
    }

    pub fn toolbar_style(mut self, style: WindowToolbarStyle) -> Self {
        self.toolbar_style = Some(style);
        self
    }

    pub fn close_only(mut self, close_only: bool) -> Self {
        self.close_only = close_only;
        self
    }

    pub fn hairline(self, hairline: bool) -> Self {
        self.style(move |s| TitlebarStyle {
            hairline: hairline.then(TitlebarStyle::line),
            ..s
        })
    }

    /// The bar lies over an opaque fill of the app's, so nothing scrolls under it and the pointer always lights it.
    pub(crate) fn solid(mut self, solid: bool) -> Self {
        self.solid = solid;
        self
    }

    /// `Hidden` leaves the bar with no fill and no hairline, so the content shows through it.
    pub fn toolbar_background_visibility(self, visibility: Visibility) -> Self {
        if visibility != Visibility::Hidden {
            return self;
        }
        self.style(|s| TitlebarStyle {
            background: StateValue::new(ShapeStyle::Clear),
            sidebar_background: StateValue::new(ShapeStyle::Clear),
            hairline: Some((ShapeStyle::Clear, 0.0)),
            ..s
        })
    }

    pub fn style(mut self, restyle: impl Fn(TitlebarStyle) -> TitlebarStyle + 'static) -> Self {
        self.style = self.style.style(restyle);
        self
    }
}

impl ProbeExt for Titlebar {
    fn probe(mut self, id: &'static str) -> Self {
        self.probe = Some(id);
        self
    }
}

impl Component for Titlebar {
    fn render(&self) -> impl IntoElement {
        let title_area = use_state(Area::default);
        let mut title_hovered = use_state(|| false);
        let proxy_drag = use_drag_source();
        let mut drop_area = use_state(Area::default);
        let mut title_targeted = use_state(|| false);
        let title_dropped = use_hook(|| Rc::new(RefCell::new(Vec::<PathBuf>::new())));
        let controls =
            try_consume_root_context::<WindowControls>().filter(|_| self.preview.is_none());
        let close_only = self.close_only
            || controls
                .as_ref()
                .is_some_and(|controls| controls.hud || controls.panel);
        let panel = controls.as_ref().is_some_and(|controls| controls.panel);
        let toolbar_panel = controls
            .as_ref()
            .and_then(|controls| controls.panel_behavior)
            .is_some_and(|behavior| behavior.toolbar);
        let toolbar_style = self.toolbar_style.unwrap_or(
            if self.sidebar || self.left.is_some() || !self.toolbar.is_empty() {
                WindowToolbarStyle::Unified
            } else {
                WindowToolbarStyle::UnifiedCompact
            },
        );
        let unified = toolbar_style == WindowToolbarStyle::Unified;
        let expanded = toolbar_style == WindowToolbarStyle::Expanded;
        let preference = toolbar_style == WindowToolbarStyle::Preference;
        // With no toolbar the bar is AppKit's titled one: 32 high, the title after the lights (research csd-window-designs, row A).
        let titled =
            self.toolbar_style.is_none() && toolbar_style == WindowToolbarStyle::UnifiedCompact;
        let bar = if panel {
            Bar::Utility
        } else if close_only || titled || expanded || preference {
            Bar::Titlebar
        } else if unified {
            Bar::Unified
        } else {
            Bar::UnifiedCompact
        };
        crate::compact::use_toolbar_items((!panel && !close_only).then_some(toolbar_style));
        // SwiftUI's `navigationTitle` is also the window's title, which the Window menu and Mission Control list.
        if let (Some(controls), Some(title)) = (&controls, &self.title) {
            controls.set_title(title.clone());
        }
        let bar_controls = controls.clone();
        let named_style = (!panel && !close_only).then_some(toolbar_style);
        use_side_effect_with_deps(&(bar, named_style), move |(bar, style)| {
            if let Some(controls) = &bar_controls {
                controls.set_titlebar(*bar, *style);
            }
        });
        let content_widths = use_state(|| (0.0f32, 0.0f32));
        let overflow_states = (
            use_state(|| 0),
            use_state(Vec::new),
            use_state(|| 0.0),
            use_state(|| None),
        );
        let (collapsed, forms) = (use_state(|| false), use_state(Vec::new));
        let squeeze = use_state(|| 1.0f32);
        let latest = use_hook(|| Rc::new(Cell::new(None::<Overflow>)));
        let search = use_hook(|| {
            let latest = latest.clone();
            let slot = SearchSlot {
                room: State::create(SearchRoom::default()),
                widths: State::create((0.0, 0.0, 0.0)),
                refit: Rc::new(move || {
                    if let Some(overflow) = latest.get() {
                        overflow.fit();
                    }
                }),
            };
            provide_context(slot.clone());
            slot
        });
        let search_width = search.widths.peek().0;
        let last_search_width = use_hook(|| Rc::new(Cell::new(search_width)));
        let returning = search_width < last_search_width.replace(search_width);
        let (status, title, fixed) = match (&self.preview, &controls) {
            (Some(preview), _) => (preview.status, preview.title.clone(), preview.fixed),
            (None, Some(controls)) => (
                *controls.status.read(),
                controls.shown_title.read().clone(),
                controls.fixed,
            ),
            (None, None) => (WindowStatus::default(), Cow::default(), false),
        };
        let title = match self.shows_title {
            true => self.title.clone().unwrap_or(title),
            false => Cow::default(),
        };
        let drag = use_window_drag(fixed);
        // With `OnHover` the pinned bar gives way to the content; it shows only while AppKit's bar is down, where its row rides.
        let on_hover = controls
            .as_ref()
            .is_some_and(WindowControls::toolbar_slides_over);
        let bar_down = controls
            .as_ref()
            .is_some_and(|controls| *controls.focus_bar.read());
        // AppKit's own title bar holds no kit toolbar; a Wayland compositor's server-side frame (a tiled window) leaves
        // the bar to the kit, without lights, as a tiled Finder window keeps its toolbar.
        let appkit_bar =
            status.decoration == DecorationResponse::Server && crate::platform::NATIVE_LIGHTS;
        if appkit_bar && !self.toolbar.is_empty() {
            static WARNED: std::sync::Once = std::sync::Once::new();
            WARNED.call_once(|| {
                tracing::warn!(
                    "BarrierKit: the system draws this window's title bar, so the Titlebar's toolbar items do not show; on macOS set WindowStyle::HiddenTitleBar"
                )
            });
        }
        let host = use_toolbar_host(self.toolbar_id, &self.toolbar, status.activated && !panel);
        let display_mode = host.map(ToolbarHost::mode).unwrap_or_default();
        crate::environment::use_provide_environment(display_mode);
        // No hook below: a bar can hide and come back.
        if appkit_bar || (on_hover && !bar_down) {
            return rect()
                .width(Size::fill())
                .height(Size::px(0.0))
                .into_element();
        }

        let overlaid = controls
            .as_ref()
            .is_some_and(WindowControls::titlebar_overlaid);
        let style: TitlebarStyle = resolve(&self.style);
        // A utility panel's bar is AppKit's short one (Finder's View Options and Get Info).
        let style = match panel {
            true => TitlebarStyle {
                close_only_height: ctdesign::TITLEBAR_UTILITY_HEIGHT as f32,
                // AppKit's `titlebarAppearsTransparent` over a toolbar panel: the window's own background and no separator.
                close_only_background: StateValue::new(match toolbar_panel {
                    true => ShapeStyle::Clear,
                    false => ShapeStyle::Color(crate::theme::resolved().surfaces.toolbar),
                }),
                hairline: (!toolbar_panel).then(TitlebarStyle::line),
                ..style
            },
            false => style,
        };
        let style = match display_mode {
            ToolbarDisplayMode::IconAndLabel => TitlebarStyle {
                sidebar_height: TOOLBAR_ICON_AND_LABEL_HEIGHT,
                ..style
            },
            _ => style,
        };
        let control = crate::sidebar::sidebar_control();
        let sidebar = self.sidebar && control.is_none_or(|control| control.settled());
        let overhang = try_consume_context::<BarOverhang>();
        let (leading, trailing) = overhang.map_or((0.0, 0.0), |over| {
            (*over.leading.read(), *over.trailing.read())
        });
        let window_width = Platform::get().current_window().root_size.read().width;
        // Beside a sidebar, over detail content that does not scroll under it or beside a presented inspector, AppKit's bar draws its veil, as SwiftUI's (27.3); the inspector's own scrolling does not count.
        let scrolled_under = scroll_under(
            style.sidebar_height,
            control.map_or(0.0, |control| control.occupied()),
            window_width - trailing,
            false,
        );
        let beside_inspector = overhang.is_some_and(|over| *over.inspector.read());
        // AppKit's inspector pane draws its own top line, so the bar's stops at the pane, as SwiftUI's.
        let inspector_inset = crate::modifiers::use_safe_area_insets().trailing;
        let hairline_trail = match beside_inspector && crate::glass_panel::native_pane_glass() {
            true => inspector_inset,
            false => 0.0,
        };
        let bar_over_still = sidebar && !status.fullscreen && (!scrolled_under || beside_inspector);
        if let Some(BarOverhang { mut band, .. }) = overhang {
            band.set_if_modified(bar_over_still);
        }
        // Under Reduce Transparency the bar is solid and AppKit's pocket draws a line over content that scrolls under, as Finder's icon and column views, though not over a list's pinned header; the kit draws it on every platform, over Malaysia's solid strip too.
        let pinned_header = overhang.is_some_and(|over| *over.pinned_header.read());
        // Content scrolling under a title with no toolbar items gets macOS 27's hard edge: an even band and a line; at rest the bar stays clear, as SwiftUI's split view (measured 27.3); Finder's bar, with items, keeps none at rest.
        let titled_edge = sidebar
            && !status.fullscreen
            && !title.is_empty()
            && !matches!(style.hairline, Some((ShapeStyle::Clear, _)))
            && self.toolbar.is_empty()
            && scroll_under(
                style.sidebar_height,
                control.map_or(0.0, |control| control.occupied()),
                window_width - trailing,
                true,
            )
            && !pinned_header;
        let pocket_line = titled_edge
            || (bar_over_still && beside_inspector && !pinned_header)
            || (sidebar
                && !status.fullscreen
                && scrolled_under
                && !pinned_header
                && crate::glass::transparency_reduced());
        let style = TitlebarStyle {
            hairline: style
                .hairline
                .clone()
                .or_else(|| pocket_line.then(TitlebarStyle::line)),
            ..style
        };
        let state = ControlState {
            focused: status.activated,
            ..ControlState::default()
        };
        let paints = Paints::current(state);
        let glass_under = crate::glass::native_glass()
            && *style.background.resolve(state) == ShapeStyle::WindowBackground;
        let background = paints.fill(&match bar_fill(
            overlaid || on_hover,
            close_only,
            bar_over_still,
            sidebar && !status.fullscreen,
            glass_under,
        ) {
            BarFill::Clear => StateValue::new(ShapeStyle::Clear),
            BarFill::CloseOnly => style.close_only_background.clone(),
            BarFill::Sidebar => style.sidebar_background.clone(),
            BarFill::Window => style.background.clone(),
        });
        // Revealed in AppKit's full-screen bar, the row is clear over the platform's band, which lies under the toolbar's glass.
        let background = match controls.as_ref().is_some_and(system_bar_revealed) {
            true => paints.fill(&StateValue::new(ShapeStyle::Clear)),
            false => background,
        };

        let title_ink = if expanded || titled {
            &style.row_title
        } else {
            &style.title
        };
        // A utility panel's small title is secondary ink, as AppKit draws it.
        let title_color = match panel {
            true => paints.color(&ShapeStyle::Role(Role::SecondaryLabel)),
            false => paints.color(title_ink.resolve(state)),
        };
        let lights_shown = controls
            .as_ref()
            .is_none_or(WindowControls::traffic_lights_shown);
        let draws_lights = controls
            .as_ref()
            .is_none_or(WindowControls::draws_traffic_lights);
        let traffic = if sidebar || !lights_shown || !draws_lights {
            None
        } else {
            // A `.preference` bar is a settings window's, where only close works, as in Finder's and SwiftUI's `Settings`.
            Some(
                rect()
                    .map(controls.as_ref().filter(|_| overlaid), |el, controls| {
                        el.opacity(*controls.focus_bar_progress.read())
                            .child(crate::platform::backdrop::Declared::layer())
                    })
                    // AppKit sets the utility panel's close button 1 pt below the bar's middle: its disc at y 8 of 24.
                    .map(panel.then_some(()), |el, _| {
                        el.padding(Gaps::new(
                            2.0 * ctdesign::TRAFFIC_UTILITY_ORIGIN + ctdesign::TRAFFIC_UTILITY_SIZE
                                - ctdesign::TITLEBAR_UTILITY_HEIGHT as f32,
                            0.0,
                            0.0,
                            0.0,
                        ))
                    })
                    .child(
                        TrafficLights::for_window(status.activated, fixed)
                            .close_only(close_only && !toolbar_panel || preference)
                            .utility(panel),
                    )
                    .into_element(),
            )
        };

        let (hidden, widths, button, title_width) = overflow_states;
        let toolbar = match host.filter(|host| unified && *host.customizing.read()) {
            Some(host) => editable(
                &self.toolbar,
                host,
                theme::color(paints.color(&ShapeStyle::Role(Role::Separator))),
            ),
            None => configured(&self.toolbar, host.and_then(|host| host.items()).as_deref()),
        };
        let count = toolbar
            .iter()
            .filter(
                |content| matches!(content, ToolbarContent::Item(item) if item.menu_form.is_some()),
            )
            .count();
        let overflow = Overflow {
            hidden,
            widths,
            button,
            title: title_width,
            collapsed,
            forms,
            search: SearchRoomStates {
                room: search.room,
                widths: search.widths,
            },
            mode: display_mode,
            count,
            gap: style.item_gap,
            title_outset: 2.0 * (style.sidebar_spacing - TITLEBAR_ITEM_OUTSET),
            rendered: (*hidden.read()).min(count),
            rendered_collapsed: *collapsed.read(),
            squeeze,
            rendered_squeeze: 0.0,
            returning,
        };
        let overflow = Overflow {
            rendered_squeeze: overflow.squeezed_room(&toolbar),
            ..overflow
        };
        latest.set(Some(overflow));
        let slots = self.toolbar_slots(&toolbar, &style, overflow);
        let title_font = if panel {
            ctdesign::UTILITY_TITLE
        } else if unified {
            style.sidebar_title_font
        } else {
            style.title_font
        };
        let subtitle = self.subtitle.clone().filter(|_| self.shows_title);
        let system_shown_subtitle = subtitle.clone();
        let stacked = unified && subtitle.is_some();
        let title = match subtitle.as_ref().filter(|_| !unified) {
            Some(subtitle) => Cow::Owned(format!("{title} – {subtitle}")),
            None => title,
        };
        let title_label = if stacked {
            with_font(label(), TOOLBAR_TITLE_SUBTITLED)
        } else if unified {
            with_font(label(), title_font)
        } else {
            text_style(label(), title_font)
        }
        .text(title)
        .color(theme::color(title_color))
        .max_lines(1)
        .text_overflow(TextOverflow::Ellipsis)
        .map(self.probe, |label, id| {
            label.a11y_builder(move |node| node.set_author_id(id))
        });
        let title_label = match subtitle.filter(|_| stacked) {
            Some(subtitle) => rect()
                .direction(Direction::Vertical)
                .child(title_label)
                .child(
                    with_font(label(), SUBHEADLINE)
                        .text(subtitle)
                        .color(theme::color(
                            paints.color(&ShapeStyle::Role(Role::SecondaryLabel)),
                        ))
                        .max_lines(1)
                        .text_overflow(TextOverflow::Ellipsis),
                )
                .into_element(),
            None => title_label.into_element(),
        };
        // Over the full-screen band the title and the lights ride on layers of their own, above the band's.
        let title_label =
            if status.fullscreen && (status.decoration == DecorationResponse::Hybrid || overlaid) {
                rect()
                    .child(crate::platform::backdrop::Declared::layer())
                    .child(title_label)
                    .into_element()
            } else {
                title_label.into_element()
            };
        let title_label = match &self.title_icon {
            Some(icon) => {
                let proxy = rect().child(icon.clone());
                let proxy = match self.title_drag.clone() {
                    // The icon's press starts the drag, not the title bar's window move.
                    Some(payload) => proxy_drag
                        .attach(proxy, move || payload.call(()))
                        .on_mouse_down(|event: Event<MouseEventData>| event.stop_propagation()),
                    None => proxy,
                };
                rect()
                    .direction(Direction::Horizontal)
                    .cross_align(Alignment::Center)
                    .spacing(ctdesign::SPACE_1)
                    .on_hover(move |hovered| title_hovered.set_if_modified(hovered))
                    .maybe_child((*title_hovered.read()).then_some(proxy))
                    .child(title_label)
                    .into_element()
            }
            None => title_label,
        };
        let title_label = match &self.title_menu {
            Some((items, on_activate)) => {
                let (shown, chosen) = (items.clone(), on_activate.clone());
                let mut area = title_area;
                rect()
                    .on_sized(move |event: Event<SizedEventData>| area.set_if_modified(event.area))
                    // Finder's title also opens the path on a Command click, below the title.
                    .on_press(move |_| {
                        if opens_path_menu(crate::platform::modifier_flags()) {
                            crate::buttons::open_menu_below(
                                shown.clone(),
                                *area.peek(),
                                Some(chosen.clone()),
                            );
                        }
                    })
                    .child(title_label)
                    .context_menu(items.clone(), on_activate.clone())
                    .into_element()
            }
            None => title_label,
        };
        let title_label = match self.title_drop.clone() {
            Some(action) => {
                let (taken, left) = (title_dropped.clone(), title_dropped);
                rect()
                    .on_sized(move |event: Event<SizedEventData>| {
                        drop_area.set_if_modified(event.area)
                    })
                    .on_global_file_hover(move |event: Event<FileEventData>| {
                        let at = (event.cursor.x as f32, event.cursor.y as f32);
                        let over = drop_area.peek().contains(at.into());
                        title_targeted.set_if_modified(over);
                        if over {
                            title_hovered.set_if_modified(true);
                        }
                    })
                    .on_file_drop(move |event: Event<FileEventData>| {
                        if *title_targeted.peek() {
                            event.stop_propagation();
                            taken.borrow_mut().extend(event.file_paths.iter().cloned());
                        }
                    })
                    .on_global_file_hover_cancelled(move |_| {
                        title_targeted.set_if_modified(false);
                        let paths = std::mem::take(&mut *left.borrow_mut());
                        if !paths.is_empty() {
                            action.call(paths);
                        }
                    })
                    .child(title_label)
                    .into_element()
            }
            None => title_label,
        };

        let shield = crate::platform::backdrop::OpenSheets::any().then(|| drag.clone());
        let native_lights = status.decoration == DecorationResponse::Hybrid
            && controls
                .as_ref()
                .is_none_or(|controls| !controls.standard_window_buttons_hidden)
            && (!status.fullscreen
                || controls
                    .as_ref()
                    .is_some_and(|controls| *controls.focus_bar.read()));
        // A titled bar has no toolbar row for AppKit's bar to hold.
        // The scroll view of a preference pane starts at the bar's foot and stops there, so the bar stays AppKit's over it.
        let touching = if preference { 2.0 } else { 0.0 };
        let system_bar = |height: f32| {
            !close_only
                && !titled
                && !panel
                && !overlaid
                && !sidebar
                && !status.fullscreen
                && *style.background.resolve(state) == ShapeStyle::WindowBackground
                && crate::glass::native_glass()
                && !scroll_under(height - touching, 0.0, window_width - trailing, false)
        };
        // On AppKit's own bar, AppKit draws the expanded or preference title row, as SwiftUI's and Finder's; a compositor draws none.
        let system_title = (expanded || preference)
            && crate::platform::NATIVE_LIGHTS
            && system_bar(if preference {
                preference_height()
            } else {
                TITLEBAR_EXPANDED_TITLE_HEIGHT + style.height
            });
        if let Some(controls) = &controls {
            controls.set_subtitle(
                system_shown_subtitle
                    .as_deref()
                    .filter(|_| expanded && system_title)
                    .unwrap_or(""),
            );
        }
        let (bar, height) = if preference && !close_only {
            self.preference_bar(
                traffic,
                slots,
                (!system_title).then_some(title_label),
                system_title,
                drag,
                background,
            )
        } else if expanded && !close_only {
            self.expanded_bar(
                &style,
                traffic,
                native_lights,
                slots,
                (!status.fullscreen && !system_title).then_some(title_label),
                status.fullscreen,
                system_title,
                drag,
                background,
            )
        } else if unified {
            let lights = match traffic {
                Some(traffic) => Lights::Drawn(traffic),
                None if native_lights && !sidebar => Lights::Native,
                None => Lights::Absent,
            };
            self.sidebar_bar(
                &style,
                &paints,
                lights,
                slots,
                title_label,
                status.fullscreen,
                titled_edge,
                hairline_trail,
                drag,
                background,
                overflow,
            )
        } else {
            let native_gap = native_lights.then(|| {
                let lights: TrafficLightsStyle = resolve(&Theme::tengen());
                rect().width(Size::px(lights.length())).into_element()
            });
            self.centered_bar(
                &style,
                traffic.or(native_gap),
                slots,
                title_label,
                status.fullscreen,
                drag,
                background,
                close_only,
                titled,
                content_widths,
            )
        };
        let bar = match host.filter(|_| unified) {
            Some(host) => {
                let toolbar = self.toolbar.clone();
                let title = self.title.clone().unwrap_or_default();
                let customizing = *host.customizing.read();
                let allowed = allowed_ids(&self.toolbar, &self.allowed_items);
                host.attach(rect().width(Size::fill()).child(bar))
                    .maybe_child(customizing.then(|| CustomizationOverlay {
                        toolbar,
                        allowed,
                        title,
                        host,
                        bar_height: height,
                    }))
                    .into_element()
            }
            None => bar,
        };
        // The wrapper stays without a sheet, so opening one does not remount the toolbar's items.
        let bar = rect()
            .a11y_role(AccessibilityRole::Toolbar)
            .width(Size::fill())
            .child(bar)
            .maybe_child(shield.map(|drag| {
                rect()
                    .position(Position::new_absolute().top(0.0).left(0.0))
                    .width(Size::fill())
                    .height(Size::px(height))
                    .layer(crate::sheet::SHEET_TITLEBAR)
                    .on_mouse_down(drag)
            }))
            .into_element();
        // Over content that does not scroll under it, AppKit draws its own title bar beneath the row, as under SwiftUI's toolbar.
        let bar = if system_bar(height) && !system_title {
            rect()
                .width(Size::fill())
                .child(crate::platform::backdrop::Declared::titlebar(height))
                .child(bar)
                .into_element()
        } else {
            bar
        };
        let bar = if on_hover {
            rect()
                .width(Size::fill())
                .height(Size::px(0.0))
                .child(
                    rect()
                        .position(Position::new_absolute().top(0.0).left(0.0))
                        .width(Size::fill())
                        .child(bar),
                )
                .into_element()
        } else {
            bar
        };
        let bar = if leading > 0.0 || trailing > 0.0 {
            rect()
                .width(Size::fill())
                .margin(Gaps::new(0.0, -trailing, 0.0, -leading))
                .layer(TITLEBAR_OVERLAY_LAYER)
                .child(bar)
                .into_element()
        } else {
            bar
        };
        if let Some(controls) = &controls {
            let mut taken = controls.titlebar_height;
            let slides_in = overlaid && controls.toolbar_on_hover;
            taken.set_if_modified(if slides_in || on_hover { 0.0 } else { height });
            let mut drawn = controls.bar_height;
            drawn.set_if_modified(height);
        }
        // The tab bar lies under the bar row, the system's (macOS) or the kit's; the content keeps clear of it, as Finder's.
        let tabs = controls
            .as_ref()
            .map(|controls| controls.tabs.read().clone())
            .unwrap_or_default();
        let system_tab_bar = controls
            .as_ref()
            .map_or(0.0, |controls| *controls.tab_bar_inset.read() - height);
        let tab_band = match (!tabs.is_empty(), system_tab_bar > 0.0) {
            _ if overlaid || on_hover => 0.0,
            (true, _) => TAB_BAR.band,
            (false, true) => system_tab_bar,
            (false, false) => 0.0,
        };
        if let Some(controls) = &controls {
            let mut band = controls.tab_bar_height;
            band.set_if_modified(tab_band);
        }
        let bar = if tab_band > 0.0 {
            rect()
                .width(Size::fill())
                .child(bar)
                .child(match tabs.is_empty() {
                    true => rect().height(Size::px(system_tab_bar)).into_element(),
                    false => TabBar(tabs).into_element(),
                })
                .into_element()
        } else {
            bar
        };
        let bar = place_overlaid(bar, height, controls.as_ref(), overlaid);
        match self.sidebar {
            true => HoverBand {
                bar,
                solid: self.solid,
                clear_at_rest: !status.fullscreen && !pocket_line,
            }
            .into_element(),
            false => bar,
        }
    }
}

// AppKit's scroll pocket has a rollover: over a detail that scrolls, the bar of an active window shows the band of scrolled content while the pointer is over it, faded in with nothing under it to blur (docs/barrierkit/09-titlebars.md).
#[derive(PartialEq)]
struct HoverBand {
    bar: Element,
    solid: bool,
    clear_at_rest: bool,
}

impl Component for HoverBand {
    fn render(&self) -> impl IntoElement {
        let mut hovered = use_state(|| false);
        let mut frame = use_state(Area::default);
        let (target, duration) = match *hovered.read() {
            true => (1.0, ctdesign::SCROLL_POCKET_HOVER_IN_MS),
            false => (0.0, ctdesign::SCROLL_POCKET_HOVER_OUT_MS),
        };
        let progress = crate::animation::use_animated_opacity(
            target,
            crate::styles::Animation::Custom {
                duration_ms: duration.into(),
                curve: ctdesign::ease_in_ease_out,
            },
        );
        let bar = *frame.read();
        let under =
            |scrolled_only| scroll_under(bar.max_y(), bar.min_x(), bar.max_x(), scrolled_only);
        let lit = progress > 0.0
            && self.clear_at_rest
            && (self.solid || (under(false) && !under(true)))
            && crate::platform::window_activated()
            && crate::glass::composed_by_compositor();
        rect()
            .width(Size::fill())
            .on_sized(move |event: Event<SizedEventData>| frame.set_if_modified(event.area))
            .on_pointer_over(move |_| hovered.set_if_modified(true))
            .on_pointer_out(move |_| hovered.set_if_modified(false))
            .maybe_child(lit.then(|| {
                let resolved = crate::theme::resolved();
                let ground = crate::styles::per_scheme([
                    ctdesign::BG_WINDOW_LIGHT,
                    ctdesign::BG_WINDOW_DARK,
                    ctdesign::BG_WINDOW_DARK_TINT,
                ]);
                let (scale, offset) = crate::group::pocket_tone(resolved.scheme.is_dark());
                let tone = |level: f32| (level * scale + offset).min(1.0);
                let band = ctdesign::Rgba {
                    r: tone(ground.r),
                    g: tone(ground.g),
                    b: tone(ground.b),
                    a: 1.0,
                };
                let band = resolved.tint_part(ctappearance::TintPart::Window, band);
                let (line, thickness) = TitlebarStyle::line();
                rect()
                    .key("hover-band")
                    .position(Position::new_absolute().top(0.0).left(0.0))
                    .width(Size::fill())
                    .height(Size::px(bar.height()))
                    .main_align(Alignment::End)
                    .opacity(progress)
                    .background(crate::theme::color(band))
                    .child(
                        rect()
                            .width(Size::fill())
                            .height(Size::px(thickness))
                            .background(
                                Paints::current(ControlState::default())
                                    .fill(&StateValue::new(line)),
                            ),
                    )
            }))
            .child(self.bar.clone())
    }
}

pub(crate) fn system_bar_revealed(controls: &WindowControls) -> bool {
    *controls.system_bar_reach.read() > 0.0 && !controls.toolbar_on_hover
}

// AppKit's revealed full-screen bar clips the kit's row at its foot, so Finder's line lies in the window just below it, across the detail.
pub(crate) fn system_bar_foot() -> Option<Element> {
    let controls = try_consume_root_context::<WindowControls>()?;
    if !system_bar_revealed(&controls) {
        return None;
    }
    let reach = *controls.system_bar_reach.read();
    let (left, width) = *controls.sidebar_span.read();
    let (line, thickness) = TitlebarStyle::line();
    Some(
        rect()
            .position(Position::new_global().top(reach).left(left + width))
            .width(Size::window_percent(100.0))
            .height(Size::px(thickness))
            .layer(TITLEBAR_OVERLAY_LAYER)
            .background(Paints::current(ControlState::default()).fill(&StateValue::new(line)))
            .into_element(),
    )
}

type ScrollKey = State<(f32, f32)>;

#[derive(Clone, Copy)]
pub(crate) struct ScrollFrames(pub(crate) State<Vec<(ScrollKey, torin::prelude::Area, bool)>>);

impl ScrollFrames {
    pub(crate) fn report(self, key: ScrollKey, area: torin::prelude::Area) {
        self.update(key, |frame| frame.0 = area);
    }

    // Whether the view's content has moved up from its start, under a bar over its top.
    pub(crate) fn report_scrolled(self, key: ScrollKey, scrolled: bool) {
        self.update(key, |frame| frame.1 = scrolled);
    }

    fn update(mut self, key: ScrollKey, change: impl FnOnce(&mut (torin::prelude::Area, bool))) {
        let known = self
            .0
            .peek()
            .iter()
            .find(|(other, ..)| *other == key)
            .map(|(_, area, scrolled)| (*area, *scrolled));
        let mut frame = known.unwrap_or_default();
        change(&mut frame);
        if known != Some(frame) {
            let mut frames = self.0.write();
            frames.retain(|(other, ..)| *other != key);
            frames.push((key, frame.0, frame.1));
        }
    }

    pub(crate) fn forget(mut self, key: ScrollKey) {
        if let Some(mut frames) = self.0.try_write() {
            frames.retain(|(other, ..)| *other != key);
        }
    }
}

#[derive(Debug, PartialEq)]
enum BarFill {
    Clear,
    CloseOnly,
    Sidebar,
    Window,
}

// What the bar row paints. Where the platform draws the toolbar's glass under the bar, the window's own background
// would cover it, so the row stays clear as beside a sidebar (AppKit's window background is clear already).
fn bar_fill(
    overlaid: bool,
    close_only: bool,
    bar_over_still: bool,
    beside_sidebar: bool,
    glass_under: bool,
) -> BarFill {
    if overlaid {
        BarFill::Clear
    } else if close_only {
        BarFill::CloseOnly
    } else if bar_over_still {
        BarFill::Sidebar
    } else if beside_sidebar || glass_under {
        BarFill::Clear
    } else {
        BarFill::Window
    }
}

#[cfg(test)]
mod bar_fill_tests {
    use super::*;

    #[test]
    fn over_the_platforms_glass_the_bar_stays_clear_with_or_without_a_sidebar() {
        let fill = |beside_sidebar, glass_under| {
            bar_fill(false, false, false, beside_sidebar, glass_under)
        };
        assert_eq!(fill(true, true), BarFill::Clear);
        assert_eq!(fill(false, true), BarFill::Clear);
        assert_eq!(fill(true, false), BarFill::Clear);
        assert_eq!(fill(false, false), BarFill::Window);
    }
}

// Whether a scroll view right of `left` reaches under the bar.
pub(crate) fn scroll_under(bar_height: f32, left: f32, right: f32, scrolled_only: bool) -> bool {
    try_consume_root_context::<ScrollFrames>().is_some_and(|frames| {
        frames.0.read().iter().any(|(_, area, scrolled)| {
            (*scrolled || !scrolled_only)
                && area.min_x() >= left
                && area.min_x() < right
                && area.min_y() <= bar_height + 1.0
                && area.max_y() > bar_height
        })
    })
}

struct ToolbarSlots {
    navigation: Option<Element>,
    principal: Option<Element>,
    trailing: Option<Element>,
}

enum Lights {
    Drawn(Element),
    Native,
    Absent,
}

// The unified bar keeps its title `TITLEBAR_TITLE_MIN_WIDTH` wide, as Finder: items with a menu form leave it from the right for a «»» menu.
#[derive(Clone, Copy)]
struct Overflow {
    hidden: State<usize>,
    widths: State<Vec<f32>>,
    button: State<f32>,
    // The title's width with the hidden count and the form of the layout that measured it.
    title: State<Option<(f32, usize, bool, f32)>>,
    collapsed: State<bool>,
    // Each item with a collapsed form: its width expanded and collapsed, as last measured.
    forms: State<Vec<(f32, f32)>>,
    search: SearchRoomStates,
    mode: ToolbarDisplayMode,
    count: usize,
    gap: f32,
    // What Finder's title cell adds to the title's own room: its numbers are the room between the neighbours' item frames.
    title_outset: f32,
    rendered: usize,
    rendered_collapsed: bool,
    // The fraction of its room the first hidden item keeps while the search field opens or closes over it.
    squeeze: State<f32>,
    rendered_squeeze: f32,
    // Items come back because the search field closes: Finder grows their glyphs in.
    returning: bool,
}

impl Overflow {
    // The first hidden item, still drawn at this fraction of its room while the field opens or closes over it; `Navigation`
    // items leave whole, last.
    fn squeezed(&self, toolbar: &[ToolbarContent]) -> Option<(usize, f32)> {
        let squeeze = *self.squeeze.read();
        let index = self.count.checked_sub(self.rendered)?;
        let item = toolbar
            .iter()
            .filter_map(|content| match content {
                ToolbarContent::Item(item) if item.menu_form.is_some() => Some(item),
                _ => None,
            })
            .nth(index)?;
        (self.rendered > 0
            && squeeze > 0.0
            && squeeze < 1.0
            && item.placement != ToolbarItemPlacement::Navigation)
            .then_some((index, squeeze))
    }

    fn squeezed_room(&self, toolbar: &[ToolbarContent]) -> f32 {
        self.squeezed(toolbar).map_or(0.0, |(index, squeeze)| {
            squeeze * (self.widths.peek().get(index).copied().unwrap_or(0.0) + self.gap)
        })
    }

    fn measure_item(mut self, index: usize, width: f32) {
        if self.widths.peek().get(index) != Some(&width) {
            let mut widths = self.widths.write();
            let len = widths.len().max(index + 1);
            widths.resize(len, 0.0);
            widths[index] = width;
        }
        self.fit();
    }

    fn measure_form(mut self, index: usize, collapsed: bool, width: f32) {
        let mut forms = self.forms.peek().clone();
        forms.resize(forms.len().max(index + 1), (0.0, 0.0));
        let (expanded, folded) = &mut forms[index];
        *if collapsed { folded } else { expanded } = width;
        self.forms.set_if_modified(forms);
        self.fit();
    }

    fn measure_button(mut self, width: f32) {
        self.button.set_if_modified(width);
        self.fit();
    }

    fn measure_title(mut self, width: f32) {
        self.title.set_if_modified(Some((
            width,
            self.rendered,
            self.rendered_collapsed,
            self.rendered_squeeze,
        )));
        self.fit();
    }

    fn fit(mut self) {
        let Some((title, hidden, collapsed, squeezed)) = *self.title.peek() else {
            return;
        };
        let forms = self.forms.peek().clone();
        let measured = Measured {
            title: title + self.title_outset,
            hidden,
            collapsed,
            spread: forms
                .iter()
                .filter(|(expanded, folded)| *expanded > 0.0 && *folded > 0.0)
                .map(|(expanded, folded)| (expanded - folded).max(0.0))
                .sum(),
            collapsible: !forms.is_empty(),
            search: *self.search.widths.peek(),
            squeezed,
        };
        // Before it first shows, the «»» circle is a toolbar item alone: as wide as it is high.
        let button = self.button.peek().max(TOOLGROUP.height as f32) + self.gap;
        let fitted = fit_bar(measured, &self.widths.peek(), self.count, button, self.gap);
        // A form shows once before any item leaves for it, or its folded width is never known.
        let unfolded = fitted.collapsed && !collapsed && forms.iter().any(|form| form.1 == 0.0);
        self.hidden
            .set_if_modified(if unfolded { 0 } else { fitted.hidden });
        self.squeeze.set_if_modified(fitted.squeeze);
        self.collapsed.set_if_modified(fitted.collapsed);
        self.search.room.set_if_modified(fitted.room);
    }
}

#[derive(Clone, Copy)]
struct SearchRoomStates {
    room: State<SearchRoom>,
    widths: State<(f32, f32, f32)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Measured {
    title: f32,
    hidden: usize,
    collapsed: bool,
    // How much wider the expanded forms are than the collapsed ones.
    spread: f32,
    collapsible: bool,
    // The search field's own width, the width it showed and what its own lacks of the open one; zero without one.
    search: (f32, f32, f32),
    // The room the squeezed first hidden item took in the measured layout.
    squeezed: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Fitted {
    hidden: usize,
    collapsed: bool,
    room: SearchRoom,
    squeeze: f32,
}

// Finder's bar in one pass, from a layout normalized to every item shown, expanded forms and the field at its own width, so it
// cannot oscillate (chapter 9): an expanded form keeps the title its minimum plus the reserve, and the circle once the field
// grows; the field stays open when that leaves it its minimum; items leave from the right while the title lacks its minimum.
fn fit_bar(measured: Measured, widths: &[f32], count: usize, button: f32, gap: f32) -> Fitted {
    let circle = TOOLGROUP.height as f32;
    let floor = TITLEBAR_TITLE_MIN_WIDTH + TITLEBAR_TITLE_RESERVE;
    let (own, shown, growth) = measured.search;
    let width = |index: usize| widths.get(index).copied();
    let freed: f32 = (count.saturating_sub(measured.hidden)..count)
        .map(|index| width(index).unwrap_or(0.0) + gap)
        .sum::<f32>()
        - if measured.hidden > 0 { button } else { 0.0 }
        - measured.squeezed;
    let folded = if measured.collapsed {
        measured.spread
    } else {
        0.0
    };
    let base = measured.title - folded + shown - own - freed;
    let room = base + own;
    let spare = room - TOOLBAR_SEARCH_MIN_WIDTH - floor - circle;
    let full = (spare >= 0.0).then(|| {
        (TOOLBAR_SEARCH_MIN_WIDTH + TOOLBAR_SEARCH_SHARE * spare).min(TOOLBAR_SEARCH_WIDTH)
    });
    let grown = if own > circle { circle } else { 0.0 };
    let collapsed = measured.collapsible && base < floor + grown;
    let fill = if collapsed && room - circle >= floor {
        (room + measured.spread - floor - circle).min(TOOLBAR_SEARCH_OPEN_WIDTH)
    } else {
        0.0
    };
    let mut title = base + if collapsed { measured.spread } else { 0.0 } - (own.max(fill) - own);
    // A button leaves its glass group with more than its width and the gap, so an item comes back only with a gap to spare.
    let spare = |hidden: usize| if hidden < measured.hidden { gap } else { 0.0 };
    let mut hidden = 0;
    let mut squeeze = 1.0;
    while title < TITLEBAR_TITLE_MIN_WIDTH + spare(hidden) && hidden < count {
        let opens = if hidden == 0 { button } else { 0.0 };
        let freed = width(count - 1 - hidden).unwrap_or(f32::MAX) + gap;
        title += freed - opens;
        hidden += 1;
        // Finder's items merge into the growing field instead of leaving at once (https://github.com/ES-MRT/fushi/blob/main/docs/finder-behavior/micro-animations.md §1).
        squeeze = if own > circle {
            // The merge ends as the field does: an open one leaves no item part of its room.
            ((title - TITLEBAR_TITLE_MIN_WIDTH) / freed)
                .min(growth / circle)
                .clamp(0.0, 1.0)
        } else {
            0.0
        };
    }
    Fitted {
        hidden,
        collapsed,
        room: SearchRoom { full, fill },
        squeeze: if hidden > 0 { squeeze } else { 1.0 },
    }
}

// The title's path menu opens on a Command click, which BK reports as Control.
fn opens_path_menu(held: Modifiers) -> bool {
    held.contains(Modifiers::CONTROL)
}

// The title of an item's menu form, and whether that row is enabled.
fn form_title(item: &ToolbarItem) -> (Option<Cow<'static, str>>, bool) {
    match item.menu_form.as_ref().and_then(|(rows, _)| rows.first()) {
        Some(
            MenuItem::Action { label, enabled, .. } | MenuItem::Submenu { label, enabled, .. },
        ) => (Some(label.clone()), *enabled),
        _ => (None, true),
    }
}

// An item as the display mode shows it (Finder, macOS 27.2): `IconAndLabel` puts its label under its own capsule,
// `LabelOnly` turns its menu form into a text pill; an item with neither keeps its view and draws the mode itself.
fn shown_as(item: ToolbarItem, mode: ToolbarDisplayMode) -> ToolbarItem {
    let (title, enabled) = form_title(&item);
    match mode {
        ToolbarDisplayMode::IconOnly => item,
        ToolbarDisplayMode::IconAndLabel => {
            let Some(text) = item.label.clone().or(title) else {
                return item;
            };
            // A group of controls stays enabled while its parts vary, as an `NSToolbarItemGroup`: only a lone control dims its label.
            let enabled = enabled || !item.bare_button;
            let capsule = |view: &Element| match item.bare_button {
                true => ToolGroup::new().child(view.clone()).into_element(),
                false => view.clone(),
            };
            let collapsed = item
                .collapsed
                .as_ref()
                .map(|view| crate::compact::toolbar_labeled(capsule(view), text.clone(), enabled));
            let view = crate::compact::toolbar_labeled(capsule(&item.view), text, enabled);
            ToolbarItem {
                bare_button: false,
                collapsed,
                ..item.with_view(view)
            }
        }
        ToolbarDisplayMode::LabelOnly => match (item.menu_form.clone(), title) {
            (Some((rows, on_activate)), Some(title)) => ToolbarItem {
                bare_button: false,
                collapsed: None,
                ..item.with_view(
                    crate::compact::ToolbarPill {
                        title,
                        enabled,
                        rows,
                        on_activate,
                    }
                    .into_element(),
                )
            },
            _ => item,
        },
    }
}

fn holds(item: &MenuItem, id: &str) -> bool {
    match item {
        MenuItem::Action { id: own, .. } => own == id,
        MenuItem::Submenu { items, .. } | MenuItem::Palette { items } => {
            items.iter().any(|item| holds(item, id))
        }
        MenuItem::Header { .. } | MenuItem::Separator | MenuItem::Search { .. } => false,
    }
}

fn overflow_item(
    forms: Vec<(Vec<MenuItem>, Callback<String, ()>)>,
    overflow: Overflow,
) -> ToolbarContent {
    let items = forms.iter().flat_map(|(rows, _)| rows.clone()).collect();
    let menu = MenuButton::system_image(text!("more-items"), Symbol::ChevronDoubleRight, items)
        .on_activate(move |id: String| {
            let owner = forms
                .iter()
                .find(|(rows, _)| rows.iter().any(|row| holds(row, &id)));
            if let Some((_, on_activate)) = owner {
                on_activate.call(id);
            }
        });
    ToolbarContent::from(ToolbarItem::new(
        ToolbarItemPlacement::PrimaryAction,
        rect()
            .key("toolbar-overflow")
            .on_sized(move |event: Event<SizedEventData>| {
                overflow.measure_button(event.area.width())
            })
            .child(crate::environment::EnvironmentScope::new(
                crate::controls::OverflowGlass(true),
                ToolGroup::new().child(menu),
            )),
    ))
}

impl Titlebar {
    // The last `overflow.hidden` items with a menu form leave; the «»» menu takes the place of the first of them.
    fn fitted_toolbar(
        &self,
        toolbar: &[ToolbarContent],
        overflow: Overflow,
    ) -> Vec<ToolbarContent> {
        let mode = overflow.mode;
        let shown = overflow.count.saturating_sub(*overflow.hidden.read());
        let menu_forms = |content: &ToolbarContent| match content {
            ToolbarContent::Item(item) => item.menu_form.clone(),
            ToolbarContent::Spacer(_) => None,
        };
        let hidden_rows: Vec<_> = toolbar.iter().filter_map(menu_forms).skip(shown).collect();
        // Navigation items leave last, as Finder's Back/Forward, and «»» stays with the trailing items.
        let placements: Vec<_> = toolbar
            .iter()
            .filter_map(|content| match content {
                ToolbarContent::Item(item) if item.menu_form.is_some() => Some(item.placement),
                _ => None,
            })
            .collect();
        let opens = (shown..placements.len())
            .find(|&at| placements[at] != ToolbarItemPlacement::Navigation)
            .unwrap_or(shown);
        let mut index = 0;
        let mut form = 0;
        let collapsed = *overflow.collapsed.read();
        let squeezed = overflow.squeezed(toolbar);
        toolbar
            .iter()
            .flat_map(|content| {
                let ToolbarContent::Item(item) = content else {
                    return vec![content.clone()];
                };
                let item = shown_as((**item).clone(), mode);
                let item = match &item.collapsed {
                    Some(folded) => {
                        let at = form;
                        form += 1;
                        let view = if collapsed { folded } else { &item.view };
                        item.clone().with_view(
                            rect()
                                .on_sized(move |event: Event<SizedEventData>| {
                                    overflow.measure_form(at, collapsed, event.area.width())
                                })
                                .child(view.clone())
                                .into_element(),
                        )
                    }
                    None => item.clone(),
                };
                if item.menu_form.is_none() {
                    return vec![ToolbarContent::from(item)];
                }
                let at = index;
                index += 1;
                let leaving = squeezed
                    .filter(|(squeezed, _)| *squeezed == at)
                    .map(|(_, squeeze)| ToolbarContent::from(item.clone().squeezed(squeeze)));
                if at == opens {
                    return leaving
                        .into_iter()
                        .chain([overflow_item(hidden_rows.clone(), overflow)])
                        .collect();
                }
                let host = toolbar_host().zip(item.id);
                if at >= shown {
                    return leaving.into_iter().collect();
                }
                let view = rect()
                    .on_sized(move |event: Event<SizedEventData>| {
                        overflow.measure_item(at, event.area.width())
                    })
                    .child(item.view.clone())
                    .map(host, |view, (host, id)| host.attach_item(view, id));
                vec![ToolbarContent::from(
                    item.clone().with_view(view.into_element()),
                )]
            })
            .collect()
    }

    fn toolbar_slots(
        &self,
        toolbar: &[ToolbarContent],
        style: &TitlebarStyle,
        overflow: Overflow,
    ) -> ToolbarSlots {
        let gap = style.item_gap;
        let toolbar = self.fitted_toolbar(toolbar, overflow);
        let sections = lay_out(&toolbar);
        let row = |views: Vec<Element>| {
            row(views, gap).map(|row| {
                crate::environment::EnvironmentScope::new(
                    crate::controls::ToolbarReturning(overflow.returning),
                    row,
                )
                .into_element()
            })
        };
        if self.shows_title {
            ToolbarSlots {
                navigation: row(sections.navigation),
                principal: row(sections.center),
                trailing: row(sections.trailing),
            }
        } else {
            ToolbarSlots {
                navigation: row(sections
                    .navigation
                    .into_iter()
                    .chain(sections.trailing)
                    .collect()),
                principal: row(sections.center),
                trailing: None,
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn sidebar_bar(
        &self,
        style: &TitlebarStyle,
        paints: &Paints,
        traffic: Lights,
        slots: ToolbarSlots,
        title_label: Element,
        fullscreen: bool,
        hard_edge: bool,
        hairline_trail: f32,
        drag: impl Fn(Event<MouseEventData>) + 'static,
        background: Fill,
        overflow: Overflow,
    ) -> (Element, f32) {
        let occupied = crate::sidebar::sidebar_control().map_or(0.0, |control| control.occupied());
        let height = style.sidebar_height;
        let padding_x = style.sidebar_padding_x;
        let sidebar: SidebarStyle = resolve(&Theme::tengen());
        let lights: TrafficLightsStyle = resolve(&Theme::tengen());
        let (traffic_x, traffic_y) = sidebar.lights_position;
        let lights_end = traffic_x + lights.length();
        let lights_space = !matches!(traffic, Lights::Absent);
        let toggle = crate::sidebar::sidebar_control().filter(|_| self.sidebar_toggle);
        let item_first = self.left.is_some() || toggle.is_some() || slots.navigation.is_some();
        let lights_beside_title = lights_space && self.left.is_none() && slots.navigation.is_none();
        let lights_gap = if item_first {
            TITLEBAR_TOOLBAR_START.unified
        } else {
            padding_x
        };
        let padding_left = if lights_space {
            padding_x.max(lights_end + lights_gap - occupied)
        } else if fullscreen && occupied == 0.0 {
            // The bar's spacing also follows the empty left slot, so the title lands at the start and an item 13 before it, as SwiftUI's.
            TITLEBAR_FULLSCREEN_START.unified - style.sidebar_spacing
        } else {
            padding_x
        };
        // The lights stay at the sidebar's window position while it folds (fold in place).
        let fixed_lights = match traffic {
            Lights::Drawn(traffic) => Some(
                rect()
                    .position(
                        Position::new_absolute()
                            .left(traffic_x - occupied - padding_left)
                            .top(traffic_y),
                    )
                    .layer(TITLEBAR_OVERLAY_LAYER + 1)
                    .child(traffic),
            ),
            Lights::Native | Lights::Absent => None,
        };

        let left_slot = rect()
            .width(Size::auto())
            .height(Size::fill())
            .direction(Direction::Horizontal)
            .cross_align(Alignment::Center)
            .main_align(Alignment::Center)
            .spacing(padding_x)
            .probe("titlebar-left-slot")
            .maybe_child(
                self.left
                    .clone()
                    .or_else(|| toggle.map(|_| SidebarToggle.into_element()))
                    .map(held_from_bar),
            )
            .maybe_child(slots.navigation);

        let principal = slots.principal.map(|principal| {
            // AppKit centers the principal item on the window, not on the room the lights leave.
            rect()
                .position(
                    Position::new_absolute()
                        .left(-occupied - padding_left)
                        .top(0.0),
                )
                .width(Size::window_percent(100.0))
                .height(Size::px(height))
                .center()
                .child(principal)
        });
        let title = rect()
            .width(Size::flex(1.0))
            // Never below zero: a bar too narrow for its items runs past its trailing end, never over the sidebar.
            .min_width(Size::px(0.0))
            .height(Size::fill())
            .direction(Direction::Horizontal)
            .cross_align(Alignment::Center)
            .main_align(style.sidebar_title_alignment.clone())
            .probe("titlebar-title")
            .on_sized(move |event: Event<SizedEventData>| {
                overflow.measure_title(event.area.width())
            })
            .maybe_child(principal.is_none().then_some(title_label));

        let root = rect()
            .width(Size::fill())
            .height(Size::px(height))
            .background(background)
            .direction(Direction::Horizontal)
            .content(Content::flex())
            .cross_align(Alignment::Center)
            .spacing(if lights_beside_title {
                style.lights_spacing
            } else {
                style.sidebar_spacing
            })
            .padding(Gaps::new(0.0, padding_x, 0.0, padding_left))
            .on_mouse_down(drag)
            .maybe_child(
                (hard_edge && crate::glass::composed_by_compositor())
                    .then(|| Declared::hard_edge(VerticalEdge::Top, height, 0.0, None)),
            )
            .child(left_slot)
            .child(title)
            .maybe_child(slots.trailing.map(|right| {
                rect()
                    .width(Size::auto())
                    .height(Size::fill())
                    .direction(Direction::Horizontal)
                    .cross_align(Alignment::Center)
                    .probe("titlebar-right-slot")
                    .child(right)
            }))
            .maybe_child(fixed_lights)
            .maybe_child(principal);
        (
            over_hairline(root, style, paints, height, hairline_trail),
            height,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn expanded_bar(
        &self,
        style: &TitlebarStyle,
        traffic: Option<Element>,
        native_lights: bool,
        slots: ToolbarSlots,
        title_label: Option<Element>,
        fullscreen: bool,
        system_bar: bool,
        drag: impl Fn(Event<MouseEventData>) + 'static,
        background: Fill,
    ) -> (Element, f32) {
        let lights: TrafficLightsStyle = resolve(&Theme::tengen());
        let (lights_x, lights_y, diameter) = ctappearance::traffic::button_rect(0);
        let title_height = if fullscreen {
            fullscreen_title_height()
        } else {
            TITLEBAR_EXPANDED_TITLE_HEIGHT
        };
        let lights_center = (lights_y + diameter / 2.0) as f32;
        let title_row = rect()
            .width(Size::fill())
            .height(Size::px(title_height))
            .direction(Direction::Horizontal)
            .cross_align(Alignment::Center)
            .padding(Gaps::new(
                2.0 * lights_center - title_height,
                style.padding_x,
                0.0,
                lights_x as f32,
            ))
            .spacing(TITLEBAR_EXPANDED_TITLE_GAP)
            .probe("titlebar-title")
            .maybe_child(traffic)
            .maybe_child(native_lights.then(|| {
                rect()
                    .width(Size::px(lights.length()))
                    .height(Size::px(diameter as f32))
            }))
            .maybe_child(title_label);
        let toolbar_row = rect()
            .width(Size::fill())
            .height(Size::px(style.height))
            .direction(Direction::Horizontal)
            .cross_align(Alignment::Center)
            .padding(Gaps::new(
                0.0,
                style.sidebar_padding_x,
                TITLEBAR_EXPANDED_TOOLBAR_BOTTOM,
                TITLEBAR_TOOLBAR_START.expanded,
            ))
            .spacing(style.sidebar_spacing)
            .probe("titlebar-left-slot")
            // Only the toolbar row lies on AppKit's bar, so it rides over it while AppKit draws the title row.
            .maybe_child(
                system_bar.then(|| crate::platform::backdrop::Declared::titlebar(style.height)),
            )
            .maybe_child(self.left.clone().map(held_from_bar))
            .maybe_child(slots.navigation)
            .maybe_child(slots.trailing)
            .child(
                rect()
                    .width(Size::flex(1.0))
                    .height(Size::fill())
                    .main_align(Alignment::Center)
                    .cross_align(Alignment::Center)
                    .maybe_child(slots.principal),
            );
        let height = title_height + style.height;
        let bar = rect()
            .width(Size::fill())
            .height(Size::px(height))
            .background(background)
            .content(Content::flex())
            .on_mouse_down(drag)
            .child(title_row)
            .child(toolbar_row)
            // Native lights in full screen mean AppKit's bar is down; its row rides there and SwiftUI drops this line.
            .maybe_child((fullscreen && !native_lights).then(|| {
                let (paint, thickness) = TitlebarStyle::line();
                rect()
                    .position(Position::new_absolute().top(height).left(0.0))
                    .width(Size::percent(100.0))
                    .height(Size::px(thickness))
                    .background(
                        Paints::current(ControlState::default()).fill(&StateValue::new(paint)),
                    )
            }));
        (bar.into_element(), height)
    }

    // AppKit's `.preference` bar: the title centered on the lights' row, over a row that centers the `Principal` items, as Finder's Settings (measured 2026-11-27).
    fn preference_bar(
        &self,
        traffic: Option<Element>,
        slots: ToolbarSlots,
        title_label: Option<Element>,
        system_bar: bool,
        drag: impl Fn(Event<MouseEventData>) + 'static,
        background: Fill,
    ) -> (Element, f32) {
        let (lights_x, lights_y, diameter) = ctappearance::traffic::button_rect(0);
        let title_height = ctdesign::TITLEBAR.thickness as f32;
        let lights_center = (lights_y + diameter / 2.0) as f32;
        let title_row = rect()
            .width(Size::fill())
            .height(Size::px(title_height))
            .direction(Direction::Horizontal)
            .main_align(Alignment::Center)
            .cross_align(Alignment::Center)
            .probe("titlebar-title")
            .maybe_child(traffic.map(|traffic| {
                rect()
                    .position(Position::new_absolute().top(0.0).left(0.0))
                    .height(Size::px(title_height))
                    .direction(Direction::Horizontal)
                    .cross_align(Alignment::Center)
                    .padding(Gaps::new(
                        2.0 * lights_center - title_height,
                        0.0,
                        0.0,
                        lights_x as f32,
                    ))
                    .child(traffic)
            }))
            .maybe_child(title_label);
        let toolbar_row = rect()
            .width(Size::fill())
            .height(Size::px(TITLEBAR_PREFERENCE_TOOLBAR_HEIGHT))
            .direction(Direction::Horizontal)
            .main_align(Alignment::Center)
            .probe("titlebar-left-slot")
            // Only the toolbar row lies on AppKit's bar, so it rides over it while AppKit draws the title row.
            .maybe_child(system_bar.then(|| {
                crate::platform::backdrop::Declared::titlebar(TITLEBAR_PREFERENCE_TOOLBAR_HEIGHT)
            }))
            .maybe_child(slots.principal);
        let height = preference_height();
        let bar = rect()
            .width(Size::fill())
            .height(Size::px(height))
            .background(background)
            .on_mouse_down(drag)
            .child(title_row)
            .child(toolbar_row)
            // AppKit draws the `.preference` bar's separator at rest; the kit draws it where AppKit's bar is not under it.
            .maybe_child((!system_bar).then(|| {
                let (paint, thickness) = TitlebarStyle::line();
                rect()
                    .position(Position::new_absolute().top(height).left(0.0))
                    .width(Size::percent(100.0))
                    .height(Size::px(thickness))
                    .background(
                        Paints::current(ControlState::default()).fill(&StateValue::new(paint)),
                    )
            }));
        (bar.into_element(), height)
    }

    #[allow(clippy::too_many_arguments)]
    fn centered_bar(
        &self,
        style: &TitlebarStyle,
        traffic: Option<Element>,
        slots: ToolbarSlots,
        title_label: Element,
        fullscreen: bool,
        drag: impl Fn(Event<MouseEventData>) + 'static,
        background: Fill,
        close_only: bool,
        titled: bool,
        mut content_widths: State<(f32, f32)>,
    ) -> (Element, f32) {
        let height = if close_only || titled {
            style.close_only_height
        } else {
            style.height
        };
        let lights: TrafficLightsStyle = resolve(&Theme::tengen());
        let padding_x = if traffic.is_some() {
            ctappearance::traffic::inset(height as u32) as f32
        } else if fullscreen {
            TITLEBAR_FULLSCREEN_START.compact
        } else {
            style.padding_x
        };
        let alignment = title_alignment(
            slots.principal.is_some(),
            style.title_alignment.clone(),
            close_only,
        );
        let leading = alignment != Alignment::Center;
        let items_first = self.left.is_some() || slots.navigation.is_some();
        let lights_gap = match (leading || items_first, titled) {
            (true, true) => TITLEBAR_EXPANDED_TITLE_GAP,
            (true, false) => TITLEBAR_TOOLBAR_START.compact,
            (false, _) => 0.0,
        };
        let (left_width, right_width) = *content_widths.read();
        let slot_width = match leading {
            true => Size::auto(),
            false => Size::px(lights.length().max(left_width).max(right_width)),
        };
        let left_slot = rect()
            .width(slot_width.clone())
            .height(Size::fill())
            .direction(Direction::Horizontal)
            .cross_align(Alignment::Center)
            .probe("titlebar-left-slot")
            .child(
                rect()
                    .direction(Direction::Horizontal)
                    .cross_align(Alignment::Center)
                    .spacing(style.spacing)
                    .on_sized(move |event: Event<SizedEventData>| {
                        let width = event.area.size.width;
                        let right = content_widths.peek().1;
                        content_widths.set_if_modified((width, right));
                    })
                    .maybe_child(traffic.map(|lights| {
                        rect()
                            .padding(Gaps::new(0.0, lights_gap, 0.0, 0.0))
                            .child(lights)
                    }))
                    .maybe_child(self.left.clone().map(held_from_bar))
                    .maybe_child(slots.navigation),
            );

        let right_slot = rect()
            .width(slot_width)
            .height(Size::fill())
            .direction(Direction::Horizontal)
            .main_align(Alignment::End)
            .cross_align(Alignment::Center)
            .probe("titlebar-right-slot")
            .child(
                rect()
                    .on_sized(move |event: Event<SizedEventData>| {
                        let width = event.area.size.width;
                        let left = content_widths.peek().0;
                        content_widths.set_if_modified((left, width));
                    })
                    .maybe_child(slots.trailing),
            );

        let title = rect()
            .width(Size::flex(1.0))
            .height(Size::fill())
            .padding(Gaps::new(
                0.0,
                0.0,
                0.0,
                if leading && items_first {
                    style.sidebar_spacing
                } else {
                    0.0
                },
            ))
            .cross_align(alignment)
            .main_align(Alignment::Center)
            .probe("titlebar-title")
            .child(slots.principal.unwrap_or(title_label));

        let root = rect()
            .width(Size::fill())
            .height(Size::px(height))
            .background(background)
            .direction(Direction::Horizontal)
            .content(Content::flex())
            .cross_align(Alignment::Center)
            .padding(Gaps::new(0.0, padding_x, 0.0, padding_x))
            .on_mouse_down(drag)
            .child(left_slot)
            .child(title)
            .child(right_slot);
        let paints = Paints::current(ControlState::default());
        (over_hairline(root, style, &paints, height, 0.0), height)
    }
}

fn over_hairline(
    bar: impl IntoElement,
    style: &TitlebarStyle,
    paints: &Paints,
    height: f32,
    trail: f32,
) -> Element {
    rect()
        .width(Size::fill())
        .height(Size::px(height))
        .child(bar)
        .maybe_child(style.hairline.as_ref().map(|(paint, thickness)| {
            rect()
                .position(Position::new_absolute().top(height).left(0.0))
                .width(Size::percent(100.0))
                .padding(Gaps::new(0.0, trail, 0.0, 0.0))
                .child(
                    rect()
                        .width(Size::fill())
                        .height(Size::px(*thickness))
                        .background(paints.fill(&StateValue::new(paint.clone()))),
                )
        }))
        .into_element()
}

// A `Principal` item is centered on the window; a title follows the theme, else its bar: centered on a close-only bar, after the lights on the others, as macOS 26 does.
fn title_alignment(principal: bool, themed: Option<Alignment>, close_only: bool) -> Alignment {
    match themed {
        _ if principal => Alignment::Center,
        Some(alignment) => alignment,
        None if close_only => Alignment::Center,
        None => Alignment::Start,
    }
}

fn place_overlaid(
    bar: Element,
    height: f32,
    controls: Option<&WindowControls>,
    overlaid: bool,
) -> Element {
    let Some(controls) = controls.filter(|_| overlaid) else {
        return bar;
    };
    let Some(top) = controls.titlebar_overlay_top() else {
        return rect()
            .width(Size::fill())
            .height(Size::px(0.0))
            .into_element();
    };
    let opacity = *controls.focus_bar_progress.read();
    let pinned = !controls.toolbar_on_hover;
    let global = Position::new_global().top(top).left(0.0);
    // A compositor blurs what lies under the revealed band, as AppKit's, and draws the toolbar's glass over it.
    let composed = crate::glass::composed_by_compositor();
    let revealed = composed && opacity > 0.0;
    let bar = rect()
        .position(Position::new_absolute().top(top).left(0.0))
        .width(Size::fill())
        .layer(TITLEBAR_OVERLAY_LAYER)
        .opacity(if pinned { 1.0 } else { opacity })
        // A surface of its own, so the toolbar's glass lies over the band's solid.
        .maybe_child(revealed.then(crate::platform::backdrop::Declared::filled_layer))
        .child(bar);
    // As Finder's: the window color with the toolbar's line at the band's foot over the detail; over the sidebar the blurred rows, or under Reduce
    // Transparency the sidebar's solid and line.
    let (left, width) = *controls.sidebar_span.read();
    let (line, thickness) = TitlebarStyle::line();
    let paints = Paints::current(ControlState::default());
    let fill = |color: ctdesign::Rgba| paints.fill(&StateValue::new(ShapeStyle::Color(color)));
    let reduced = crate::glass::transparency_reduced() && width > 0.0;
    let column = |x: f32, w: Size, h: f32, y: f32, ink: Fill| {
        rect()
            .position(Position::new_absolute().top(y).left(x))
            .width(w)
            .height(Size::px(h))
            .opacity(opacity)
            .background(ink)
    };
    // The band spans the whole window, whatever column holds the titlebar.
    rect()
        .width(Size::fill())
        .height(Size::px(if pinned { height } else { 0.0 }))
        .child(
            rect()
                .position(global)
                .width(Size::window_percent(100.0))
                .height(Size::px(height + if revealed { thickness } else { 0.0 }))
                .layer(TITLEBAR_OVERLAY_LAYER)
                // A layer of its own: where chromes are surfaces, the content's would cover a band on the window's. At rest the
                // compositor's band would cover the sidebar's own top, which Finder's toolbar leaves.
                .maybe_child(
                    (!composed || revealed).then(crate::platform::backdrop::Declared::filled_layer),
                )
                .maybe_child(
                    (!composed).then(|| crate::glass::fullscreen_backdrop(height, opacity)),
                )
                .maybe_child(revealed.then(|| {
                    column(
                        left + width,
                        Size::window_percent(100.0),
                        height,
                        0.0,
                        fill(crate::theme::resolved().surfaces.window),
                    )
                }))
                .maybe_child(revealed.then(|| {
                    column(
                        left + width,
                        Size::window_percent(100.0),
                        thickness,
                        height,
                        paints.fill(&StateValue::new(line.clone())),
                    )
                }))
                .maybe_child((revealed && reduced).then(|| {
                    column(
                        left,
                        Size::px(width),
                        height,
                        0.0,
                        fill(crate::theme::resolved().sidebar.bg),
                    )
                }))
                .maybe_child((revealed && reduced).then(|| {
                    column(
                        left,
                        Size::px(width),
                        thickness,
                        height,
                        fill(crate::styles::per_scheme([
                            ctdesign::GLASS_SIDEBAR_REDUCED_LINE_LIGHT,
                            ctdesign::GLASS_SIDEBAR_REDUCED_LINE_DARK,
                            ctdesign::GLASS_SIDEBAR_REDUCED_LINE_DARK,
                        ])),
                    )
                })),
        )
        // As Finder's, the rows blur under the band and come back gradually below it; a surface no wider than the sidebar keeps the detail out of that blur.
        .maybe_child((revealed && width > 0.0 && !reduced).then(|| {
            rect()
                .position(Position::new_global().top(top).left(left))
                .width(Size::px(width))
                .height(Size::px(height))
                .layer(TITLEBAR_OVERLAY_LAYER)
                .child(crate::platform::backdrop::Declared::soft_top_edge(height))
        }))
        .child(bar)
        .into_element()
}

pub(crate) const TITLEBAR_OVERLAY_LAYER: i16 = i16::MAX / 32;

pub fn sidebar_bar_height() -> f32 {
    let style: TitlebarStyle = resolve(&Theme::tengen());
    style.sidebar_height
}

pub(crate) fn preference_height() -> f32 {
    ctdesign::TITLEBAR.thickness as f32 + TITLEBAR_PREFERENCE_TOOLBAR_HEIGHT
}

// Pinned in full screen, an expanded bar is as tall as a unified one, as SwiftUI's.
pub(crate) fn fullscreen_title_height() -> f32 {
    (ctdesign::SETTINGS.toolbar_height - ctdesign::TITLEBAR_CLIENT_HEIGHT) as f32
}

// The toggle sits after the traffic lights, over the sidebar while it shows, as `NavigationSplitView`'s on macOS 27 (measured 27.3); `trailing`, at the shown sidebar's far edge, as Print Center's. Returns how far it moves from where the bar's left zone puts it, and the width it keeps there.
pub(crate) fn sidebar_toggle_placement(occupied: f32, trailing: bool) -> (f32, f32) {
    let style: TitlebarStyle = resolve(&Theme::tengen());
    let sidebar: SidebarStyle = resolve(&Theme::tengen());
    let lights: TrafficLightsStyle = resolve(&Theme::tengen());
    let platter = TOOLGROUP.height as f32;
    let padding_x = style.sidebar_padding_x;
    let fullscreen = try_consume_root_context::<WindowControls>()
        .is_some_and(|controls| controls.status.read().fullscreen);
    let start = if fullscreen {
        SIDEBAR.toggle_start_fullscreen
    } else {
        TITLEBAR_TOOLBAR_START.unified
    };
    let after_lights = sidebar.lights_position.0 + lights.length() + start;
    let toggle_x = match trailing {
        true => after_lights.max(occupied - SIDEBAR.toggle_end_inset - platter),
        false => after_lights,
    };
    let zone_x = (occupied + padding_x).max(toggle_x);
    (
        toggle_x - zone_x,
        (toggle_x + platter - zone_x).clamp(0.0, platter),
    )
}

pub fn use_window_drag(fixed: bool) -> impl Fn(Event<MouseEventData>) + Clone {
    let last_click = use_hook(|| Rc::new(Cell::new(None::<(Instant, (f64, f64))>)));
    let fixed_cell = use_hook(|| Rc::new(Cell::new(fixed)));
    fixed_cell.set(fixed);
    move |event: Event<MouseEventData>| {
        if event.button != Some(MouseButton::Left) {
            return;
        }
        let controls = WindowControls::get();
        let now = Instant::now();
        let point = (event.global_location.x, event.global_location.y);
        let double = last_click.get().is_some_and(|(then, before)| {
            now.duration_since(then)
                <= Duration::from_millis(u64::from(TITLEBAR_DOUBLE_CLICK.interval_ms))
                && (before.0 - point.0).abs() <= TITLEBAR_DOUBLE_CLICK.slop
                && (before.1 - point.1).abs() <= TITLEBAR_DOUBLE_CLICK.slop
        });
        if double {
            last_click.set(None);
            run_action(
                &controls,
                double_click_action(window_behavior().double_click_titlebar, !fixed_cell.get()),
            );
        } else {
            last_click.set(Some((now, point)));
            controls.move_window();
        }
    }
}

#[cfg(test)]
mod tests {

    use super::*;

    // Finder's View control, Group, Share, Edit Tags, Action and Keka at sidebar 222 (https://github.com/ES-MRT/fushi/blob/main/docs/finder-behavior/micro-animations.md §1, §5).
    const ITEMS: [f32; 6] = [162.0, 49.0, 36.0, 38.0, 37.0, 51.0];
    const VIEW_POPUP: f32 = 47.0;
    const GAP: f32 = 6.0;
    const BUTTON: f32 = 38.0 + GAP;

    fn measured(title: f32, collapsed: bool, (own, shown): (f32, f32)) -> Measured {
        Measured {
            title,
            hidden: 0,
            collapsed,
            spread: ITEMS[0] - VIEW_POPUP,
            collapsible: true,
            search: (own, shown, TOOLBAR_SEARCH_OPEN_WIDTH - own),
            squeezed: 0.0,
        }
    }

    // The title of a window `width` wide: it starts at 307 and the field ends 7 before the edge.
    fn title_of(width: f32, fitted: Fitted, shown: f32) -> f32 {
        let visible = ITEMS.len() - fitted.hidden;
        let items: f32 = (0..visible)
            .map(|index| match (index, fitted.collapsed) {
                (0, true) => VIEW_POPUP,
                _ => ITEMS[index],
            })
            .map(|item| item + GAP)
            .sum();
        let button = if fitted.hidden > 0 { BUTTON } else { 0.0 };
        width - 307.0 - 7.0 - GAP - shown - items - button - squeezed_room(fitted)
    }

    fn squeezed_room(fitted: Fitted) -> f32 {
        match ITEMS.len().checked_sub(fitted.hidden) {
            Some(index) if fitted.hidden > 0 && fitted.squeeze < 1.0 => {
                fitted.squeeze * (ITEMS[index] + GAP)
            }
            _ => 0.0,
        }
    }

    #[test]
    fn a_leaving_item_keeps_the_room_the_opening_field_does_not_need_yet() {
        let fit = |title| {
            fit_bar(
                measured(title, true, (120.0, 120.0)),
                &ITEMS,
                6,
                BUTTON,
                GAP,
            )
        };
        let (just, almost) = (fit(TITLEBAR_TITLE_MIN_WIDTH - 1.0), fit(150.0));
        assert_eq!((just.hidden, almost.hidden), (1, 1));
        assert!(
            just.squeeze > almost.squeeze && almost.squeeze > 0.0,
            "{just:?} {almost:?}"
        );
        let closed = fit_bar(measured(150.0, true, (38.0, 38.0)), &ITEMS, 6, BUTTON, GAP);
        assert_eq!(closed.squeeze, 0.0);
        let open = (TOOLBAR_SEARCH_OPEN_WIDTH, TOOLBAR_SEARCH_OPEN_WIDTH);
        let settled = fit_bar(measured(150.0, true, open), &ITEMS, 6, BUTTON, GAP);
        assert_eq!((settled.hidden, settled.squeeze), (1, 0.0));
    }

    #[test]
    fn closed_bar_keeps_the_expanded_form_while_the_title_has_its_reserve() {
        let fit = |title| fit_bar(measured(title, false, (38.0, 38.0)), &ITEMS, 6, BUTTON, GAP);
        assert!(!fit(252.0).collapsed);
        assert!(fit(251.0).collapsed);
    }

    #[test]
    fn a_grown_field_also_keeps_the_circle_for_the_expanded_form() {
        let fit = |title| fit_bar(measured(title, false, (94.0, 94.0)), &ITEMS, 6, BUTTON, GAP);
        assert!(!fit(290.0).collapsed);
        assert!(fit(289.0).collapsed);
    }

    #[test]
    fn a_field_that_collapses_the_view_holds_its_neighbours_still() {
        let fitted = fit_bar(
            measured(280.0, false, (101.0, 101.0)),
            &ITEMS,
            6,
            BUTTON,
            GAP,
        );
        assert!(fitted.collapsed);
        // Finder fills 224 at 1100 pt.
        assert!((200.0..=230.0).contains(&fitted.room.fill), "{fitted:?}");
    }

    #[test]
    fn the_field_stays_open_from_finders_width() {
        let full = |width: f32| {
            let closed = Fitted {
                hidden: 0,
                collapsed: false,
                room: SearchRoom::default(),
                squeeze: 1.0,
            };
            fit_bar(
                measured(title_of(width, closed, 38.0), false, (38.0, 38.0)),
                &ITEMS,
                6,
                BUTTON,
                GAP,
            )
            .room
            .full
        };
        assert_eq!(full(1160.0), None);
        assert!(full(1200.0).is_some_and(|width| width >= TOOLBAR_SEARCH_MIN_WIDTH));
    }

    #[test]
    fn an_item_that_leaves_a_glass_group_does_not_come_back_at_once() {
        let widths = [75.0, 47.0, 49.0, 34.5, 34.0, 38.0];
        let hidden = |title, hidden| {
            let measured = Measured {
                title,
                hidden,
                collapsed: true,
                spread: 113.0,
                collapsible: true,
                search: (242.0, 242.0, 0.0),
                squeezed: 0.0,
            };
            fit_bar(measured, &widths, 6, BUTTON, GAP).hidden
        };
        assert_eq!(hidden(158.0, 2), 3);
        assert_eq!(hidden(202.0, 3), 3);
    }

    #[test]
    fn fit_settles_in_one_pass_at_every_width() {
        for width in 538..1400 {
            for own in [38.0, 94.0, 160.0, TOOLBAR_SEARCH_OPEN_WIDTH] {
                let mut fitted = Fitted {
                    hidden: 0,
                    collapsed: false,
                    room: SearchRoom::default(),
                    squeeze: 1.0,
                };
                let mut passes = Vec::new();
                for _ in 0..4 {
                    let shown = own.max(fitted.room.fill);
                    let title = title_of(width as f32, fitted, shown);
                    let mut next = measured(title, fitted.collapsed, (own, shown));
                    next.hidden = fitted.hidden;
                    next.squeezed = squeezed_room(fitted);
                    fitted = fit_bar(next, &ITEMS, 6, BUTTON, GAP);
                    passes.push(fitted);
                }
                assert_eq!(
                    passes[2], passes[3],
                    "width {width}, field {own}: {passes:?}"
                );
            }
        }
    }
}

#[cfg(all(test, feature = "testing"))]
mod title_drop_tests {
    use std::cell::RefCell;
    use std::path::PathBuf;

    use freya_core::integration::{FileEventName, PlatformEvent};
    use freya_testing::TestingRunner;
    use torin::prelude::{CursorPoint, Size2D};

    use super::*;
    use crate::platform::WindowOptions;

    thread_local! {
        static DROPPED: RefCell<Vec<PathBuf>> = const { RefCell::new(Vec::new()) };
    }

    fn bar() -> impl IntoElement {
        Titlebar::new()
            .title("Fotos")
            .title_drop_destination(|paths: Vec<PathBuf>| {
                DROPPED.with(|kept| kept.borrow_mut().extend(paths))
            })
    }

    fn drop_at(x: f64, y: f64) -> Vec<PathBuf> {
        let (controls, timers) = WindowControls::detached(&WindowOptions::new("Fotos", "fotos"));
        let (mut window, ()) = TestingRunner::new(
            bar,
            Size2D::new(600.0, 120.0),
            move |runner| {
                runner.provide_root_context(move || timers);
                runner.provide_root_context(move || controls);
            },
            1.0,
        );
        window.sync_and_update();
        for (name, paths) in [
            (FileEventName::FileHover, vec![]),
            (FileEventName::FileDrop, vec![PathBuf::from("/tmp/a.txt")]),
            (FileEventName::FileHoverCancelled, vec![]),
        ] {
            window.send_event(PlatformEvent::File {
                name,
                cursor: CursorPoint::new(x, y),
                file_paths: paths,
            });
            window.sync_and_update();
        }
        DROPPED.with(|kept| kept.take())
    }

    #[test]
    fn files_dropped_on_the_title_reach_it_and_a_drop_elsewhere_does_not() {
        // The plain bar's title stands after the traffic lights, 85 points in.
        assert_eq!(drop_at(110.0, 20.0), vec![PathBuf::from("/tmp/a.txt")]);
        assert!(drop_at(20.0, 100.0).is_empty());
    }
}

#[cfg(all(test, feature = "testing"))]
mod overflow_tests {
    use freya_testing::TestingRunner;
    use torin::prelude::Size2D;

    use super::*;
    use crate::compact::{IconButton, ToolbarSearch};
    use crate::platform::WindowOptions;
    use crate::styles::ToolbarSearchStyle;
    use crate::symbol::Symbol;

    fn bar() -> impl IntoElement {
        let item = |view: Element, name: &'static str| {
            ToolbarItem::new(ToolbarItemPlacement::PrimaryAction, view)
                .menu_form(vec![MenuItem::action(name, name)], |_| {})
        };
        let button = |name| IconButton::new(Symbol::Tag, name).into_element();
        let form = |width| rect().width(Size::px(width)).into_element();
        let search =
            ToolbarSearch::new(use_state(String::new), "Search").style(|_| ToolbarSearchStyle {
                width: TOOLBAR_SEARCH_OPEN_WIDTH,
            });
        Titlebar::new()
            .title("Documents")
            .toolbar(item(form(162.0), "View").collapsed(form(47.0)))
            .toolbar(item(button("Share"), "Share"))
            .toolbar(item(button("Tags"), "Tags"))
            .toolbar(item(button("Action"), "Action"))
            .toolbar(ToolbarItem::new(
                ToolbarItemPlacement::PrimaryAction,
                search,
            ))
    }

    #[test]
    fn a_bar_that_starts_with_its_field_open_shows_the_items_that_fit_and_whole() {
        let shown = |width| {
            let options = WindowOptions::new("Documents", "documents");
            let (controls, timers) = WindowControls::detached(&options);
            let (mut window, ()) = TestingRunner::new(
                bar,
                Size2D::new(width, 120.0),
                move |runner| {
                    runner.provide_root_context(move || timers);
                    runner.provide_root_context(move || controls);
                },
                1.0,
            );
            for _ in 0..8 {
                window.sync_and_update();
            }
            window.find_many(|node, element| {
                let label = element.accessibility().builder.label().map(str::to_owned)?;
                ["Share", "Tags", "Action"]
                    .contains(&label.as_str())
                    .then(|| (label, node.layout().area.width()))
            })
        };
        let whole = |names: &[&str]| -> Vec<(String, f32)> {
            let width = TOOLGROUP.height as f32;
            names.iter().map(|name| (name.to_string(), width)).collect()
        };
        assert_eq!(shown(560.0), whole(&[]));
        assert_eq!(shown(680.0), whole(&["Share"]));
        assert_eq!(shown(800.0), whole(&["Share", "Tags", "Action"]));
    }
}

#[cfg(all(test, feature = "testing"))]
mod sheet_shield_tests {
    use freya_testing::TestingRunner;
    use torin::prelude::Size2D;

    use super::*;
    use crate::elements::Counted;
    use crate::platform::WindowOptions;
    use crate::platform::backdrop::OpenSheets;

    fn bar() -> impl IntoElement {
        let open = try_consume_root_context::<OpenSheets>();
        use_side_effect(move || {
            if let Some(OpenSheets(mut open)) = open
                && *open.peek() == 0
            {
                open.set(1);
            }
        });
        Titlebar::new().title("Fotos").toolbar(ToolbarItem::new(
            ToolbarItemPlacement::PrimaryAction,
            Counted,
        ))
    }

    #[test]
    fn a_sheet_opening_keeps_the_toolbar_items_mounted() {
        let (controls, timers) = WindowControls::detached(&WindowOptions::new("Fotos", "fotos"));
        let (mut window, ()) = TestingRunner::new(
            bar,
            Size2D::new(600.0, 120.0),
            move |runner| {
                runner.provide_root_context(move || timers);
                runner.provide_root_context(move || controls);
                runner.provide_root_context(|| OpenSheets(State::create(0)));
            },
            1.0,
        );
        for _ in 0..4 {
            window.sync_and_update();
        }
        assert_eq!(Counted::take(), 1);
    }

    #[test]
    fn an_item_stays_mounted_when_another_comes_before_it() {
        fn bar() -> impl IntoElement {
            let mut more = use_state(|| false);
            use_side_effect(move || more.set_if_modified(true));
            let item = |view: Element| ToolbarItem::new(ToolbarItemPlacement::PrimaryAction, view);
            Titlebar::new()
                .toolbar(item(rect().into_element()))
                .map(more.read().then_some(()), |bar, ()| {
                    bar.toolbar(item(rect().into_element()))
                })
                .toolbar(item(Counted.into_element()))
        }
        let (controls, timers) = WindowControls::detached(&WindowOptions::new("Fotos", "fotos"));
        let (mut window, ()) = TestingRunner::new(
            bar,
            Size2D::new(600.0, 120.0),
            move |runner| {
                runner.provide_root_context(move || timers);
                runner.provide_root_context(move || controls);
            },
            1.0,
        );
        for _ in 0..4 {
            window.sync_and_update();
        }
        assert_eq!(Counted::take(), 1);
    }
}

#[cfg(all(test, feature = "testing"))]
mod overlaid_bar_tests {
    use std::any::Any;

    use freya_testing::TestingRunner;
    use torin::prelude::Size2D;

    use super::*;
    use crate::platform::backdrop::{Declared, Effect};
    use crate::platform::{WindowOptions, WindowStatus};

    #[test]
    fn the_revealed_full_screen_bar_paints_its_band_on_a_layer_of_its_own() {
        let (mut controls, timers) =
            WindowControls::detached(&WindowOptions::new("Fotos", "fotos"));
        controls.focus_overlay = true;
        let mut status = controls.status;
        let shown = *status.peek();
        status.set(WindowStatus {
            fullscreen: true,
            ..shown
        });
        let mut progress = controls.focus_bar_progress;
        progress.set(1.0);
        let overlaid = controls.clone();
        let (mut window, ()) = TestingRunner::new(
            move || {
                place_overlaid(
                    rect().height(Size::px(52.0)).into_element(),
                    52.0,
                    Some(&overlaid),
                    true,
                )
            },
            Size2D::new(600.0, 400.0),
            move |runner| {
                runner.provide_root_context(move || timers);
                runner.provide_root_context(move || controls.clone());
            },
            1.0,
        );
        window.sync_and_update();
        let band = window.find(|node, element| {
            (element as &dyn Any)
                .downcast_ref::<Declared>()
                .filter(|declared| matches!(declared.effect, Effect::Layer))
                .map(|_| node.layout().area)
                .filter(|area| area.width() > 0.0)
        });
        let band = band.expect("the band declares a layer");
        assert_eq!((band.width(), band.height()), (600.0, 52.0));
    }
}

#[cfg(all(test, feature = "testing"))]
mod title_alignment_tests {
    use freya_testing::TestingRunner;
    use torin::prelude::Size2D;

    use super::*;
    use crate::platform::WindowOptions;

    #[test]
    fn a_principal_item_is_centered_and_a_title_follows_the_theme_else_its_bar() {
        assert_eq!(
            title_alignment(true, Some(Alignment::Start), false),
            Alignment::Center
        );
        assert_eq!(
            title_alignment(false, Some(Alignment::Center), false),
            Alignment::Center
        );
        assert_eq!(title_alignment(false, None, true), Alignment::Center);
        assert_eq!(title_alignment(false, None, false), Alignment::Start);
    }

    // The bar's height and the x of an 80 by 17 view in it, in a 600 wide window.
    fn laid_out(bar: fn() -> Titlebar) -> (f32, f32) {
        let (controls, timers) = WindowControls::detached(&WindowOptions::new("Fotos", "fotos"));
        let height = controls.titlebar_height;
        let (mut window, ()) = TestingRunner::new(
            bar,
            Size2D::new(600.0, 120.0),
            move |runner| {
                runner.provide_root_context(move || timers);
                runner.provide_root_context(move || controls);
            },
            1.0,
        );
        for _ in 0..3 {
            window.sync_and_update();
        }
        let x = window.find(|node, _| {
            let area = node.layout().area;
            (area.width() == 80.0 && area.height() == 17.0).then_some(area.min_x())
        });
        (*height.peek(), x.unwrap_or(-1.0))
    }

    fn marker() -> Rect {
        rect().width(Size::px(80.0)).height(Size::px(17.0))
    }

    #[test]
    fn a_compact_bar_centers_its_principal_item_on_the_window() {
        let (height, x) = laid_out(|| {
            Titlebar::new()
                .toolbar_style(WindowToolbarStyle::UnifiedCompact)
                .toolbar(ToolbarItem::new(ToolbarItemPlacement::Principal, marker()))
        });
        assert_eq!((height, x), (40.0, 260.0));
    }

    #[test]
    fn a_bar_without_a_toolbar_is_appkits_titled_bar() {
        let (height, _) = laid_out(|| Titlebar::new().title("Fotos"));
        assert_eq!(height, ctdesign::TITLEBAR.thickness as f32);
    }
}

#[cfg(test)]
mod rollover_tests {
    use freya_testing::TestingRunner;
    use torin::prelude::Size2D;

    use super::*;
    use crate::elements::Counted;

    #[test]
    fn a_sidebar_bar_lights_up_under_the_pointer_only_over_a_view_that_scrolls() {
        let lit = |scrolls: bool| {
            let window = move || {
                use_hook(|| {
                    provide_root_context(crate::platform::backdrop::BackdropSupport(true));
                    provide_root_context(ScrollFrames(State::create(Vec::new())));
                });
                crate::theme::use_appearance(|config| config.reduce_transparency = false);
                let content = rect().width(Size::fill()).height(Size::px(2000.0));
                rect()
                    .expanded()
                    .child(Titlebar::new().title("Notes").with_sidebar(true).toolbar(
                        ToolbarItem::new(ToolbarItemPlacement::PrimaryAction, Counted),
                    ))
                    .child(match scrolls {
                        true => crate::scroll::ScrollView::new()
                            .expanded()
                            .child(content)
                            .into_element(),
                        false => content.into_element(),
                    })
            };
            let size = Size2D::new(600.0, 400.0);
            let (mut runner, ()) = TestingRunner::new(window, size, |_| {}, 1.0);
            runner.sync_and_update();
            Counted::take();
            runner.move_cursor((300.0, 20.0));
            runner.poll_n(Duration::from_millis(10), 40);
            assert_eq!(Counted::take(), 0, "the band mounts the bar again");
            runner
                .find(|node, element| {
                    let area = node.layout().area;
                    let opacity = Rect::try_downcast(element)?.effect.as_ref()?.opacity?;
                    (area.min_y() == 0.0 && area.width() == size.width).then_some(opacity)
                })
                .is_some()
        };
        assert!(lit(true));
        assert!(!lit(false));
    }
}

#[cfg(test)]
mod window_tests {
    use freya_testing::TestingRunner;
    use torin::prelude::Size2D;

    use super::*;
    use crate::platform::{WindowOptions, WindowToolbarFullScreenVisibility};

    fn window(app: impl Fn() -> Titlebar + 'static, controls: &WindowControls) -> TestingRunner {
        let controls = controls.clone();
        let (_, timers) = WindowControls::detached(&WindowOptions::new("Fotos", "fotos"));
        let (mut window, ()) = TestingRunner::new(
            app,
            Size2D::new(600.0, 120.0),
            move |runner| {
                runner.provide_root_context(move || timers);
                runner.provide_root_context(move || controls);
            },
            1.0,
        );
        for _ in 0..3 {
            window.sync_and_update();
        }
        window
    }

    #[test]
    fn every_empty_part_of_a_bar_moves_the_window_and_its_items_do_not() {
        let item = || rect().width(Size::px(80.0)).height(Size::px(17.0));
        for (style, sidebar) in [
            (WindowToolbarStyle::Unified, true),
            (WindowToolbarStyle::Unified, false),
            (WindowToolbarStyle::UnifiedCompact, false),
            (WindowToolbarStyle::Expanded, false),
        ] {
            let bar = move || {
                let trailing = ToolbarItem::new(ToolbarItemPlacement::PrimaryAction, item());
                Titlebar::new()
                    .toolbar_style(style)
                    .with_sidebar(sidebar)
                    .title("Fotos")
                    .left(item())
                    .toolbar(trailing)
            };
            let (controls, _) = WindowControls::detached(&WindowOptions::new("Fotos", "fotos"));
            let mut window = window(bar, &controls);
            let items = window.find_many(|node, _| {
                let area = node.layout().area;
                (area.size == Size2D::new(80.0, 17.0)).then_some(area)
            });
            assert!(items.len() >= 2, "{style:?}: {items:?}");
            let mut moves = |x: f32, y: f32| {
                controls.asked_moves();
                window.click_cursor((f64::from(x), f64::from(y)));
                window.sync_and_update();
                controls.asked_moves()
            };
            for item in items {
                let (x, y) = (item.center().x, item.center().y);
                assert_eq!(moves(x, y), 0, "{style:?}: on an item");
                assert_eq!(moves(x, item.min_y() - 4.0), 1, "{style:?}: over an item");
                assert_eq!(moves(item.max_x() + 6.0, y), 1, "{style:?}: past an item");
            }
        }
    }

    #[test]
    fn a_bar_hidden_in_full_screen_comes_down_with_the_systems() {
        let options = WindowOptions::new("Fotos", "fotos")
            .window_toolbar_full_screen_visibility(WindowToolbarFullScreenVisibility::OnHover);
        let (controls, _) = WindowControls::detached(&options);
        let mut status = controls.status;
        status.set(WindowStatus {
            fullscreen: true,
            decoration: DecorationResponse::Hybrid,
            ..WindowStatus::default()
        });
        let bar = || Titlebar::new().title("Fotos").toolbar_id("fotos");
        let mut window = window(bar, &controls);
        assert_eq!(*controls.bar_height.peek(), 0.0);
        let mut bar_down = controls.focus_bar;
        window.run_in(|| bar_down.set(true));
        window.sync_and_update();
        assert!(*controls.bar_height.peek() > 0.0);
    }
}
