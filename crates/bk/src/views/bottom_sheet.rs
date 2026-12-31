use std::borrow::Cow;

use ctdesign::{BODY, BOTTOM_SHEET, Rgba};
use freya_core::prelude::*;
use torin::prelude::{Alignment, Position, Size};

use crate::accessibility::AccessibilityModifiers;
use crate::animation::use_animated;
use crate::elements::{Text, forward_key};
use crate::gesture::{DragGesture, DragValue, use_gesture_state};
use crate::interaction::use_interaction;
use crate::modifiers::ViewModifiers;
use crate::shapes::ShapeModifiers;
use crate::styles::{
    Animation, BottomSheetStyle, ControlState, CornerStyle, Painted, Paints, Shape, Theme, resolve,
};
use crate::theme::color;

/// A height where a [`BottomSheet`] stops, as SwiftUI's `PresentationDetent`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PresentationDetent {
    /// Half of the view.
    Medium,
    /// All of the view but `BottomSheetStyle::margin`.
    Large,
    Fraction(f32),
    Height(f32),
}

/// A sheet that comes from the bottom of a view and follows a drag, as SwiftUI's `.sheet` with
/// `.presentationDetents(_:)`. A drag down, a press outside or `is_presented` closes it.
#[derive(PartialEq)]
pub struct BottomSheet {
    label: Cow<'static, str>,
    is_presented: State<bool>,
    sheet: Element,
    content: Option<Element>,
    bar: Option<Cow<'static, str>>,
    detents: Vec<PresentationDetent>,
    style: Theme,
    key: DiffKey,
}

impl BottomSheet {
    pub fn new(
        label: impl Into<Cow<'static, str>>,
        is_presented: State<bool>,
        sheet: impl IntoElement,
    ) -> Self {
        Self {
            label: label.into(),
            is_presented,
            sheet: sheet.into_element(),
            content: None,
            bar: None,
            detents: vec![PresentationDetent::Large],
            style: Theme::tengen(),
            key: DiffKey::None,
        }
    }

    /// The view the sheet covers.
    pub fn child(mut self, content: impl IntoElement) -> Self {
        self.content = Some(content.into_element());
        self
    }

    /// A bar with `title` that stays at the bottom while the sheet is closed; a press or a drag up opens the sheet.
    pub fn bar(mut self, title: impl Into<Cow<'static, str>>) -> Self {
        self.bar = Some(title.into());
        self
    }

    /// The heights a drag stops at; the sheet opens at the lowest. Only `Large` by default.
    pub fn presentation_detents(
        mut self,
        detents: impl IntoIterator<Item = PresentationDetent>,
    ) -> Self {
        self.detents = detents.into_iter().collect();
        self
    }

    pub fn style(
        mut self,
        restyle: impl Fn(BottomSheetStyle) -> BottomSheetStyle + 'static,
    ) -> Self {
        self.style = self.style.style(restyle);
        self
    }
}

/// The heights the sheet stops at, from the closed one up. A place counts stops: 0.5 is halfway to the lowest detent.
#[derive(Clone, PartialEq)]
struct Stops(Vec<f32>);

impl Stops {
    fn new(closed: f32, available: f32, margin: f32, detents: &[PresentationDetent]) -> Self {
        let room = (available - margin).max(closed + 1.0);
        let mut stops: Vec<f32> = detents
            .iter()
            .map(|detent| match *detent {
                PresentationDetent::Medium => available / 2.0,
                PresentationDetent::Large => room,
                PresentationDetent::Fraction(fraction) => available * fraction,
                PresentationDetent::Height(height) => height,
            })
            .map(|height| height.max(closed + 1.0).min(room))
            .collect();
        stops.push(closed);
        stops.sort_by(f32::total_cmp);
        stops.dedup();
        Self(stops)
    }

    fn last(&self) -> usize {
        self.0.len() - 1
    }

    /// The height a drag down by `drag` leaves of the sheet at `stop`.
    fn dragged(&self, stop: usize, drag: f32) -> f32 {
        (self.0[stop.min(self.last())] - drag).clamp(self.0[0], self.0[self.last()])
    }

    fn place(&self, height: f32) -> f32 {
        let above = self.0.partition_point(|stop| *stop < height);
        if above == 0 || self.last() == 0 {
            return 0.0;
        }
        let above = above.min(self.last());
        let below = self.0[above - 1];
        (above - 1) as f32 + (height - below) / (self.0[above] - below)
    }

