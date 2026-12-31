use crate::accessibility::adjustable;
use crate::elements::{Overrides, forward_overrides};
use crate::interaction::window_shows_focus;
use crate::styles::{
    ControlState, Paints, ShapeStyle, SplitPanesStyle, StateValue, Theme, resolve,
};
use ctdesign::{SPLIT_PANES, SPLIT_VIEW};
use freya_core::prelude::*;
use std::borrow::Cow;
use std::rc::Rc;
use torin::prelude::{Content, Direction, Gaps, Position, Size};

#[derive(PartialEq)]
pub struct SplitPanes {
    label: Cow<'static, str>,
    direction: Direction,
    panes: Vec<Element>,
    ratios: Vec<f32>,
    on_ratios: Option<Callback<Vec<f32>, ()>>,
    style: Theme,
    overrides: Overrides,
}

impl SplitPanes {
    pub fn new(label: impl Into<Cow<'static, str>>, direction: Direction) -> Self {
        Self {
            label: label.into(),
            direction,
            panes: Vec::new(),
            ratios: Vec::new(),
            on_ratios: None,
            style: Theme::tengen(),
            overrides: Overrides::default(),
        }
    }

    pub fn style(mut self, restyle: impl Fn(SplitPanesStyle) -> SplitPanesStyle + 'static) -> Self {
        self.style = self.style.style(restyle);
        self
    }

    pub fn pane(mut self, pane: impl IntoElement) -> Self {
        self.panes.push(pane.into_element());
        self
    }

    pub fn ratios(mut self, ratios: Vec<f32>) -> Self {
        self.ratios = ratios;
        self
    }

    pub fn on_ratios(mut self, callback: impl Into<Callback<Vec<f32>, ()>>) -> Self {
        self.on_ratios = Some(callback.into());
        self
    }
}

forward_overrides!(SplitPanes);

impl Component for SplitPanes {
    forward_overrides!();

    fn render(&self) -> impl IntoElement {
        let style: SplitPanesStyle = resolve(&self.style);
        let mut length = use_state(|| 0.0f32);
        let direction = self.direction;
        let horizontal = direction == Direction::Horizontal;
        let count = self.panes.len();
        let ratios: Vec<f32> = if self.ratios.len() == count {
            self.ratios.clone()
        } else {
            vec![1.0 / count.max(1) as f32; count]
        };
        let shares = if horizontal {
            ratios.clone()
        } else {
            let free = *length.read() - style.divider_width * count.saturating_sub(1) as f32;
            let scale = *Platform::get().current_window().scale_factor.read() as f32;
            stacked_shares(&ratios, free, scale)
        };
        let row = rect()
            .a11y_role(AccessibilityRole::Group)
            .a11y_alt(&*self.label)
            .expanded()
            .direction(direction)
            .content(Content::flex())
            .on_sized(move |event: Event<SizedEventData>| {
                let area = event.data().area;
                length.set_if_modified(if horizontal {
                    area.width()
                } else {
                    area.height()
                });
            })
            .children(self.panes.iter().enumerate().flat_map(|(index, pane)| {
                let on_ratios = self.on_ratios.clone();
                let on_center = self.on_ratios.clone();
                let divider_width = style.divider_width;
                let divider = (index > 0).then(|| {
                    let pair = ratios.clone();
                    Divider {
                        label: self.label.clone(),
                        place: index - 1,
                        resizable: self.on_ratios.is_some(),
                        direction,
                        ratios: ratios.clone(),
                        thickness: divider_width,
                        paint: style.divider.clone(),
                        on_center: Callback::new(move |()| {
                            if let Some(on_center) = &on_center {
                                on_center.call(centered(&pair, index - 1));
                            }
                        }),
                        on_drag: Callback::new(move |(ratios, delta): (Vec<f32>, f32)| {
                            let free = *length.peek() - divider_width * (count - 1) as f32;
                            if let (Some(on_ratios), true) = (&on_ratios, free > 0.0) {
                                on_ratios.call(dragged(&ratios, index - 1, delta, free));
                            }
                        }),
                    }
                    .into_element()
                });
                let cell = rect().overflow(Overflow::Clip).child(pane.clone());
                let cell = if horizontal {
                    cell.width(Size::flex(shares[index])).height(Size::fill())
                } else {
                    cell.height(Size::flex(shares[index])).width(Size::fill())
                };
                divider.into_iter().chain([cell.into_element()])
            }));
        self.overrides.apply(row)
    }
}

