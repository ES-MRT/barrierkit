use crate::elements::{Overrides, forward_container, forward_overrides};
use ctappearance::{ColorScheme, SidebarSurface};
use ctdesign::{
    DRAG, Font, GlassSelection, Rgba, SCROLL_BAR, SIDEBAR, SIDEBAR_GLASS_SELECTION_DARK,
    SIDEBAR_GLASS_SELECTION_LIGHT, SIDEBAR_ICON_WIDTHS, SIDEBAR_INSERTION_LINE,
    SIDEBAR_SEARCH_EDGE, SYMBOL, SidebarPalette, SidebarSearchEdgeMetrics, TOOLGROUP,
};
use freya_core::events::name::EventName;
use freya_core::prelude::*;
use freya_engine::prelude::{
    BlendMode, Canvas as SkCanvas, Paint, RRect as SkRRect, Rect as SkRect, SaveLayerRec, TileMode,
    image_filters,
};
use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;
use torin::prelude::{Alignment, Area, Content, Direction, Gaps, Position, Size};

use crate::ProbeExt;
use crate::adornments::{Avatar, Badge};
use crate::animation::with_animation;
use crate::app::{Action, Shortcut, ShortcutKey};
use crate::binding::Binding;
use crate::canvas::{Canvas, CanvasContext};
use crate::compact::IconButton;
use crate::controls::ToolGroup;
use crate::drag::{DragEnd, DragPayload, use_drag_source};
use crate::environment::{EnvironmentScope, use_is_enabled};
use crate::focus::{FocusState, Focused, use_focus_state};
use crate::gesture::earlier;
use crate::i18n::text;
use crate::interaction::{control_state, use_interaction};
use crate::modifiers::{EnvironmentModifiers, SafeAreaInsets};
use crate::platform::WindowControls;
use crate::scroll::{ScrollController, ScrollView, THUMB_LAYER};
use crate::style::{Palette, linear, text, text_style, with_font};
use crate::styles::Painted;
use crate::styles::{
    Animation, BadgeStyle, ControlState, LayoutDirection, Paints, Role, ScrollViewStyle,
    ShapeStyle, SidebarAccountStyle, SidebarItemStyle, SidebarSectionStyle, SidebarStyle,
    StateValue, SymbolTileStyle, TextStyleScope, Theme, TitlebarStyle, TrafficLightsStyle,
    appearance_index, resolve,
};
use crate::symbol::{
    Image, ImageScale, Symbol, SymbolWeight, SystemLook, control_symbol, item_symbol, tile_symbol,
};

// Finder's eject button and section chevrons on macOS 27, measured pixel for pixel.
const EJECT_LOOK: SystemLook = SystemLook {
    points: 13.0,
    weight: SymbolWeight::Regular,
    scale: ImageScale::Small,
};
const SECTION_CHEVRON_LOOK: SystemLook = SystemLook {
    points: 11.0,
    weight: SymbolWeight::Semibold,
    scale: ImageScale::Medium,
};
use crate::theme;
use crate::titlebar::{TITLEBAR_OVERLAY_LAYER, sidebar_toggle_placement, use_window_drag};
use crate::traffic::TrafficLights;
use freya_core::{accessibility::tree::ACCESSIBILITY_ROOT_ID, prelude::try_consume_root_context};

pub(crate) fn sidebar_palette() -> SidebarPalette {
    let palette = crate::theme::resolved().sidebar.palette;
    if crate::backdrop::tinted().is_none() {
        return palette;
    }
    let ink = Palette::current();
    SidebarPalette {
        item_ink: ink.label,
        item_icon: ink.secondary_label,
        selected_bg: ink.accent,
        selected_ink: ink.on_accent,
        inactive_selected_bg: ink.selected_control,
        inactive_ink: ink.secondary_label,
        inactive_selected_ink: ink.secondary_label,
        section_ink: ink.secondary_label,
        section_ink_inactive: ink.secondary_label,
        section_chevron: ink.secondary_label,
        count_ink: ink.secondary_label,
        line: ink.separator,
        ..palette
    }
}

pub(crate) fn over_backdrop(surface: SidebarSurface) -> SidebarSurface {
    if crate::backdrop::tinted().is_none() {
        return surface;
    }
    SidebarSurface {
        bg: Rgba::TRANSPARENT,
        palette: sidebar_palette(),
        glass: None,
    }
}

#[derive(Clone, PartialEq)]
struct InSidebar;

pub(crate) fn in_sidebar() -> bool {
    try_consume_context::<FocusState<InSidebar>>().is_some()
}

// AppKit's sidebar is not first responder until it is clicked or focused, so its selection starts gray.
#[derive(Clone, Copy)]
struct Engaged(State<bool>);

// The field `Sidebar::searchable` pins stands on its own glass, as SwiftUI's `.searchable(placement: .sidebar)`; a field in
// the content does not.
#[derive(Clone, Copy, Default, PartialEq)]
pub(crate) struct PinnedSearch(pub(crate) bool);

/// AppKit's `NSTableRowView.isEmphasized` for the rows of the sidebar around a view: a selected row is in the accent,
/// because the sidebar has the focus, and what an app draws on that row takes `Palette::on_accent`.
pub fn is_emphasized() -> bool {
    try_consume_context::<Emphasized>().is_none_or(|Emphasized(emphasized)| *emphasized.read())
}

// Asked once for all the rows: the answer needs every row's focus, and they redraw only when it changes.
#[derive(Clone, Copy)]
struct Emphasized(Memo<bool>);

/// The rows of a sidebar, by where they lie, for the keys that go from one to another.
#[derive(Clone, Default)]
struct Rows(Rc<RefCell<Vec<Rc<Row>>>>);

struct Row {
    id: AccessibilityId,
    area: State<Area>,
    select: RefCell<Option<Callback<(), ()>>>,
}

// AppKit's source list and GTK's navigation sidebar: ↑, ↓, Home and End select another row. Tab still stops at each.
fn use_row_keys(
    id: AccessibilityId,
    area: State<Area>,
    select: Option<Callback<(), ()>>,
) -> impl Fn(Rect) -> Rect {
    let rows = use_hook(|| try_consume_context::<Rows>().unwrap_or_default());
    let row = use_hook(|| {
        let row = Rc::new(Row {
            id,
            area,
            select: RefCell::default(),
        });
        rows.0.borrow_mut().push(row.clone());
        row
    });
    row.select.replace(select);
    use_drop({
        let rows = rows.clone();
        move || rows.0.borrow_mut().retain(|kept| !Rc::ptr_eq(kept, &row))
    });
    move |mut element| {
        let (rows, pressed) = (rows.clone(), earlier(&mut element, EventName::KeyDown));
        element.on_key_down(move |event: Event<KeyboardEventData>| {
            // A field inside the row keeps its own arrows.
            let is_own = event.modifiers.is_empty() && id.is_focused();
            match rows.reached(id, &event).filter(|_| is_own) {
                Some(row) => {
                    event.stop_propagation();
                    // Without prevent_default Freya also moves the focus on the arrows.
                    event.prevent_default();
                    row.id.request_focus();
                    let select = row.select.borrow().clone();
                    if let Some(select) = select.filter(|_| row.id != id) {
                        select.call(());
                    }
                }
                None => pressed(event),
            }
        })
    }
}

impl Rows {
    fn reached(&self, from: AccessibilityId, event: &KeyboardEventData) -> Option<Rc<Row>> {
        let mut rows = self.0.borrow().clone();
        rows.retain(|row| row.id == from || row.select.borrow().is_some());
        rows.sort_by(|a, b| a.area.peek().min_y().total_cmp(&b.area.peek().min_y()));
        let last = rows.len().checked_sub(1)?;
        let at = rows.iter().position(|row| row.id == from)?;
        let to = match event.key {
            Key::Named(NamedKey::ArrowUp) => at.saturating_sub(1),
            Key::Named(NamedKey::ArrowDown) => (at + 1).min(last),
            Key::Named(NamedKey::Home) => 0,
            Key::Named(NamedKey::End) => last,
            _ => return None,
        };
        Some(rows[to].clone())
    }
}

// Without focus the selection is gray and the symbol keeps its tint, as in SwiftUI's sidebar.
fn unemphasized(s: SidebarItemStyle) -> SidebarItemStyle {
    let palette = item_palette(false);
    SidebarItemStyle {
        selected_background: StateValue::new(ShapeStyle::Color(palette.selected_bg)),
        selected_label: StateValue::new(ShapeStyle::Color(palette.selected_ink))
            .disabled(ShapeStyle::Role(Role::TertiaryLabel)),
        selected_symbol: s.symbol.clone(),
        ..s
    }
}

// In an inactive window AppKit's sidebar greys an unselected row's glyph, a tag's colored dot too.
fn glyph_color(tint: Rgba, selected: bool, activated: bool, inactive: Rgba) -> Rgba {
    match activated || selected {
        true => tint,
        false => inactive,
    }
}

// Over glass the selection is a veil the glass shows through, as in SwiftUI; elsewhere it is the opaque token.
fn glass_selection() -> Option<GlassSelection> {
    crate::glass_panel::sidebar_glass().map(|_| match theme::resolved().scheme {
        ColorScheme::Light => SIDEBAR_GLASS_SELECTION_LIGHT,
        ColorScheme::Dark | ColorScheme::DarkTint => SIDEBAR_GLASS_SELECTION_DARK,
    })
}

pub(crate) fn item_palette(emphasized: bool) -> SidebarPalette {
    let palette = sidebar_palette();
    let veil = glass_selection();
    if !crate::platform::window_activated() {
        SidebarPalette {
            selected_bg: veil.map_or(palette.inactive_selected_bg, |veil| veil.inactive),
            selected_ink: palette.inactive_selected_ink,
            item_ink: palette.inactive_ink,
            item_icon: palette.inactive_ink,
            ..palette
        }
    } else if !emphasized {
        SidebarPalette {
            selected_bg: veil.map_or(palette.unfocused_selected_bg, |veil| veil.unfocused),
            selected_ink: palette.item_ink,
            ..palette
        }
    } else {
        palette
    }
}

