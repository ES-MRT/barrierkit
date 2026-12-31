use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use ctdesign::{DRAG, HAIRLINE, Rgba, SUBHEADLINE, SYMBOL, TAB_BAR};
use freya_core::prelude::*;
use torin::prelude::{Alignment, Area, Content, Direction, Gaps, Position, Size};

use crate::animation::use_animated;
use crate::app::{MenuActions, NEW_TAB};
use crate::platform::backdrop::{Declared, GlassLook};
use crate::platform::{ObjectId, WindowControls};
use crate::style::with_font;
use crate::styles::{Animation, ControlState, Paints, Role, ShapeStyle, per_scheme};
use crate::symbol::{ImageScale, Symbol, SymbolWeight, SystemLook, control_symbol};
use crate::theme;

const PLUS_LOOK: SystemLook = SystemLook {
    points: TAB_BAR.plus_glyph,
    weight: SymbolWeight::Regular,
    scale: ImageScale::Medium,
};
const CLOSE_LOOK: SystemLook = SystemLook {
    points: TAB_BAR.close_glyph,
    weight: SymbolWeight::Regular,
    scale: ImageScale::Small,
};

type TabDrop = Callback<(Vec<PathBuf>, bool), ()>;

thread_local! {
    // Each window's handler for a drop on its tab: the tab bar that takes it may be another window's.
    static TAB_DROPS: RefCell<HashMap<ObjectId, TabDrop>> = RefCell::new(HashMap::new());
}

/// Files dropped on this window's tab in a kit-drawn tab bar, with `false`, or on its bar's "+", with `true`: the
/// window moves them into its place or opens them in new tabs, as Finder's tabs take a drop.
pub fn use_tab_drop(callback: impl Into<TabDrop>) {
    let id = WindowControls::get().id();
    TAB_DROPS.with(|drops| drops.borrow_mut().insert(id.clone(), callback.into()));
    use_drop(move || {
        TAB_DROPS.with(|drops| drops.borrow_mut().remove(&id));
    });
}

// Hands `paths` to the window's own handler; false when it has none.
fn deliver(window: &ObjectId, paths: Vec<PathBuf>, new_tab: bool) -> bool {
    let handler = TAB_DROPS.with(|drops| drops.borrow().get(window).cloned());
    handler
        .map(|handler| handler.call((paths, new_tab)))
        .is_some()
}

// A file drag's state over one target: under the drag, and the files dropped since the drag came.
fn use_drop_target() -> (State<Area>, State<bool>, Rc<RefCell<Vec<PathBuf>>>) {
    (
        use_state(Area::default),
        use_state(|| false),
        use_hook(|| Rc::new(RefCell::new(Vec::new()))),
    )
}

/// Finder's window tab bar, drawn by the kit where the system draws none: a track of equal tabs and a "+". The tabs are
/// the windows of the group; the one drawing it is the selected one.
pub(crate) struct TabBar(pub(crate) Vec<WindowControls>);

impl PartialEq for TabBar {
    fn eq(&self, other: &Self) -> bool {
        self.0
            .iter()
            .map(WindowControls::id)
            .eq(other.0.iter().map(WindowControls::id))
    }
}

