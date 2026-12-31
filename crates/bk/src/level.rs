use std::borrow::Cow;
use std::cell::RefCell;
use std::rc::Rc;

use ctdesign::{Rgba, SLIDER, SLIDER_KEY_STEP};
use freya_core::prelude::*;
use torin::prelude::{Area, CursorPoint, Position, Size};

use crate::accessibility::adjustable;
use crate::backdrop::Tint;
use crate::controlled::commit;
use crate::controls::{dimmed, opacity_when, shadowed};
use crate::elements::{Overrides, forward_overrides};
use crate::environment::use_disabled;
use crate::interaction::{Interaction, control_state, use_interaction};
use crate::layout::ambient;
use crate::platform::{Knob, KnobOutbox, KnobSupport, Knobs};
use crate::styles::Painted;
use crate::styles::{
    Animation, LayoutDirection, LevelSliderStyle, Paints, Shape, ShapeStyle, StateValue, Theme,
    disabled_slider_fill, resolve,
};
use crate::symbol::symbol;

#[derive(PartialEq)]
pub struct LevelSlider {
    label: Cow<'static, str>,
    value: State<f32>,
    disabled: bool,
    style: Theme,
    overrides: Overrides,
}

impl LevelSlider {
    pub fn new(label: impl Into<Cow<'static, str>>, value: State<f32>) -> Self {
        Self {
            label: label.into(),
            value,
            disabled: false,
            style: Theme::tengen(),
            overrides: Overrides::default(),
        }
    }

    pub fn tint(self, tint: Tint) -> Self {
        self.style(move |style| LevelSliderStyle {
            fill: StateValue::new(tint.into()).disabled(disabled_slider_fill()),
            ..style
        })
    }