#[derive(Clone, Copy, PartialEq)]
pub struct SidebarControl {
    pub(crate) visible: State<bool>,
    pub(crate) auto_hidden: State<bool>,
    pub(crate) occupied: State<f32>,
    pub(crate) settled: State<bool>,
    pub(crate) overlaid: State<bool>,
    pub(crate) animation: State<Animation>,
    pub(crate) present: bool,
    pub(crate) toggle_trailing: bool,
}

impl SidebarControl {
    pub fn occupied(&self) -> f32 {
        *self.occupied.read()
    }

    pub fn settled(&self) -> bool {
        *self.settled.read()
    }

    pub fn toggle(self) {
        if !self.present {
            return;
        }
        let (mut visible, mut auto_hidden) = (self.visible, self.auto_hidden);
        with_animation(*self.animation.peek(), || {
            auto_hidden.set(false);
            let shown = *visible.peek();
            visible.set(!shown);
        });
    }

    pub fn dismiss(self) {
        let mut visible = self.visible;
        if *self.overlaid.peek() {
            with_animation(*self.animation.peek(), || visible.set(false));
        }
    }
}

pub fn sidebar_control() -> Option<SidebarControl> {
    try_consume_context::<SidebarControl>().filter(|control| control.present)
}

pub const TOGGLE_SIDEBAR: Action = Action::new("toggle-sidebar", || text!("toggle-sidebar"))
    .shortcut(Shortcut::new(
        Modifiers::CONTROL.union(Modifiers::ALT),
        ShortcutKey::Char('s'),
    ));

#[derive(PartialEq)]
pub struct SidebarToggle;

impl Component for SidebarToggle {
    fn render(&self) -> impl IntoElement {
        let control = sidebar_control();
        let (offset, width) = sidebar_toggle_placement(
            control.map_or(0.0, |control| control.occupied()),
            control.is_some_and(|control| control.toggle_trailing),
        );
        rect()
            .width(Size::px(width))
            .height(Size::px(TOOLGROUP.height as f32))
            .child(
                rect()
                    .position(Position::new_absolute().top(0.0).left(offset))
                    .maybe(offset < 0.0, |el| el.layer(TITLEBAR_OVERLAY_LAYER + 1))
                    .child(
                        ToolGroup::new().probe("sidebar-toggle").child(
                            IconButton::new(Symbol::SidebarLeft, TOGGLE_SIDEBAR.title())
                                .disabled(control.is_none())
                                .on_press(move |_| {
                                    if let Some(control) = control {
                                        control.toggle();
                                    }
                                }),
                        ),
                    ),
            )
    }
}

// How far the bar runs past the detail: left over the content column and right over the inspector, as SwiftUI's toolbar.
#[derive(Clone, Copy)]
pub(crate) struct BarOverhang {
    pub(crate) leading: State<f32>,
    pub(crate) trailing: State<f32>,
    // Whether the bar draws its veil and separator: the inspector's glass then starts below the bar, which runs over it as over the detail.
    pub(crate) band: State<bool>,
    // Whether a top safe area bar covers the detail: its hard edge is Finder's toolbar band, so the divider starts below it.
    pub(crate) hard_top: State<bool>,
    // Whether a table pins its header under the bar: the bar shows its hard edge over it, as Finder's toolbar over its list header.
    pub(crate) pinned_header: State<bool>,
    // Whether the inspector is presented: the bar keeps its band and line at rest, as SwiftUI's `.inspector`.
    pub(crate) inspector: State<bool>,
}

pub struct SymbolTile(Rect, Symbol, Theme);

impl SymbolTile {
    // In an inactive window only the accent turns grey; a tile of its own colour keeps the light ink, as in macOS.
    pub fn new(glyph: Symbol, tint: Rgba) -> Self {
        Self::styled(glyph, Self::tinted(tint))
    }

    fn tinted(tint: Rgba) -> Theme {
        let ink = theme::resolved().on_accent;
        Theme::tengen().style(move |s| SymbolTileStyle {
            background: StateValue::new(ShapeStyle::Color(tint)),
            symbol: StateValue::new(ShapeStyle::Color(ink)),
            ..s
        })
    }

    pub fn rim(self, rim: Rgba) -> Self {
        self.style(move |s| SymbolTileStyle {
            border: Some((ShapeStyle::Color(rim), SIDEBAR.rim_width)),
            ..s
        })
    }

    pub fn style(self, restyle: impl Fn(SymbolTileStyle) -> SymbolTileStyle + 'static) -> Self {
        Self::styled(self.1, self.2.style(restyle))
    }

    fn styled(glyph: Symbol, theme: Theme) -> Self {
        let style: SymbolTileStyle = resolve(&theme);
        let paints = Paints::current(ControlState::default());
        let resolved = theme::resolved();
        let (plate, ink) = ctappearance::icon_plate::tile(
            resolved.icon_style,
            resolved.icon_dark,
            resolved.icon_tint,
            paints.color(style.background.resolve(ControlState::default())),
        );
        let (size, symbol_size) = whole_pixels(
            style.size,
            style.symbol_size,
            *Platform::get().current_window().scale_factor.read() as f32,
        );
        let corner_radius = style
            .shape
            .corner_radius(size, size, LayoutDirection::LeftToRight);
        let layer = || {
            rect()
                .position(Position::new_absolute().top(0.0).left(0.0))
                .width(Size::px(size))
                .height(Size::px(size))
                .corner_radius(corner_radius)
        };
        let tile = rect()
            .width(Size::px(size))
            .height(Size::px(size))
            .center()
            .maybe_child(
                crate::app_icon::tile_plate(&plate, size, corner_radius.top_left()).map(
                    |(handle, margin)| {
                        // Freya paints by depth, not sibling order: at the tile's own depth the plate lies under the symbol.
                        freya_core::elements::image::image(handle)
                            .position(Position::new_absolute().top(-margin).left(-margin))
                            .layer(-1)
                            .width(Size::px(size + 2.0 * margin))
                            .height(Size::px(size + 2.0 * margin))
                            .snap_to_grid(true)
                    },
                ),
            )
            .maybe_child(
                style
                    .border
                    .as_ref()
                    .map(|border| layer().bordered(&paints, Some(border))),
            )
            .child(tile_symbol(
                glyph,
                size,
                symbol_size,
                ink.unwrap_or_else(|| paints.color(style.symbol.resolve(ControlState::default()))),
            ));
        Self(tile, glyph, theme)
    }
}

forward_container!(SymbolTile);

// The tile and its symbol in whole device pixels, an even number apart: the symbol, snapped to the pixel grid as the
// plate is, then sits a whole pixel in from each edge and stays centred wherever the row puts the tile.
fn whole_pixels(size: f32, symbol_size: f32, scale: f32) -> (f32, f32) {
    let side = (size * scale).round().max(1.0);
    let symbol = (symbol_size * scale).round().min(side);
    let symbol = symbol - (side - symbol) % 2.0;
    (side / scale, symbol / scale)
}

#[derive(PartialEq)]
pub struct Sidebar {
    children: Vec<Element>,
    searchable: Option<Element>,
    traffic_lights: bool,
    style: Theme,
    probe: Option<&'static str>,
    overrides: Overrides,
}

impl Default for Sidebar {
    fn default() -> Self {
        Self::new()
    }
}

impl ProbeExt for Sidebar {
    fn probe(mut self, id: &'static str) -> Self {
        self.probe = Some(id);
        self
    }
}

impl Sidebar {
    pub fn new() -> Self {
        Self {
            children: Vec::new(),
            searchable: None,
            traffic_lights: false,
            style: Theme::tengen(),
            probe: None,
            overrides: Overrides::default(),
        }
    }

    pub fn traffic_lights(mut self, show: bool) -> Self {
        self.traffic_lights = show;
        self
    }

    /// A search field pinned above the rows, below the traffic lights; the rows that scroll past it fade away behind it.
    pub fn searchable(mut self, field: impl IntoElement) -> Self {
        self.searchable = Some(field.into_element());
        self
    }

    pub fn style(mut self, restyle: impl Fn(SidebarStyle) -> SidebarStyle + 'static) -> Self {
        self.style = self.style.style(restyle);
        self
    }
}

impl ChildrenExt for Sidebar {
    fn children_mut(&mut self) -> &mut Vec<Element> {
        &mut self.children
    }
}

forward_overrides!(Sidebar);

// The rows under a pinned search field `inset` from both edges: they fade over the ramp above its foot,
// and what is left of them shows blurred through the field. `base` is what the sidebar paints under them.
fn fade_behind_field(canvas: &SkCanvas, (width, height): (f32, f32), inset: f32, base: Rgba) {
    let SidebarSearchEdgeMetrics {
        ramp,
        blur,
        opacity,
    } = SIDEBAR_SEARCH_EDGE;
    let bounds = SkRect::new(0.0, 0.0, width, height);
    let wash = |mode, tone: Rgba, stops: [f32; 2]| {
        let stops = [0, 1].map(|at| {
            let a = tone.a * stops[at];
            (at as f32, Rgba { a, ..tone })
        });
        let mut paint = Paint::default();
        paint.set_blend_mode(mode);
        paint.set_shader(linear((0.0, height - ramp), (0.0, height), &stops));
        canvas.draw_rect(bounds, &paint);
    };
    let whole = Rgba { a: 1.0, ..base };
    wash(BlendMode::DstOut, whole, [1.0, 0.0]);
    wash(BlendMode::Plus, base, [1.0, 0.0]);

    let field = SkRect::new(inset, 0.0, width - inset, height);
    let radius = height / 2.0;
    let reach = SkRect::new(0.0, 0.0, width, height + 3.0 * blur);
    let Some(blurred) = image_filters::blur((blur, blur), TileMode::Clamp, None, reach) else {
        return;
    };
    let mut glass = Paint::default();
    glass.set_blend_mode(BlendMode::Src);
    glass.set_alpha_f(opacity);
    canvas.save();
    canvas.clip_rrect(SkRRect::new_rect_xy(field, radius, radius), None, true);
    canvas.save_layer(
        &SaveLayerRec::default()
            .bounds(&field)
            .backdrop(&blurred)
            .paint(&glass),
    );
    canvas.restore();
    wash(BlendMode::Plus, base, [1.0 - opacity; 2]);
    canvas.restore();
}

impl Component for Sidebar {
    forward_overrides!();