impl Component for TabBar {
    fn render(&self) -> impl IntoElement {
        let own = WindowControls::get().id();
        let count = self.0.len();
        // A tab just added mounts its bar with one tab fewer, so it grows in at the trailing end, as Finder's does.
        let grows_in = count > 1 && self.0.last().is_some_and(|tab| tab.id() == own);
        let mut grown = use_state(|| !grows_in);
        use_side_effect(move || {
            if !*grown.peek() {
                grown.set(true);
            }
        });
        let target = if *grown.read() { count } else { count - 1 };
        let shown = use_animated(
            target as f32,
            Animation::Spring {
                duration_ms: TAB_BAR.spring_ms,
                bounce: TAB_BAR.spring_bounce,
            },
        )
        .max(1.0);
        let mut track = use_state(|| 0.0f32);
        let inner = (*track.read() - 2.0 * inset()).max(0.0);
        let (width, last_width) = tab_widths(inner, shown, count);
        let actions = use_hook(try_consume_root_context::<MenuActions>);
        let (mut plus_area, mut over_plus, plus_dropped) = use_drop_target();
        let (plus_taken, plus_left) = (plus_dropped.clone(), plus_dropped);
        let plus_owner = WindowControls::get().id();
        let tabs = self.0.iter().enumerate().map(|(index, tab)| {
            let last = index + 1 == count;
            let previous_selected = index > 0 && self.0[index - 1].id() == own;
            Tab {
                selected: tab.id() == own,
                window: tab.clone(),
                width: if last { last_width } else { width },
                divider: index > 0 && tab.id() != own && !previous_selected,
            }
            .into_element()
        });
        rect()
            .width(Size::fill())
            .height(Size::px(TAB_BAR.band))
            .padding(Gaps::new(0.0, TAB_BAR.trailing, 0.0, TAB_BAR.leading))
            .direction(Direction::Horizontal)
            .content(Content::flex())
            .spacing(TAB_BAR.gap)
            .child(
                glass_track(*track.read(), tabs.collect())
                    .a11y_role(AccessibilityRole::TabList)
                    .width(Size::flex(1.0))
                    .on_sized(move |event: Event<SizedEventData>| {
                        track.set_if_modified(event.area.width())
                    }),
            )
            .child(
                glass(
                    rect()
                        .width(Size::px(TAB_BAR.plus))
                        .height(Size::px(TAB_BAR.plus))
                        .corner_radius(TAB_BAR.plus / 2.0),
                    (TAB_BAR.plus, TAB_BAR.plus),
                    [TAB_BAR.plus_light, TAB_BAR.plus_dark],
                    None,
                )
                .center()
                .a11y_role(AccessibilityRole::Button)
                .a11y_alt(crate::i18n::text!("new-tab"))
                .on_press(move |_| {
                    if let Some(actions) = &actions {
                        actions.dispatch(NEW_TAB.id);
                    }
                })
                // A folder dropped on the "+" opens in a new tab, as Finder's.
                .on_sized(move |event: Event<SizedEventData>| plus_area.set_if_modified(event.area))
                .on_global_file_hover(move |event: Event<FileEventData>| {
                    let at = (event.cursor.x as f32, event.cursor.y as f32);
                    over_plus.set_if_modified(plus_area.peek().contains(at.into()));
                })
                .on_file_drop(move |event: Event<FileEventData>| {
                    if *over_plus.peek() {
                        plus_taken
                            .borrow_mut()
                            .extend(event.file_paths.iter().cloned());
                    }
                })
                .on_global_file_hover_cancelled(move |_| {
                    over_plus.set_if_modified(false);
                    let paths = std::mem::take(&mut *plus_left.borrow_mut());
                    if !paths.is_empty() {
                        deliver(&plus_owner, paths, true);
                    }
                })
                .child(symbol(Symbol::Plus, PLUS_LOOK, Role::Label)),
            )
    }
}

/// The capsule the tabs lie on, over its glass once it is laid out at `width`.
pub(crate) fn glass_track(width: f32, tabs: Vec<Element>) -> Rect {
    glass(
        rect()
            .height(Size::px(TAB_BAR.height))
            .corner_radius(TAB_BAR.height / 2.0),
        (width, TAB_BAR.height),
        [TAB_BAR.track_light, TAB_BAR.track_dark],
        Some([TAB_BAR.glass_tint_light, TAB_BAR.glass_tint_dark]),
    )
    .child(
        rect()
            .width(Size::fill())
            .height(Size::fill())
            .padding(inset())
            .direction(Direction::Horizontal)
            .content(Content::flex())
            .children(tabs),
    )
}

/// One tab's pill: the veil of the selected one or of the one under the pointer.
pub(crate) fn pill(width: Size, selected: bool, hovered: bool) -> Rect {
    let veil = match (selected, hovered) {
        (true, _) => Some([TAB_BAR.selected_light, TAB_BAR.selected_dark]),
        (false, true) => Some([TAB_BAR.hover_light, TAB_BAR.hover_dark]),
        (false, false) => None,
    };
    rect()
        .width(width)
        .height(Size::px(TAB_BAR.tab_height))
        .corner_radius(TAB_BAR.tab_height / 2.0)
        .center()
        .map(veil, |tab, [light, dark]| {
            tab.background(theme::color(per_scheme([light, dark, dark])))
        })
}

pub(crate) fn divider() -> Rect {
    let paints = Paints::current(ControlState::default());
    rect()
        .position(
            Position::new_absolute()
                .left(0.0)
                .top((TAB_BAR.tab_height - TAB_BAR.divider_height) / 2.0),
        )
        .width(Size::px(HAIRLINE))
        .height(Size::px(TAB_BAR.divider_height))
        .background(theme::color(
            paints.color(&ShapeStyle::Role(Role::SegmentDivider)),
        ))
}

// AppKit's selected tab title is medium, the others regular.
pub(crate) fn title_look(selected: bool) -> (ctdesign::Font, Role) {
    let (weight, ink) = match selected {
        true => (510, Role::Label),
        false => (SUBHEADLINE.weight, Role::SecondaryLabel),
    };
    let font = ctdesign::Font {
        weight,
        ..SUBHEADLINE
    };
    (font, ink)
}

