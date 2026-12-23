use std::borrow::Cow;
use std::time::{Duration, Instant};

use ctdesign::{PAGE_VIEW, Rgba};
use freya_core::prelude::*;
use torin::prelude::{Alignment, Content, Direction, Gaps, Position, Size, Size2D};

use crate::accessibility::AccessibilityModifiers;
use crate::animation::use_animated;
use crate::controlled::commit;
use crate::elements::{Overrides, forward_key, forward_overrides};
use crate::gesture::{DragGesture, DragValue};
use crate::i18n::text;
use crate::interaction::use_interaction;
use crate::modifiers::ViewModifiers;
use crate::styles::{Animation, Axis, ControlState, PageViewStyle, Paints, Theme, resolve};
use crate::theme::color;

/// SwiftUI's `TabView` with `.tabViewStyle(.page)`: pages side by side that a swipe, a drag, the wheel or the arrow keys turn, with
/// an indicator for each.
#[derive(PartialEq)]
pub struct PageView {
    label: Cow<'static, str>,
    selection: State<usize>,
    pages: Vec<Element>,
    axis: Axis,
    scroll_wheel: bool,
    long_swipes: bool,
    style: Theme,
    key: DiffKey,
    overrides: Overrides,
}

impl PageView {
    pub fn new(label: impl Into<Cow<'static, str>>, selection: State<usize>) -> Self {
        Self {
            label: label.into(),
            selection,
            pages: Vec::new(),
            axis: Axis::Horizontal,
            scroll_wheel: true,
            long_swipes: false,
            style: Theme::tengen(),
            key: DiffKey::None,
            overrides: Overrides::default(),
        }
    }

    pub fn page(mut self, page: impl IntoElement) -> Self {
        self.pages.push(page.into_element());
        self
    }

    /// Horizontal by default.
    pub fn axis(mut self, axis: Axis) -> Self {
        self.axis = axis;
        self
    }

    /// Whether a turn of a mouse wheel turns a page; it does by default.
    pub fn scroll_wheel(mut self, turns: bool) -> Self {
        self.scroll_wheel = turns;
        self
    }

    /// Lets one swipe go past several pages.
    pub fn long_swipes(mut self, long: bool) -> Self {
        self.long_swipes = long;
        self
    }

    pub fn style(mut self, restyle: impl Fn(PageViewStyle) -> PageViewStyle + 'static) -> Self {
        self.style = self.style.style(restyle);
        self
    }
}

forward_key!(PageView);

forward_overrides!(PageView);

fn along((x, y): (f32, f32), axis: Axis) -> f32 {
    match axis {
        Axis::Horizontal => x,
        Axis::Vertical => y,
    }
}

/// The page where a swipe from `from` that is heading `thrown` pages on ends.
fn landing(from: f32, thrown: f32, last: f32, long_swipes: bool) -> usize {
    let thrown = if long_swipes {
        thrown
    } else {
        thrown.clamp(-1.0, 1.0)
    };
    (from + thrown).round().clamp(0.0, last) as usize
}

/// Where a swipe began and where the pages are, in pages: 0.5 is halfway between the first and the second.
#[derive(Clone, Copy, PartialEq)]
struct Swipe {
    from: f32,
    at: f32,
}

impl Component for PageView {
    forward_key!();