    /// A spring may pass either end.
    fn height(&self, place: f32) -> f32 {
        if self.last() == 0 {
            return self.0[0];
        }
        let below = (place.max(0.0) as usize).min(self.last() - 1);
        let (low, high) = (self.0[below], self.0[below + 1]);
        low + (place - below as f32) * (high - low)
    }

    /// The stop nearest to where a drag is heading.
    fn landing(&self, stop: usize, heading: f32) -> usize {
        let height = self.dragged(stop, heading);
        let distance = |index: &usize| (self.0[*index] - height).abs();
        (0..self.0.len())
            .min_by(|a, b| distance(a).total_cmp(&distance(b)))
            .unwrap_or_default()
    }
}

fn cover() -> Rect {
    rect()
        .position(Position::new_absolute().top(0.0).left(0.0))
        // Freya's fill is only the room that the views before leave.
        .width(Size::percent(100.0))
        .height(Size::percent(100.0))
}

forward_key!(BottomSheet);

impl Component for BottomSheet {
    forward_key!();

    fn render(&self) -> impl IntoElement {
        let style: BottomSheetStyle = resolve(&self.style);
        let mut is_presented = self.is_presented;
        let drag = use_gesture_state(None::<f32>);
        let mut available = use_state(|| 0.0f32);
        let mut detent = use_state(|| 1usize);
        let open = *is_presented.read();
        use_side_effect_with_deps(&open, move |open| {
            if !open {
                detent.set_if_modified(1);
            }
        });

        let closed = self.bar.as_ref().map_or(0.0, |_| style.bar_height);
        let stops = Stops::new(closed, *available.read(), style.margin, &self.detents);
        let stop = if open { *detent.read() } else { 0 };
        // The place springs, not the height, so the sheet follows a window that changes its size at once.
        let place = use_animated(
            stops.place(stops.dragged(stop, drag.get().unwrap_or_default())),
            if drag.get().is_some() {
                Animation::None
            } else {
                style.animation
            },
        );
        let height = stops.height(place).max(0.0);
        let shown = place.clamp(0.0, 1.0);
        let radius = style.radius * shown;
        let shape = Shape::UnevenRoundedRectangle {
            top_leading: radius,
            top_trailing: radius,
            bottom_leading: 0.0,
            bottom_trailing: 0.0,
            style: CornerStyle::Continuous,
        };
        let state = ControlState::default();
        let paints = Paints::current(state);
        let scrim = paints.color(style.scrim.resolve(state));
        let grabber = style.drag_indicator.as_ref().map(|ink| {
            let (width, height) = BOTTOM_SHEET.grabber.into();
            rect()
                .position(
                    Position::new_absolute()
                        .top(BOTTOM_SHEET.grabber_top)
                        .left(0.0),
                )
                .width(Size::fill())
                .cross_align(Alignment::Center)
                .interactive(false)
                .child(
                    rect()
                        .width(Size::px(width))
                        .height(Size::px(height))
                        .corner_radius(height / 2.0)
                        .background(color(paints.color(ink))),
                )
        });
        let bar = self.bar.clone().map(|title| {
            rect()
                .width(Size::fill())
                .opacity(1.0 - (place * 3.0).clamp(0.0, 1.0))
                // A drag that ends on the bar is no click.
                .interactive(!open && drag.get().is_none())
                .accessibility_hidden(open)
                .child(SheetBar {
                    title,
                    height: style.bar_height,
                    is_presented,
                })
        });
        let sheet = (shown > 0.0).then(|| {
            cover()
                .opacity(shown)
                .interactive(open)
                .accessibility_hidden(!open)
                .a11y_role(AccessibilityRole::Dialog)
                .a11y_alt(&*self.label)
                .a11y_builder(|node| node.set_modal())
                .child(self.sheet.clone())
                .maybe_child(grabber)
        });
        let panel = rect()
            .position(Position::new_absolute().bottom(0.0).left(0.0))
            // Freya paints the views of one layer in any order.
            .layer(1)
            .width(Size::fill())
            .height(Size::px(height))
            .painted(&paints, &style.background)
            .clip_shape(shape)
            .map(style.border.as_ref(), |panel, (ink, width)| {
                panel.border(
                    Border::new()
                        .width(*width)
                        .alignment(BorderAlignment::Center)
                        .fill(color(paints.color(ink))),
                )
            })
            .high_priority_gesture(
                DragGesture::new()
                    .minimum_distance(BOTTOM_SHEET.drag_distance)
                    .updating(drag, |value, drag| *drag = Some(value.translation.1))
                    .on_ended(move |value: DragValue| {
                        let landing = stops.landing(stop, value.predicted_end_translation().1);
                        if landing > 0 {
                            detent.set_if_modified(landing);
                        }
                        is_presented.set_if_modified(landing > 0);
                    }),
            )
            .maybe_child(bar)
            .maybe_child(sheet);
        rect()
            .expanded()
            .overflow(Overflow::Clip)
            .on_sized(move |event: Event<SizedEventData>| {
                available.set_if_modified(event.area.height())
            })
            .maybe_child(self.content.clone().map(|content| {
                rect()
                    .expanded()
                    .padding((0.0, 0.0, closed, 0.0))
                    .interactive(!open)
                    .accessibility_hidden(open)
                    .child(content)
            }))
            .child(
                cover()
                    .layer(Layer::Overlay)
                    .child(
                        cover()
                            .background(color(Rgba {
                                a: scrim.a * shown,
                                ..scrim
                            }))
                            .interactive(open)
                            .on_pointer_press(move |_| is_presented.set(false)),
                    )
                    .maybe_child((height > 0.0).then_some(panel)),
            )
    }
}

