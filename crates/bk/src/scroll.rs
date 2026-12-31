use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use ctappearance::{ScrollBarClick, ScrollBars};
use ctdesign::{Rgba, SCROLL_PHYSICS};
use freya_components::scrollviews::{ScrollConfig, ScrollController as Inner};
use freya_core::prelude::*;
use torin::prelude::{Area, CursorPoint, Direction, Gaps, Position, Size};

use crate::adornments::Divider;
use crate::elements::{Overrides, forward_overrides};
use crate::gesture::{DragGesture, DragValue, Priority, attach};
use crate::modifiers::SafeAreaInsets;
use crate::platform::Timers;
use crate::scroll_physics::{Glide, VelocityTracker, rubber_band, rubber_band_input};
use crate::styles::{
    ControlState, LayoutDirection, Paints, ScrollViewStyle, ShapeStyle, StateValue, Theme, resolve,
};
use crate::theme::color;

mod position;
mod viewport;

pub(crate) use position::use_visible_rows;
pub use position::{IdentityModifiers, ScrollGeometry, ScrollPhase, ScrollPosition};
use position::{Targets, use_scroll_events, use_scroll_position};
use viewport::Viewport;
pub(crate) use viewport::VirtualRows;

// Freya paints by tree depth; the thumb must sit above the scrolled content, like Freya's own bar.
pub(crate) const THUMB_LAYER: i16 = 999;

#[derive(Clone, PartialEq)]
pub struct ScrollView {
    children: Vec<Element>,
    direction: Direction,
    scroll_bar: bool,
    autohides: bool,
    top_line: bool,
    edge_effect: bool,
    controller: Option<ScrollController>,
    position: Option<State<ScrollPosition>>,
    on_geometry_change: Option<Callback<ScrollGeometry, ()>>,
    on_phase_change: Option<Callback<(ScrollPhase, ScrollPhase), ()>>,
    style: Theme,
    overrides: Overrides,
}

#[derive(Clone, Copy, PartialEq)]
pub struct ScrollController {
    inner: Inner,
    viewport: State<(f32, f32)>,
    content: State<(f32, f32)>,
    phase: State<ScrollPhase>,
    over: State<f32>,
    motion: State<Option<TaskHandle>>,
    animation: State<Option<TaskHandle>>,
    targets: State<Targets>,
}

pub fn use_scroll_controller() -> ScrollController {
    let inner = freya_components::scrollviews::use_scroll_controller(ScrollConfig::default);
    let viewport = use_state(|| (0.0, 0.0));
    let content = use_state(|| (0.0, 0.0));
    ScrollController {
        inner,
        viewport,
        content,
        phase: use_state(ScrollPhase::default),
        over: use_state(|| 0.0),
        motion: use_state(|| None),
        animation: use_state(|| None),
        targets: use_state(Targets::default),
    }
}

impl From<ScrollController> for (i32, i32) {
    fn from(controller: ScrollController) -> Self {
        controller.inner.into()
    }
}

fn clamped(offset: i32, delta: f64, viewport: f32, content: f32) -> i32 {
    let limit = (content - viewport).max(0.0);
    (offset as f32 + delta as f32).clamp(-limit, 0.0) as i32
}

pub fn revealed_offset(offset: i32, top: f32, bottom: f32, viewport: f32) -> i32 {
    let shown_top = -offset as f32;
    if top < shown_top {
        -(top.floor() as i32)
    } else if bottom > shown_top + viewport {
        -((bottom - viewport).ceil() as i32)
    } else {
        offset
    }
}

impl ScrollController {
    pub(crate) fn raw(self) -> Inner {
        self.inner
    }

    pub(crate) fn set_viewport(mut self, size: (f32, f32)) {
        self.viewport.set_if_modified(size);
    }

    pub(crate) fn viewport(self) -> (f32, f32) {
        *self.viewport.read()
    }

    pub(crate) fn set_content(mut self, size: (f32, f32)) {
        self.content.set_if_modified(size);
    }

    pub fn scroll_to_x(&mut self, to: i32) -> bool {
        self.inner.scroll_to_x(to)
    }

    pub fn reveal_y(mut self, top: f32, bottom: f32) {
        let (_, offset): (i32, i32) = self.into();
        let next = revealed_offset(offset, top, bottom, self.viewport.peek().1);
        if next != offset {
            self.inner.scroll_to_y(next);
        }
    }

    // Freya sends the wheel only to the hovered node and its ancestors; a layer over the view uses this.
    pub fn scroll_by_wheel(mut self, event: &WheelEventData) {
        let (x, y): (i32, i32) = self.into();
        let (viewport, content) = (*self.viewport.peek(), *self.content.peek());
        self.inner
            .scroll_to_x(clamped(x, event.delta_x, viewport.0, content.0));
        self.inner
            .scroll_to_y(clamped(y, event.delta_y, viewport.1, content.1));
    }

    // A positive `delta` shows more of the end, as a drag held near the bottom edge asks.
    pub(crate) fn scroll_by_y(mut self, delta: f32) {
        let (_, y): (i32, i32) = self.into();
        let (viewport, content) = (self.viewport.peek().1, self.content.peek().1);
        self.inner
            .scroll_to_y(clamped(y, -f64::from(delta), viewport, content));
    }
}

// A touchpad scroll past an edge stretches the content and a release glides (docs/barrierkit/05-controls.md#scrolling). The rest offset stays
// in Freya's controller; the stretch is a shift of the whole view, so nothing else reads it.
#[derive(Clone)]
pub(crate) struct Elastic {
    over: State<f32>,
    glide: State<Option<TaskHandle>>,
    reduced_motion: State<bool>,
    pose: Rc<Cell<(f32, f32)>>,
    tracker: Rc<RefCell<VelocityTracker>>,
    began: Rc<Instant>,
    touching: Rc<Cell<bool>>,
    panned: Rc<Cell<f32>>,
    // Whether the touchpad gesture under way goes along this view's axis; `None` until it moves.
    along: Rc<Cell<Option<bool>>>,
}

