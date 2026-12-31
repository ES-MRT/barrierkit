use ctdesign::{ControlSize, Rgba, Rgba8};
use freya_core::events::name::EventName;
use freya_core::prelude::*;
use std::borrow::Cow;
use std::path::PathBuf;
use torin::prelude::{Area, Gaps, Position, Size};

use crate::app::Shortcut;
use crate::document::OpenedUrl;
use crate::environment::{DisabledScope, EnvironmentScope, use_is_enabled};
use crate::file_dialog::{ContentType, DefaultDirectory, FileDialog};
use crate::focus::{DefaultFocus, FocusState, Focused};
use crate::gesture::earlier;
use crate::glass_container::{Glass, GlassContainer};
use crate::layout::{Frame, LayoutDirectionScope};
use crate::menu::MenuItem;
use crate::shapes::UNBOUNDED;
use crate::styles::{
    ControlState, ControlStyle, GlassContainerStyle, LayoutDirection, Painted, Paints, ShadowStyle,
    Shape, ShapeStyle, StateValue, StyleScope, Theme,
};
use crate::theme::color;
use crate::transition::{ContentTransition, ContentTransitioned};
use crate::views::feedback::Alert;
use crate::views::split::SplitView;

pub trait ViewModifiers: EventHandlersExt + Sized {
    fn context_menu(
        self,
        items: Vec<MenuItem>,
        on_activate: impl Into<Callback<String, ()>>,
    ) -> Self {
        crate::context_menu::context_menu(self, items, on_activate)
    }

    fn sheet(self, is_presented: State<bool>, content: impl Fn() -> Element) -> Self
    where
        Self: ChildrenExt,
    {
        let presented = *is_presented.read();
        self.maybe_child(presented.then(|| crate::views::feedback::Sheet::new(content())))
    }

    /// SwiftUI's `.inspector(isPresented:content:)` on a view without a sidebar: a `SplitView` of the view and `content`.
    fn inspector(self, content: impl IntoElement, presented: bool) -> SplitView
    where
        Self: IntoElement,
    {
        SplitView::without_sidebar(self).inspector(content, presented)
    }

    /// SwiftUI's `.safeAreaBar(edge:)`: `bar` floats over the view's top or bottom on the system's hard scroll edge effect, and every vertical `ScrollView` inside insets its content by the bar's height there, so rows pass blurred behind the bar and the first and last scroll clear of it.
    fn safe_area_bar(self, edge: VerticalEdge, bar: impl IntoElement) -> SafeAreaBar
    where
        Self: IntoElement,
    {
        SafeAreaBar {
            content: self.into_element(),
            bar: bar.into_element(),
            edge,
            inactive_band: false,
            solid: false,
        }
    }

    fn alert(self, is_presented: State<bool>, content: impl Fn() -> Alert) -> Self
    where
        Self: ChildrenExt,
    {
        let presented = *is_presented.read();
        self.maybe_child(presented.then(|| content().dismissing(is_presented)))
    }

    fn popover(
        self,
        is_presented: State<bool>,
        size: (f32, f32),
        content: impl Fn() -> Element + 'static,
    ) -> Self
    where
        Self: LayoutExt,
    {
        crate::popover::use_popover(self, is_presented, size, content)
    }

    fn on_hover(mut self, perform: impl Into<Callback<bool, ()>>) -> Self {
        let perform = perform.into();
        let leave = perform.clone();
        let entered = earlier(&mut self, EventName::PointerEnter);
        let left = earlier(&mut self, EventName::PointerLeave);
        self.on_pointer_enter(move |event| {
            perform.call(true);
            entered(event);
        })
        .on_pointer_leave(move |event| {
            leave.call(false);
            left(event);
        })
    }

    /// SwiftUI's `onContinuousHover`: where the pointer is while it is over the view, and when it leaves.
    fn on_continuous_hover(
        self,
        perform: impl Into<Callback<crate::gesture::HoverPhase, ()>>,
    ) -> Self {
        crate::gesture::use_continuous_hover(self, perform.into())
    }

    fn on_tap_gesture(self, count: u32, perform: impl Into<Callback<(), ()>>) -> Self {
        let perform = perform.into();
        self.gesture(
            crate::gesture::TapGesture::new()
                .count(count)
                .on_ended(move |_| perform.call(())),
        )
    }

    fn gesture(self, gesture: impl crate::gesture::Attachable) -> Self {
        crate::gesture::attach(
            self,
            gesture,
            crate::gesture::Priority::Normal,
            use_is_enabled(),
        )
    }