    fn render(&self) -> impl IntoElement {
        let style: PageViewStyle = resolve(&self.style);
        let (axis, selection) = (self.axis, self.selection);
        let (scroll_wheel, long_swipes) = (self.scroll_wheel, self.long_swipes);
        let mut swipe = use_state(|| None::<Swipe>);
        let mut size = use_state(Size2D::default);
        let mut last_turn = use_state(|| None::<Instant>);

        let follows = swipe.read().is_some();
        let last = self.pages.len().saturating_sub(1) as f32;
        let place = swipe
            .read()
            .map_or(*selection.read() as f32, |swipe| swipe.at)
            .min(last);
        let progress = use_animated(
            place,
            if follows {
                Animation::None
            } else {
                style.animation
            },
        );
        let current = place.round() as usize;
        let Size2D { width, height, .. } = *size.read();
        let length = along((width, height), axis).max(1.0);

        let mut begin = move |from: f32| {
            let begun = swipe.peek().unwrap_or(Swipe { from, at: from });
            swipe.set_if_modified(Some(begun));
            begun
        };
        let mut follow = move |to: f32| {
            let swiped = *swipe.peek();
            if let Some(Swipe { from, .. }) = swiped {
                swipe.set_if_modified(Some(Swipe {
                    from,
                    at: to.clamp(0.0, last),
                }));
            }
        };
        let mut release = move |thrown: Option<f32>| {
            let Some(Swipe { from, at }) = *swipe.peek() else {
                return;
            };
            swipe.set(None);
            let thrown = thrown.unwrap_or(at - from);
            commit(selection, landing(from, thrown, last, long_swipes));
        };

        let pages = self.pages.iter().enumerate().map(|(index, page)| {
            let at = (index as f32 - progress) * length;
            let (left, top) = match axis {
                Axis::Horizontal => (at, 0.0),
                Axis::Vertical => (0.0, at),
            };
            rect()
                .key(index)
                .position(Position::new_absolute().left(left).top(top))
                .width(Size::px(width))
                .height(Size::px(height))
                .center()
                .accessibility_hidden(current != index)
                .child(page.clone())
        });
        let (fill, rest) = (Size::fill(), Size::flex(1.0));
        let (direction, pages_width, pages_height) = match axis {
            Axis::Horizontal => (Direction::Vertical, fill, rest),
            Axis::Vertical => (Direction::Horizontal, rest, fill),
        };
        let viewport = rect()
            .width(pages_width)
            .height(pages_height)
            .overflow(Overflow::Clip)
            .on_sized(move |event: Event<SizedEventData>| size.set_if_modified(event.area.size))
            .gesture(
                DragGesture::new()
                    .minimum_distance(PAGE_VIEW.drag_distance)
                    .on_changed(move |value: DragValue| {
                        let Swipe { from, .. } = begin(progress);
                        follow(from - along(value.translation, axis) / length);
                    })
                    .on_ended(move |value: DragValue| {
                        release(Some(
                            -along(value.predicted_end_translation(), axis) / length,
                        ));
                    }),
            )
            .child(
                rect()
                    .expanded()
                    // A drag that ends on a control does not press it.
                    .interactive(!follows)
                    .children(pages),
            );
        let strip = Size::px(style.strip);
        let root = rect()
            .expanded()
            .direction(direction)
            .content(Content::Flex)
            .on_wheel(move |event: Event<WheelEventData>| {
                let delta = (event.delta_x as f32, event.delta_y as f32);
                match (event.source, event.phase) {
                    (WheelSource::Line, _) => {
                        let delta = if delta.1 == 0.0 { delta.0 } else { delta.1 };
                        // One turn of a mouse wheel sends several events.
                        let rests = last_turn.peek().is_none_or(|turn| {
                            turn.elapsed() >= Duration::from_millis(PAGE_VIEW.wheel_rest_ms)
                        });
                        if scroll_wheel && delta != 0.0 && rests {
                            last_turn.set(Some(Instant::now()));
                            commit(selection, landing(place, -delta.signum(), last, false));
                        }
                    }
                    (_, TouchPhase::Ended | TouchPhase::Cancelled) => release(None),
                    _ => {
                        let swiped = *swipe.peek();
                        let swipe = swiped.unwrap_or_else(|| Swipe {
                            at: progress,
                            ..begin(progress.round())
                        });
                        let to = swipe.at - along(delta, axis) / length;
                        follow(if long_swipes {
                            to
                        } else {
                            to.clamp(swipe.from - 1.0, swipe.from + 1.0)
                        });
                    }
                }
            })
            .child(rect().width(strip.clone()).height(strip).interactive(false))
            .child(viewport)
            .child(PageIndicators {
                label: self.label.clone(),
                selection,
                progress,
                current,
                count: self.pages.len(),
                axis,
                style: self.style.clone(),
            });
        self.overrides.apply(root)
    }
}