impl PartialEq for Elastic {
    fn eq(&self, other: &Self) -> bool {
        self.over == other.over
    }
}

pub(crate) fn use_elastic(controller: ScrollController) -> Elastic {
    Elastic {
        over: controller.over,
        glide: controller.motion,
        reduced_motion: crate::animation::use_reduced_motion(),
        pose: use_hook(|| Rc::new(Cell::new((0.0, 0.0)))),
        tracker: use_hook(|| Rc::new(RefCell::new(VelocityTracker::default()))),
        began: use_hook(|| Rc::new(Instant::now())),
        touching: use_hook(|| Rc::new(Cell::new(false))),
        panned: use_hook(|| Rc::new(Cell::new(0.0))),
        along: use_hook(Rc::default),
    }
}

impl Elastic {
    // The shift of the content along the axis, negative past the far edge.
    pub(crate) fn shift(&self) -> f32 {
        -*self.over.read()
    }

    pub(crate) fn wheel(
        &self,
        controller: ScrollController,
        horizontal: bool,
    ) -> impl Fn(Event<WheelEventData>) + 'static {
        let this = self.clone();
        move |event| this.handle(controller, horizontal, &event)
    }

    fn handle(
        &self,
        controller: ScrollController,
        horizontal: bool,
        event: &Event<WheelEventData>,
    ) {
        let along = |(width, height): (f32, f32)| if horizontal { width } else { height };
        let (bounds, content) = (*controller.viewport.peek(), *controller.content.peek());
        let viewport = along(bounds);
        let limit = (along(content) - viewport).max(0.0);
        if limit == 0.0 && *self.over.peek() == 0.0 {
            return;
        }
        let (across, down) = (event.delta_x.abs(), event.delta_y.abs());
        // Freya animates a line scroll by frames the kit's runner never draws, so a mouse wheel's lines move the content at once.
        if event.source == WheelSource::Line {
            if !horizontal && down == 0.0 && content.0 <= bounds.0 {
                return;
            }
            event.stop_propagation();
            // AppKit turns a mouse wheel sideways in a view that only scrolls sideways, as Finder's gallery strip.
            let mut lines = event.data().clone();
            if horizontal && lines.delta_x == 0.0 {
                (lines.delta_x, lines.delta_y) = (lines.delta_y, 0.0);
            }
            controller.scroll_by_wheel(&lines);
            return;
        }
        if event.source != WheelSource::Pixel {
            return;
        }
        // A gesture belongs to the axis it starts along, as with NSScrollView's `usesPredominantAxisScrolling`; the
        // others go on to the view around this one.
        let mut phase = event.phase;
        if phase == TouchPhase::Started {
            self.along.set(None);
        }
        let over = matches!(phase, TouchPhase::Ended | TouchPhase::Cancelled);
        if self.along.get().is_none() && !over && (across, down) != (0.0, 0.0) {
            self.along.set(Some(horizontal == (across > down)));
            if phase == TouchPhase::Moved {
                phase = TouchPhase::Started;
            }
        }
        let along = self.along.get();
        if over {
            self.along.set(None);
        }
        if along != Some(true) {
            return;
        }
        event.stop_propagation();
        let delta = -(if horizontal {
            event.delta_x
        } else {
            event.delta_y
        }) as f32;
        let span = (viewport, limit);
        match phase {
            TouchPhase::Started => {
                self.grab(controller, horizontal, viewport);
                self.drag(controller, horizontal, span, delta);
            }
            TouchPhase::Moved => self.drag(controller, horizontal, span, delta),
            TouchPhase::Ended => self.release(controller, horizontal, limit, true),
            TouchPhase::Cancelled => self.release(controller, horizontal, limit, false),
        }
    }

    // The pan of a finger, as a gesture of the lowest priority on the content (docs/barrierkit/05-controls.md#gestures). The finger's
    // velocity at the release is the glide's, whichever platform: only a wheel has system momentum.
    pub(crate) fn pan(&self, controller: ScrollController, horizontal: bool) -> DragGesture {
        let (changed, ended, cancelled) = (self.clone(), self.clone(), self.clone());
        let (changed_controller, last) = (controller, self.panned.clone());
        let started = last.clone();
        let along = move |(width, height): (f32, f32)| if horizontal { width } else { height };
        let span = move |controller: ScrollController| {
            let viewport = along(*controller.viewport.peek());
            (
                viewport,
                (along(*controller.content.peek()) - viewport).max(0.0),
            )
        };
        DragGesture::new()
            .touches_only()
            .on_changed(move |value: DragValue| {
                let (viewport, limit) = span(changed_controller);
                let travel = if horizontal {
                    value.translation.0
                } else {
                    value.translation.1
                };
                if !changed.touching.get() {
                    changed.touching.set(true);
                    changed.grab(changed_controller, horizontal, viewport);
                    started.set(0.0);
                }
                let delta = -(travel - last.get());
                last.set(travel);
                if *changed.reduced_motion.peek() {
                    changed_controller.set_phase(ScrollPhase::Interacting);
                    let (rest, _) = changed.pose.get();
                    let rest = (rest + delta).clamp(0.0, limit);
                    changed.pose.set((rest, 0.0));
                    scroll_to(changed_controller, horizontal, rest);
                } else {
                    changed.drag(changed_controller, horizontal, (viewport, limit), delta);
                }
            })
            .on_ended(move |value: DragValue| {
                let (_, limit) = span(controller);
                let speed = -(if horizontal {
                    value.velocity.0
                } else {
                    value.velocity.1
                });
                ended.touching.set(false);
                if *ended.reduced_motion.peek() {
                    controller.set_phase(ScrollPhase::Idle);
                    return;
                }
                ended.release_at(controller, horizontal, limit, speed);
            })
            .on_over(move |()| {
                if !cancelled.touching.replace(false) {
                    return;
                }
                if *cancelled.reduced_motion.peek() {
                    controller.set_phase(ScrollPhase::Idle);
                    return;
                }
                let (_, limit) = span(controller);
                cancelled.release_at(controller, horizontal, limit, 0.0);
            })
    }

    fn now(&self) -> f32 {
        self.began.elapsed().as_secs_f32() * 1000.0
    }

    fn band(&self) -> f32 {
        if self.touching.get() {
            SCROLL_PHYSICS.touch_band
        } else {
            SCROLL_PHYSICS.band
        }
    }

    fn stop(&self) {
        let task = self.glide.clone().write().take();
        if let Some(task) = task {
            task.cancel();
        }
    }

    fn grab(&self, controller: ScrollController, horizontal: bool, viewport: f32) {
        self.stop();
        controller.stop_animation();
        controller.set_phase(ScrollPhase::Tracking);
        self.tracker.borrow_mut().clear();
        let inner: (i32, i32) = controller.into();
        let inner = -(if horizontal { inner.0 } else { inner.1 }) as f32;
        let (mut rest, _) = self.pose.get();
        if rest.max(0.0).round() != inner.round() {
            rest = inner;
        }
        let stretch = *self.over.peek() - rest.min(0.0);
        self.pose
            .set((rest, rubber_band_input(stretch, viewport, self.band())));
    }

    fn drag(
        &self,
        controller: ScrollController,
        horizontal: bool,
        (viewport, limit): (f32, f32),
        delta: f32,
    ) {
        controller.set_phase(ScrollPhase::Interacting);
        self.tracker.borrow_mut().push(self.now(), delta);
        let (rest, raw) = self.pose.get();
        let position = rest + raw + delta;
        let rest = position.clamp(0.0, limit);
        let raw = match *self.reduced_motion.peek() {
            true => 0.0,
            false => position - rest,
        };
        self.pose.set((rest, raw));
        scroll_to(controller, horizontal, rest.max(0.0));
        let shown = rest.min(0.0) + rubber_band(raw, viewport, self.band());
        let mut over = self.over;
        over.set(shown);
    }

    fn release(&self, controller: ScrollController, horizontal: bool, limit: f32, flung: bool) {
        let speed = if flung && !crate::platform::SYSTEM_MOMENTUM {
            self.tracker.borrow().velocity(self.now())
        } else {
            0.0
        };
        self.release_at(controller, horizontal, limit, speed);
    }

    fn release_at(&self, controller: ScrollController, horizontal: bool, limit: f32, speed: f32) {
        self.tracker.borrow_mut().clear();
        let (rest, _) = self.pose.get();
        let glide = Glide::new(rest, speed, limit, *self.over.peek() - rest.min(0.0));
        self.run(glide, controller, horizontal);
    }

    fn run(&self, glide: Glide, controller: ScrollController, horizontal: bool) {
        self.stop();
        let (over, pose) = (self.over, self.pose.clone());
        let stretches = !*self.reduced_motion.peek();
        let finish = move |rest: f32, stretch: f32| {
            let stretch = if stretches { stretch } else { 0.0 };
            pose.set((rest, 0.0));
            scroll_to(controller, horizontal, rest.max(0.0));
            let mut over = over;
            over.set(rest.min(0.0) + stretch);
        };
        if glide.at(0.0).done {
            finish(glide.at(0.0).rest, 0.0);
            controller.set_phase(ScrollPhase::Idle);
            return;
        }
        controller.set_phase(ScrollPhase::Decelerating);
        let (ticker, platform, clock) = (
            RenderingTicker::get(),
            Platform::get().current_window(),
            AnimationClock::get(),
        );
        let mut task = self.glide;
        let handle = spawn(async move {
            let (mut at, mut previous) = (0.0, Instant::now());
            loop {
                ticker.tick().await;
                at += clock
                    .correct_elapsed_duration(previous.elapsed())
                    .as_secs_f32()
                    * 1000.0;
                previous = Instant::now();
                let position = glide.at(at);
                finish(position.rest, position.over);
                if position.done {
                    finish(position.rest, 0.0);
                    break;
                }
                platform.send(UserEvent::RequestRedraw);
            }
            controller.set_phase(ScrollPhase::Idle);
            task.write().take();
        });
        task.write().replace(handle);
    }
}