    fn simultaneous_gesture(self, gesture: impl crate::gesture::Attachable) -> Self {
        crate::gesture::attach(
            self,
            gesture,
            crate::gesture::Priority::Simultaneous,
            use_is_enabled(),
        )
    }

    fn high_priority_gesture(self, gesture: impl crate::gesture::Attachable) -> Self {
        crate::gesture::attach(
            self,
            gesture,
            crate::gesture::Priority::High,
            use_is_enabled(),
        )
    }

    fn help(self, text: impl Into<Cow<'static, str>>) -> Self
    where
        Self: AccessibilityExt,
    {
        let text = text.into();
        let hint = text.clone();
        let view = self.a11y_builder(move |node| {
            if node.label() != Some(&*hint) && node.description().is_none() {
                node.set_description(hint);
            }
        });
        crate::tooltip::use_tooltip(text).attach(view)
    }

    /// SwiftUI's `.dropDestination(for:action:)` for files: `action` gets the paths dropped on the view once the drag
    /// ends.
    fn drop_destination(self, action: impl Into<Callback<Vec<PathBuf>, ()>>) -> Self {
        let action = action.into();
        let enabled = use_is_enabled();
        let dropped = use_hook(|| std::rc::Rc::new(std::cell::RefCell::new(Vec::<PathBuf>::new())));
        let ended = dropped.clone();
        // Each file comes as its own drop; the hover's end after them closes the drop, as on Linux it follows at once.
        self.on_file_drop(move |event: Event<FileEventData>| {
            if enabled {
                dropped
                    .borrow_mut()
                    .extend(event.file_paths.iter().cloned());
            }
        })
        .on_global_file_hover_cancelled(move |_| {
            let paths = std::mem::take(&mut *ended.borrow_mut());
            if !paths.is_empty() {
                action.call(paths);
            }
        })
    }

    fn focus_ring(self, corner_radius: f32, color: Rgba) -> Self
    where
        Self: DecorationExt,
    {
        crate::interaction::ring(self, corner_radius, color)
    }

    fn foreground_style(self, style: ShapeStyle) -> Self
    where
        Self: TextStyleExt,
    {
        match crate::styles::on_selection(&style) {
            Some(ink) => self.color(color(ink)),
            None => {
                self.color(Paints::current(ControlState::default()).fill(&StateValue::new(style)))
            }
        }
    }

    fn background_style(self, style: ShapeStyle) -> Self
    where
        Self: BackgroundExt + DecorationExt + EffectExt,
    {
        self.painted(
            &Paints::current(ControlState::default()),
            &StateValue::new(style),
        )
    }

    fn shadows(self, shadows: Vec<ShadowStyle>) -> Self
    where
        Self: DecorationExt,
    {
        shadows
            .into_iter()
            .fold(self, |view, shadow| view.shadow(Shadow::from(shadow)))
    }

    /// A sheet of the window that chooses files; `on_completion` runs with the paths only when the user chose.
    fn file_importer(
        self,
        is_presented: State<bool>,
        allowed_content_types: Vec<ContentType>,
        allows_multiple_selection: bool,
        on_completion: impl Into<Callback<Vec<PathBuf>, ()>>,
    ) -> Self {
        let dialog = FileDialog::open()
            .allowed_content_types(allowed_content_types)
            .allows_multiple_selection(allows_multiple_selection);
        crate::file_dialog::use_file_dialog(is_presented, dialog, on_completion.into());
        self
    }

    /// A sheet of the window that asks where to save; the app writes the file at the path it receives.
    fn file_exporter(
        self,
        is_presented: State<bool>,
        default_filename: impl Into<String>,
        allowed_content_types: Vec<ContentType>,
        on_completion: impl Into<Callback<PathBuf, ()>>,
    ) -> Self {
        let dialog =
            FileDialog::save(default_filename).allowed_content_types(allowed_content_types);
        let done = on_completion.into();
        let first = Callback::new(move |paths: Vec<PathBuf>| {
            if let Some(path) = paths.into_iter().next() {
                done.call(path);
            }
        });
        crate::file_dialog::use_file_dialog(is_presented, dialog, first);
        self
    }

    /// Runs for each file or address that Finder, `open` or a link hands the app.
    fn on_open_url(self, perform: impl Into<Callback<OpenedUrl, ()>>) -> Self {
        crate::document::use_open_url(perform.into());
        self
    }
}

impl<T: EventHandlersExt> ViewModifiers for T {}

pub trait StyleModifiers: IntoElement + Sized {
    fn control_style<S: ControlStyle>(self, restyle: impl Fn(S) -> S + 'static) -> StyleScope {
        StyleScope::new(Theme::tengen().style(restyle), self)
    }

