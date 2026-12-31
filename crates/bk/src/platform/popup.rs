use freya_core::integration::AppComponent;
use freya_core::prelude::State;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Instant,
};

use super::{ObjectId, calloop::ping::Ping, window_style::PopoverShape};
use crate::styles::{PopupRoot, current_theme};
use ctdesign::PopoverMetrics;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct PopupId(u64);

impl PopupId {
    fn next(counter: &Rc<Cell<u64>>) -> Self {
        let id = counter.get();
        counter.set(id + 1);
        Self(id)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PopupAnchor {
    #[default]
    TopLeft,
    Top,
    TopRight,
    Left,
    Right,
    BottomLeft,
    Bottom,
    BottomRight,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PopupGravity {
    #[default]
    TopLeft,
    Top,
    TopRight,
    Left,
    Right,
    BottomLeft,
    Bottom,
    BottomRight,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PopupConstraintAdjustment {
    pub flip_x: bool,
    pub flip_y: bool,
    pub slide_x: bool,
    pub slide_y: bool,
    pub resize_y: bool,
}

#[derive(Clone)]
pub struct PopupSpec {
    pub anchor_rect: (i32, i32, u32, u32),
    pub anchor: PopupAnchor,
    pub gravity: PopupGravity,
    pub offset: (i32, i32),
    pub size: (u32, u32),
    pub constraint_adjustment: PopupConstraintAdjustment,
    pub grab: bool,
    /// Draws on AppKit's sheet material with a sheet's corners on macOS; elsewhere the content paints its surface.
    pub sheet: bool,
    /// Draws on the menu material with Control Center's corner, under content that paints Control Center's tint.
    pub control_center: bool,
    /// Draws on the popover material with `CORNER_SEARCH_SUGGESTIONS`, without a grab, as the list under an empty search field.
    pub search_suggestions: bool,
    pub on_dismissed: Option<Rc<dyn Fn()>>,
    /// Turns the material clockwise by these degrees about its centre, on Linux: `size` stays the material's, the
    /// surface grows around it to hold the turned shape, and the content draws itself turned at the surface's centre.
    pub turn: f32,
}

impl Default for PopupSpec {
    fn default() -> Self {
        Self {
            anchor_rect: (0, 0, 0, 0),
            anchor: PopupAnchor::default(),
            gravity: PopupGravity::default(),
            offset: (0, 0),
            size: (100, 100),
            constraint_adjustment: PopupConstraintAdjustment::default(),
            grab: false,
            sheet: false,
            control_center: false,
            search_suggestions: false,
            on_dismissed: None,
            turn: 0.0,
        }
    }
}

#[derive(Clone)]
pub struct Popups {
    pub(crate) queue: Rc<RefCell<Vec<PopupCommand>>>,
    pub(crate) ping: Ping,
    pub(crate) next_id: Rc<Cell<u64>>,
    pub(crate) last_serial: Rc<Cell<u32>>,
    pub(crate) owner: ObjectId,
    pub(crate) current: Option<PopupId>,
    // The popup's top left in its parent, as the system placed it.
    pub(crate) placed: Rc<Cell<(i32, i32)>>,
    pub(crate) scroll_shift: Rc<Cell<f32>>,
    pub(crate) glass_luma: State<Option<f32>>,
}

impl Popups {
    pub fn get() -> Self {
        freya_core::prelude::consume_root_context()
    }

    pub fn open(&self, spec: PopupSpec, content: AppComponent) -> PopupId {
        let surface = PopupSurface::of(&spec, None);
        self.push_open(spec, content, None, surface)
    }

    /// A capsule on the menu material with no arrow, as the names and icon backings of a Dock stack's fan.
    pub fn open_capsule(&self, spec: PopupSpec, content: AppComponent) -> PopupId {
        self.push_open(spec, content, None, PopupSurface::Capsule)
    }

    /// A menu's surface with `CORNER_MENU_BAR_EXTRA`, as the window of a status item of the menu bar.
    pub fn open_menu_bar_extra(&self, spec: PopupSpec, content: AppComponent) -> PopupId {
        self.push_open(spec, content, None, PopupSurface::MenuBarExtra)
    }

    /// The compositor draws the arrow in a band of `spec.size` along the edge that faces the
    /// anchor rectangle; `content` leaves that band empty.
    pub fn open_popover(
        &self,
        spec: PopupSpec,
        content: AppComponent,
        shape: PopoverShape,
        metrics: PopoverMetrics,
    ) -> PopupId {
        let popover = PopoverStyle { shape, metrics };
        let surface = PopupSurface::of(&spec, Some(popover));
        self.push_open(spec, content, Some(popover), surface)
    }

    pub(crate) fn open_alert(&self, spec: PopupSpec, content: AppComponent) -> PopupId {
        self.push_open(spec, content, None, PopupSurface::Alert)
    }

    fn push_open(
        &self,
        spec: PopupSpec,
        content: AppComponent,
        popover: Option<PopoverStyle>,
        surface: PopupSurface,
    ) -> PopupId {
        let id = PopupId::next(&self.next_id);
        let root = self.current.is_none();
        if let Some(open) = GRABBED.with(|grabbed| superseded(grabbed, id, spec.grab && root)) {
            self.queue.borrow_mut().push(PopupCommand::Close {
                id: open,
                close: PopupClose::Instant,
            });
        }
        let content = AppComponent::new(PopupRoot {
            theme: current_theme(),
            content,
        });
        self.queue.borrow_mut().push(PopupCommand::Open {
            owner: self.owner.clone(),
            parent: self.current,
            id,
            spec,
            content,
            serial: self.last_serial.get(),
            popover,
            surface,
        });
        self.ping.ping();
        id
    }

    pub fn close(&self, id: PopupId) {
        let close = match CHOOSING.with(Cell::get) {
            true => PopupClose::Chosen,
            false => PopupClose::Dismissed,
        };
        self.queue
            .borrow_mut()
            .push(PopupCommand::Close { id, close });
        self.ping.ping();
    }

    pub(crate) fn blink_until(until: Instant) {
        BLINKING_UNTIL.with(|blinking| blinking.set(Some(until)));
    }

    pub(crate) fn chosen(dismiss: impl FnOnce()) {
        CHOOSING.with(|choosing| choosing.set(true));
        dismiss();
        CHOOSING.with(|choosing| choosing.set(false));
    }

    pub fn reposition(&self, id: PopupId, spec: PopupSpec) {
        self.queue
            .borrow_mut()
            .push(PopupCommand::Reposition { id, spec });
        self.ping.ping();
    }
}

thread_local! {
    // The app's open top-level grabbing popup (a context or pop-up menu); the kit's windows share one thread.
    static GRABBED: Cell<Option<PopupId>> = const { Cell::new(None) };
    static CHOOSING: Cell<bool> = const { Cell::new(false) };
    static BLINKING_UNTIL: Cell<Option<Instant>> = const { Cell::new(None) };
}

pub(crate) fn blinking() -> bool {
    BLINKING_UNTIL
        .with(Cell::get)
        .is_some_and(|until| Instant::now() < until)
}

// One grabbing menu at a time, as macOS and xdg-shell keep it: a new top-level one closes the one
// open, so a right click elsewhere moves the menu instead of stacking another. Child popups (submenus)
// leave it.
fn superseded(
    grabbed: &Cell<Option<PopupId>>,
    id: PopupId,
    grabbing_root: bool,
) -> Option<PopupId> {
    grabbing_root.then(|| grabbed.replace(Some(id))).flatten()
}

#[derive(Clone)]
pub struct PopupHandle {
    pub(super) id: PopupId,
    pub(super) popups: Popups,
}

impl PopupHandle {
    pub fn get() -> Self {
        freya_core::prelude::consume_root_context()
    }

    pub fn id(&self) -> PopupId {
        self.id
    }

    pub fn opens_left(&self) -> bool {
        self.popups.placed.get().0 < 0
    }

    /// The popup's top left in its parent's window, after the system kept it on screen.
    pub fn placed(&self) -> (i32, i32) {
        self.popups.placed.get()
    }

    pub fn scroll_shift(&self) -> f32 {
        self.popups.scroll_shift.get()
    }

    pub fn set_scroll_shift(&self, shift: f32) {
        self.popups.scroll_shift.set(shift);
    }

    pub fn close(&self) {
        self.popups.close(self.id);
    }

    pub fn reposition(&self, spec: PopupSpec) {
        self.popups.reposition(self.id, spec);
    }

    /// Draws Liquid Glass under each rect, in the popup's coordinates, rounded at its own corner radius, in place
    /// of the popup's material; an empty list brings the material back. Linux only: macOS keeps the material.
    pub fn glass_effect(&self, shapes: Vec<GlassShape>) {
        self.popups.queue.borrow_mut().push(PopupCommand::Glass {
            id: self.id,
            shapes,
        });
        self.popups.ping.ping();
    }

    /// Takes pointer input only inside these rects, in the popup's coordinates; an empty list takes it over the whole panel.
    /// Linux only: macOS keeps the whole popup.
    pub fn content_shape(&self, rects: Vec<(i32, i32, i32, i32)>) {
        self.popups
            .queue
            .borrow_mut()
            .push(PopupCommand::ContentShape { id: self.id, rects });
        self.popups.ping.ping();
    }

    pub fn open_child(&self, spec: PopupSpec, content: AppComponent) -> PopupId {
        self.popups.open(spec, content)
    }
}

/// A rect of glass in a popup's coordinates: x, y, width and height, its corner radius and, when it is cut by
/// the edge of a scroll view, the part of it that shows, and whether its glass is clear or regular.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlassShape {
    pub rect: (i32, i32, i32, i32),
    pub radius: u32,
    pub clip: Option<(i32, i32, i32, i32)>,
    pub clear: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PopoverStyle {
    pub(crate) shape: PopoverShape,
    pub(crate) metrics: PopoverMetrics,
}

pub(crate) enum PopupCommand {
    Open {
        owner: ObjectId,
        parent: Option<PopupId>,
        id: PopupId,
        spec: PopupSpec,
        content: AppComponent,
        #[allow(dead_code, reason = "a Wayland grab serial; macOS ignores it")]
        serial: u32,
        popover: Option<PopoverStyle>,
        surface: PopupSurface,
    },
    Reposition {
        id: PopupId,
        spec: PopupSpec,
    },
    #[allow(
        dead_code,
        reason = "the compositor's glass behind a Wayland popup; macOS ignores it"
    )]
    Glass {
        id: PopupId,
        shapes: Vec<GlassShape>,
    },
    #[allow(dead_code, reason = "a Wayland popup's input region; macOS ignores it")]
    ContentShape {
        id: PopupId,
        rects: Vec<(i32, i32, i32, i32)>,
    },
    Close {
        id: PopupId,
        close: PopupClose,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PopupClose {
    Instant,
    Dismissed,
    Chosen,
}

pub(crate) fn close_fade(kind: PopupSurface, close: PopupClose) -> Option<(u32, [f32; 4])> {
    match (kind, close) {
        (
            PopupSurface::Menu | PopupSurface::MenuBarExtra | PopupSurface::PointingMenu(_),
            PopupClose::Dismissed,
        ) => Some((
            ctdesign::GLASS_MENU_CLOSE_MS,
            ctdesign::GLASS_MENU_CLOSE_CURVE,
        )),
        (
            PopupSurface::Menu | PopupSurface::MenuBarExtra | PopupSurface::PointingMenu(_),
            PopupClose::Chosen,
        ) => Some((
            ctdesign::GLASS_MENU_CHOICE_CLOSE_MS,
            ctdesign::GLASS_MENU_CHOICE_CLOSE_CURVE,
        )),
        _ => None,
    }
}

// A popup whose close is queued is not pumped again: the owner that queued it may have dropped the states its content reads.
pub(crate) fn closing(queue: &RefCell<Vec<PopupCommand>>, id: PopupId) -> bool {
    queue
        .borrow()
        .iter()
        .any(|command| matches!(command, PopupCommand::Close { id: closed, .. } if *closed == id))
}

pub(crate) fn anchor_rect(area: torin::prelude::Area) -> (i32, i32, u32, u32) {
    (
        area.origin.x.round() as i32,
        area.origin.y.round() as i32,
        area.size.width.round() as u32,
        area.size.height.round() as u32,
    )
}

/// The surface a popup sits on: a sheet's, an alert's (over a surface that is no window), a popover's, Control Center's, a tooltip's (a popup with no grab), a menu's,
/// a menu bar extra's (a menu with its window's corner), a Dock menu's (a menu with a tail) or a Dock label's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum PopupSurface {
    Sheet,
    Alert,
    Popover,
    ControlCenter,
    Tooltip,
    SearchSuggestions,
    Menu,
    MenuBarExtra,
    PointingMenu(f32),
    Label(f32),
    Capsule,
}

impl PopupSurface {
    pub(crate) fn of(spec: &PopupSpec, popover: Option<PopoverStyle>) -> Self {
        match popover {
            Some(PopoverStyle {
                shape: PopoverShape::Popover,
                ..
            }) => Self::Popover,
            Some(PopoverStyle {
                shape: PopoverShape::Menu,
                metrics,
            }) => Self::PointingMenu(metrics.radius),
            Some(PopoverStyle {
                shape: PopoverShape::Label,
                metrics,
            }) => Self::Label(metrics.radius),
            None if spec.sheet => Self::Sheet,
            None if spec.control_center => Self::ControlCenter,
            None if spec.search_suggestions => Self::SearchSuggestions,
            None if !spec.grab => Self::Tooltip,
            None => Self::Menu,
        }
    }

    /// Whether a screen reader finds the popup's tree: a tooltip and a Dock label repeat what the control they name says.
    pub(crate) fn speaks(self) -> bool {
        !matches!(self, Self::Tooltip | Self::Label(_))
    }

    pub(crate) fn corner(self) -> f32 {
        match self {
            Self::Sheet => ctdesign::CORNER_SHEET.fitted,
            Self::Alert => ctdesign::CORNER_ALERT.fitted,
            Self::Popover => ctdesign::POPOVER.radius,
            Self::ControlCenter => ctdesign::CORNER_CONTROL_CENTER.fitted,
            Self::Tooltip => ctdesign::CORNER_TOOLTIP.fitted,
            Self::SearchSuggestions => ctdesign::CORNER_SEARCH_SUGGESTIONS.fitted,
            Self::Menu => ctdesign::CORNER_MENU.fitted,
            Self::MenuBarExtra => ctdesign::CORNER_MENU_BAR_EXTRA.fitted,
            Self::PointingMenu(radius) | Self::Label(radius) => radius,
            // The compositor and Freya fit a corner to half the shorter side, which makes a capsule.
            Self::Capsule => f32::from(u16::MAX),
        }
    }
}

/// Whether the system draws each popup's surface: AppKit on macOS, Malaysia on Linux (it frames the popups of
/// clients of `limitless_window_style_v1` version 2 or later). Elsewhere the kit draws it ([`PopupFrame`]).
#[derive(Clone, Copy)]
pub(crate) struct SystemPopupFrames(pub(crate) bool);

impl SystemPopupFrames {
    pub(crate) fn get() -> bool {
        freya_core::prelude::try_consume_root_context::<Self>().is_none_or(|frames| frames.0)
    }
}

/// Whether the system draws a material under each popup, so the kit leaves the panel's fill out: AppKit on macOS,
/// Malaysia on Linux when it frames the popups or offers `limitless_effects_v1`.
#[derive(Clone, Copy)]
pub(crate) struct PopupMaterials(pub(crate) bool);

impl PopupMaterials {
    pub(crate) fn get() -> bool {
        freya_core::prelude::try_consume_root_context::<Self>().is_none_or(|materials| materials.0)
    }
}

/// The surface the kit draws under a popup the system does not frame: a corner, the frame lines and the shadow of a
/// window that is not main, which is what AppKit gives a popup panel. A sheet paints its own panel and shadow.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PopupFrame(pub(crate) PopupSurface);

impl PopupFrame {
    pub(crate) fn new(system_frames: bool, surface: PopupSurface) -> Option<Self> {
        (!system_frames).then_some(Self(surface))
    }

    /// The clear band around the surface, in logical pixels, that holds its shadow in either scheme.
    pub(crate) fn margin(self) -> u32 {
        let reach = match self.0 {
            PopupSurface::Sheet => [ctdesign::SHADOW, ctdesign::SHADOW_DARK]
                .into_iter()
                .flat_map(|shadow| [shadow.ambient, shadow.contact])
                .map(|layer| shadow_reach(layer.blur as f32, layer.y_offset as f32, 0.0))
                .max(),
            _ => [ctdesign::WINDOW_SHADOW_LIGHT, ctdesign::WINDOW_SHADOW_DARK]
                .into_iter()
                .map(|shadow| {
                    let box_shadow = shadow.inactive;
                    shadow_reach(
                        2.0 * box_shadow.sigma,
                        box_shadow.y_offset,
                        ctdesign::WINDOW_SHADOW_SPREAD,
                    )
                })
                .max(),
        };
        reach.unwrap_or_default()
    }
}

// Freya blurs a shadow with σ = blur / 2, and a Gaussian has faded out 3σ past the box it blurs.
fn shadow_reach(blur: f32, y_offset: f32, spread: f32) -> u32 {
    (1.5 * blur + y_offset.abs() + spread).ceil() as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_popup_margin_holds_its_whole_shadow() {
        // WINDOW_SHADOW_DARK.inactive: σ 7.75, 7 down, grown by WINDOW_SHADOW_SPREAD 0.5.
        assert_eq!(PopupFrame(PopupSurface::Menu).margin(), 31);
        // SHADOW_DARK's ambient layer: blur 56, 22 down.
        assert_eq!(PopupFrame(PopupSurface::Sheet).margin(), 106);
    }

    #[test]
    fn a_second_menu_closes_the_first_and_a_submenu_closes_none() {
        let grabbed = Cell::new(None);
        let (first, second, submenu) = (PopupId(1), PopupId(2), PopupId(3));
        assert_eq!(superseded(&grabbed, first, true), None);
        // Two successive opens leave one menu: the second closes the first.
        assert_eq!(superseded(&grabbed, second, true), Some(first));
        assert_eq!(superseded(&grabbed, submenu, false), None);
        assert_eq!(grabbed.get(), Some(second));
    }
}