fn scroll_to(controller: ScrollController, horizontal: bool, rest: f32) {
    let mut inner = controller.inner;
    let to = -rest.round() as i32;
    if horizontal {
        inner.scroll_to_x(to);
    } else {
        inner.scroll_to_y(to);
    }
}

impl Default for ScrollView {
    fn default() -> Self {
        Self::new()
    }
}

impl ScrollView {
    pub fn new() -> Self {
        Self {
            children: Vec::new(),
            direction: Direction::Vertical,
            scroll_bar: true,
            autohides: true,
            top_line: false,
            edge_effect: false,
            controller: None,
            position: None,
            on_geometry_change: None,
            on_phase_change: None,
            style: Theme::tengen(),
            overrides: Overrides::default(),
        }
    }

    pub fn style(mut self, restyle: impl Fn(ScrollViewStyle) -> ScrollViewStyle + 'static) -> Self {
        self.style = self.style.style(restyle);
        self
    }

    pub fn edge_effect(mut self, edge_effect: bool) -> Self {
        self.edge_effect = edge_effect;
        self
    }

    pub fn direction(mut self, direction: Direction) -> Self {
        self.direction = direction;
        self
    }

    pub fn scroll_bar(mut self, scroll_bar: bool) -> Self {
        self.scroll_bar = scroll_bar;
        self
    }