// Finder's track and "+" are Liquid Glass: AppKit's or the compositor's where it composes glass (limitless on
// Linux), else their tint alone.
fn glass(
    capsule: Rect,
    (width, height): (f32, f32),
    [light, dark]: [Rgba; 2],
    tint: Option<[Rgba; 2]>,
) -> Rect {
    if crate::glass::native_glass() && width > 0.0 {
        // The native glass draws its HAIRLINE rim outside its frame, as `ToolGroup`'s does.
        let size = (width - 2.0 * HAIRLINE, height - 2.0 * HAIRLINE);
        capsule.child(Declared::glass(
            size.1 / 2.0,
            size,
            (HAIRLINE, HAIRLINE),
            GlassLook {
                tint: tint.map(|[light, dark]| per_scheme([light, dark, dark])),
                ..GlassLook::default()
            },
        ))
    } else {
        capsule.background(theme::color(per_scheme([light, dark, dark])))
    }
}

// The width of each tab but the last, and of the last. While a tab grows in at the end, it is never narrower than its
// selected pill is tall, so the pill shows from the bar's first frame, as Finder's.
fn tab_widths(inner: f32, shown: f32, count: usize) -> (f32, f32) {
    let width = inner / shown;
    let last = width.min(inner - width * (count - 1) as f32);
    if count < 2 || shown >= count as f32 || last >= TAB_BAR.tab_height {
        return (width, last);
    }
    let last = TAB_BAR.tab_height.min(inner);
    ((inner - last) / (count - 1) as f32, last)
}

fn inset() -> f32 {
    (TAB_BAR.height - TAB_BAR.tab_height) / 2.0
}

fn symbol(symbol: Symbol, look: SystemLook, ink: Role) -> Element {
    let paints = Paints::current(ControlState::default());
    control_symbol(
        symbol,
        look.points,
        SYMBOL.stroke * look.points / SYMBOL.grid,
        paints.color(&ShapeStyle::Role(ink)),
        look,
    )
}

struct Tab {
    window: WindowControls,
    selected: bool,
    width: f32,
    divider: bool,
}

impl PartialEq for Tab {
    fn eq(&self, other: &Self) -> bool {
        self.window.id() == other.window.id()
            && (self.selected, self.width, self.divider)
                == (other.selected, other.width, other.divider)
    }
}

impl Component for Tab {
    fn render(&self) -> impl IntoElement {
        let mut hovered = use_state(|| false);
        let (mut area, mut dragged_over, dropped) = use_drop_target();
        let hovers = use_hook(|| Rc::new(Cell::new(0u64)));
        let timers = crate::platform::use_owned_timers();
        let paints = Paints::current(ControlState::default());
        let selected = self.selected;
        let title = self.window.shown_title.read().clone();
        let (font, ink) = title_look(selected);
        let (select, close, spring, target) = (
            self.window.clone(),
            self.window.clone(),
            self.window.clone(),
            self.window.clone(),
        );
        let springs = hovers.clone();
        let (taken, left) = (dropped.clone(), dropped);
        let pointed = *hovered.read() || *dragged_over.read();
        pill(Size::px(self.width.max(0.0)), selected, pointed)
            .a11y_role(AccessibilityRole::Tab)
            .a11y_alt(title.clone())
            // No stop of Tab, as AppKit's: the Window menu goes from one tab to another.
            .a11y_builder(move |node| node.set_selected(selected))
            .on_pointer_enter(move |_| hovered.set(true))
            .on_pointer_leave(move |_| hovered.set(false))
            .on_sized(move |event: Event<SizedEventData>| area.set_if_modified(event.area))
            // A drag held over a tab selects it after the spring delay, so the drop lands in its window, as Finder's.
            .on_global_file_hover(move |event: Event<FileEventData>| {
                let at = (event.cursor.x as f32, event.cursor.y as f32);
                let over = area.peek().contains(at.into());
                if over == *dragged_over.peek() {
                    return;
                }
                dragged_over.set(over);
                hovers.set(hovers.get() + 1);
                let (hover, hovers, spring) = (hovers.get(), hovers.clone(), spring.clone());
                if over && !selected {
                    timers.after(
                        Duration::from_millis(DRAG.spring_delay_ms as u64),
                        move || {
                            if hovers.get() == hover {
                                spring.make_key_and_order_front();
                            }
                        },
                    );
                }
            })
            .on_file_drop(move |event: Event<FileEventData>| {
                if *dragged_over.peek() {
                    taken.borrow_mut().extend(event.file_paths.iter().cloned());
                }
            })
            // A drop on a tab goes into that tab's window, which comes to the front, as Finder's.
            .on_global_file_hover_cancelled(move |_| {
                springs.set(springs.get() + 1);
                dragged_over.set_if_modified(false);
                let paths = std::mem::take(&mut *left.borrow_mut());
                if !paths.is_empty() && deliver(&target.id(), paths, false) && !selected {
                    target.make_key_and_order_front();
                }
            })
            .on_press(move |_| {
                if !selected {
                    select.make_key_and_order_front();
                }
            })
            .maybe_child(self.divider.then(divider))
            .maybe_child(hovered.read().then(|| {
                rect()
                    .position(
                        Position::new_absolute()
                            .left(TAB_BAR.close_inset)
                            .top((TAB_BAR.tab_height - TAB_BAR.close) / 2.0),
                    )
                    .width(Size::px(TAB_BAR.close))
                    .height(Size::px(TAB_BAR.close))
                    .center()
                    .a11y_role(AccessibilityRole::Button)
                    .a11y_alt(crate::i18n::text!("close-tab"))
                    .on_press(move |event: Event<PressEventData>| {
                        event.stop_propagation();
                        close.close();
                    })
                    .child(symbol(Symbol::XMark, CLOSE_LOOK, Role::SecondaryLabel))
            }))
            .child(
                with_font(label(), font)
                    .text(title)
                    .color(theme::color(paints.color(&ShapeStyle::Role(ink))))
                    .max_lines(1)
                    .text_overflow(TextOverflow::Ellipsis)
                    .text_align(TextAlign::Center)
                    .width(Size::px(
                        (self.width - 2.0 * TAB_BAR.label_padding_x).max(0.0),
                    )),
            )
            .main_align(Alignment::Center)
    }
}

