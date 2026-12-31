use ctdesign::{DRAG, PATH_CONTROL, Rgba, SYMBOL};
use freya_core::prelude::*;
use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;
use torin::prelude::{Alignment, Area, Direction, Gaps, Size};

use crate::animation::use_animated;
use crate::context_menu::context_menu_with;
use crate::controls::dimmed;
use crate::drag::{DragPayload, use_drag_source};
use crate::elements::{Overrides, forward_overrides};
use crate::environment::use_is_enabled;
use crate::fonts::measure_face;
use crate::menu::MenuItem;
use crate::style::with_font;
use crate::styles::{
    ControlState, Paints, PathControlStyle, Role, ShapeStyle, StateValue, Theme, resolve,
};
use crate::symbol::{Image, Symbol, item_symbol, path_location_arrow, stroked_symbol};
use crate::theme::color;

#[derive(Clone, PartialEq)]
enum ItemIcon {
    Symbol(Symbol),
    Image(Bytes),
}

type ItemMenu = (
    Callback<usize, Vec<MenuItem>>,
    Callback<(usize, String), ()>,
);

#[derive(PartialEq)]
pub struct PathControl {
    label: Cow<'static, str>,
    items: Vec<(ItemIcon, Cow<'static, str>)>,
    on_select: Option<Callback<usize, ()>>,
    primary_action: Option<Callback<usize, ()>>,
    context_menu: Option<ItemMenu>,
    on_drop: Option<DropAction>,
    dragged: Option<Callback<usize, DragPayload>>,
    style: Theme,
    overrides: Overrides,
}

type DropAction = Callback<(usize, Vec<PathBuf>), ()>;

impl PathControl {
    pub fn new(label: impl Into<Cow<'static, str>>) -> Self {
        Self {
            label: label.into(),
            items: Vec::new(),
            on_select: None,
            primary_action: None,
            context_menu: None,
            on_drop: None,
            dragged: None,
            style: Theme::tengen(),
            overrides: Overrides::default(),
        }
    }

    pub fn style(
        mut self,
        restyle: impl Fn(PathControlStyle) -> PathControlStyle + 'static,
    ) -> Self {
        self.style = self.style.style(restyle);
        self
    }

    pub fn item(mut self, icon: Symbol, name: impl Into<Cow<'static, str>>) -> Self {
        self.items.push((ItemIcon::Symbol(icon), name.into()));
        self
    }

    /// An item with its own image (SVG, PNG or JPEG bytes) in its colors, as Finder's file icons.
    pub fn image_item(
        mut self,
        image: impl Into<Bytes>,
        name: impl Into<Cow<'static, str>>,
    ) -> Self {
        self.items
            .push((ItemIcon::Image(image.into()), name.into()));
        self
    }

    pub fn on_select(mut self, callback: impl Into<Callback<usize, ()>>) -> Self {
        self.on_select = Some(callback.into());
        self
    }

    /// Runs on a double click of an item, as `NSPathControl.doubleAction`.
    pub fn primary_action(mut self, action: impl Into<Callback<usize, ()>>) -> Self {
        self.primary_action = Some(action.into());
        self
    }

    /// A secondary click on an item opens the menu built for its index; `on_activate` gets that index and the chosen
    /// item's id, as AppKit's `clickedPathItem`.
    pub fn context_menu(
        mut self,
        menu: impl Fn(usize) -> Vec<MenuItem> + 'static,
        on_activate: impl Into<Callback<(usize, String), ()>>,
    ) -> Self {
        self.context_menu = Some((Callback::new(menu), on_activate.into()));
        self
    }

    /// SwiftUI's `.draggable`: a part drags out what `payload` gives for its index, as Finder drags a folder out of its
    /// path bar.
    pub fn draggable(mut self, payload: impl Fn(usize) -> DragPayload + 'static) -> Self {
        self.dragged = Some(Callback::new(payload));
        self
    }

    /// SwiftUI's `.dropDestination`: files dropped on an item go to `action` with its index; the item under a drag
    /// shows selected, as Finder's path bar takes a drop on a folder.
    pub fn drop_destination(mut self, action: impl Into<DropAction>) -> Self {
        self.on_drop = Some(action.into());
        self
    }
}

forward_overrides!(PathControl);

impl Component for PathControl {
    forward_overrides!();