    fn render(&self) -> impl IntoElement {
        let style: SidebarStyle = resolve(&self.style);
        let glass = crate::glass_panel::sidebar_glass();
        let style = if glass.is_some() {
            SidebarStyle {
                background: StateValue::new(ShapeStyle::Clear),
                ..style
            }
        } else {
            style
        };
        let lights: TrafficLightsStyle = resolve(&Theme::tengen());
        let paints = Paints::current(ControlState::default());
        let (traffic_x, traffic_y) = style.lights_position;

        let controls = try_consume_root_context::<WindowControls>();
        let draws_lights = controls
            .as_ref()
            .is_none_or(|controls| controls.draws_traffic_lights());
        let lights_shown = controls
            .as_ref()
            .is_none_or(|controls| controls.traffic_lights_shown());
        let overlay_top = controls
            .as_ref()
            .and_then(|controls| controls.titlebar_overlay_top());
        let resting_top = style.padding_top;
        let lights_top = traffic_y + lights.diameter + style.lights_gap;
        let slides_over = controls
            .as_ref()
            .is_some_and(WindowControls::toolbar_slides_over);
        // A window without its buttons, such as an open panel, has no bar the rows must clear.
        let bar_pinned = draws_lights
            && !controls.as_ref().is_some_and(|controls| {
                controls.standard_window_buttons_hidden
                    || controls.titlebar_overlaid() && controls.toolbar_on_hover
            });
        let host = crate::titlebar::toolbar_host();
        // Finder's sidebar starts below the taller Icon and Text bar too.
        let bar_extra = match host.map(crate::titlebar::ToolbarHost::mode) {
            Some(crate::toolbar::ToolbarDisplayMode::IconAndLabel) => {
                ctdesign::TOOLBAR_ICON_AND_LABEL_HEIGHT - ctdesign::SETTINGS.toolbar_height as f32
            }
            _ => 0.0,
        };
        let top_height = bar_extra
            + match (
                lights_shown || bar_pinned,
                controls.as_ref().filter(|_| overlay_top.is_some()),
            ) {
                (false, _) if slides_over => 0.0,
                (false, _) => resting_top,
                (true, Some(controls)) if !bar_pinned => {
                    let progress = *controls.focus_bar_progress.read();
                    let revealed_top = lights_top + *controls.focus_bar_height.read();
                    resting_top + (revealed_top - resting_top) * progress
                }
                (true, _) => lights_top + overlay_top.unwrap_or_default(),
            };
        let padding_x = style.padding_x;
        // As Finder's, the rows scroll on under the title bar and blur away there; under Reduce Transparency the bar stays solid.
        // Behind a pinned search field they fade at its foot instead, as System Settings'.
        let under_bar = self.traffic_lights
            && self.searchable.is_none()
            && overlay_top.is_none()
            && crate::glass::composed_by_compositor()
            && !crate::glass::transparency_reduced();
        let mut header_height = use_state(|| 0.0);
        let pinned = top_height
            + self
                .searchable
                .as_ref()
                .map_or(0.0, |_| *header_height.read());
        // Over a backdrop of the app's own the rows are cut at the foot: fading them would fade it too.
        let base = paints.color(style.background.resolve(ControlState::default()));
        let ramp = if glass.is_some() || base.a >= 1.0 {
            SIDEBAR_SEARCH_EDGE.ramp
        } else {
            0.0
        };
        let inset = match self.searchable {
            _ if under_bar => 0.0,
            Some(_) if !crate::glass::transparency_reduced() => {
                (pinned - style.search_gap - ramp).max(top_height)
            }
            _ => pinned,
        };
        let field_height = pinned - style.search_gap - top_height;
        let fades = ramp > 0.0 && inset < pinned && !under_bar && field_height > 0.0;

        let (status, fixed) = controls
            .as_ref()
            .map(|controls| (*controls.status.read(), controls.fixed))
            .unwrap_or_default();
        let drag = use_window_drag(fixed);

        let focus = use_focus_state::<InSidebar>();
        use_provide_context(move || focus);
        let engaged = use_state(|| false);
        use_provide_context(move || Engaged(engaged));
        let emphasized = use_memo(move || {
            focus.get().is_some() || (*engaged.read() && ACCESSIBILITY_ROOT_ID.is_focused())
        });
        use_provide_context(move || Emphasized(emphasized));
        use_provide_context(Rows::default);
        let mut panel_area = use_state(Area::default);
        let native_pane = crate::glass_panel::native_pane_glass();
        crate::glass_panel::use_publish(
            glass.is_some(),
            0.0,
            *panel_area.read(),
            native_pane,
            crate::platform::PanelMaterial::Sidebar,
        );
        let span = controls.as_ref().map(|controls| controls.sidebar_span);
        if let Some(mut span) = span {
            let area = *panel_area.read();
            span.set_if_modified((area.min_x(), area.width()));
        }
        use_drop(move || {
            if let Some(mut span) = span {
                span.set((0.0, 0.0));
            }
        });
        let area = *panel_area.read();
        let scrolled_under = under_bar
            && crate::titlebar::scroll_under(
                area.min_y() + pinned,
                area.min_x(),
                area.max_x(),
                true,
            );
        let sidebar_body = rect()
            .expanded()
            .direction(Direction::Vertical)
            .painted(&paints, &style.background)
            .a11y_role(AccessibilityRole::Navigation)
            .on_sized(move |event: Event<SizedEventData>| panel_area.set_if_modified(event.area))
            .padding(Gaps::new(inset, padding_x, 0.0, padding_x))
            .maybe_child(glass.filter(|_| !native_pane).map(|_| {
                let size = panel_area.read().size;
                crate::glass_panel::hole((-padding_x, -inset), (size.width, size.height), 0.0)
            }))
            .child(Focused::new(
                focus,
                InSidebar,
                // The scroller lies on the sidebar's own edge and starts below what is pinned, as AppKit's.
                ScrollView::new()
                    .style(|style| ScrollViewStyle {
                        thumb_opacity: SCROLL_BAR.sidebar_opacity[appearance_index()],
                        track_opacity: SCROLL_BAR.sidebar_track_opacity[appearance_index()],
                        ..style
                    })
                    .children(self.children.iter().cloned())
                    .environment(SafeAreaInsets {
                        top: pinned - inset,
                        bottom: 0.0,
                        trailing: -padding_x,
                    }),
            ))
            .maybe_child(fades.then(|| {
                let revision = [base.r, base.g, base.b, base.a, padding_x]
                    .iter()
                    .fold(0, |hash: u64, part| {
                        hash.rotate_left(13) ^ u64::from(part.to_bits())
                    });
                rect()
                    .position(
                        Position::new_absolute()
                            .top(top_height - inset)
                            .left(-padding_x),
                    )
                    .width(Size::px(area.width()))
                    .height(Size::px(field_height))
                    // Over the rows, however deep they nest, and under the field.
                    .layer(THUMB_LAYER - 2)
                    .interactive(false)
                    .child(Canvas::new(revision, move |context: &mut CanvasContext| {
                        fade_behind_field(
                            context.canvas,
                            (context.width, context.height),
                            padding_x,
                            base,
                        );
                    }))
            }))
            .maybe_child(self.searchable.clone().map(|field| {
                rect()
                    .key("search")
                    .position(Position::new_absolute().top(top_height - inset).left(0.0))
                    .width(Size::fill())
                    .padding(Gaps::new(0.0, 0.0, style.search_gap, 0.0))
                    .on_sized(move |event: Event<SizedEventData>| {
                        header_height.set_if_modified(event.area.height())
                    })
                    .layer(THUMB_LAYER)
                    .child(EnvironmentScope::new(PinnedSearch(true), field))
            }))
            .child(
                rect()
                    .position(Position::new_absolute().top(-inset).left(-padding_x))
                    .width(Size::px(SIDEBAR.width as f32))
                    .height(Size::px(top_height))
                    .probe("sidebar-drag-strip")
                    .on_mouse_down(drag)
                    .map(host, |strip, host| host.attach(strip)),
            );

        let sidebar_shown = sidebar_control().is_none_or(|control| control.settled());
        let floating_lights = self.traffic_lights && lights_shown && draws_lights && sidebar_shown;
        // Under Reduce Transparency every AppKit sidebar draws a line below its top bar, as Finder's and System Settings', in every view.
        let bar_line = self.traffic_lights
            && (lights_shown || status.fullscreen)
            && sidebar_shown
            && crate::glass::transparency_reduced();
        // Under AppKit's revealed full-screen bar, which is clear, Finder's sidebar is solid down to the bar's foot and its line lies there.
        let revealed_reach = controls
            .as_ref()
            .filter(|controls| crate::titlebar::system_bar_revealed(controls))
            .map(|controls| *controls.system_bar_reach.read());
        let root = rect()
            .expanded()
            .child(sidebar_body)
            .maybe_child(native_pane.then(crate::platform::backdrop::Declared::pane))
            .maybe_child(bar_line.then(|| {
                let (_, thickness) = TitlebarStyle::line();
                let paint = ShapeStyle::Color(crate::styles::per_scheme([
                    ctdesign::GLASS_SIDEBAR_REDUCED_LINE_LIGHT,
                    ctdesign::GLASS_SIDEBAR_REDUCED_LINE_DARK,
                    ctdesign::GLASS_SIDEBAR_REDUCED_LINE_DARK,
                ]));
                let top = revealed_reach.unwrap_or(pinned);
                rect()
                    .position(Position::new_absolute().top(0.0).left(0.0))
                    // Over the bar, which overhangs the sidebar on a layer of its own.
                    .layer(crate::titlebar::TITLEBAR_OVERLAY_LAYER + 1)
                    .width(Size::fill())
                    .height(Size::px(top + thickness))
                    .maybe(revealed_reach.is_some(), |band| {
                        band.child(rect().width(Size::fill()).height(Size::px(top)).background(
                            paints.fill(&StateValue::new(ShapeStyle::Color(
                                crate::theme::resolved().sidebar.bg,
                            ))),
                        ))
                    })
                    .child(
                        rect()
                            .position(Position::new_absolute().top(top).left(0.0))
                            .width(Size::fill())
                            .height(Size::px(thickness))
                            .background(paints.fill(&StateValue::new(paint))),
                    )
            }))
            .maybe_child(floating_lights.then(|| {
                rect()
                    .position(
                        Position::new_absolute()
                            .top(traffic_y + overlay_top.unwrap_or_default())
                            .left(traffic_x),
                    )
                    .map(
                        controls.as_ref().filter(|_| overlay_top.is_some()),
                        |el, controls| {
                            // Above the bar, which overhangs the sidebar on layers of its own.
                            el.layer(crate::sheet::SHEET_TRAFFIC_LIGHTS)
                                .opacity(*controls.focus_bar_progress.read())
                                .child(crate::platform::backdrop::Declared::layer())
                        },
                    )
                    // Above the rows' blur, on a surface of their own.
                    .maybe(scrolled_under, |el| {
                        el.layer(crate::sheet::SHEET_TRAFFIC_LIGHTS)
                            .child(crate::platform::backdrop::Declared::layer())
                    })
                    .width(Size::px(lights.length()))
                    .height(Size::px(lights.diameter))
                    .probe("sidebar-traffic-lights")
                    .child(TrafficLights::for_window(status.activated, fixed))
            }));

        // A surface beside the pane's, so the edge blurs the rows drawn on it.
        let root = rect()
            .expanded()
            .child(root)
            .maybe_child(scrolled_under.then(|| {
                rect()
                    .position(Position::new_absolute().top(0.0).left(0.0))
                    .width(Size::fill())
                    .height(Size::px(pinned))
                    .layer(crate::titlebar::TITLEBAR_OVERLAY_LAYER - 1)
                    .interactive(false)
                    .child(crate::platform::backdrop::Declared::soft_top_edge(pinned))
            }));
        self.overrides.apply(root.map(self.probe, ProbeExt::probe))
    }
}