    pub fn style(
        mut self,
        restyle: impl Fn(LevelSliderStyle) -> LevelSliderStyle + 'static,
    ) -> Self {
        self.style = self.style.style(restyle);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

forward_overrides!(LevelSlider);

impl Component for LevelSlider {
    forward_overrides!();

    fn render(&self) -> impl IntoElement {
        let interaction = use_interaction();
        let style: LevelSliderStyle = resolve(&self.style);
        let disabled = use_disabled(self.disabled);
        let state = control_state(interaction, disabled);
        let paints = Paints::current(state);
        let value = self.value;
        let mut width = use_state(|| 0.0f32);
        let origin = use_state(CursorPoint::default);
        let moves = use_state(|| 0u8);
        let enabled = !disabled;
        let fraction = value.read().clamp(0.0, 1.0);
        let measured = *width.read();
        let direction = ambient();
        let right_to_left = direction == LayoutDirection::RightToLeft;

        let height = style.height;
        let track = style.track_height;
        let knob_width = style.knob_size.map_or(0.0, |(width, _)| width);
        let offset = knob_width / 2.0;
        let run = (measured - knob_width).max(0.0);
        let set = move |new: f32| commit(value, new.clamp(0.0, 1.0));
        let from_point = move |point: CursorPoint| {
            let along = ((point.x as f32 - offset) / run.max(1.0)).clamp(0.0, 1.0);
            if right_to_left { 1.0 - along } else { along }
        };
        let step = move |by: f32| set(fraction + by * SLIDER_KEY_STEP);
        let forward = if right_to_left {
            NamedKey::ArrowLeft
        } else {
            NamedKey::ArrowRight
        };

        let mut root = interaction
            .attach(rect(), enabled)
            .a11y_role(AccessibilityRole::Slider)
            .a11y_alt(&*self.label)
            .a11y_builder(move |node| {
                node.set_numeric_value(f64::from(fraction));
                node.set_min_numeric_value(0.0);
                node.set_max_numeric_value(1.0);
                node.set_numeric_value_step(f64::from(SLIDER_KEY_STEP));
            })
            .width(Size::fill())
            .height(Size::px(height))
            .on_sized(move |event: Event<SizedEventData>| {
                width.set_if_modified(event.data().area.size.width);
            })
            .maybe(enabled, |el| {
                on_drag(el, interaction, origin, moves, from_point, set)
                    .on_key_down(move |event: Event<KeyboardEventData>| {
                        let by = match event.key {
                            Key::Named(NamedKey::ArrowUp) => 1.0,
                            Key::Named(key) if key == forward => 1.0,
                            Key::Named(
                                NamedKey::ArrowLeft | NamedKey::ArrowRight | NamedKey::ArrowDown,
                            ) => -1.0,
                            _ => return,
                        };
                        event.stop_propagation();
                        step(by);
                    })
                    .map(Some(step), adjustable)
            });

        let animation = click_animation(interaction, moves, style.animation);
        let knob_x = run * crate::animation::use_animated(fraction, animation);
        let stretch = use_stretch(knob_x, run * fraction, animation);
        let knob_scale = use_pressed_scale(
            interaction.held(),
            style.knob_pressed_scale,
            style.press_animation,
        );
        let share = glass_share(interaction.held(), knob_scale, style.knob_pressed_scale);
        let glass = style
            .knob_glass
            .as_ref()
            .filter(|_| share > 0.0 && knobs_supported())
            .map(|paint| Rgba {
                a: SLIDER.knob_glass_alpha,
                ..paints.color(paint)
            });
        let knob_area = use_knob_glass(Knob::Slider, glass, knob_scale, share);
        let fill_width = (knob_x + offset).max(style.fill_min);
        let mirrored = |left: f32, size: f32, parent: f32| {
            if right_to_left {
                parent - left - size
            } else {
                left
            }
        };
        let part = |left: f32,
                    top: f32,
                    width: f32,
                    height: f32,
                    shape: Shape,
                    paint: &StateValue<ShapeStyle>| {
            rect()
                .position(Position::new_absolute().left(left).top(top))
                .width(Size::px(width))
                .height(Size::px(height))
                .corner_radius(shape.corner_radius(width, height, direction))
                .painted(&paints, paint)
        };
        let parts_opacity = opacity_when(disabled, style.opacity, style.disabled_opacity);

        let fill = part(
            mirrored(0.0, fill_width, measured),
            0.0,
            fill_width,
            track,
            style.track_shape,
            &style.fill,
        );
        let icon = style.symbol.map(|lead| {
            let icon_size = style.icon_size;
            rect()
                .position(
                    Position::new_absolute()
                        .left(mirrored(style.icon_inset, icon_size, measured))
                        .top((track - icon_size) / 2.0),
                )
                .child(symbol(
                    lead,
                    icon_size,
                    paints.color(style.icon.resolve(state)),
                ))
        });
        // freya 0.5.3 dims each element on its own (render_pipeline.rs): a dimmed knob would show the fill.
        root = root.child(dimmed(
            part(
                0.0,
                (height - track) / 2.0,
                measured,
                track,
                style.track_shape,
                &style.track,
            )
            .child(fill)
            .map(icon, |el, icon| el.child(icon)),
            parts_opacity,
        ));
        if let Some((knob_width, knob_height)) = style.knob_size {
            let left = mirrored(knob_x, knob_width, measured);
            let top = (height - knob_height) / 2.0;
            let knob = part(
                left,
                top,
                knob_width,
                knob_height,
                style.knob_shape,
                &style.knob,
            );
            let knob = knob
                .bordered(&paints, style.knob_border.as_ref())
                .layer(KNOB_ABOVE_FILL)
                .map(stretched(knob_scale, stretch, false), |el, scale| {
                    el.scale(scale)
                });
            let knob = dimmed(shadowed(knob, &style.knob_shadows), style.opacity);
            root = root.child(knob.maybe(glass.is_some(), |el| {
                glass_knob(el, style.opacity * (1.0 - share), knob_area)
            }));
        }
        let radius = style.track_shape.corner_radius(height, height, direction);
        self.overrides
            .apply(interaction.focus_ring(root, radius.top_left()))
    }
}

pub(crate) fn use_pressed_scale(held: bool, scale: f32, animation: Animation) -> f32 {
    crate::animation::use_animated(if held { scale } else { 1.0 }, animation)
}

// The knob stretches by its lead over a slower spring to the same place: zero at rest, on a drag and on a jump.
pub(crate) fn use_stretch(shown: f32, target: f32, animation: Animation) -> f32 {
    let trailing = match animation {
        Animation::None => Animation::None,
        _ => Animation::Spring {
            duration_ms: SLIDER.knob_stretch_ms,
            bounce: SLIDER.knob_stretch_bounce,
        },
    };
    let lead = shown - crate::animation::use_animated(target, trailing);
    (lead.abs() * SLIDER.knob_stretch).min(SLIDER.knob_stretch_max)
}

pub(crate) fn stretched(scale: f32, stretch: f32, vertical: bool) -> Option<(f32, f32)> {
    let (along, across) = (scale * (1.0 + stretch), scale * (1.0 - stretch));
    let scale = if vertical {
        (across, along)
    } else {
        (along, across)
    };
    (scale != (1.0, 1.0)).then_some(scale)
}

pub(crate) fn knobs_supported() -> bool {
    try_consume_root_context::<KnobSupport>().is_some_and(|support| support.0)
        && !crate::glass::transparency_reduced()
}

// How much of a held knob is glass: it fades in as the knob grows and out as it shrinks.
pub(crate) fn glass_share(held: bool, scale: f32, pressed_scale: f32) -> f32 {
    if pressed_scale == 1.0 {
        f32::from(u8::from(held))
    } else {
        ((scale - 1.0) / (pressed_scale - 1.0)).clamp(0.0, 1.0)
    }
}

pub(crate) fn use_knob_glass(
    kind: Knob,
    tint: Option<Rgba>,
    scale: f32,
    opacity: f32,
) -> State<Area> {
    let area = use_state(Area::default);
    let measured = *area.read();
    let knobs = tint
        .filter(|_| measured.width() > 0.0 && measured.height() > 0.0)
        .map_or_else(Knobs::default, |tint| {
            let (width, height) = (measured.width() * scale, measured.height() * scale);
            let left = measured.min_x() + (measured.width() - width) / 2.0;
            let top = measured.min_y() + (measured.height() - height) / 2.0;
            let [red, green, blue, alpha] = tint.to_rgba8();
            Knobs {
                kind,
                tint: u32::from_be_bytes([alpha, red, green, blue]),
                opacity,
                rects: vec![(
                    left.round() as i32,
                    top.round() as i32,
                    width.round() as i32,
                    height.round() as i32,
                )],
            }
        });
    let sent = use_hook(|| Rc::new(RefCell::new(Knobs::default())));
    let outbox = use_hook(KnobOutbox::get);
    if *sent.borrow() != knobs {
        *sent.borrow_mut() = knobs.clone();
        outbox.put(knobs);
    }
    use_drop(move || {
        if *sent.borrow() != Knobs::default() {
            outbox.put(Knobs::default());
        }
    });
    area
}

pub(crate) fn glass_knob(knob: Rect, opacity: f32, mut area: State<Area>) -> Rect {
    knob.opacity(opacity)
        .on_sized(move |event: Event<SizedEventData>| area.set_if_modified(event.area))
}

// A click jumps to the pointer with the style's animation; the moves after it follow the pointer 1:1, as do keys and code.
pub(crate) fn click_animation(
    interaction: Interaction,
    moves: State<u8>,
    animation: Animation,
) -> Animation {
    if interaction.held() && *moves.read() == 1 {
        animation
    } else {
        Animation::None
    }
}

pub(crate) fn on_drag<T: 'static>(
    root: Rect,
    interaction: Interaction,
    mut origin: State<CursorPoint>,
    mut moves: State<u8>,
    from_point: impl Fn(CursorPoint) -> T + Copy + 'static,
    set: impl Fn(T) + Clone + 'static,
) -> Rect {
    let set_move = set.clone();
    root.on_mouse_down(move |event: Event<MouseEventData>| {
        if event.button != Some(MouseButton::Left) {
            return;
        }
        origin.set((event.global_location - event.element_location).to_point());
        moves.set(1);
        set(from_point(event.element_location));
    })
    .on_global_pointer_move(move |event: Event<PointerEventData>| {
        if interaction.held() {
            moves.set_if_modified(2);
            set_move(from_point(
                event.global_location() - origin.peek().to_vector(),
            ));
        }
    })
}

// freya 0.5.3 paints by depth (data.rs `LayerState`); a sibling knob must outrank the fill, two levels down.
pub(crate) const KNOB_ABOVE_FILL: i16 = 2;

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use freya_core::integration::{MouseEventName, PlatformEvent};
    use freya_testing::TestingRunner;
    use torin::prelude::Size2D;