/// Heights in whole device pixels: a divider halfway between two goes to the upper one, as in `VSplitView`; the layout
/// takes one between side-by-side panes to the right, as `HSplitView` does.
fn stacked_shares(ratios: &[f32], free: f32, scale: f32) -> Vec<f32> {
    let total: f32 = ratios.iter().sum();
    if !(free > 0.0 && total > 0.0) {
        return ratios.to_vec();
    }
    let (mut share, mut top) = (0.0, 0.0);
    ratios
        .iter()
        .map(|ratio| {
            share += ratio;
            let bottom = (free * share / total * scale - 0.5).ceil() / scale;
            let height = bottom - top;
            top = bottom;
            height
        })
        .collect()
}

/// The two panes beside `divider` with half their room each, as a double click on the divider leaves them.
fn centered(ratios: &[f32], divider: usize) -> Vec<f32> {
    let half = (ratios[divider] + ratios[divider + 1]) / 2.0;
    let mut next = ratios.to_vec();
    next[divider] = half;
    next[divider + 1] = half;
    next
}

fn dragged(ratios: &[f32], divider: usize, delta: f32, free: f32) -> Vec<f32> {
    let total: f32 = ratios.iter().sum();
    let pair = ratios[divider] + ratios[divider + 1];
    if !(total.is_finite() && pair > 0.0) {
        return ratios.to_vec();
    }
    let minimum = (SPLIT_PANES.pane_min / free * total).min(pair / 2.0);
    let shift = delta / free * total;
    let left = (ratios[divider] + shift).clamp(minimum, pair - minimum);
    let mut next = ratios.to_vec();
    next[divider] = left;
    next[divider + 1] = pair - left;
    next
}

#[derive(PartialEq)]
struct Divider {
    label: Cow<'static, str>,
    place: usize,
    resizable: bool,
    direction: Direction,
    ratios: Vec<f32>,
    thickness: f32,
    paint: StateValue<ShapeStyle>,
    on_center: Callback<(), ()>,
    on_drag: Callback<(Vec<f32>, f32), ()>,
}