#[derive(Clone, PartialEq)]
enum RowIcon {
    Symbol(Symbol),
    Tile(Symbol, Rgba),
    Image(Image),
}

#[derive(PartialEq)]
pub struct SidebarItem {
    label: Cow<'static, str>,
    title: Option<Callback<(), Element>>,
    subtitle: Option<Cow<'static, str>>,
    icon: Option<RowIcon>,
    selected: bool,
    style: Theme,
    badge: Option<Cow<'static, str>>,
    on_select: Option<Callback<(), ()>>,
    on_eject: Option<Callback<(), ()>>,
    on_drop: Option<Callback<Vec<PathBuf>, ()>>,
    dragged: Option<Callback<(), DragPayload>>,
    on_drag_end: Option<Callback<DragEnd, ()>>,
    probe: Option<&'static str>,
    overrides: Overrides,
}

impl ProbeExt for SidebarItem {
    fn probe(mut self, id: &'static str) -> Self {
        self.probe = Some(id);
        self
    }
}

impl SidebarItem {
    pub fn new(label: impl Into<Cow<'static, str>>) -> Self {
        Self {
            label: label.into(),
            title: None,
            subtitle: None,
            icon: None,
            selected: false,
            style: Theme::tengen(),
            badge: None,
            on_select: None,
            on_eject: None,
            on_drop: None,
            dragged: None,
            on_drag_end: None,
            probe: None,
            overrides: Overrides::default(),
        }
    }

    /// SwiftUI's `Label { title } icon:`: `title` draws in place of the label's text, in the row's font and ink, and the row takes its height; the label stays the accessible name.
    pub fn title<V: IntoElement>(mut self, title: impl Fn() -> V + 'static) -> Self {
        self.title = Some(Callback::new(move |()| title().into_element()));
        self
    }

    /// System Settings' search result: `subtitle` under the label, both wrapping, the symbol on the first line.
    pub fn subtitle(mut self, subtitle: impl Into<Cow<'static, str>>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    pub fn symbol(mut self, symbol: Symbol) -> Self {
        self.icon = Some(RowIcon::Symbol(symbol));
        self
    }

    pub fn symbol_tile(mut self, symbol: Symbol, tint: Rgba) -> Self {
        self.icon = Some(RowIcon::Tile(symbol, tint));
        self
    }

    /// SwiftUI's `Label` with an image as its icon: `image`, such as an app's icon, `SidebarItemStyle::tile_size` wide.
    pub fn image(mut self, image: Image) -> Self {
        self.icon = Some(RowIcon::Image(image));
        self
    }

    /// SwiftUI's `.tag` in a `List(selection:)`: selected while `selection` holds `value`; a click stores it.
    pub fn tag<T: Clone + PartialEq + 'static>(
        mut self,
        selection: impl Into<Binding<T>>,
        value: T,
    ) -> Self {
        let selection = selection.into();
        self.selected = selection.get() == value;
        self.on_select = Some(Callback::new(move |_| selection.set(value.clone())));
        self
    }

    /// SwiftUI's `.badge` in a sidebar: a count in a gray capsule at the row's end, as System Settings' notices.
    pub fn badge(mut self, count: impl Into<Cow<'static, str>>) -> Self {
        self.badge = Some(count.into());
        self
    }

    /// Finder's eject button at the row's end, as on a removable volume; the label truncates before it.
    pub fn on_eject(mut self, callback: impl Into<Callback<(), ()>>) -> Self {
        self.on_eject = Some(callback.into());
        self
    }

    /// SwiftUI's `.dropDestination`: files dropped on the row go to `action`. A drag held over it shows it selected,
    /// and after `DRAG.spring_delay_ms` selects it, as Finder's spring-loaded sidebar.
    pub fn drop_destination(mut self, action: impl Into<Callback<Vec<PathBuf>, ()>>) -> Self {
        self.on_drop = Some(action.into());
        self
    }

    /// SwiftUI's `.draggable`: the row drags out what `payload` gives, as a reference no other app may take, so a
    /// drop outside the app ends the drag untaken; `on_end` hears how it ended, as Finder's sidebar removes a row
    /// dragged out of it.
    pub fn draggable(
        mut self,
        payload: impl Fn() -> DragPayload + 'static,
        on_end: impl Into<Callback<DragEnd, ()>>,
    ) -> Self {
        self.dragged = Some(Callback::new(move |()| payload()));
        self.on_drag_end = Some(on_end.into());
        self
    }

    pub fn emphasized(self, emphasized: bool) -> Self {
        if emphasized {
            self
        } else {
            self.style(unemphasized)
        }
    }

    pub fn style(
        mut self,
        restyle: impl Fn(SidebarItemStyle) -> SidebarItemStyle + 'static,
    ) -> Self {
        self.style = self.style.style(restyle);
        self
    }
}

forward_overrides!(SidebarItem);

impl Component for SidebarItem {
    forward_overrides!();