    fn control_size(self, size: ControlSize) -> StyleScope {
        StyleScope::new(Theme::control_size(size), self)
    }

    fn frame(self) -> Frame {
        Frame::new(self)
    }

    /// Glass behind the view in `shape`; an uneven shape takes its largest corner as one radius. Reduce Transparency makes a regular glass the toolbar's plain fill, as SwiftUI's is.
    fn glass_effect(self, glass: Glass, shape: Shape) -> impl IntoElement {
        let corners = shape.corner_radius(UNBOUNDED, UNBOUNDED, LayoutDirection::LeftToRight);
        let radius = corners
            .top_left()
            .max(corners.top_right())
            .max(corners.bottom_right())
            .max(corners.bottom_left());
        GlassContainer::new(0.0)
            .style(move |style| GlassContainerStyle {
                clear: glass.clear,
                solid: if glass.clear {
                    style.solid
                } else {
                    StateValue::new(ShapeStyle::Color(crate::theme::resolved().toolgroup.bg))
                },
                ..style
            })
            .shaped_item("glass", radius, matches!(shape, Shape::Circle), self)
    }

    /// Crossfades the view when it changes; it runs inside `with_animation`, as in SwiftUI.
    fn content_transition(self, transition: ContentTransition) -> impl IntoElement {
        ContentTransitioned::new(self.into_element(), transition)
    }
}

impl<T: IntoElement> StyleModifiers for T {}

pub trait EnvironmentModifiers: IntoElement + Sized {
    fn disabled(self, disabled: bool) -> impl IntoElement {
        DisabledScope::new(disabled, self)
    }

    fn environment<T: Clone + PartialEq + 'static>(self, value: T) -> impl IntoElement {
        EnvironmentScope::inherited(value, self)
    }

    fn layout_direction(self, direction: LayoutDirection) -> impl IntoElement {
        LayoutDirectionScope::new(direction, self)
    }

    fn keyboard_shortcut(self, shortcut: Shortcut) -> impl IntoElement {
        EnvironmentScope::new(Some(shortcut), self)
    }

    fn file_dialog_default_directory(self, directory: impl Into<PathBuf>) -> impl IntoElement {
        EnvironmentScope::inherited(DefaultDirectory(Some(directory.into())), self)
    }

    fn focused<T: Clone + PartialEq + 'static>(
        self,
        state: FocusState<T>,
        value: T,
    ) -> impl IntoElement {
        Focused::new(state, value, self)
    }

    fn default_focus<T: Clone + PartialEq + 'static>(
        self,
        state: FocusState<T>,
        value: T,
    ) -> impl IntoElement {
        DefaultFocus::new(state, value, self)
    }
}

impl<T: IntoElement> EnvironmentModifiers for T {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VerticalEdge {
    Top,
    Bottom,
}

/// The heights of the bars floating over the views around (`safe_area_bar`), which scroll views add above and below their content, and the width of an inspector laid over their trailing edge (`SplitView::automatically_adjusts_safe_area_insets`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SafeAreaInsets {
    pub top: f32,
    pub bottom: f32,
    pub trailing: f32,
}

/// SwiftUI's `safeAreaInsets` of a `GeometryProxy`: what the bars of the `safe_area_bar`s around cover of a view; a view that scrolls by itself pads its content by them.
pub fn use_safe_area_insets() -> SafeAreaInsets {
    crate::environment::use_environment::<SafeAreaInsets>()
}

#[derive(PartialEq)]
pub struct SafeAreaBar {
    content: Element,
    bar: Element,
    edge: VerticalEdge,
    inactive_band: bool,
    solid: bool,
}

impl SafeAreaBar {
    /// The edge also shows at rest while the window is inactive, as System Settings' title bar over its pane.
    pub fn inactive_band(mut self) -> Self {
        self.inactive_band = true;
        self
    }

    /// The bar paints its own opaque fill, so it takes no edge effect: with one, the fill would cover the glass of its controls.
    pub(crate) fn solid(mut self, solid: bool) -> Self {
        self.solid = solid;
        self
    }
}

