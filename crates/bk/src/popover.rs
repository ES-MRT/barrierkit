use std::cell::{Cell, RefCell};
use std::rc::Rc;

use ctdesign::POPOVER;
use freya_core::integration::AppComponent;
use freya_core::prelude::*;
use torin::prelude::{Area, Gaps};

use crate::environment::Inherited;
use crate::platform::{
    PopoverShape, PopupAnchor, PopupConstraintAdjustment, PopupGravity, PopupHandle, PopupId,
    PopupSpec, Popups,
};
use crate::styles::{Edge, LayoutDirection};
use crate::theme::color;

pub struct Popover {
    size: (f32, f32),
    arrow_edge: Edge,
    content: Rc<dyn Fn() -> Element>,
    on_dismissed: Option<Rc<dyn Fn()>>,
}

impl Popover {
    pub fn new(size: (f32, f32), content: impl Fn() -> Element + 'static) -> Self {
        Self {
            size,
            arrow_edge: Edge::Bottom,
            content: Rc::new(content),
            on_dismissed: None,
        }
    }

    /// The edge of the anchor its arrow points at; the popover opens on that side, or on the opposite one without room.
    pub fn arrow_edge(mut self, edge: Edge) -> Self {
        self.arrow_edge = edge;
        self
    }

    pub fn on_dismissed(mut self, callback: impl Fn() + 'static) -> Self {
        self.on_dismissed = Some(Rc::new(callback));
        self
    }