    fn render(&self) -> impl IntoElement {
        let style: SidebarItemStyle = resolve(&self.style);
        let engaged = try_consume_context::<Engaged>();
        let style = if is_emphasized() {
            style
        } else {
            unemphasized(style)
        };
        let interaction = use_interaction();
        let enabled = use_is_enabled();
        let state = control_state(interaction, !enabled);
        let paints = Paints::current(state);
        let mut area = use_state(Area::default);
        let on_select = self.on_select.clone().filter(|_| enabled);
        let keys = use_row_keys(interaction.a11y_id, area, on_select.clone());
        let mut targeted = use_state(|| false);
        // A row selected from elsewhere, as by a link to a settings pane, scrolls into view once, as in AppKit.
        let scroller = try_consume_context::<ScrollController>();
        let selection = use_reactive(&self.selected);
        let revealed = use_hook(|| Rc::new(Cell::new(false)));
        use_side_effect(move || {
            let (selected, area) = (*selection.read(), *area.read());
            let shown = selected
                && (revealed.get()
                    || (area.height() > 0.0
                        && scroller.is_some_and(|scroller| scroller.reveal(area))));
            revealed.set(shown);
        });
        let dropped = use_hook(|| Rc::new(RefCell::new(Vec::<PathBuf>::new())));
        let hovers = use_hook(|| Rc::new(Cell::new(0u64)));
        let timers = crate::platform::use_owned_timers();
        let drag = use_drag_source();
        let selected = self.selected || *targeted.read();
        // A selected Label (symbol and title) is semibold in SwiftUI's sidebar; a selected text is not.
        let (background, ink, font) = if selected {
            (
                &style.selected_background,
                &style.selected_label,
                match self.icon {
                    Some(_) => Font {
                        weight: SIDEBAR.item_label_selected_weight,
                        ..style.selected_font
                    },
                    None => style.selected_font,
                },
            )
        } else {
            (&style.background, &style.label, style.font)
        };
        let corner_radius =
            style
                .shape
                .corner_radius(style.height, style.height, LayoutDirection::LeftToRight);

        let row = interaction.attach(rect(), enabled);
        let row = match (self.dragged.clone(), self.on_drag_end.clone()) {
            (Some(payload), Some(on_end)) if enabled => {
                drag.attach_reference(row, move || payload.call(()), on_end)
            }
            _ => row,
        };
        let grows = self.title.is_some() || self.subtitle.is_some();
        let padding_y = match grows {
            true => SIDEBAR.item_subtitle_padding_y,
            false => 0.0,
        };
        let row = row
            .width(Size::fill())
            .height(match grows {
                true => Size::auto(),
                false => Size::px(style.height),
            })
            .direction(Direction::Horizontal)
            .content(Content::flex())
            .cross_align(match self.subtitle {
                Some(_) if self.title.is_none() => Alignment::Start,
                _ => Alignment::Center,
            })
            .spacing(style.spacing)
            .padding(Gaps::new(
                padding_y,
                style.padding_x,
                padding_y,
                if self.icon.is_some() {
                    style.padding_x
                } else {
                    style.text_padding_x
                },
            ))
            .corner_radius(corner_radius)
            .painted(&paints, background)
            .a11y_role(AccessibilityRole::ListItem)
            .a11y_alt(match &self.badge {
                Some(count) => format!("{}, {count}", self.label).into(),
                None => self.label.clone(),
            })
            .a11y_builder(move |node| {
                node.set_selected(self.selected);
            })
            .map(on_select.clone(), |el, callback| {
                let control = sidebar_control();
                el.on_press(move |_| {
                    if let Some(Engaged(mut engaged)) = engaged {
                        engaged.set_if_modified(true);
                    }
                    callback.call(());
                    if let Some(control) = control {
                        control.dismiss();
                    }
                })
            })
            .with(keys)
            .on_sized(move |event: Event<SizedEventData>| area.set_if_modified(event.area))
            .map(self.on_drop.clone().filter(|_| enabled), |el, action| {
                let (dropping, left, springs) = (dropped.clone(), dropped, hovers.clone());
                let spring = on_select.clone();
                let between = try_consume_context::<DropsBetween>().is_some();
                el.on_global_file_hover(move |event: Event<FileEventData>| {
                    let row = *area.peek();
                    let edge = if between { row.height() / 4.0 } else { 0.0 };
                    let (x, y) = (event.cursor.x as f32, event.cursor.y as f32);
                    let over = (row.min_x()..row.max_x()).contains(&x)
                        && (row.min_y() + edge..row.max_y() - edge).contains(&y);
                    if over == *targeted.peek() {
                        return;
                    }
                    targeted.set(over);
                    hovers.set(hovers.get() + 1);
                    let (hover, hovers) = (hovers.get(), hovers.clone());
                    if let Some(spring) = spring.clone().filter(|_| over) {
                        timers.after(
                            Duration::from_millis(DRAG.spring_delay_ms as u64),
                            move || {
                                if hovers.get() == hover {
                                    spring.call(());
                                }
                            },
                        );
                    }
                })
                .on_file_drop(move |event: Event<FileEventData>| {
                    if *targeted.peek() {
                        // The row takes the drop, not the section around it (Favorites adds a dropped folder).
                        event.stop_propagation();
                        dropping
                            .borrow_mut()
                            .extend(event.file_paths.iter().cloned());
                    }
                })
                // Each dropped file comes as its own event; the hover's end after them closes the drop.
                .on_global_file_hover_cancelled(move |_| {
                    springs.set(springs.get() + 1);
                    targeted.set_if_modified(false);
                    let paths = std::mem::take(&mut *left.borrow_mut());
                    if !paths.is_empty() {
                        action.call(paths);
                    }
                })
            })
            .maybe_child(self.icon.clone().map(|icon| -> Element {
                match icon {
                    RowIcon::Image(image) => image.frame(style.tile_size, style.tile_size).into(),
                    RowIcon::Tile(glyph, tint) => {
                        let size = style.tile_size;
                        let theme = SymbolTile::tinted(tint);
                        SymbolTile::styled(
                            glyph,
                            theme.style(move |s: SymbolTileStyle| s.sized(size)),
                        )
                        .into_element()
                    }
                    RowIcon::Symbol(glyph) => {
                        let width =
                            SIDEBAR_ICON_WIDTHS[theme::resolved().sidebar_icon_size as usize];
                        let ink = if selected {
                            &style.selected_symbol
                        } else {
                            &style.symbol
                        };
                        rect()
                            .width(Size::px(width))
                            .height(Size::px(width))
                            .center()
                            .child(item_symbol(
                                glyph,
                                style.symbol_size,
                                style.symbol_stroke,
                                glyph_color(
                                    paints.color(ink.resolve(state)),
                                    selected,
                                    crate::platform::window_activated(),
                                    sidebar_palette().inactive_ink,
                                ),
                            ))
                            .into_element()
                    }
                }
            }))
            .child(match self.subtitle.clone() {
                _ if self.title.is_some() => {
                    rect()
                        .width(Size::flex(1.0))
                        .maybe_child(self.title.clone().map(|title| {
                            TextStyleScope::new(font, ink.resolve(state).clone(), title)
                        }))
                        .into_element()
                }
                None => with_font(label(), font)
                    // SwiftUI centers a Label's odd-height content and rounds its title a pixel down.
                    .maybe(self.icon.is_some(), |title| {
                        let drop = SIDEBAR.item_label_text_drop;
                        title.margin(Gaps::new(drop, 0.0, -drop, 0.0))
                    })
                    .text(self.label.clone())
                    .color(theme::color(paints.color(ink.resolve(state))))
                    .width(Size::flex(1.0))
                    .max_lines(1)
                    .text_overflow(TextOverflow::Ellipsis)
                    .into_element(),
                Some(subtitle) => {
                    let secondary = match selected {
                        true => paints.color(ink.resolve(state)),
                        false => paints.color(&ShapeStyle::Role(Role::SecondaryLabel)),
                    };
                    rect()
                        .width(Size::flex(1.0))
                        .direction(Direction::Vertical)
                        .child(
                            with_font(label(), font)
                                .text(self.label.clone())
                                .color(theme::color(paints.color(ink.resolve(state)))),
                        )
                        .child(
                            with_font(label(), style.font)
                                .text(subtitle)
                                .color(theme::color(secondary)),
                        )
                        .into_element()
                }
            })
            .maybe_child(self.badge.clone().map(|count| {
                let ink = if crate::platform::window_activated() {
                    Role::Label
                } else {
                    Role::TertiaryLabel
                };
                Badge::new(count).style(move |style| BadgeStyle {
                    background: StateValue::new(ShapeStyle::Role(Role::SystemFill)),
                    label: StateValue::new(ShapeStyle::Role(ink)),
                    ..style
                })
            }))
            .maybe_child(self.on_eject.clone().map(|eject| {
                rect()
                    .a11y_role(AccessibilityRole::Button)
                    .a11y_alt(text!("eject"))
                    .maybe(enabled, |el| {
                        el.on_press(move |event: Event<PressEventData>| {
                            event.stop_propagation();
                            eject.call(());
                        })
                    })
                    .child(control_symbol(
                        Symbol::EjectFill,
                        SIDEBAR.item_eject_glyph,
                        SYMBOL.stroke * SIDEBAR.item_eject_glyph / SYMBOL.grid,
                        paints.color(&ShapeStyle::Role(Role::TertiaryLabel)),
                        EJECT_LOOK,
                    ))
            }))
            .map(self.probe, ProbeExt::probe);
        self.overrides
            .apply(interaction.focus_ring(row, corner_radius.top_left()))
    }
}

#[derive(PartialEq)]
pub struct SidebarSection {
    title: Cow<'static, str>,
    children: Vec<Element>,
    is_expanded: Option<State<bool>>,
    on_insert: Option<Callback<(usize, Vec<PathBuf>), ()>>,
    style: Theme,
    overrides: Overrides,
}

impl SidebarSection {
    pub fn new(title: impl Into<Cow<'static, str>>) -> Self {
        Self {
            title: title.into(),
            children: Vec::new(),
            is_expanded: None,
            on_insert: None,
            style: Theme::tengen(),
            overrides: Overrides::default(),
        }
    }

    /// SwiftUI's `onInsert`: files dropped between the rows go to `action` with the index of the row they land before,
    /// and a line shows the place, as NSOutlineView's drop between rows. A row's middle half still takes its own drop.
    pub fn on_insert(mut self, action: impl Into<Callback<(usize, Vec<PathBuf>), ()>>) -> Self {
        self.on_insert = Some(action.into());
        self
    }

    /// SwiftUI's `Section(isExpanded:)`: the section opens and folds with this `State`, as Finder keeps Tags folded.
    pub fn is_expanded(mut self, expanded: State<bool>) -> Self {
        self.is_expanded = Some(expanded);
        self
    }

    pub fn style(
        mut self,
        restyle: impl Fn(SidebarSectionStyle) -> SidebarSectionStyle + 'static,
    ) -> Self {
        self.style = self.style.style(restyle);
        self
    }
}

impl ChildrenExt for SidebarSection {
    fn children_mut(&mut self) -> &mut Vec<Element> {
        &mut self.children
    }
}

forward_overrides!(SidebarSection);

// Inside a section that takes inserts a row takes a drop on its middle half only: near its edges the drop goes between
// the rows, as NSOutlineView decides between a drop on an item and a drop between items.
#[derive(Clone, Copy)]
struct DropsBetween;

// The gap a drop at `y` lands in, with rows `row_height` tall from `top`: the row it comes before, or none over a row's
// middle half (which the row takes) and away from the rows.
fn insertion_index(y: f32, top: f32, row_height: f32, count: usize) -> Option<usize> {
    let rows = (y - top) / row_height;
    let nearest = rows.round();
    let near_a_gap = (rows - nearest).abs() <= 0.25;
    (near_a_gap && (0.0..=count as f32).contains(&nearest)).then_some(nearest as usize)
}

impl Component for SidebarSection {
    forward_overrides!();