#[derive(PartialEq)]
struct PageIndicators {
    label: Cow<'static, str>,
    selection: State<usize>,
    progress: f32,
    current: usize,
    count: usize,
    axis: Axis,
    style: Theme,
}

impl Component for PageIndicators {
    fn render(&self) -> impl IntoElement {
        let style: PageViewStyle = resolve(&self.style);
        let interaction = use_interaction();
        let (selection, current, count) = (self.selection, self.current, self.count);
        let turn = move |by: f32| {
            let last = count.saturating_sub(1) as f32;
            commit(selection, landing(current as f32, by, last, false));
        };
        let state = ControlState::default();
        let ink = Paints::current(state).color(style.indicator.resolve(state));
        let (long, short) = style.indicator_size;
        let strip = Size::px(style.strip);
        let (width, height, direction, strip_width, strip_height) = match self.axis {
            Axis::Horizontal => (long, short, Direction::Horizontal, Size::fill(), strip),
            Axis::Vertical => (short, long, Direction::Vertical, strip, Size::fill()),
        };
        let (rest, lit) = style.indicator_opacity;
        let marks = (0..count).map(|index| {
            let near = (1.0 - (self.progress - index as f32).abs()).max(0.0);
            rect()
                .key(index)
                .width(Size::px(width))
                .height(Size::px(height))
                .corner_radius(short.min(long) / 2.0)
                .background(color(Rgba {
                    a: ink.a * (rest + (lit - rest) * near),
                    ..ink
                }))
        });
        let indicators = interaction
            .attach(rect(), true)
            .a11y_role(AccessibilityRole::Slider)
            .a11y_alt(&*self.label)
            .a11y_builder(move |node| {
                node.set_value(text!(
                    "page-of",
                    page = (current + 1).to_string(),
                    pages = count.to_string()
                ));
                node.add_action(AccessibilityAction::Increment);
                node.add_action(AccessibilityAction::Decrement);
            })
            .on_accessibility_action(
                move |event: Event<AccessibilityActionEventData>| match event.action {
                    AccessibilityAction::Increment => turn(1.0),
                    AccessibilityAction::Decrement => turn(-1.0),
                    _ => {}
                },
            )
            .on_key_down(move |event: Event<KeyboardEventData>| {
                let by = match event.key {
                    Key::Named(NamedKey::ArrowRight | NamedKey::ArrowDown) => 1.0,
                    Key::Named(NamedKey::ArrowLeft | NamedKey::ArrowUp) => -1.0,
                    _ => return,
                };
                event.stop_propagation();
                event.prevent_default();
                turn(by);
            })
            .direction(direction)
            .cross_align(Alignment::Center)
            .main_align(Alignment::Center)
            .spacing(style.indicator_spacing)
            .padding(Gaps::new_all(PAGE_VIEW.padding))
            .min_width(Size::px(PAGE_VIEW.min_target))
            .min_height(Size::px(PAGE_VIEW.min_target))
            .children(marks);
        rect()
            .width(strip_width)
            .height(strip_height)
            .center()
            .child(interaction.focus_ring(indicators, PAGE_VIEW.min_target / 2.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_swipe_turns_one_page_unless_long_swipes_are_on() {
        assert_eq!(landing(0.0, 0.4, 2.0, false), 0);
        assert_eq!(landing(0.0, 0.6, 2.0, false), 1);
        assert_eq!(landing(0.0, 2.2, 2.0, false), 1);
        assert_eq!(landing(0.0, 2.2, 2.0, true), 2);
        assert_eq!(landing(2.0, -5.0, 2.0, true), 0);
        assert_eq!(landing(2.0, 1.0, 2.0, false), 2);
    }
}