    // NSTextView's scroll view keeps its legacy track while the text fits; SwiftUI's ScrollView hides it.
    pub(crate) fn autohides(mut self, autohides: bool) -> Self {
        self.autohides = autohides;
        self
    }

    pub fn top_line(mut self, top_line: bool) -> Self {
        self.top_line = top_line;
        self
    }

    pub fn controller(mut self, controller: ScrollController) -> Self {
        self.controller = Some(controller);
        self
    }

    pub fn scroll_position(mut self, position: State<ScrollPosition>) -> Self {
        self.position = Some(position);
        self
    }

    pub fn on_scroll_geometry_change(
        mut self,
        action: impl Into<Callback<ScrollGeometry, ()>>,
    ) -> Self {
        self.on_geometry_change = Some(action.into());
        self
    }

    pub fn on_scroll_phase_change(
        mut self,
        action: impl Into<Callback<(ScrollPhase, ScrollPhase), ()>>,
    ) -> Self {
        self.on_phase_change = Some(action.into());
        self
    }
}

impl ChildrenExt for ScrollView {
    fn children_mut(&mut self) -> &mut Vec<Element> {
        &mut self.children
    }
}

fn thumb(viewport: f32, content: f32, scrolled: f32, min_length: f32) -> Option<(f32, f32)> {
    if viewport <= 0.0 || content <= viewport {
        return None;
    }
    let length = (viewport * viewport / content)
        .max(min_length)
        .min(viewport);
    let travel = (-scrolled / (content - viewport)).clamp(0.0, 1.0);
    Some((travel * (viewport - length), length))
}

fn track_click(
    click: ScrollBarClick,
    at: f32,
    thumb: (f32, f32),
    track: f32,
    offset: i32,
    viewport: f32,
    content: f32,
) -> i32 {
    let (start, length) = thumb;
    match click {
        ScrollBarClick::NextPage if at < start => {
            clamped(offset, viewport.into(), viewport, content)
        }
        ScrollBarClick::NextPage if at > start + length => {
            clamped(offset, (-viewport).into(), viewport, content)
        }
        ScrollBarClick::NextPage => offset,
        ScrollBarClick::ClickedSpot => {
            let travel = ((at - length / 2.0) / (track - length).max(1.0)).clamp(0.0, 1.0);
            -(travel * (content - viewport).max(0.0)).round() as i32
        }
    }
}

fn bar_rect(
    style: &ScrollViewStyle,
    (horizontal, cross): (bool, f32),
    offset: f32,
    length: f32,
    breadth: f32,
) -> Rect {
    let (position, width, height) = if horizontal {
        (
            Position::new_absolute().left(offset).bottom(style.inset),
            length,
            breadth,
        )
    } else {
        (
            Position::new_absolute()
                .top(offset)
                .right(style.inset + cross),
            breadth,
            length,
        )
    };
    rect()
        .position(position)
        .layer(THUMB_LAYER)
        .width(Size::px(width))
        .height(Size::px(height))
        .corner_radius(
            style
                .thumb_shape
                .corner_radius(width, height, LayoutDirection::LeftToRight),
        )
}

#[derive(Clone, Copy)]
enum FadedEdge {
    Top,
    Left,
    Right,
}

fn edge_fade(style: &ScrollViewStyle, edge: FadedEdge) -> Rect {
    let paints = Paints::current(ControlState::default());
    let ground = paints.color(style.edge.resolve(ControlState::default()));
    let (position, angle) = match edge {
        FadedEdge::Top => (Position::new_absolute().top(0.0).left(0.0), 0.0),
        FadedEdge::Left => (Position::new_absolute().top(0.0).left(0.0), -90.0),
        FadedEdge::Right => (Position::new_absolute().top(0.0).right(0.0), 90.0),
    };
    let fade = rect()
        .position(position)
        .layer(THUMB_LAYER)
        .interactive(Interactive::No)
        .background(
            LinearGradient::new()
                .angle(angle)
                .stop((color(ground), 0.0))
                .stop((color(Rgba { a: 0.0, ..ground }), 100.0)),
        );
    match edge {
        FadedEdge::Top => fade
            .width(Size::percent(100.0))
            .height(Size::px(style.edge_height)),
        FadedEdge::Left | FadedEdge::Right => fade
            .width(Size::px(style.edge_height))
            .height(Size::percent(100.0)),
    }
}

pub(crate) struct ScrollBarParts {
    pub(crate) reserved: f32,
    pub(crate) track: Option<Rect>,
    pub(crate) thumb: Option<Rect>,
}