    fn render(&self) -> impl IntoElement {
        let own = use_state(|| true);
        let expanded = self.is_expanded.unwrap_or(own);
        let style: SidebarSectionStyle = resolve(&self.style);
        let interaction = use_interaction();
        let enabled = use_is_enabled();
        let state = control_state(interaction, !enabled);
        let paints = Paints::current(state);
        let show_chevron = interaction.hovered() || interaction.keyboard_focused();

        let toggle = {
            let mut expanded = expanded;
            move |_| expanded.toggle()
        };

        let measured = use_state(|| 0.0f32);
        let target = f32::from(u8::from(*expanded.read()));
        let progress = crate::animation::use_animated(target, style.animation);
        let inserts = self.on_insert.is_some();
        use_hook(|| inserts.then(|| provide_context(DropsBetween)));
        let mut rows_area = use_state(Area::default);
        let mut gap = use_state(|| None::<usize>);
        let dropped = use_hook(|| Rc::new(RefCell::new(Vec::<PathBuf>::new())));
        let count = self.children.len();
        let row_height = if count == 0 {
            resolve::<SidebarItemStyle>(&Theme::tengen()).height
        } else {
            *measured.read() / count as f32
        };
        let line = (*gap.read()).map(|before| {
            rect()
                .position(
                    Position::new_absolute()
                        .left(style.padding_x)
                        .top(before as f32 * row_height - SIDEBAR_INSERTION_LINE / 2.0),
                )
                .width(Size::px(
                    (rows_area.read().width() - 2.0 * style.padding_x).max(0.0),
                ))
                .height(Size::px(SIDEBAR_INSERTION_LINE))
                .corner_radius(SIDEBAR_INSERTION_LINE / 2.0)
                .background(theme::color(
                    paints.color(&ShapeStyle::Role(Role::SelectedContent)),
                ))
        });

        // Padding, not margin: a drop takes only the element under it, and the gap under the last row must be the section's.
        let root = rect()
            .width(Size::fill())
            .direction(Direction::Vertical)
            .padding(Gaps::new(0.0, 0.0, style.margin_bottom, 0.0))
            .child(
                interaction
                    .attach(rect(), enabled)
                    .width(Size::fill())
                    .height(Size::px(style.height))
                    .padding(Gaps::new(0.0, style.padding_x, 0.0, style.padding_x))
                    .direction(Direction::Horizontal)
                    .cross_align(Alignment::Center)
                    .main_align(Alignment::SpaceBetween)
                    .a11y_role(AccessibilityRole::DisclosureTriangle)
                    .a11y_alt(self.title.clone())
                    .a11y_builder(move |node| {
                        let open = *expanded.read();
                        node.set_expanded(open);
                        // accesskit's macOS adapter has no AXExpanded: the toggle's value is the state it reads.
                        node.set_toggled(open.into());
                    })
                    .maybe(enabled, |el| el.on_press(toggle))
                    .child(
                        label()
                            // Finder's title sits further in and lower than the row centers it.
                            .margin(Gaps::new(
                                SIDEBAR.section_title_drop,
                                0.0,
                                -SIDEBAR.section_title_drop,
                                SIDEBAR.section_title_inset,
                            ))
                            .text(self.title.clone())
                            .with(|el| text_style(el, style.font))
                            .color(theme::color(paints.color(style.title.resolve(state))))
                            .max_lines(1),
                    )
                    .maybe(show_chevron, |el| {
                        el.child(crate::disclosure::turning_chevron(
                            control_symbol(
                                Symbol::ChevronRight,
                                style.chevron_size,
                                SYMBOL.stroke * style.chevron_size / SYMBOL.grid,
                                paints.color(style.chevron.resolve(state)),
                                SECTION_CHEVRON_LOOK,
                            ),
                            // Finder's chevron flips in the motion's first frame; only the rows move.
                            target,
                            (0.0, 0.0),
                            (0.0, 0.0),
                        ))
                    }),
            )
            .child(
                rect()
                    .width(Size::fill())
                    .on_sized(move |event: Event<SizedEventData>| {
                        rows_area.set_if_modified(event.area)
                    })
                    // The rows of a folded section are no stop of the keyboard, nor of a screen reader.
                    .maybe_child((target > 0.0 || progress > 0.0).then(|| {
                        crate::disclosure::drawer(progress, measured, self.children.iter().cloned())
                    }))
                    .maybe_child(line),
            )
            .map(
                self.on_insert.clone().filter(|_| enabled),
                |root, action| {
                    let (taken, left) = (dropped.clone(), dropped);
                    root.on_global_file_hover(move |event: Event<FileEventData>| {
                        let area = *rows_area.peek();
                        let (x, y) = (event.cursor.x as f32, event.cursor.y as f32);
                        let beside = (area.min_x()..area.max_x()).contains(&x) && *expanded.peek();
                        let before = beside
                            .then(|| insertion_index(y, area.min_y(), row_height, count))
                            .flatten();
                        gap.set_if_modified(before);
                    })
                    .on_file_drop(move |event: Event<FileEventData>| {
                        if gap.peek().is_some() {
                            taken.borrow_mut().extend(event.file_paths.iter().cloned());
                        }
                    })
                    .on_global_file_hover_cancelled(move |_| {
                        let before = *gap.peek();
                        gap.set_if_modified(None);
                        let paths = std::mem::take(&mut *left.borrow_mut());
                        if let (Some(before), false) = (before, paths.is_empty()) {
                            action.call((before, paths));
                        }
                    })
                },
            );
        self.overrides.apply(root)
    }
}

#[derive(PartialEq)]
pub struct SidebarAccount {
    initials: Cow<'static, str>,
    name: Cow<'static, str>,
    detail: Cow<'static, str>,
    picture: Option<Bytes>,
    selected: bool,
    is_emphasized: bool,
    on_select: Option<Callback<(), ()>>,
    style: Theme,
    overrides: Overrides,
}

impl SidebarAccount {
    pub fn new(
        initials: impl Into<Cow<'static, str>>,
        name: impl Into<Cow<'static, str>>,
        detail: impl Into<Cow<'static, str>>,
    ) -> Self {
        Self {
            initials: initials.into(),
            name: name.into(),
            detail: detail.into(),
            picture: None,
            selected: false,
            is_emphasized: true,
            on_select: None,
            style: Theme::tengen(),
            overrides: Overrides::default(),
        }
    }

    /// The bytes of a picture file, drawn instead of the initials.
    pub fn picture(mut self, picture: Option<Bytes>) -> Self {
        self.picture = picture;
        self
    }

    /// As [`SidebarItem::tag`]: selected while `selection` holds `value`; a press stores it.
    pub fn tag<T: Clone + PartialEq + 'static>(
        mut self,
        selection: impl Into<Binding<T>>,
        value: T,
    ) -> Self {
        let selection = selection.into();
        self.selected = selection.get() == value;
        self.on_select = Some(Callback::new(move |_| selection.set(value.clone())));
        self
    }

    pub fn emphasized(mut self, emphasized: bool) -> Self {
        self.is_emphasized = emphasized;
        self
    }

    pub fn style(
        mut self,
        restyle: impl Fn(SidebarAccountStyle) -> SidebarAccountStyle + 'static,
    ) -> Self {
        self.style = self.style.style(restyle);
        self
    }
}

forward_overrides!(SidebarAccount);

impl Component for SidebarAccount {
    forward_overrides!();

    fn render(&self) -> impl IntoElement {
        let style: SidebarAccountStyle = resolve(&self.style);
        let row_style: SidebarItemStyle = resolve(&Theme::tengen());
        let row_style = match self.is_emphasized && is_emphasized() {
            true => row_style,
            false => unemphasized(row_style),
        };
        let engaged = try_consume_context::<Engaged>();
        let interaction = use_interaction();
        let enabled = use_is_enabled();
        let state = control_state(interaction, !enabled);
        let mut area = use_state(Area::default);
        let on_select = self.on_select.clone().filter(|_| enabled);
        let keys = use_row_keys(interaction.a11y_id, area, on_select.clone());
        let paints = Paints::current(state);
        let ink = |paint: &StateValue<ShapeStyle>| {
            let paint = match self.selected {
                true => &row_style.selected_label,
                false => paint,
            };
            paints.color(paint.resolve(state))
        };
        let corner_radius =
            row_style
                .shape
                .corner_radius(style.height, style.height, LayoutDirection::LeftToRight);
        let avatar = Avatar::new(&self.initials);
        let avatar = match self.picture.clone() {
            Some(picture) => avatar.picture(picture),
            None => avatar,
        };
        let row = match self.on_select.clone() {
            None => rect().a11y_alt(self.name.clone()),
            Some(select) => {
                let control = sidebar_control();
                let selected = self.selected;
                interaction
                    .attach(rect(), enabled)
                    .a11y_role(AccessibilityRole::ListItem)
                    .a11y_alt(format!("{}, {}", self.name, self.detail))
                    .a11y_builder(move |node| node.set_selected(selected))
                    .maybe(enabled, |el| {
                        el.on_press(move |_| {
                            if let Some(Engaged(mut engaged)) = engaged {
                                engaged.set_if_modified(true);
                            }
                            select.call(());
                            if let Some(control) = control {
                                control.dismiss();
                            }
                        })
                    })
                    .with(keys)
                    .on_sized(move |event: Event<SizedEventData>| area.set_if_modified(event.area))
            }
        };
        let row = row
            .width(Size::fill())
            .height(Size::px(style.height))
            .margin(Gaps::new(0.0, 0.0, style.margin_bottom, 0.0))
            .direction(Direction::Horizontal)
            .cross_align(Alignment::Center)
            .spacing(style.spacing)
            .padding(Gaps::new(0.0, style.padding_x, 0.0, style.padding_x))
            .corner_radius(corner_radius)
            .maybe(self.selected, |row| {
                row.painted(&paints, &row_style.selected_background)
            })
            .child(avatar)
            .child(
                rect()
                    .direction(Direction::Vertical)
                    .child(text(self.name.clone(), style.name_font, ink(&style.name)))
                    .child(text(
                        self.detail.clone(),
                        style.detail_font,
                        ink(&style.detail),
                    )),
            );
        self.overrides
            .apply(interaction.focus_ring(row, corner_radius.top_left()))
    }
}

#[cfg(test)]
mod drop_tests {
    use std::cell::RefCell;
    use std::path::PathBuf;

    use freya_core::integration::{FileEventName, PlatformEvent};
    use freya_testing::TestingRunner;
    use torin::prelude::{CursorPoint, Size2D};

    use super::*;

    thread_local! {
        static DROPPED: RefCell<Vec<PathBuf>> = const { RefCell::new(Vec::new()) };
    }

    fn row() -> impl IntoElement {
        SidebarItem::new("Fotos").drop_destination(|paths: Vec<PathBuf>| {
            DROPPED.with(|dropped| dropped.borrow_mut().extend(paths))
        })
    }

    fn file(window: &mut TestingRunner, name: FileEventName, y: f64, paths: &[&str]) {
        window.send_event(PlatformEvent::File {
            name,
            cursor: CursorPoint::new(40.0, y),
            file_paths: paths.iter().map(PathBuf::from).collect(),
        });
        window.sync_and_update();
    }

    fn dropped() -> Vec<PathBuf> {
        DROPPED.with(|dropped| dropped.borrow().clone())
    }

    #[test]
    fn files_dropped_on_a_sidebar_row_reach_it_when_the_drag_ends() {
        let (mut window, _) = TestingRunner::new(row, Size2D::new(240.0, 100.0), |_| {}, 1.0);
        window.sync_and_update();
        file(&mut window, FileEventName::FileHover, 10.0, &[]);
        file(&mut window, FileEventName::FileDrop, 10.0, &["/tmp/a.txt"]);
        file(&mut window, FileEventName::FileDrop, 10.0, &["/tmp/b.txt"]);
        assert!(dropped().is_empty());
        file(&mut window, FileEventName::FileHoverCancelled, 10.0, &[]);
        assert_eq!(
            dropped(),
            vec![PathBuf::from("/tmp/a.txt"), PathBuf::from("/tmp/b.txt")]
        );
    }