#[derive(PartialEq)]
struct SheetBar {
    title: Cow<'static, str>,
    height: f32,
    is_presented: State<bool>,
}

impl Component for SheetBar {
    fn render(&self) -> impl IntoElement {
        let mut is_presented = self.is_presented;
        let interaction = use_interaction();
        interaction.inner_focus_ring(
            interaction
                .attach(rect(), !*is_presented.read())
                .a11y_role(AccessibilityRole::Button)
                .a11y_alt(&*self.title)
                .width(Size::fill())
                .height(Size::px(self.height))
                .center()
                .on_press(move |_| is_presented.set(true))
                .child(Text::new(self.title.clone()).font(BODY).line_limit(1)),
        )
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use freya_testing::TestingRunner;
    use torin::prelude::Size2D;

    use super::*;

    #[test]
    fn a_drag_moves_the_sheet_between_its_bar_and_its_highest_detent() {
        let stops = Stops::new(46.0, 560.0, 60.0, &[PresentationDetent::Large]);
        assert_eq!(stops.dragged(0, 100.0), 46.0);
        assert_eq!(stops.dragged(0, -100.0), 146.0);
        assert_eq!(stops.dragged(1, -100.0), 500.0);
        assert_eq!(stops.place(500.0), 1.0);
        assert_eq!(stops.height(0.5), 273.0);
        let unmeasured = Stops::new(46.0, 0.0, 60.0, &[PresentationDetent::Large]);
        assert_eq!(unmeasured.place(46.0), 0.0);
    }

    #[test]
    fn a_sheet_ends_at_the_detent_nearest_to_where_a_drag_heads() {
        let detents = [PresentationDetent::Large, PresentationDetent::Medium];
        let stops = Stops::new(0.0, 560.0, 60.0, &detents);
        assert_eq!(stops.landing(0, -130.0), 0);
        assert_eq!(stops.landing(0, -150.0), 1);
        assert_eq!(stops.landing(1, -120.0), 2);
        assert_eq!(stops.landing(2, 400.0), 0);
        assert_eq!(stops.height(1.5), 390.0);
    }
    thread_local! {
        static OPEN: Cell<Option<State<bool>>> = const { Cell::new(None) };
        static PRESSES: Cell<u32> = const { Cell::new(0) };
    }

    #[test]
    fn a_closed_sheet_lets_presses_through_and_one_outside_closes_it() {
        let (mut window, _) = TestingRunner::new(
            || {
                let open = use_state(|| false);
                OPEN.set(Some(open));
                let content = rect()
                    .expanded()
                    .on_press(|_| PRESSES.set(PRESSES.get() + 1));
                BottomSheet::new("Sheet", open, rect()).child(content)
            },
            Size2D::new(300.0, 400.0),
            |_| {},
            1.0,
        );
        window.sync_and_update();
        let outside = (150.0, 20.0);
        window.click_cursor(outside);
        window.sync_and_update();
        assert_eq!(PRESSES.get(), 1);
        let mut open = OPEN.get().expect("the sheet's state");
        window.run_in(|| open.set(true));
        window.sync_and_update();
        window.click_cursor(outside);
        window.sync_and_update();
        assert!(!window.run_in(|| *open.peek()));
        assert_eq!(PRESSES.get(), 1);
    }
}