// The bar of a scroll view: the legacy one that is always shown beside the content and the overlay one that
// fades in while scrolling. A view that draws its own content (a virtual table) takes it from here too.
pub(crate) fn use_scroll_bar(
    controller: ScrollController,
    horizontal: bool,
    enabled: bool,
    autohides: bool,
    style: &ScrollViewStyle,
    // The safe area's bars at the start and end of the axis: the bar runs between them, as Finder's below the toolbar and above the path bar.
    (start, end): (f32, f32),
    // A vertical bar stands this far in from the trailing edge, left of an inspector laid over the view, as Finder's left of its preview pane.
    cross: f32,
) -> ScrollBarParts {
    let paints = Paints::current(ControlState::default());
    let ink = |paint: &StateValue<ShapeStyle>| paints.color(paint.resolve(ControlState::default()));
    let resolved = crate::theme::resolved();
    let always = match resolved.scroll_bars {
        ScrollBars::Always => true,
        ScrollBars::WhenScrolling => false,
        ScrollBars::Automatic => crate::platform::SCROLLED_WITH_A_MOUSE.load(Ordering::Relaxed),
    };
    let (viewport, content) = (controller.viewport, controller.content);
    let (scrolled_x, scrolled_y): (i32, i32) = controller.into();
    let scrolled = if horizontal { scrolled_x } else { scrolled_y };
    let along = move |(width, height): (f32, f32)| if horizontal { width } else { height };
    let mut shown_at = use_state(|| scrolled);
    let mut scrolls = use_state(|| 0u32);
    let mut scrolling = use_state(|| false);
    if *shown_at.peek() != scrolled {
        shown_at.set(scrolled);
        let scroll = *scrolls.peek() + 1;
        scrolls.set(scroll);
        scrolling.set(true);
        if let Some(timers) = try_consume_root_context::<Timers>() {
            timers.after(Duration::from_millis(style.hide_delay_ms), move || {
                if scrolls.try_peek().is_some_and(|last| *last == scroll) {
                    let mut scrolling = scrolling;
                    scrolling.set(false);
                }
            });
        }
    }
    let mut grab = use_state(|| None::<(f32, i32)>);
    let shown = *scrolling.read() || grab.read().is_some();
    let fade = crate::animation::use_animated_own(
        f32::from(u8::from(shown)),
        if shown { style.fade_in } else { style.fade_out },
    );
    let visibility = if always { 1.0 } else { fade };
    let (breadth, opacity, edge) = if always {
        (style.track_width, style.thumb_opacity, style.inset)
    } else {
        (style.thumb_width, style.thumb_opacity, 0.0)
    };
    let track_length = along(*viewport.read()) - 2.0 * edge - start - end;
    // The content pads itself by the bars the track leaves out: content that fits the viewport fits the track.
    let bar = thumb(
        track_length,
        along(*content.read()) - 2.0 * edge - start - end,
        scrolled as f32,
        style.min_thumb_length,
    )
    .filter(|_| enabled && visibility > 0.0);
    let tracked = always && enabled && (bar.is_some() || !autohides);
    let reserved = if tracked {
        style.track_width + 2.0 * style.inset
    } else {
        0.0
    };
    let track = tracked.then(|| {
        let click = resolved.scroll_bar_click;
        let (shown, whole) = (along(*viewport.peek()), along(*content.peek()));
        let mut inner = controller.inner;
        bar_rect(
            style,
            (horizontal, cross),
            edge + start,
            track_length,
            breadth,
        )
        .background(color(Rgba {
            a: style.track_opacity,
            ..ink(&style.track)
        }))
        .on_mouse_down(move |event: Event<MouseEventData>| {
            event.stop_propagation();
            let Some(thumb) = bar else {
                return;
            };
            let at = if horizontal {
                event.element_location.x
            } else {
                event.element_location.y
            } as f32;
            let next = track_click(click, at, thumb, track_length, scrolled, shown, whole);
            if horizontal {
                inner.scroll_to_x(next);
            } else {
                inner.scroll_to_y(next);
            }
        })
    });
    let thumb = bar.map(|(offset, length)| {
        let at = move |point: CursorPoint| if horizontal { point.x } else { point.y } as f32;
        let range = (along(*content.peek()) - along(*viewport.peek())).max(0.0);
        let per_point = range / (track_length - length).max(1.0);
        let mut inner = controller.inner;
        bar_rect(
            style,
            (horizontal, cross),
            edge + start + offset,
            length,
            breadth,
        )
        .background(color(Rgba {
            a: opacity * visibility,
            ..ink(&style.thumb)
        }))
        .on_mouse_down(move |event: Event<MouseEventData>| {
            event.stop_propagation();
            grab.set(Some((at(event.global_location), scrolled)));
        })
        .on_global_pointer_move(move |event: Event<PointerEventData>| {
            let Some((from, start)) = *grab.peek() else {
                return;
            };
            let moved = (at(event.global_location()) - from) * per_point;
            let next = (start as f32 - moved).clamp(-range, 0.0).round() as i32;
            if horizontal {
                inner.scroll_to_x(next);
            } else {
                inner.scroll_to_y(next);
            }
        })
        .on_global_pointer_up(move |_| grab.set_if_modified(None))
    });
    ScrollBarParts {
        reserved,
        track,
        thumb,
    }
}

forward_overrides!(ScrollView);

#[derive(Clone, Copy)]
pub(crate) struct InScrollView;

impl Component for ScrollView {
    forward_overrides!();