    use super::*;
    use crate::controls::{CircularSlider, Slider};

    thread_local! {
        static HEARD: Cell<usize> = const { Cell::new(0) };
        static VALUE: Cell<Option<State<f32>>> = const { Cell::new(None) };
    }

    #[test]
    fn only_the_main_button_moves_a_slider_and_its_arrows_do_not_scroll_the_page() {
        fn page(control: fn(State<f32>) -> Element) -> Element {
            let value = use_state(|| 0.5f32);
            VALUE.set(Some(value));
            rect()
                .on_key_down(|event: Event<KeyboardEventData>| {
                    HEARD.set(
                        HEARD.get() + usize::from(event.key == Key::Named(NamedKey::ArrowDown)),
                    )
                })
                .child(control(value))
                .into_element()
        }
        for app in [
            || page(|value| LevelSlider::new("Level", value).into_element()),
            || page(|value| Slider::new("Slider", value).into_element()),
            || page(|value| CircularSlider::new("Dial", value).into_element()),
        ] {
            let (mut window, _) = TestingRunner::new(app, Size2D::new(200.0, 100.0), |_| {}, 1.0);
            window.sync_and_update();
            window.sync_and_update();
            let value = VALUE.get().expect("the page rendered");
            for name in [MouseEventName::MouseDown, MouseEventName::MouseUp] {
                window.send_event(PlatformEvent::Mouse {
                    name,
                    cursor: (12.0, 5.0).into(),
                    button: Some(MouseButton::Right),
                });
                window.sync_and_update();
            }
            assert_eq!(*value.peek(), 0.5);
            for key in [NamedKey::Tab, NamedKey::ArrowDown] {
                window.press_key(Key::Named(key));
                window.sync_and_update();
            }
            assert!(*value.peek() < 0.5);
            assert_eq!(HEARD.get(), 0);
        }
    }
}