    fn render(&self) -> impl IntoElement {
        let style: PathControlStyle = resolve(&self.style);
        let mut area = use_state(Area::default);
        let last = self.items.len().saturating_sub(1);
        let fixed = |index: usize| {
            style.lead
                + style.icon_size
                + style.icon_gap
                + if index < last { style.separator } else { 0.0 }
        };
        let names: Vec<f32> = self
            .items
            .iter()
            .map(|(_, name)| measure_face(name, style.font))
            .collect();
        let natural: Vec<f32> = names
            .iter()
            .enumerate()
            .map(|(index, name)| fixed(index) + name + style.gap + style.name_padding)
            .collect();
        let minimum: Vec<f32> = (0..self.items.len()).map(fixed).collect();
        let available = area.read().width();
        let fitted = if available > 0.0 {
            fitted_widths(&natural, &minimum, available)
        } else {
            natural.clone()
        };
        let enabled = use_is_enabled();
        let crumbs = self.items.iter().enumerate().map(|(index, (icon, name))| {
            Crumb {
                index,
                icon: icon.clone(),
                name: name.clone(),
                name_width: names[index],
                natural: natural[index],
                fitted: fitted[index],
                last: index == last,
                on_select: self.on_select.clone().filter(|_| enabled),
                primary_action: self.primary_action.clone().filter(|_| enabled),
                context_menu: self.context_menu.clone().filter(|_| enabled),
                on_drop: self.on_drop.clone().filter(|_| enabled),
                dragged: self.dragged.clone().filter(|_| enabled),
                theme: self.style.clone(),
            }
            .into_element()
        });
        let root = dimmed(
            rect()
                .a11y_role(AccessibilityRole::Navigation)
                .a11y_alt(&*self.label)
                .width(Size::fill())
                .height(Size::px(style.height))
                .overflow(Overflow::Clip)
                .direction(Direction::Horizontal)
                .cross_align(Alignment::Center)
                .on_sized(move |event: Event<SizedEventData>| area.set_if_modified(event.area))
                .children(crumbs),
            style.opacity,
        );
        self.overrides.apply(root)
    }
}

/// Each item's width in `available` points, as Finder fits its path bar: the middle items shrink first, the widest
/// to one common width, none under its `minimum`; then the first item, the last one's parent and the last one.
pub(crate) fn fitted_widths(natural: &[f32], minimum: &[f32], available: f32) -> Vec<f32> {
    let mut widths = natural.to_vec();
    let count = widths.len();
    let mut excess = widths.iter().sum::<f32>() - available;
    if count == 0 || excess <= 0.0 {
        return widths;
    }
    let middle: Vec<usize> = (1..count.saturating_sub(2)).collect();
    excess = level(&mut widths, minimum, &middle, excess);
    let mut order = vec![0, count.saturating_sub(2), count - 1];
    order.dedup();
    for index in order {
        let cut = (widths[index] - minimum[index]).max(0.0).min(excess);
        widths[index] -= cut;
        excess -= cut;
    }
    widths
}

// Lowers the widest of `items` to one common width, none under its minimum, until `excess` is gone; returns the rest.
fn level(widths: &mut [f32], minimum: &[f32], items: &[usize], excess: f32) -> f32 {
    let total: f32 = items.iter().map(|&index| widths[index]).sum();
    let floor: f32 = items
        .iter()
        .map(|&index| widths[index].min(minimum[index]))
        .sum();
    if total - floor <= excess {
        for &index in items {
            widths[index] = widths[index].min(minimum[index]);
        }
        return excess - (total - floor);
    }
    let capped = |cap: f32, index: usize| widths[index].min(cap.max(minimum[index]));
    let target = total - excess;
    let (mut low, mut high) = (
        0.0,
        items.iter().map(|&index| widths[index]).fold(0.0, f32::max),
    );
    for _ in 0..32 {
        let cap = (low + high) / 2.0;
        if items.iter().map(|&index| capped(cap, index)).sum::<f32>() > target {
            high = cap;
        } else {
            low = cap;
        }
    }
    let fitted: Vec<f32> = items.iter().map(|&index| capped(low, index)).collect();
    for (&index, width) in items.iter().zip(fitted) {
        widths[index] = width;
    }
    0.0
}

#[derive(PartialEq)]
struct Crumb {
    index: usize,
    icon: ItemIcon,
    name: Cow<'static, str>,
    name_width: f32,
    natural: f32,
    fitted: f32,
    last: bool,
    on_select: Option<Callback<usize, ()>>,
    primary_action: Option<Callback<usize, ()>>,
    context_menu: Option<ItemMenu>,
    on_drop: Option<DropAction>,
    dragged: Option<Callback<usize, DragPayload>>,
    theme: Theme,
}

impl Component for Crumb {
    fn render(&self) -> impl IntoElement {
        let style: PathControlStyle = resolve(&self.theme);
        let state = ControlState::default();
        let paints = Paints::current(state);
        let mut hovered = use_state(|| false);
        let mut area = use_state(Area::default);
        let mut targeted = use_state(|| false);
        let dropped = use_hook(|| Rc::new(RefCell::new(Vec::<PathBuf>::new())));
        // Each change of the hovered segment counts, so a pending spring knows the drag moved on.
        let springs = use_hook(|| Rc::new(Cell::new(0u64)));
        let timers = crate::platform::use_owned_timers();
        let drag = use_drag_source();
        let cut = self.fitted < self.natural;
        // Under the pointer or a drag a cut item opens to its whole name and pushes the items after it, as Finder's.
        let opened = use_animated(
            f32::from(u8::from(cut && (*hovered.read() || *targeted.read()))),
            style.animation,
        );
        let width = self.fitted + (self.natural - self.fitted) * opened;
        let fixed = style.lead
            + style.icon_size
            + style.icon_gap
            + if self.last { 0.0 } else { style.separator };
        let name_box = (width - fixed).max(0.0);
        let index = self.index;
        let on_select = self.on_select.clone();
        let icon_ink = paints.color(style.icon.resolve(state));
        let chevron_ink = paints.color(style.chevron.resolve(state));
        let label_width = self.name_width.ceil();
        let label_fill = if *targeted.read() {
            paints.fill(&StateValue::new(ShapeStyle::Role(Role::OnSelectedContent)))
        } else if width < self.natural {
            faded(
                paints.color(style.label.resolve(state)),
                label_width,
                name_box - style.gap,
                style.fade,
            )
        } else {
            paints.fill(&style.label)
        };
        let part = match self.dragged.clone() {
            Some(payload) => drag.attach(rect(), move || payload.call(index)),
            None => rect(),
        };
        part.a11y_role(AccessibilityRole::Link)
            .a11y_alt(self.name.clone())
            .width(Size::px(width))
            .height(Size::fill())
            .overflow(Overflow::Clip)
            .padding(Gaps::new(0.0, 0.0, 0.0, style.lead))
            .direction(Direction::Horizontal)
            .cross_align(Alignment::Center)
            .on_pointer_enter(move |_| hovered.set(true))
            .on_pointer_leave(move |_| hovered.set(false))
            .on_sized(move |event: Event<SizedEventData>| area.set_if_modified(event.area))
            .maybe(*targeted.read(), |el| {
                el.corner_radius(style.height / 2.0).background(color(
                    paints.color(&ShapeStyle::Role(Role::SelectedContent)),
                ))
            })
            .map(self.on_drop.clone(), |el, action| {
                let (dropping, left) = (dropped.clone(), dropped);
                let (spring, moved) = (self.primary_action.clone(), springs.clone());
                el.on_global_file_hover(move |event: Event<FileEventData>| {
                    let at = (event.cursor.x as f32, event.cursor.y as f32);
                    let inside = area.peek().contains(at.into());
                    if inside == *targeted.peek() {
                        return;
                    }
                    targeted.set(inside);
                    springs.set(springs.get() + 1);
                    // A segment held under the drag opens, as Finder's path bar springs.
                    if let (true, Some(spring)) = (inside, spring.clone()) {
                        let (hover, springs) = (springs.get(), springs.clone());
                        timers.after(
                            Duration::from_millis(DRAG.spring_delay_ms as u64),
                            move || {
                                if springs.get() == hover {
                                    spring.call(index);
                                }
                            },
                        );
                    }
                })
                .on_file_drop(move |event: Event<FileEventData>| {
                    if *targeted.peek() {
                        dropping
                            .borrow_mut()
                            .extend(event.file_paths.iter().cloned());
                    }
                })
                // Each dropped file comes as its own event; the hover's end after them closes the drop.
                .on_global_file_hover_cancelled(move |_| {
                    moved.set(moved.get() + 1);
                    targeted.set_if_modified(false);
                    let paths = std::mem::take(&mut *left.borrow_mut());
                    if !paths.is_empty() {
                        action.call((index, paths));
                    }
                })
            })
            .maybe(on_select.is_some(), |el| {
                el.on_press(move |_| {
                    if let Some(on_select) = &on_select {
                        on_select.call(index);
                    }
                })
            })
            .map(self.primary_action.clone(), |el, action| {
                el.on_mouse_down(move |event: Event<MouseEventData>| {
                    if EventsCombos::<()>::pressed(event.global_location).is_double() {
                        action.call(index);
                    }
                })
            })
            .map(self.context_menu.clone(), |el, (menu, on_activate)| {
                context_menu_with(
                    el,
                    move || menu.call(index),
                    move |id: String| on_activate.call((index, id)),
                )
            })
            .child(match &self.icon {
                ItemIcon::Symbol(icon) => item_symbol(
                    *icon,
                    style.icon_size,
                    SYMBOL.stroke * style.icon_size / SYMBOL.grid,
                    icon_ink,
                ),
                ItemIcon::Image(image) => Image::data(image.clone())
                    .size(style.icon_size)
                    .into_element(),
            })
            .child(
                rect()
                    .width(Size::px(name_box))
                    .height(Size::fill())
                    .margin(Gaps::new(0.0, 0.0, 0.0, style.icon_gap))
                    .overflow(Overflow::Clip)
                    .main_align(Alignment::Center)
                    .child(
                        with_font(label().text(self.name.clone()), style.font)
                            .width(Size::px(label_width))
                            .max_lines(1)
                            .color(label_fill),
                    ),
            )
            .maybe(!self.last, |el| {
                el.child(
                    rect()
                        .width(Size::px(style.separator))
                        .height(Size::fill())
                        .center()
                        .child(path_location_arrow(chevron_ink).unwrap_or_else(|| {
                            stroked_symbol(
                                Symbol::ChevronRight,
                                style.chevron_size,
                                PATH_CONTROL.chevron_stroke,
                                chevron_ink,
                            )
                            .into_element()
                        })),
                )
            })
    }
}

// The ink itself fades: an overlay needs the bar's color, and Freya may paint it under the text (a layer is a hash
// set). At 90° a gradient's first stop is on the right, as in the scroll view's edge fade.
fn faded(ink: Rgba, label_width: f32, visible: f32, length: f32) -> Fill {
    let at = |x: f32| Rgba {
        a: ink.a * ((visible - x) / length).clamp(0.0, 1.0),
        ..ink
    };
    let from_right = |x: f32| ((label_width - x) / label_width.max(1.0) * 100.0).clamp(0.0, 100.0);
    let solid = (visible - length).max(0.0);
    LinearGradient::new()
        .angle(90.0)
        .stop((color(at(visible)), 0.0))
        .stop((color(at(visible)), from_right(visible)))
        .stop((color(at(solid)), from_right(solid)))
        .stop((color(at(0.0)), 100.0))
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    // Finder's path bar on macOS 27.2 at five window widths (docs/barrierkit/05-controls.md#path-control).
    const NATURAL: [f32; 12] = [
        107.0, 70.0, 54.0, 93.0, 132.0, 262.0, 92.0, 47.0, 192.0, 196.0, 212.0, 105.0,
    ];

    fn fitted(available: f32) -> Vec<f32> {
        let mut minimum = [29.0; 12];
        minimum[11] = 24.0;
        fitted_widths(&NATURAL, &minimum, available)
            .into_iter()
            .map(f32::round)
            .collect()
    }

    #[test]
    fn middle_items_level_first_then_the_first_the_parent_and_the_last() {
        assert_eq!(fitted(2000.0), NATURAL.to_vec());
        assert_eq!(
            fitted(1461.0),
            [
                107.0, 70.0, 54.0, 93.0, 132.0, 183.0, 92.0, 47.0, 183.0, 183.0, 212.0, 105.0
            ]
        );
        assert_eq!(
            fitted(1260.0),
            [
                107.0, 70.0, 54.0, 93.0, 120.0, 120.0, 92.0, 47.0, 120.0, 120.0, 212.0, 105.0
            ]
        );
        assert_eq!(fitted(766.0)[1..10], [38.0; 9]);
        assert_eq!(fitted(662.0)[0], 84.0);
        assert_eq!(fitted(562.0)[10], 167.0);
        assert_eq!(fitted(362.0)[11], 43.0);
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
        static DROPPED: RefCell<Vec<(usize, Vec<PathBuf>)>> = const { RefCell::new(Vec::new()) };
    }

    fn bar() -> impl IntoElement {
        PathControl::new("Path")
            .item(Symbol::Folder, "Disk")
            .item(Symbol::Folder, "Fotos")
            .drop_destination(|dropped: (usize, Vec<PathBuf>)| {
                DROPPED.with(|kept| kept.borrow_mut().push(dropped))
            })
    }

    #[test]
    fn files_dropped_on_a_path_item_reach_its_index_when_the_drag_ends() {
        let (mut window, _) = TestingRunner::new(bar, Size2D::new(600.0, 40.0), |_| {}, 1.0);
        window.sync_and_update();
        // The second item starts where the first one's natural width ends.
        let at = window.run_in(|| {
            let style: PathControlStyle = resolve(&Theme::tengen());
            let first = style.lead
                + style.icon_size
                + style.icon_gap
                + style.separator
                + measure_face("Disk", style.font)
                + style.gap
                + style.name_padding;
            CursorPoint::new(
                f64::from(first + style.lead + style.icon_size / 2.0),
                f64::from(style.height / 2.0),
            )
        });
        for (name, paths) in [
            (FileEventName::FileHover, vec![]),
            (FileEventName::FileDrop, vec![PathBuf::from("/tmp/a.txt")]),
            (FileEventName::FileHoverCancelled, vec![]),
        ] {
            window.send_event(PlatformEvent::File {
                name,
                cursor: at,
                file_paths: paths,
            });
            window.sync_and_update();
        }
        let dropped = DROPPED.with(|kept| kept.borrow().clone());
        assert_eq!(dropped, vec![(1, vec![PathBuf::from("/tmp/a.txt")])]);
    }
}