    fn render(&self) -> impl IntoElement {
        use_provide_context(|| InScrollView);
        let style: ScrollViewStyle = resolve(&self.style);
        let own = use_scroll_controller();
        let controller = self.controller.unwrap_or(own);
        provide_context(controller);
        let horizontal = self.direction == Direction::Horizontal;
        let (mut viewport, mut content) = (controller.viewport, controller.content);
        let (scrolled_x, scrolled_y): (i32, i32) = controller.into();
        let scrolled = if horizontal { scrolled_x } else { scrolled_y };
        let along = move |(width, height): (f32, f32)| if horizontal { width } else { height };
        let size = |area: Area| (area.width(), area.height());
        let insets = crate::modifiers::use_safe_area_insets();
        // An inspector over the trailing edge ends the range and the bars at it, as AppKit's `contentInsets`; the content still draws under it.
        let (bars_inset, cross) = if horizontal {
            ((0.0, insets.trailing), 0.0)
        } else {
            ((insets.top, insets.bottom), insets.trailing)
        };
        let bars = use_scroll_bar(
            controller,
            horizontal,
            self.scroll_bar,
            self.autohides,
            &style,
            bars_inset,
            cross,
        );
        let elastic = use_elastic(controller);
        use_scroll_position(controller, self.position);
        use_scroll_events(
            controller,
            self.on_geometry_change.clone(),
            self.on_phase_change.clone(),
        );
        let frames = try_consume_root_context::<crate::titlebar::ScrollFrames>();
        use_side_effect(move || {
            let (_, scrolled_y): (i32, i32) = controller.into();
            if let Some(frames) = frames {
                frames.report_scrolled(viewport, scrolled_y < 0);
            }
        });
        use_drop(move || {
            if let Some(frames) = frames {
                frames.forget(viewport);
            }
        });
        let reserved = bars.reserved;
        let root = rect()
            .expanded()
            .on_sized(move |event: Event<SizedEventData>| {
                viewport.set_if_modified(size(event.area));
                if let Some(frames) = frames {
                    frames.report(viewport, event.area);
                }
            })
            .child(
                rect()
                    .expanded()
                    .overflow(Overflow::Clip)
                    .maybe(horizontal, |el| el.offset_x(elastic.shift()))
                    .maybe(!horizontal, |el| el.offset_y(elastic.shift()))
                    .child(Viewport {
                        controller,
                        elastic: elastic.clone(),
                        direction: self.direction,
                        // The bars' insets end at this view: a scroll view inside its content scrolls clear of them already.
                        child: crate::environment::EnvironmentScope::new(
                            match horizontal {
                                true => SafeAreaInsets {
                                    trailing: 0.0,
                                    ..insets
                                },
                                false => SafeAreaInsets {
                                    top: 0.0,
                                    bottom: 0.0,
                                    ..insets
                                },
                            },
                            rect()
                                .direction(self.direction)
                                .maybe(!horizontal, |el| el.width(Size::fill()))
                                // A legacy scroller takes its track from the content, as AppKit's; the viewport ignores a margin.
                                .padding(if horizontal {
                                    Gaps::new(0.0, insets.trailing, reserved, 0.0)
                                } else {
                                    Gaps::new(insets.top, reserved, insets.bottom, 0.0)
                                })
                                // A finger scrolls a disabled view, as the wheel does.
                                .with(|el| {
                                    let pan = elastic.pan(controller, horizontal);
                                    attach(el, pan, Priority::Normal, true)
                                })
                                .on_sized(move |event: Event<SizedEventData>| {
                                    content.set_if_modified(size(event.area));
                                    controller.set_origin(event.area, (insets.top, insets.bottom));
                                })
                                .children(self.children.clone()),
                        )
                        .into_element(),
                    }),
            )
            .maybe_child((self.edge_effect && scrolled < 0).then(|| {
                if horizontal {
                    edge_fade(&style, FadedEdge::Left)
                } else {
                    edge_fade(&style, FadedEdge::Top)
                }
            }))
            .maybe_child(
                (self.edge_effect
                    && horizontal
                    && along(*content.read()) - along(*viewport.read()) + scrolled as f32 >= 1.0)
                    .then(|| edge_fade(&style, FadedEdge::Right)),
            )
            .maybe_child(self.top_line.then(|| {
                let paints = Paints::current(ControlState::default());
                Divider::new()
                    .position(Position::new_absolute().top(0.0).left(0.0))
                    .layer(THUMB_LAYER)
                    .background(color(
                        paints.color(style.top_line.resolve(ControlState::default())),
                    ))
            }))
            .maybe_child(bars.track)
            .maybe_child(bars.thumb);
        self.overrides.apply(root)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::time::Duration;

    use freya_testing::{TestingRunner, prelude::*};
    use torin::prelude::{CursorPoint, Size2D};

    use crate::prelude::*;

    thread_local! {
        static SCROLLED: Cell<f32> = const { Cell::new(0.0) };
        static CONTENT_END: Cell<f32> = const { Cell::new(0.0) };
    }

    // A sideways scroll view under an inspector 100 pt wide, asked to show its end.
    fn under_an_inspector() -> impl IntoElement {
        let shown = use_state(|| ScrollPosition::edge(Edge::Trailing));
        let content = rect()
            .width(Size::px(1000.0))
            .height(Size::px(50.0))
            .on_sized(|event: Event<SizedEventData>| CONTENT_END.set(event.area.max_x()));
        crate::environment::EnvironmentScope::new(
            SafeAreaInsets {
                trailing: 100.0,
                ..SafeAreaInsets::default()
            },
            ScrollView::new()
                .direction(Direction::Horizontal)
                .expanded()
                .scroll_position(shown)
                .child(content),
        )
    }

    #[test]
    fn a_sideways_scroll_view_ends_its_range_at_an_inspector_over_its_trailing_edge() {
        let (mut window, _) =
            TestingRunner::new(under_an_inspector, Size2D::new(400.0, 100.0), |_| {}, 1.0);
        for _ in 0..4 {
            window.sync_and_update();
        }
        assert_eq!(CONTENT_END.get(), 300.0);
    }

    thread_local! {
        static POSITION: Cell<Option<State<ScrollPosition>>> = const { Cell::new(None) };
    }

    fn positioned() -> impl IntoElement {
        let position = use_state(ScrollPosition::default);
        POSITION.set(Some(position));
        ScrollView::new()
            .expanded()
            .scroll_position(position)
            .on_scroll_geometry_change(|geometry: ScrollGeometry| {
                SCROLLED.set(geometry.content_offset.1)
            })
            .child(rect().width(Size::fill()).height(Size::px(2000.0)))
    }

    fn open_positioned() -> (TestingRunner, State<ScrollPosition>) {
        SCROLLED.set(0.0);
        let (mut window, _) =
            TestingRunner::new(positioned, Size2D::new(1000.0, 600.0), |_| {}, 1.0);
        window.poll_n(Duration::from_millis(5), 10);
        (window, POSITION.get().expect("the position"))
    }

    fn poll_until(window: &mut TestingRunner, done: impl Fn() -> bool) {
        for _ in 0..2000 {
            if done() {
                return;
            }
            window.poll_n(Duration::from_millis(5), 1);
        }
        panic!("it never happened");
    }

    #[test]
    fn a_scroll_position_set_with_an_animation_does_not_jump_to_its_end() {
        let (mut window, mut position) = open_positioned();
        let slow = Animation::Custom {
            duration_ms: 60_000,
            curve: |time| time,
        };
        window.run_in(|| with_animation(slow, || position.set(ScrollPosition::at(0.0, 600.0))));
        poll_until(&mut window, || SCROLLED.get() > 0.0);
        window.poll(Duration::from_millis(5), Duration::from_millis(300));
        assert!(SCROLLED.get() < 300.0, "{}", SCROLLED.get());
        assert!(!window.run_in(|| position.peek().is_positioned_by_user()));
    }

    #[test]
    fn a_scroll_position_set_with_an_animation_arrives() {
        let (mut window, mut position) = open_positioned();
        let quick = Animation::Ease { duration_ms: 200 };
        window.run_in(|| with_animation(quick, || position.set(ScrollPosition::at(0.0, 600.0))));
        poll_until(&mut window, || SCROLLED.get() == 600.0);
    }

    #[test]
    fn the_first_turn_of_the_wheel_moves_a_view_with_a_scroll_position() {
        let (mut window, position) = open_positioned();
        scroll(&mut window, WheelSource::Line, TouchPhase::Moved, -30.0);
        poll_until(&mut window, || SCROLLED.get() == 30.0);
        assert!(window.run_in(|| position.peek().is_positioned_by_user()));
    }

    #[test]
    fn a_scroll_bar_fades_in_at_its_own_pace_inside_with_animation() {
        crate::animation::set_animation_speed(0.02);
        let (mut window, mut position) = open_positioned();
        let quick = Animation::Ease { duration_ms: 10 };
        window.run_in(|| with_animation(quick, || position.set(ScrollPosition::at(0.0, 600.0))));
        while SCROLLED.get() == 0.0 {
            window.run_in(|| with_animation(quick, || ()));
            window.poll_n(Duration::from_millis(5), 1);
        }
        window.poll(Duration::from_millis(5), Duration::from_millis(1000));
        let style: ScrollViewStyle = window.run_in(|| resolve(&Theme::tengen()));
        let ink = window.find(|node, element| {
            let area = node.layout().area;
            (area.width() == style.thumb_width && area.height() >= style.min_thumb_length)
                .then(|| element.style().background.clone())
        });
        let Some(Fill::Color(ink)) = ink else {
            panic!("no thumb")
        };
        assert!(f32::from(ink.a()) < 128.0 * style.thumb_opacity, "{ink:?}");
    }

    fn window() -> impl IntoElement {
        let detail = rect()
            .width(Size::fill())
            .height(Size::fill())
            .child(
                ScrollView::new()
                    .expanded()
                    .on_scroll_geometry_change(|geometry: ScrollGeometry| {
                        SCROLLED.set(geometry.content_offset.1)
                    })
                    .child(rect().width(Size::fill()).height(Size::px(2000.0))),
            )
            .safe_area_bar(VerticalEdge::Top, Titlebar::new().title("Window"));
        SplitView::new(Sidebar::new(), detail).inspector(rect().expanded(), true)
    }

    fn scroll(window: &mut TestingRunner, source: WheelSource, phase: TouchPhase, delta_y: f64) {
        scroll_both(window, source, phase, (0.0, delta_y));
    }

    fn scroll_both(
        window: &mut TestingRunner,
        source: WheelSource,
        phase: TouchPhase,
        delta: (f64, f64),
    ) {
        window.send_event(PlatformEvent::Wheel {
            name: WheelEventName::Wheel,
            scroll: CursorPoint::from(delta),
            cursor: CursorPoint::from((480.0, 300.0)),
            source,
            phase,
        });
        window.sync_and_update();
        window.sync_and_update();
    }

    #[test]
    fn a_negative_delta_scrolls_content_under_a_toolbar_beside_an_inspector_towards_the_end() {
        let (mut window, _) = TestingRunner::new(window, Size2D::new(1000.0, 600.0), |_| {}, 1.0);
        window.sync_and_update();
        scroll(&mut window, WheelSource::Line, TouchPhase::Moved, -30.0);
        assert_eq!(SCROLLED.get(), 30.0);
        scroll(&mut window, WheelSource::Pixel, TouchPhase::Started, -20.0);
        scroll(&mut window, WheelSource::Pixel, TouchPhase::Moved, -20.0);
        scroll(&mut window, WheelSource::Pixel, TouchPhase::Ended, 0.0);
        assert!(SCROLLED.get() >= 70.0, "{}", SCROLLED.get());
    }

    thread_local! {
        static OUTER: Cell<Direction> = const { Cell::new(Direction::Vertical) };
        static OFFSETS: Cell<[(f32, f32); 2]> = const { Cell::new([(0.0, 0.0); 2]) };
    }

    // A view that scrolls one way inside a view that scrolls the other.
    fn crossed() -> impl IntoElement {
        let outer = OUTER.get();
        let inner = match outer {
            Direction::Vertical => Direction::Horizontal,
            Direction::Horizontal => Direction::Vertical,
        };
        let view = |place: usize, direction: Direction| {
            ScrollView::new()
                .direction(direction)
                .on_scroll_geometry_change(move |geometry: ScrollGeometry| {
                    let mut offsets = OFFSETS.get();
                    offsets[place] = geometry.content_offset;
                    OFFSETS.set(offsets);
                })
        };
        let long = || {
            rect()
                .width(Size::px(3000.0))
                .height(Size::px(3000.0))
                .into_element()
        };
        view(0, outer).expanded().child(
            rect()
                .width(Size::px(3000.0))
                .height(Size::px(3000.0))
                .child(
                    view(1, inner)
                        .width(Size::px(1000.0))
                        .height(Size::px(600.0))
                        .child(long()),
                ),
        )
    }

    #[test]
    fn a_scroll_goes_to_the_view_of_its_axis_for_the_whole_gesture() {
        for (outer, along_inner, along_outer) in [
            (Direction::Vertical, (-20.0, 0.0), (0.0, -20.0)),
            (Direction::Horizontal, (0.0, -20.0), (-20.0, 0.0)),
        ] {
            OUTER.set(outer);
            OFFSETS.set([(0.0, 0.0); 2]);
            let (mut window, _) =
                TestingRunner::new(crossed, Size2D::new(1000.0, 600.0), |_| {}, 1.0);
            window.sync_and_update();
            let moved = |place: usize| {
                let (x, y) = OFFSETS.get()[place];
                x + y
            };
            // The fingers rest, start along the outer view and stray along the inner one.
            let mut gesture = |phase, delta| {
                scroll_both(&mut window, WheelSource::Pixel, phase, delta);
            };
            gesture(TouchPhase::Started, (0.0, 0.0));
            gesture(TouchPhase::Moved, along_outer);
            gesture(TouchPhase::Moved, along_inner);
            gesture(TouchPhase::Moved, along_outer);
            gesture(TouchPhase::Ended, (0.0, 0.0));
            assert!(moved(0) >= 40.0, "{outer:?} {:?}", OFFSETS.get());
            assert_eq!(moved(1), 0.0, "{outer:?} {:?}", OFFSETS.get());

            OFFSETS.set([(0.0, 0.0); 2]);
            gesture(TouchPhase::Started, along_inner);
            gesture(TouchPhase::Moved, along_inner);
            gesture(TouchPhase::Ended, (0.0, 0.0));
            assert_eq!(moved(0), 0.0, "{outer:?} {:?}", OFFSETS.get());
            assert!(moved(1) >= 40.0, "{outer:?} {:?}", OFFSETS.get());
        }
    }
}

#[cfg(test)]
mod accessibility_actions {
    use std::cell::Cell;