    thread_local! {
        static INSERTED: RefCell<Vec<(usize, Vec<PathBuf>)>> = const { RefCell::new(Vec::new()) };
    }

    fn section() -> impl IntoElement {
        SidebarSection::new("Favoritos")
            .on_insert(|inserted: (usize, Vec<PathBuf>)| {
                INSERTED.with(|kept| kept.borrow_mut().push(inserted))
            })
            .child(row())
            .child(SidebarItem::new("Música"))
    }

    fn tall_section() -> impl IntoElement {
        let tall = |style| SidebarItemStyle {
            height: 50.0,
            ..style
        };
        SidebarSection::new("Favoritos")
            .on_insert(|_: (usize, Vec<PathBuf>)| {})
            .child(SidebarItem::new("Uno").style(tall))
            .child(SidebarItem::new("Dos").style(tall))
    }

    #[test]
    fn the_insertion_line_lies_on_the_gap_of_rows_with_their_own_height() {
        let (mut window, _) =
            TestingRunner::new(tall_section, Size2D::new(240.0, 200.0), |_| {}, 1.0);
        window.sync_and_update();
        let (top, _) = rows(&mut window);
        file(&mut window, FileEventName::FileHover, top + 50.0, &[]);
        window.sync_and_update();
        let line = window.find(|node, _| {
            let area = node.layout().area;
            (area.height() == SIDEBAR_INSERTION_LINE).then(|| area.center().y)
        });
        assert_eq!(line, Some(top as f32 + 50.0));
    }

    // The window y of the first row's top and of a row's height, as the section lays them out.
    fn rows(window: &mut TestingRunner) -> (f64, f64) {
        window.run_in(|| {
            let header = resolve::<SidebarSectionStyle>(&Theme::tengen()).height;
            let row = resolve::<SidebarItemStyle>(&Theme::tengen()).height;
            (f64::from(header), f64::from(row))
        })
    }

    #[test]
    fn a_drop_near_a_gap_lands_between_the_rows_and_one_on_a_row_lands_in_it() {
        assert_eq!(insertion_index(28.0, 0.0, 28.0, 2), Some(1));
        assert_eq!(insertion_index(-5.0, 0.0, 28.0, 2), Some(0));
        assert_eq!(insertion_index(60.0, 0.0, 28.0, 2), Some(2));
        assert_eq!(insertion_index(14.0, 0.0, 28.0, 2), None);
        assert_eq!(insertion_index(120.0, 0.0, 28.0, 2), None);
    }

    #[test]
    fn files_dropped_between_favorites_reach_the_section_with_their_place() {
        let (mut window, _) = TestingRunner::new(section, Size2D::new(240.0, 200.0), |_| {}, 1.0);
        window.sync_and_update();
        let (top, height) = rows(&mut window);
        let between = top + height;
        file(&mut window, FileEventName::FileHover, between, &[]);
        file(
            &mut window,
            FileEventName::FileDrop,
            between,
            &["/tmp/Fotos"],
        );
        file(&mut window, FileEventName::FileHoverCancelled, between, &[]);
        let inserted = INSERTED.with(|kept| kept.borrow().clone());
        assert_eq!(inserted, vec![(1, vec![PathBuf::from("/tmp/Fotos")])]);
        assert!(dropped().is_empty());
    }

    #[test]
    fn files_dropped_under_the_last_favorite_join_the_end() {
        let (mut window, _) = TestingRunner::new(section, Size2D::new(240.0, 200.0), |_| {}, 1.0);
        window.sync_and_update();
        let (top, height) = rows(&mut window);
        let under = top + 2.2 * height;
        file(&mut window, FileEventName::FileHover, under, &[]);
        file(&mut window, FileEventName::FileDrop, under, &["/tmp/Fotos"]);
        file(&mut window, FileEventName::FileHoverCancelled, under, &[]);
        let inserted = INSERTED.with(|kept| kept.borrow().clone());
        assert_eq!(inserted, vec![(2, vec![PathBuf::from("/tmp/Fotos")])]);
    }

    #[test]
    fn files_dropped_on_the_middle_of_a_favorite_go_into_it_not_between() {
        let (mut window, _) = TestingRunner::new(section, Size2D::new(240.0, 200.0), |_| {}, 1.0);
        window.sync_and_update();
        let (top, height) = rows(&mut window);
        let middle = top + height / 2.0;
        file(&mut window, FileEventName::FileHover, middle, &[]);
        file(
            &mut window,
            FileEventName::FileDrop,
            middle,
            &["/tmp/a.txt"],
        );
        file(&mut window, FileEventName::FileHoverCancelled, middle, &[]);
        assert_eq!(dropped(), vec![PathBuf::from("/tmp/a.txt")]);
        assert!(INSERTED.with(|kept| kept.borrow().is_empty()));
    }