impl Component for SafeAreaBar {
    fn render(&self) -> impl IntoElement {
        let mut frame = use_state(Area::default);
        let measured = frame.read().height();
        // A bar over the detail's top is Finder's toolbar band: the split view starts the inspector's divider below it.
        let overhang = try_consume_context::<crate::sidebar::BarOverhang>()
            .filter(|_| self.edge == VerticalEdge::Top);
        let hard_top = overhang.map(|overhang| overhang.hard_top);
        use_side_effect(move || {
            if let Some(mut hard_top) = hard_top {
                hard_top.set_if_modified(true);
            }
        });
        use_drop(move || {
            if let Some(mut hard_top) = hard_top {
                hard_top.set_if_modified(false);
            }
        });
        // Read the outer insets and give the content the sum through a scope of its own: providing them here would read them back.
        let outer = use_safe_area_insets();
        let insets = match self.edge {
            VerticalEdge::Top => SafeAreaInsets {
                top: outer.top + measured,
                ..outer
            },
            VerticalEdge::Bottom => SafeAreaInsets {
                bottom: outer.bottom + measured,
                ..outer
            },
        };
        // A bar inside another stands below it, as SwiftUI stacks nested safe area bars.
        let position = match self.edge {
            VerticalEdge::Top => Position::new_absolute().top(outer.top).left(0.0),
            VerticalEdge::Bottom => Position::new_absolute().bottom(outer.bottom).left(0.0),
        };
        // The outermost top bar's band runs over the inspector to the window's edge, one color, as Finder's toolbar over its preview pane.
        let trailing = overhang
            .filter(|_| outer.top == 0.0)
            .map_or(0.0, |overhang| *overhang.trailing.read());
        // The outermost top bar's edge shows only while content has scrolled under it, as Finder's toolbar over its icon view.
        let content_under = self.edge == VerticalEdge::Bottom
            || outer.top > 0.0
            || overhang.is_some_and(|overhang| *overhang.pinned_header.read())
            || {
                let bar = *frame.read();
                crate::titlebar::scroll_under(bar.max_y(), bar.min_x(), bar.max_x(), true)
            };
        // Revealed over full screen the title bar's own band holds the edge, so this one would merge them into one surface.
        let band_revealed = self.edge == VerticalEdge::Top
            && outer.top == 0.0
            && try_consume_root_context::<crate::platform::WindowControls>().is_some_and(
                |controls| {
                    controls.titlebar_overlaid() && *controls.focus_bar_progress.read() > 0.0
                },
            );
        let edged = !self.solid
            && crate::glass::composed_by_compositor()
            && (content_under || (self.inactive_band && !crate::platform::window_activated()))
            && !band_revealed;
        // A hard top edge ends on the bar's hairline while it shows, as macOS 27's scroll pocket over System Settings' pane.
        let hairline = (edged && self.edge == VerticalEdge::Top).then(|| {
            let (line, thickness) = crate::styles::TitlebarStyle::line();
            rect()
                .key("hairline")
                .position(Position::new_absolute().top(measured - thickness))
                .width(Size::fill())
                .height(Size::px(thickness))
                .margin(Gaps::new(0.0, -trailing, 0.0, 0.0))
                .background(Paints::current(ControlState::default()).fill(&StateValue::new(line)))
        });
        // The bar sizes itself from its content, so the edge takes the height it measured.
        let backdrop = match crate::glass::composed_by_compositor() {
            true => edged.then(|| {
                crate::platform::backdrop::Declared::hard_edge(
                    self.edge,
                    measured,
                    trailing,
                    tinted_surface(),
                )
            }),
            false => Some(
                rect()
                    .width(Size::fill())
                    .margin(Gaps::new(0.0, -trailing, 0.0, 0.0))
                    .child(bar_fill(measured))
                    .into_element(),
            ),
        };
        rect()
            .width(Size::fill())
            .height(Size::fill())
            .child(crate::environment::EnvironmentScope::new(
                insets,
                self.content.clone(),
            ))
            .child(
                rect()
                    .position(position)
                    .width(Size::fill())
                    // A bottom bar, with its edge and fill, stops at an inspector over the trailing edge, as Finder's path and status bars at its preview pane.
                    .maybe(self.edge == VerticalEdge::Bottom, |bar| {
                        bar.margin(Gaps::new(0.0, outer.trailing, 0.0, 0.0))
                    })
                    // Freya gives an enter or a press to one node, the highest layer's first; the bar floats over the content, so it takes the pointer there.
                    .layer(crate::scroll::THUMB_LAYER)
                    .on_sized(move |event: Event<SizedEventData>| frame.set_if_modified(event.area))
                    .maybe_child(backdrop)
                    .maybe_child(hairline)
                    .child(self.bar.clone()),
            )
    }
}