    use accesskit::{Action, ActionRequest, NodeId, Role, TreeId, TreeUpdate};
    use freya_testing::{TestingRunner, prelude::*};
    use torin::prelude::Size2D;

    use crate::prelude::*;
    use crate::views::collection::CollectionView;

    thread_local! {
        static PRESSED: Cell<u32> = const { Cell::new(0) };
        static LABEL: Cell<Option<State<&'static str>>> = const { Cell::new(None) };
        static SELECTION: Cell<Option<State<Vec<usize>>>> = const { Cell::new(None) };
    }

    // What a screen reader's press reaches: the bridge hands each request to Freya's accessibility tree.
    fn click(window: &mut TestingRunner, node: NodeId) {
        window.send_accessibility_action(ActionRequest {
            action: Action::Click,
            target_tree: TreeId::ROOT,
            target_node: node,
            data: None,
        });
        window.sync_and_update();
        window.sync_and_update();
    }

    fn node(update: &TreeUpdate, role: Role, label: &str) -> NodeId {
        update
            .nodes
            .iter()
            .find(|(_, node)| node.role() == role && node.label() == Some(label))
            .map(|(id, _)| *id)
            .unwrap_or_else(|| panic!("no {role:?} {label}"))
    }

    fn button_in_scroll_view() -> impl IntoElement {
        let label = use_state(|| "Go");
        LABEL.set(Some(label));
        ScrollView::new()
            .expanded()
            .child(Button::new(*label.read()).on_press(|_| PRESSED.set(PRESSED.get() + 1)))
    }