    pub fn show(self, anchor: Area) -> PopupId {
        let size = self.size;
        let native = try_consume_root_context::<crate::platform::backdrop::NativePopovers>()
            .is_some_and(|popovers| popovers.0);
        // Only a system that frames popups draws the arrow in the band; elsewhere the kit draws a plain card.
        let arrow = if native || !crate::platform::SystemPopupFrames::get() {
            0.0
        } else {
            POPOVER.arrow_height
        };
        let side = Side::of(self.arrow_edge, crate::layout::ambient());
        let gap = (POPOVER.gap - arrow).round() as i32;
        let (anchor_point, gravity, offset) = side.placement(gap);
        let vertical = matches!(side, Side::Top | Side::Bottom);
        let (width, height) = if vertical {
            (size.0, size.1 + arrow)
        } else {
            (size.0 + arrow, size.1)
        };
        let spec = PopupSpec {
            anchor_rect: crate::platform::anchor_rect(anchor),
            anchor: anchor_point,
            gravity,
            offset,
            size: (width.ceil() as u32, height.ceil() as u32),
            // As NSPopover: on the opposite side when there is no room on this one, else slid onto the screen.
            constraint_adjustment: PopupConstraintAdjustment {
                flip_x: !vertical,
                flip_y: vertical,
                slide_x: true,
                slide_y: true,
                ..PopupConstraintAdjustment::default()
            },
            grab: true,
            on_dismissed: self.on_dismissed,
            ..PopupSpec::default()
        };
        Popups::get().open_popover(
            spec,
            AppComponent::new(PopoverBody {
                content: self.content,
                inherited: Inherited::current(),
                native,
                arrow_band: side.arrow_band(arrow),
            }),
            PopoverShape::Popover,
            POPOVER,
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Side {
    Top,
    Bottom,
    Left,
    Right,
}

impl Side {
    fn of(edge: Edge, direction: LayoutDirection) -> Self {
        match (edge, direction) {
            (Edge::Top, _) => Self::Top,
            (Edge::Bottom, _) => Self::Bottom,
            (Edge::Leading, LayoutDirection::LeftToRight)
            | (Edge::Trailing, LayoutDirection::RightToLeft) => Self::Left,
            _ => Self::Right,
        }
    }

    fn placement(self, gap: i32) -> (PopupAnchor, PopupGravity, (i32, i32)) {
        match self {
            Self::Top => (PopupAnchor::Top, PopupGravity::Top, (0, -gap)),
            Self::Bottom => (PopupAnchor::Bottom, PopupGravity::Bottom, (0, gap)),
            Self::Left => (PopupAnchor::Left, PopupGravity::Left, (-gap, 0)),
            Self::Right => (PopupAnchor::Right, PopupGravity::Right, (gap, 0)),
        }
    }

    // The band of the popup along the edge that faces the anchor, where the compositor draws the arrow.
    fn arrow_band(self, arrow: f32) -> Gaps {
        match self {
            Self::Top => Gaps::new(0.0, 0.0, arrow, 0.0),
            Self::Bottom => Gaps::new(arrow, 0.0, 0.0, 0.0),
            Self::Left => Gaps::new(0.0, arrow, 0.0, 0.0),
            Self::Right => Gaps::new(0.0, 0.0, 0.0, arrow),
        }
    }
}

pub(crate) fn use_popover<E: EventHandlersExt + LayoutExt>(
    element: E,
    is_presented: State<bool>,
    size: (f32, f32),
    content: impl Fn() -> Element + 'static,
) -> E {
    let mut anchor = use_state(Area::default);
    let area = *anchor.read();
    let presented = *is_presented.read();
    let content: Rc<dyn Fn() -> Element> = Rc::new(content);
    let mut latest = use_state(|| content.clone());
    if presented {
        latest.set(content.clone());
    }
    let shown = use_hook(|| Rc::new(Cell::new(None::<PopupId>)));
    let popups: Option<Popups> = try_consume_root_context();
    let (owned_popups, owned_shown) = (popups.clone(), shown.clone());
    use_drop(move || {
        if let (Some(popups), Some(id)) = (owned_popups, owned_shown.get()) {
            popups.close(id);
        }
    });
    if let Some(popups) = popups {
        match (presented && area.size.width > 0.0, shown.get()) {
            (true, None) => {
                let opened = Rc::new(Cell::new(None));
                let dismissed = {
                    let (shown, opened) = (shown.clone(), opened.clone());
                    move || {
                        if shown.get() == opened.get() {
                            shown.set(None);
                            let mut presented = is_presented;
                            if let Some(mut presented) = presented.try_write() {
                                *presented = false;
                            }
                        }
                    }
                };
                // The popover draws again with this view, and keeps what it shows if it outlives it while it fades.
                let shown_content = RefCell::new(content);
                let content = move || {
                    if let Some(latest) = latest.try_read() {
                        shown_content.replace(latest.clone());
                    }
                    let content = shown_content.borrow().clone();
                    content()
                };
                let id = Popover::new(size, content)
                    .on_dismissed(dismissed)
                    .show(area);
                opened.set(Some(id));
                shown.set(Some(id));
            }
            (false, Some(id)) => {
                shown.set(None);
                popups.close(id);
            }
            _ => {}
        }
    }
    element.on_sized(move |event: Event<SizedEventData>| anchor.set_if_modified(event.area))
}

struct PopoverBody {
    content: Rc<dyn Fn() -> Element>,
    inherited: Option<Inherited>,
    native: bool,
    arrow_band: Gaps,
}

struct PopoverContent(Rc<dyn Fn() -> Element>);

impl PartialEq for PopoverContent {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl Component for PopoverContent {
    fn render(&self) -> impl IntoElement {
        (self.0)()
    }
}

impl App for PopoverBody {
    fn render(&self) -> impl IntoElement {
        let content = PopoverContent(self.content.clone()).into_element();
        let content = match &self.inherited {
            Some(inherited) => inherited.around(content),
            None => content,
        };
        let handle: Option<PopupHandle> = try_consume_root_context();
        rect()
            .expanded()
            .maybe(!self.native, |body| {
                body.background(color(
                    crate::theme::over_glass(crate::styles::popover_style()).bg,
                ))
                .padding(self.arrow_band)
            })
            .on_global_key_down(move |event: Event<KeyboardEventData>| {
                if event.key == Key::Named(NamedKey::Escape)
                    && let Some(handle) = &handle
                {
                    handle.close();
                }
            })
            .child(content)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_popover_opens_on_the_side_its_arrow_edge_names_and_leading_follows_the_text_direction() {
        let (left, right) = (LayoutDirection::LeftToRight, LayoutDirection::RightToLeft);
        assert_eq!(Side::of(Edge::Leading, left), Side::Left);
        assert_eq!(Side::of(Edge::Leading, right), Side::Right);
        assert_eq!(Side::of(Edge::Trailing, right), Side::Left);
        for (edge, placement, band) in [
            (
                Edge::Top,
                (PopupAnchor::Top, PopupGravity::Top, (0, -6)),
                Gaps::new(0.0, 0.0, 12.0, 0.0),
            ),
            (
                Edge::Bottom,
                (PopupAnchor::Bottom, PopupGravity::Bottom, (0, 6)),
                Gaps::new(12.0, 0.0, 0.0, 0.0),
            ),
            (
                Edge::Leading,
                (PopupAnchor::Left, PopupGravity::Left, (-6, 0)),
                Gaps::new(0.0, 12.0, 0.0, 0.0),
            ),
            (
                Edge::Trailing,
                (PopupAnchor::Right, PopupGravity::Right, (6, 0)),
                Gaps::new(0.0, 0.0, 0.0, 12.0),
            ),
        ] {
            let side = Side::of(edge, left);
            assert_eq!(side.placement(6), placement, "{edge:?}");
            assert_eq!(side.arrow_band(12.0), band, "{edge:?}");
        }
    }
}