impl Component for Divider {
    fn render(&self) -> impl IntoElement {
        let mut grabbed = use_state(|| None::<(f32, Vec<f32>)>);
        let mut hovered = use_state(|| false);
        let on_center = self.on_center.clone();
        let horizontal = self.direction == Direction::Horizontal;
        let below_bars = crate::modifiers::use_safe_area_insets().top;
        let ratios = self.ratios.clone();
        let on_drag = self.on_drag.clone();
        let along = move |(x, y): (f64, f64)| if horizontal { x } else { y } as f32;
        let icon = if horizontal {
            CursorIcon::ColResize
        } else {
            CursorIcon::RowResize
        };
        let state = ControlState {
            hovered: *hovered.read(),
            pressed: grabbed.read().is_some(),
            ..ControlState::default()
        };
        let id = use_a11y();
        let focused = matches!(*use_focus(id).read(), Focus::Keyboard) && window_shows_focus();
        let line = rect().background(match focused {
            true => crate::theme::color(crate::theme::resolved().focus_ring).into(),
            false => Paints::current(state).fill(&self.paint),
        });
        let thickness = Size::px(self.thickness);
        let line = if horizontal {
            line.width(thickness).height(Size::fill())
        } else {
            line.height(thickness).width(Size::fill())
        };
        // A side-by-side divider starts below the bars floating over the panes, as Finder's toolbar runs unbroken over both.
        let below_bar = rect()
            .width(Size::px(self.thickness))
            .height(Size::fill())
            .padding(Gaps::new(below_bars, 0.0, 0.0, 0.0));
        let reach = (SPLIT_PANES.grab - self.thickness) / 2.0;
        let (first, second) = (self.ratios[self.place], self.ratios[self.place + 1]);
        let share = f64::from(100.0 * first / (first + second)).round();
        // WAI-ARIA APG window splitter: the arrows along its axis, Home and End.
        let step = {
            let (on_drag, ratios) = (self.on_drag.clone(), self.ratios.clone());
            Rc::new(move |delta: f32| on_drag.call((ratios.clone(), delta)))
        };
        let grab = rect()
            .a11y_id(id)
            .a11y_role(AccessibilityRole::Splitter)
            .a11y_alt(&*self.label)
            .maybe(self.resizable, |grab| {
                let nudge = step.clone();
                adjustable(grab, move |turns| nudge(turns * SPLIT_VIEW.key_step))
                    .a11y_focusable(true)
                    .a11y_builder(|node| {
                        node.set_numeric_value(share);
                        node.set_min_numeric_value(0.0);
                        node.set_max_numeric_value(100.0);
                    })
                    .on_key_down(move |event: Event<KeyboardEventData>| {
                        let Key::Named(key) = event.key else {
                            return;
                        };
                        step(match (key, horizontal) {
                            (NamedKey::ArrowLeft, true) | (NamedKey::ArrowUp, false) => {
                                -SPLIT_VIEW.key_step
                            }
                            (NamedKey::ArrowRight, true) | (NamedKey::ArrowDown, false) => {
                                SPLIT_VIEW.key_step
                            }
                            (NamedKey::Home, _) => f32::NEG_INFINITY,
                            (NamedKey::End, _) => f32::INFINITY,
                            _ => return,
                        });
                        event.stop_propagation();
                    })
            })
            .cursor(icon)
            .on_pointer_enter(move |_| hovered.set(true))
            .on_pointer_leave(move |_| hovered.set(false))
            .on_mouse_down(move |event: Event<MouseEventData>| {
                let location = event.data().global_location;
                if EventsCombos::<()>::pressed(location).is_double() {
                    return on_center.call(());
                }
                grabbed.set(Some((along(location.to_tuple()), ratios.clone())));
            })
            .on_global_pointer_move(move |event: Event<PointerEventData>| {
                let Some((from, ratios)) = grabbed.peek().clone() else {
                    return;
                };
                on_drag.call((
                    ratios,
                    along(event.data().global_location().to_tuple()) - from,
                ));
            })
            .on_global_pointer_up(move |_| {
                if grabbed.peek().is_some() {
                    grabbed.set(None);
                }
            });
        let grab = if horizontal {
            grab.position(Position::new_absolute().left(-reach).top(0.0))
                .width(Size::px(SPLIT_PANES.grab))
                .height(Size::fill())
        } else {
            grab.position(Position::new_absolute().left(0.0).top(-reach))
                .height(Size::px(SPLIT_PANES.grab))
                .width(Size::fill())
        };
        let divider = line.layer(1).child(grab);
        match horizontal {
            true => below_bar.child(divider).into_element(),
            false => divider.into_element(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stacked_panes_split_on_the_device_pixel_above_the_middle() {
        assert_eq!(stacked_shares(&[0.5, 0.5], 299.0, 1.0), [149.0, 150.0]);
        assert_eq!(stacked_shares(&[0.5, 0.5], 299.0, 2.0), [149.5, 149.5]);
        assert_eq!(stacked_shares(&[0.7, 0.3], 0.0, 1.0), [0.7, 0.3]);
    }

    #[test]
    fn the_keys_move_a_divider_the_focus_is_on() {
        thread_local!(static RATIOS: std::cell::RefCell<Vec<f32>> = const { std::cell::RefCell::new(Vec::new()) });
        for (direction, back, on) in [
            (
                Direction::Horizontal,
                NamedKey::ArrowLeft,
                NamedKey::ArrowRight,
            ),
            (Direction::Vertical, NamedKey::ArrowUp, NamedKey::ArrowDown),
        ] {
            let panes = move || {
                let mut ratios = use_state(|| vec![0.5, 0.5]);
                RATIOS.set(ratios.read().clone());
                let shown = ratios.read().clone();
                SplitPanes::new("Panes", direction)
                    .pane(rect())
                    .pane(rect())
                    .ratios(shown)
                    .on_ratios(move |next| ratios.set(next))
            };
            let size = torin::prelude::Size2D::new(1000.0, 1000.0);
            let (mut window, ()) = freya_testing::TestingRunner::new(panes, size, |_| {}, 1.0);
            window.sync_and_update();
            let mut first = |key| {
                window.press_key(Key::Named(key));
                window.sync_and_update();
                window.sync_and_update();
                RATIOS.with_borrow(|ratios| ratios[0])
            };
            assert_eq!(first(NamedKey::Tab), 0.5);
            assert!(first(on) > 0.5);
            assert_eq!(first(back), 0.5);
            assert!(first(back) < 0.5);
            assert!(first(NamedKey::End) > 0.8 && first(NamedKey::Home) < 0.2);
        }
    }

    #[test]
    fn a_double_click_halves_the_room_of_the_two_panes_beside_the_divider() {
        let next = centered(&[0.2, 0.5, 0.3], 0);
        assert!((next[0] - 0.35).abs() < 1e-6);
        assert_eq!((next[0], next[2]), (next[1], 0.3));
        assert_eq!(centered(&[0.7, 0.3], 0), vec![0.5, 0.5]);
    }

    #[test]
    fn a_divider_dragged_past_either_end_stops_at_the_narrowest_pane_and_keeps_the_pair() {
        let free = 1000.0;
        let narrowest = SPLIT_PANES.pane_min / free;
        let left = dragged(&[0.5, 0.5], 0, -free, free);
        assert!((left[0] - narrowest).abs() < 1e-6 && (left[0] + left[1] - 1.0).abs() < 1e-6);
        let right = dragged(&[0.5, 0.5], 0, free, free);
        assert!((right[1] - narrowest).abs() < 1e-6);
        assert_eq!(dragged(&[f32::NAN, 0.5], 0, 10.0, free)[1], 0.5);
    }
}