// The surface under the bar while its part is tinted, which a platform's hard edge paints instead of its own untinted one.
fn tinted_surface() -> Option<Rgba8> {
    let resolved = crate::theme::resolved();
    let (part, surface) = match crate::sidebar::in_sidebar() {
        true => (ctappearance::TintPart::Sidebars, resolved.sidebar.bg),
        false => (ctappearance::TintPart::Window, resolved.surfaces.window),
    };
    (resolved.window_tint.is_some() && resolved.tints(part)).then(|| surface.to_rgba8())
}

// Without a compositor's material the bar paints TopGlass's opaque fill.
fn bar_fill(height: f32) -> Element {
    let style: crate::styles::TopGlassStyle = crate::styles::resolve(&Theme::tengen());
    let paints = Paints::current(ControlState::default());
    let tint = paints.color(style.tint.resolve(ControlState::default()));
    let part = match crate::sidebar::in_sidebar() {
        true => ctappearance::TintPart::Sidebars,
        false => ctappearance::TintPart::Window,
    };
    crate::glass::solid(
        height,
        crate::theme::resolved().tint_part(part, Rgba { a: 1.0, ..tint }),
    )
}

#[cfg(test)]
mod tests {
    use std::any::Any;

    use freya_testing::{TestingRunner, prelude::*};
    use torin::prelude::{CursorPoint, Size2D};

    use crate::platform::backdrop::{BackdropSupport, Declared};
    use crate::prelude::*;

    fn window() -> impl IntoElement {
        use_hook(|| provide_root_context(BackdropSupport(true)));
        use_hook(|| provide_root_context(crate::titlebar::ScrollFrames(State::create(Vec::new()))));
        crate::theme::use_appearance(|config| config.reduce_transparency = false);
        let scrolled = rect()
            .expanded()
            .child(
                ScrollView::new()
                    .expanded()
                    .child(rect().width(Size::fill()).height(Size::px(2000.0))),
            )
            .safe_area_bar(VerticalEdge::Top, Text::new("Title"));
        rect()
            .expanded()
            .child(scrolled)
            .safe_area_bar(VerticalEdge::Bottom, Text::new("Path"))
    }

    fn edge_holders(window: &mut TestingRunner) -> Vec<usize> {
        window.find_many(|node, _| {
            let edge = node.children().iter().any(|child| {
                (child.element().as_ref() as &dyn Any)
                    .downcast_ref::<Declared>()
                    .is_some()
            });
            edge.then(|| node.children().len())
        })
    }

    // The platform draws above an edge only the subtree of the edge's parent: a bar outside it blurs under the edge.
    #[test]
    fn each_bar_shares_the_parent_of_its_scroll_edge_so_it_draws_above_the_edge() {
        let (mut window, _) = TestingRunner::new(window, Size2D::new(600.0, 400.0), |_| {}, 1.0);
        window.sync_and_update();
        assert_eq!(
            edge_holders(&mut window).len(),
            1,
            "the top edge waits for content under it"
        );
        window.send_event(PlatformEvent::Wheel {
            name: WheelEventName::Wheel,
            scroll: CursorPoint::from((0.0, -30.0)),
            cursor: CursorPoint::from((300.0, 200.0)),
            source: WheelSource::Line,
            phase: TouchPhase::Moved,
        });
        for _ in 0..4 {
            window.sync_and_update();
        }
        let holders = edge_holders(&mut window);
        assert_eq!(holders.len(), 2, "one edge per bar: {holders:?}");
        assert!(holders.iter().all(|&children| children > 1), "{holders:?}");
    }

    #[test]
    fn a_bar_stays_mounted_when_content_scrolls_under_it() {
        use crate::elements::Counted;
        let window = || {
            use_hook(|| provide_root_context(BackdropSupport(true)));
            use_hook(|| {
                provide_root_context(crate::titlebar::ScrollFrames(State::create(Vec::new())))
            });
            crate::theme::use_appearance(|config| config.reduce_transparency = false);
            let content = rect().width(Size::fill()).height(Size::px(2000.0));
            rect()
                .expanded()
                .child(ScrollView::new().expanded().child(content))
                .safe_area_bar(VerticalEdge::Top, rect().child(Counted))
        };
        let (mut window, _) = TestingRunner::new(window, Size2D::new(600.0, 400.0), |_| {}, 1.0);
        window.sync_and_update();
        Counted::take();
        window.send_event(PlatformEvent::Wheel {
            name: WheelEventName::Wheel,
            scroll: CursorPoint::from((0.0, -30.0)),
            cursor: CursorPoint::from((300.0, 200.0)),
            source: WheelSource::Line,
            phase: TouchPhase::Moved,
        });
        for _ in 0..4 {
            window.sync_and_update();
        }
        assert_eq!(edge_holders(&mut window).len(), 1);
        assert_eq!(Counted::take(), 0);
    }