    #[test]
    fn a_drop_beside_a_sidebar_row_does_not_reach_it() {
        let (mut window, _) = TestingRunner::new(row, Size2D::new(240.0, 100.0), |_| {}, 1.0);
        window.sync_and_update();
        file(&mut window, FileEventName::FileHover, 80.0, &[]);
        file(&mut window, FileEventName::FileDrop, 80.0, &["/tmp/a.txt"]);
        file(&mut window, FileEventName::FileHoverCancelled, 80.0, &[]);
        assert!(dropped().is_empty());
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use freya_testing::TestingRunner;
    use torin::prelude::Size2D;

    use freya_engine::prelude::{Color as SkColor, SkImage, raster_n32_premul};

    use super::*;
    use crate::prelude::*;

    fn long_sidebar() -> impl IntoElement {
        Sidebar::new().children((0..40).map(|row| SidebarItem::new(format!("Row {row}"))))
    }

    #[test]
    fn the_scroller_of_a_sidebar_lies_on_its_edge_not_on_its_rows() {
        let size = Size2D::new(240.0, 200.0);
        let (mut window, _) = TestingRunner::new(long_sidebar, size, |_| {}, 1.0);
        window.sync_and_update();
        window.scroll((100.0, 100.0), (0.0, -40.0));
        window.poll_n(Duration::from_millis(5), 20);
        let style: ScrollViewStyle = window.run_in(|| resolve(&Theme::tengen()));
        let right = window.find(|node, _| {
            let area = node.layout().area;
            (area.width() == style.thumb_width && area.height() >= style.min_thumb_length)
                .then(|| area.max_x())
        });
        assert_eq!(right, Some(size.width - style.inset));
    }

    #[test]
    fn a_row_is_24_32_or_40_high_by_the_sidebar_icon_size() {
        use ctappearance::SidebarIconSize::{Large, Medium, Small};
        let (mut window, _) =
            TestingRunner::new(long_sidebar, Size2D::new(240.0, 200.0), |_| {}, 1.0);
        window.sync_and_update();
        let heights = window.run_in(|| {
            [Small, Medium, Large].map(|sidebar_icon_size| {
                let mut appearance = theme::resolved();
                appearance.sidebar_icon_size = sidebar_icon_size;
                SidebarItemStyle::tengen().accessible(&appearance).height
            })
        });
        assert_eq!(heights, [24.0, 32.0, 40.0]);
    }

    thread_local! {
        static ICON_SIZE: Cell<ctappearance::SidebarIconSize> = const { Cell::new(ctappearance::SidebarIconSize::Medium) };
    }

    fn icons() -> impl IntoElement {
        crate::theme::use_appearance(|appearance| appearance.sidebar_icon_size = ICON_SIZE.get());
        Sidebar::new()
            .child(SidebarItem::new("Symbol").symbol(Symbol::Folder))
            .child(SidebarItem::new("Tile").symbol_tile(Symbol::Folder, Rgba::rgba8(0, 0, 0, 1.0)))
            .child(SidebarItem::new("Image").image(crate::prelude::Image::rgba(1, 1, vec![255; 4])))
    }

    #[test]
    fn labels_after_a_symbol_a_tile_and_an_image_start_together_at_42_46_or_48() {
        use ctappearance::SidebarIconSize::{Large, Medium, Small};
        for (icon_size, start) in [(Small, 42.0), (Medium, 46.0), (Large, 48.0)] {
            ICON_SIZE.set(icon_size);
            let (mut window, _) = TestingRunner::new(icons, Size2D::new(240.0, 200.0), |_| {}, 1.0);
            window.sync_and_update();
            let starts = window.find_many(|node, element| {
                freya_core::prelude::Label::try_downcast(element)
                    .map(|label| (label.text.to_string(), node.layout().area.min_x()))
            });
            let expected = ["Symbol", "Tile", "Image"].map(|label| (label.to_owned(), start));
            assert_eq!(starts, expected, "{icon_size:?}");
        }
    }

    fn badged() -> impl IntoElement {
        SidebarItem::new("Inbox").badge("12")
    }

    fn badge_ink(activated: bool) -> Option<freya_core::prelude::Color> {
        let (controls, timers) = WindowControls::detached(&WindowOptions::new("Mail", "mail"));
        let mut status = controls.status;
        let (mut window, ()) = TestingRunner::new(
            badged,
            Size2D::new(240.0, 100.0),
            move |runner| {
                runner.provide_root_context(move || timers);
                runner.provide_root_context(move || controls);
            },
            1.0,
        );
        window.run_in(|| status.write().activated = activated);
        window.sync_and_update();
        window.find(|_, element| {
            freya_core::prelude::Label::try_downcast(element)
                .filter(|label| label.text == "12")
                .and_then(|label| match label.text_style_data.color {
                    Some(Fill::Color(ink)) => Some(ink),
                    _ => None,
                })
        })
    }

    #[test]
    fn a_badge_fades_with_its_row_in_an_inactive_window() {
        let (active, inactive) = (
            badge_ink(true).expect("ink"),
            badge_ink(false).expect("ink"),
        );
        assert!(inactive.a() < active.a(), "{active:?} {inactive:?}");
    }

    #[test]
    fn a_row_with_a_title_view_takes_its_height_and_the_padding_of_a_subtitle() {
        let app = || {
            Sidebar::new().child(
                SidebarItem::new("Printer")
                    .title(|| rect().height(Size::px(41.0)).child(Text::new("Printer"))),
            )
        };
        let (mut window, _) = TestingRunner::new(app, Size2D::new(240.0, 200.0), |_| {}, 1.0);
        window.sync_and_update();
        let row = window.find(|node, element| {
            (element.accessibility().builder.role() == AccessibilityRole::ListItem)
                .then(|| node.layout().area.height())
        });
        assert_eq!(row, Some(41.0 + 2.0 * SIDEBAR.item_subtitle_padding_y));
    }

    #[test]
    fn a_row_selected_out_of_sight_scrolls_into_view() {
        let app = || {
            let page = use_state(|| 30);
            Sidebar::new()
                .children((0..40).map(|row| SidebarItem::new(format!("Row {row}")).tag(page, row)))
        };
        let size = Size2D::new(240.0, 200.0);
        let (mut window, _) = TestingRunner::new(app, size, |_| {}, 1.0);
        window.sync_and_update();
        window.poll_n(Duration::from_millis(5), 20);
        let selected = window.find(|node, element| {
            freya_core::prelude::Label::try_downcast(element)
                .filter(|label| label.text == "Row 30")
                .map(|_| node.layout().area)
        });
        let selected = selected.expect("row 30");
        assert!(selected.min_y() >= 0.0 && selected.max_y() <= size.height);
    }

    #[test]
    fn a_pinned_search_field_stays_mounted_when_the_rows_get_their_fade() {
        use crate::elements::Counted;
        let sidebar = || Sidebar::new().searchable(rect().child(Counted));
        let size = Size2D::new(240.0, 200.0);
        let (mut window, _) = TestingRunner::new(sidebar, size, |_| {}, 1.0);
        window.sync_and_update();
        window.poll_n(Duration::from_millis(5), 10);
        assert_eq!(Counted::take(), 1);
    }

    #[test]
    fn a_pinned_search_field_is_larger_than_one_in_the_content_and_clears_the_rows() {
        let searchable = || {
            let query = use_state(String::new);
            Sidebar::new()
                .searchable(SearchField::new(query, "Search"))
                .child(SearchField::new(query, "Search"))
        };
        let size = Size2D::new(240.0, 200.0);
        let (mut window, _) = TestingRunner::new(searchable, size, |_| {}, 1.0);
        window.sync_and_update();
        window.poll_n(Duration::from_millis(5), 10);
        let field = |height: f32| {
            let area = window.find(|node, _| {
                let area = node.layout().area;
                (area.height() == height && area.width() > 100.0).then_some(area)
            });
            area.unwrap_or_else(|| panic!("no field {height} high"))
        };
        let pinned = field(ctdesign::SEARCH_FIELD.sidebar.height);
        let row = field(ctdesign::TEXT_FIELD.height);
        let style: SidebarStyle = window.run_in(|| resolve(&Theme::tengen()));
        assert_eq!(row.min_y() - pinned.max_y(), style.search_gap);
        let rows_fade_at_its_foot = window.find(|node, _| {
            let area = node.layout().area;
            (area.min_y() == pinned.max_y() - SIDEBAR_SEARCH_EDGE.ramp
                && area.max_y() == size.height)
                .then_some(())
        });
        assert!(rows_fade_at_its_foot.is_some());
    }

    #[test]
    fn rows_behind_a_pinned_search_field_fade_beside_it_and_blur_through_it() {
        let searchable = || {
            let query = use_state(String::new);
            let row = rect().width(Size::fill()).height(Size::px(900.0));
            Sidebar::new()
                .searchable(SearchField::new(query, "").style(|style| SearchFieldStyle {
                    background: StateValue::new(ShapeStyle::Clear),
                    ..style
                }))
                .child(row.background(SkColor::BLUE))
        };
        let size = Size2D::new(240.0, 200.0);
        let (mut window, _) = TestingRunner::new(searchable, size, |_| {}, 1.0);
        window.sync_and_update();
        window.scroll((100.0, 100.0), (0.0, -300.0));
        window.poll_n(Duration::from_millis(5), 80);
        let height = ctdesign::SEARCH_FIELD.sidebar.height;
        let field = window.find(|node, _| {
            let area = node.layout().area;
            (area.height() == height && area.width() > 100.0).then_some(area)
        });
        let field = field.expect("the pinned field");
        let picture = SkImage::from_encoded(window.render()).unwrap();
        let mut surface = raster_n32_premul((240, 200)).unwrap();
        surface.canvas().draw_image(&picture, (0, 0), None);
        let picture = surface.image_snapshot();
        let pixels = picture.peek_pixels().unwrap();
        let (corner, middle) = (SIDEBAR.padding_x as i32, field.center().x as i32);
        // How far a pixel is from the sidebar's own gray, in blue over red.
        let blue = |x: i32, above_foot: f32| {
            let color = pixels.get_color((x, (field.max_y() - above_foot) as i32));
            i32::from(color.b()) - i32::from(color.r())
        };
        assert!(blue(corner, -2.0) > 240);
        assert!((60..200).contains(&blue(corner, SIDEBAR_SEARCH_EDGE.ramp / 2.0)));
        assert!(blue(corner, SIDEBAR_SEARCH_EDGE.ramp + 2.0) < 10);
        assert!((20..200).contains(&blue(middle, 3.0)));
        assert!(blue(middle, 3.0) > blue(middle, height - 3.0));
    }

    #[test]
    fn a_tile_symbol_lies_a_whole_pixel_in_from_each_edge_at_every_scale() {
        for scale in [1.0, 1.25, 1.5, 2.0] {
            for size in [20.0, 20.0 * 11.0 / 13.0, 20.0 * 15.0 / 13.0] {
                let (side, symbol) = whole_pixels(size, size * 0.8, scale);
                let inset = (side - symbol) * scale / 2.0;
                assert!((side * scale).fract().abs() < 1e-3, "{scale} {size}");
                assert!((inset - inset.round()).abs() < 1e-3, "{scale} {size}");
            }
        }
    }
}

#[cfg(test)]
mod row_tests {
    use freya_testing::TestingRunner;
    use torin::prelude::Size2D;

    use super::*;

    thread_local! {
        static CHOSEN: Cell<&'static str> = const { Cell::new("") };
        static DRAWN: Cell<usize> = const { Cell::new(0) };
        static FOLDED: Cell<bool> = const { Cell::new(false) };
        static DISABLED: Cell<bool> = const { Cell::new(false) };
    }

    #[derive(PartialEq)]
    struct Stop;

    impl Component for Stop {
        fn render(&self) -> impl IntoElement {
            use_interaction()
                .attach(rect(), true)
                .a11y_alt("Stop")
                .width(Size::px(40.0))
                .height(Size::px(20.0))
        }
    }

    // Two sections of two rows, with two stops of the keyboard after them.
    fn window() -> TestingRunner {
        let app = || {
            let selection = use_state(|| "Fotos");
            CHOSEN.set(*selection.read());
            let open = use_state(|| !FOLDED.get());
            let row = |name: &'static str| {
                SidebarItem::new(name).tag(selection, name).title(move || {
                    DRAWN.set(DRAWN.get() + 1);
                    label().text(name)
                })
            };
            let sidebar = Sidebar::new()
                .child(
                    SidebarSection::new("Places")
                        .child(row("Fotos"))
                        .child(row("Notas")),
                )
                .child(
                    SidebarSection::new("Tags")
                        .is_expanded(open)
                        .child(row("Rojo"))
                        .child(row("Azul")),
                );
            rect()
                .expanded()
                .direction(Direction::Horizontal)
                .child(rect().width(Size::px(200.0)).child(sidebar))
                .child(Stop)
                .child(Stop)
                .disabled(DISABLED.get())
        };
        let (mut window, ()) = TestingRunner::new(app, Size2D::new(400.0, 400.0), |_| {}, 1.0);
        settle(&mut window);
        window
    }

    fn settle(window: &mut TestingRunner) {
        for _ in 0..4 {
            window.sync_and_update();
        }
    }

    fn press(window: &mut TestingRunner, key: NamedKey) {
        window.press_key(Key::Named(key));
        settle(window);
    }

    fn click(window: &mut TestingRunner, name: &str) {
        let at = window
            .find(|node, element| {
                (element.accessibility().builder.label() == Some(name))
                    .then(|| node.layout().area.center())
            })
            .expect("the row");
        window.click_cursor((f64::from(at.x), f64::from(at.y)));
        settle(window);
    }

    #[test]
    fn arrows_home_and_end_select_another_row_across_the_sections() {
        let mut window = window();
        click(&mut window, "Notas");
        assert_eq!(CHOSEN.get(), "Notas");
        for (key, chosen) in [
            (NamedKey::ArrowDown, "Rojo"),
            (NamedKey::ArrowUp, "Notas"),
            (NamedKey::End, "Azul"),
            (NamedKey::ArrowDown, "Azul"),
            (NamedKey::Home, "Fotos"),
            (NamedKey::ArrowUp, "Fotos"),
        ] {
            press(&mut window, key);
            assert_eq!(CHOSEN.get(), chosen, "{key:?}");
        }
    }

    #[test]
    fn a_folded_sections_rows_take_no_key() {
        FOLDED.set(true);
        let mut window = window();
        click(&mut window, "Fotos");
        press(&mut window, NamedKey::End);
        assert_eq!(CHOSEN.get(), "Notas");
    }

    #[test]
    fn a_disabled_sidebar_keeps_its_selection() {
        DISABLED.set(true);
        let mut window = window();
        click(&mut window, "Notas");
        assert_eq!(CHOSEN.get(), "Fotos");
    }

    #[test]
    fn the_focus_moving_outside_the_sidebar_draws_no_row_again() {
        let mut window = window();
        let stops = window.find_many(|node, element| {
            (element.accessibility().builder.label() == Some("Stop"))
                .then(|| node.layout().area.center())
        });
        let mut drawn = |at: usize| {
            DRAWN.set(0);
            window.click_cursor((f64::from(stops[at].x), f64::from(stops[at].y)));
            settle(&mut window);
            DRAWN.get()
        };
        drawn(0);
        assert_eq!((drawn(1), drawn(0)), (0, 0));
    }
}