#[cfg(all(test, feature = "testing"))]
mod tests {
    use std::cell::RefCell;
    use std::path::PathBuf;

    use freya_testing::TestingRunner;
    use torin::prelude::Size2D;

    use super::*;
    use crate::platform::WindowOptions;

    thread_local! {
        static DROPPED: RefCell<Vec<(Vec<PathBuf>, bool)>> = const { RefCell::new(Vec::new()) };
    }

    fn window() -> impl IntoElement {
        use_tab_drop(|dropped: (Vec<PathBuf>, bool)| {
            DROPPED.with(|kept| kept.borrow_mut().push(dropped))
        });
        rect()
    }

    #[test]
    fn a_tab_just_added_has_its_pill_in_the_first_frame_and_all_tabs_fill_the_track() {
        let inner = 600.0;
        // The first frame after "+": the spring still stands at the old count.
        let (others, last) = tab_widths(inner, 4.0, 5);
        assert!(last >= TAB_BAR.tab_height);
        assert!((others * 4.0 + last - inner).abs() < 0.01);
        assert_eq!(tab_widths(inner, 5.0, 5), (120.0, 120.0));
    }

    #[test]
    fn a_tab_says_that_it_is_selected() {
        let (own, timers) = WindowControls::detached(&WindowOptions::new("Own", "own"));
        let tabs = vec![own.clone()];
        let bar = move || TabBar(tabs.clone());
        let (mut runner, ()) = TestingRunner::new(
            bar,
            Size2D::new(600.0, 60.0),
            move |runner| {
                runner.provide_root_context(move || timers);
                runner.provide_root_context(move || own);
            },
            1.0,
        );
        runner.sync_and_update();
        let tabs = runner.find_many(|_, element| {
            let node = &element.accessibility().builder;
            (node.role() == AccessibilityRole::Tab).then(|| node.is_selected())
        });
        assert_eq!(tabs, [Some(true)]);
    }

    #[test]
    fn a_drop_on_a_tab_reaches_the_window_of_that_tab() {
        let (controls, timers) = WindowControls::detached(&WindowOptions::new("Tab", "tab"));
        let id = controls.id();
        let (mut runner, ()) = TestingRunner::new(
            window,
            Size2D::new(100.0, 100.0),
            move |runner| {
                runner.provide_root_context(move || timers);
                runner.provide_root_context(move || controls);
            },
            1.0,
        );
        runner.sync_and_update();
        assert!(deliver(&id, vec![PathBuf::from("/tmp/a.txt")], false));
        assert!(deliver(&id, vec![PathBuf::from("/tmp/Fotos")], true));
        let dropped = DROPPED.with(|kept| kept.borrow().clone());
        assert_eq!(
            dropped,
            vec![
                (vec![PathBuf::from("/tmp/a.txt")], false),
                (vec![PathBuf::from("/tmp/Fotos")], true)
            ]
        );
    }
}