    thread_local! {
        static DROPPED: std::cell::RefCell<Vec<std::path::PathBuf>> =
            const { std::cell::RefCell::new(Vec::new()) };
    }

    fn drop_zone() -> impl IntoElement {
        rect()
            .width(Size::px(100.0))
            .height(Size::px(50.0))
            .drop_destination(|paths: Vec<std::path::PathBuf>| {
                DROPPED.with(|dropped| dropped.borrow_mut().extend(paths))
            })
    }

    fn file(
        window: &mut TestingRunner,
        name: freya_core::integration::FileEventName,
        y: f64,
        paths: &[&str],
    ) {
        window.send_event(freya_core::integration::PlatformEvent::File {
            name,
            cursor: torin::prelude::CursorPoint::new(40.0, y),
            file_paths: paths.iter().map(std::path::PathBuf::from).collect(),
        });
        window.sync_and_update();
    }

    #[test]
    fn a_drop_destination_gets_the_files_dropped_on_it_when_the_drag_ends() {
        use freya_core::integration::FileEventName::*;
        let (mut window, _) = TestingRunner::new(drop_zone, Size2D::new(200.0, 200.0), |_| {}, 1.0);
        window.sync_and_update();
        file(&mut window, FileHover, 20.0, &[]);
        file(&mut window, FileDrop, 20.0, &["/tmp/a.txt"]);
        file(&mut window, FileDrop, 20.0, &["/tmp/b.txt"]);
        assert!(DROPPED.with(|dropped| dropped.borrow().is_empty()));
        file(&mut window, FileHoverCancelled, 20.0, &[]);
        assert_eq!(DROPPED.with(|dropped| dropped.borrow().len()), 2);
        // A drop outside the view never reaches it.
        file(&mut window, FileDrop, 150.0, &["/tmp/c.txt"]);
        file(&mut window, FileHoverCancelled, 150.0, &[]);
        assert_eq!(DROPPED.with(|dropped| dropped.borrow().len()), 2);
    }

    #[test]
    fn a_hover_is_heard_beside_a_tooltip_and_a_tap() {
        thread_local! {
            static HEARD: std::cell::RefCell<Vec<bool>> = const { std::cell::RefCell::new(Vec::new()) };
        }
        fn view() -> impl IntoElement {
            rect()
                .width(Size::px(50.0))
                .height(Size::px(50.0))
                .on_hover(|over: bool| HEARD.with(|heard| heard.borrow_mut().push(over)))
                .help("Tip")
                .on_tap_gesture(1, |()| {})
        }
        let (controls, timers) =
            crate::platform::WindowControls::detached(&WindowOptions::new("a", "a"));
        let (mut window, _) = TestingRunner::new(
            view,
            Size2D::new(200.0, 200.0),
            move |runner| {
                runner.provide_root_context(move || timers);
                runner.provide_root_context(move || controls);
            },
            1.0,
        );
        window.sync_and_update();
        for at in [(10.0, 10.0), (150.0, 150.0)] {
            window.move_cursor(at);
            window.sync_and_update();
        }
        assert_eq!(HEARD.with(|heard| heard.take()), [true, false]);
    }

    #[test]
    fn help_is_the_hint_of_a_view_unless_its_label_says_the_same() {
        let view = || {
            let named = |name: &str| rect().a11y_alt(name).help("Creates a folder");
            rect()
                .child(named("Add"))
                .child(named("Creates a folder"))
                .child(rect().accessibility_hint("Own").help("Creates a folder"))
        };
        let size = Size2D::new(100.0, 100.0);
        let (mut window, ()) = TestingRunner::new(view, size, |_| {}, 1.0);
        window.sync_and_update();
        let hints = window.find_many(|_, element| {
            let node = &element.accessibility().builder;
            node.description().map(str::to_owned)
        });
        assert_eq!(hints, ["Creates a folder", "Own"]);
    }
}