    #[test]
    fn a_button_inside_a_scroll_view_takes_an_accessibility_press() {
        let (mut window, _) = TestingRunner::new(
            button_in_scroll_view,
            Size2D::new(300.0, 200.0),
            |_| {},
            1.0,
        );
        window.sync_and_update();
        let mut label = LABEL.get().expect("the button's label");
        // A new label redraws the button, so the update names it.
        window.run_in(|| label.set("Open"));
        let update = window.sync_and_update();
        click(&mut window, node(&update, Role::Button, "Open"));
        assert_eq!(PRESSED.get(), 1);
    }

    fn grid() -> impl IntoElement {
        let selection = use_state(Vec::<usize>::new);
        SELECTION.set(Some(selection));
        CollectionView::new("Items")
            .items(["a", "b"])
            .icons(|_| Image::system(Symbol::Folder))
            .selection(selection)
    }

    #[test]
    fn a_collection_item_takes_an_accessibility_press_as_a_click() {
        let (mut window, _) = TestingRunner::new(grid, Size2D::new(600.0, 400.0), |_| {}, 1.0);
        window.sync_and_update();
        let mut selection = SELECTION.get().expect("the grid's selection");
        // A change of selection redraws every item, so the update names them.
        window.run_in(|| selection.set(vec![0, 1]));
        let update = window.sync_and_update();
        let b = node(&update, Role::ListItem, "b");
        window.run_in(|| selection.set(Vec::new()));
        window.sync_and_update();
        click(&mut window, b);
        assert_eq!(window.run_in(|| selection.peek().clone()), vec![1]);
    }

    thread_local!(static ON: Cell<Option<State<bool>>> = const { Cell::new(None) });

    #[test]
    fn a_switch_takes_an_accessibility_press_once() {
        let (mut window, _) = TestingRunner::new(
            || {
                let on = use_state(|| false);
                ON.set(Some(on));
                Switch::new("Wi-Fi", on)
            },
            Size2D::new(300.0, 200.0),
            |_| {},
            1.0,
        );
        window.sync_and_update();
        let mut on = ON.get().expect("the switch's state");
        // A change of state redraws the switch, so the update names it.
        window.run_in(|| on.set(true));
        let update = window.sync_and_update();
        click(&mut window, node(&update, Role::Switch, "Wi-Fi"));
        assert!(!window.run_in(|| *on.peek()));
    }
}
