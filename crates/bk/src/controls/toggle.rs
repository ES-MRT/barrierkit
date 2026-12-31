use ctdesign::DRAG;
use std::borrow::Cow;

use super::*;
use crate::platform::Knob;

#[derive(Clone, Copy, PartialEq)]
struct Grab {
    from: f32,
    shift: f32,
    was_on: bool,
    moved: bool,
}

fn grabbed_progress(was_on: bool, shift: f32, travel: f32, right_to_left: bool) -> f32 {
    let mirrored = |fraction: f32| {
        if right_to_left {
            1.0 - fraction
        } else {
            fraction
        }
    };
    mirrored((mirrored(f32::from(u8::from(was_on))) + shift / travel.max(1.0)).clamp(0.0, 1.0))
}

fn track_is_on(is_on: bool, dragged: Option<f32>) -> bool {
    dragged.map_or(is_on, |progress| progress >= 0.5)
}

fn released_on(grab: Grab, travel: f32, right_to_left: bool) -> bool {
    if grab.moved {
        grabbed_progress(grab.was_on, grab.shift, travel, right_to_left) >= 0.5
    } else {
        !grab.was_on
    }
}

#[derive(PartialEq)]
pub struct Switch {
    label: Cow<'static, str>,
    on: State<bool>,
    disabled: bool,
    probe: Option<&'static str>,
    style: Theme,
    overrides: Overrides,
}

impl Switch {
    pub fn new(label: impl Into<Cow<'static, str>>, on: State<bool>) -> Self {
        Self {
            label: label.into(),
            on,
            disabled: false,
            probe: None,
            style: Theme::tengen(),
            overrides: Overrides::default(),
        }
    }

    pub fn tint(self, tint: Tint) -> Self {
        self.style(move |style: SwitchStyle| style.tinted(tint))
    }

    pub fn style(mut self, restyle: impl Fn(SwitchStyle) -> SwitchStyle + 'static) -> Self {
        self.style = self.style.style(restyle);
        self
    }

    pub fn size(self, size: ControlSize) -> Self {
        self.style(move |style: SwitchStyle| style.sized(size))
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl ProbeExt for Switch {
    fn probe(mut self, id: &'static str) -> Self {
        self.probe = Some(id);
        self
    }
}

forward_overrides!(Switch);

impl Component for Switch {
    forward_overrides!();

    fn render(&self) -> impl IntoElement {
        let interaction = use_interaction();
        let on = self.on;
        let grab = use_state(|| None::<Grab>);
        let style: SwitchStyle = resolve(&self.style);
        let disabled = use_disabled(self.disabled);
        let state = control_state(interaction, disabled);
        let paints = Paints::current(state);
        let is_on = *on.read();

        let direction = ambient();
        let right_to_left = direction == LayoutDirection::RightToLeft;
        let (width, height) = (style.width, style.height);
        let (knob_width, knob_height) = style.knob_size;
        let travel = width - knob_width - 2.0 * style.inset;
        let dragged = (*grab.read())
            .map(|current| grabbed_progress(current.was_on, current.shift, travel, right_to_left));
        let animation = if interaction.held() {
            crate::styles::Animation::None
        } else {
            style.animation
        };
        // macOS slides the knob and fades the track under Reduce Motion too.
        let progress = crate::animation::use_animated_opacity(
            dragged.unwrap_or(f32::from(u8::from(is_on))),
            animation,
        );
        let knob_scale = level::use_pressed_scale(
            interaction.held(),
            style.knob_pressed_scale,
            if interaction.held() {
                style.press_animation
            } else {
                style.animation
            },
        );
        let share = level::glass_share(interaction.held(), knob_scale, style.knob_pressed_scale);
        let glass = style
            .knob_glass
            .as_ref()
            .filter(|_| share > 0.0 && level::knobs_supported())
            .map(|paint| paints.color(paint));
        let knob_area = level::use_knob_glass(Knob::Switch, glass, knob_scale, share);
        let shows_on = track_is_on(is_on, dragged);
        let filled =
            crate::animation::use_animated_opacity(f32::from(u8::from(shows_on)), style.animation);
        let along = if right_to_left {
            1.0 - progress
        } else {
            progress
        };
        let opacity = opacity_when(disabled, style.opacity, style.disabled_opacity);

        let knob_radius = style
            .knob_shape
            .corner_radius(knob_width, knob_height, direction);
        let knob = rect()
            .width(Size::px(knob_width))
            .height(Size::px(knob_height))
            .corner_radius(knob_radius)
            .painted(&paints, &style.knob)
            .position(
                Position::new_absolute()
                    .left(style.inset + travel * along)
                    .top((height - knob_height) / 2.0),
            )
            .bordered(&paints, style.knob_border.as_ref())
            .maybe(knob_scale != 1.0, |el| el.scale(knob_scale))
            .layer(1)
            .maybe(glass.is_some(), |el| {
                level::glass_knob(el, 1.0 - share, knob_area)
            });
        let radius = style.track_shape.corner_radius(width, height, direction);
        let track_body = rect()
            .width(Size::px(width))
            .height(Size::px(height))
            .corner_radius(radius)
            .background(paints.blend(&style.track, &style.fill, filled))
            .map(
                style.track_border.as_ref().filter(|_| !shows_on),
                |el, border| el.border(inner_border(&paints, border)),
            );
        let track = rect()
            .width(Size::px(width))
            .height(Size::px(height))
            .child(dimmed(track_body, opacity))
            .child(shadowed(knob, &style.knob_shadows));
        let track = interaction.focus_ring(track, radius.top_left());
        let control = match style.label_position {
            None => track,
            Some(edge) => labeled(
                rect(),
                track,
                edge_label(
                    self.label.clone(),
                    style.label_font,
                    paints.fill(&style.label),
                    opacity,
                ),
                edge,
                style.label_gap,
            ),
        };

        let root = interaction
            .attach(control, !disabled)
            .a11y_role(AccessibilityRole::Switch)
            .a11y_alt(&*self.label)
            .a11y_builder(move |node| node.set_toggled(is_on.into()))
            .maybe(!disabled, |el| {
                el.on_mouse_down(move |event: Event<MouseEventData>| {
                    if event.button == Some(MouseButton::Left) {
                        let mut grab = grab;
                        grab.set(Some(Grab {
                            from: event.global_location.x as f32,
                            shift: 0.0,
                            was_on: *on.peek(),
                            moved: false,
                        }));
                    }
                })
                .on_global_pointer_move(move |event: Event<PointerEventData>| {
                    let mut grab = grab;
                    let Some(current) = *grab.peek() else {
                        return;
                    };
                    let shift = event.global_location().x as f32 - current.from;
                    let current = Grab {
                        shift,
                        moved: current.moved || shift.abs() > DRAG.threshold,
                        ..current
                    };
                    grab.set_if_modified(Some(current));
                    if current.moved {
                        commit(on, released_on(current, travel, right_to_left));
                    }
                })
                .on_global_pointer_up(move |_| {
                    interaction.release();
                    let mut grab = grab;
                    let Some(current) = *grab.peek() else {
                        return;
                    };
                    grab.set(None);
                    let next = released_on(current, travel, right_to_left);
                    commit(on, next);
                })
                .on_key_down(move |event: Event<KeyboardEventData>| {
                    let command = Modifiers::CONTROL | Modifiers::ALT | Modifiers::META;
                    if event.key == Key::Character(" ".into())
                        && !event.modifiers.intersects(command)
                    {
                        let next = !*on.peek();
                        commit(on, next);
                    }
                })
                .a11y_builder(|node| node.add_action(AccessibilityAction::Click))
                .on_accessibility_action(
                    move |event: Event<AccessibilityActionEventData>| {
                        if event.action == AccessibilityAction::Click {
                            let next = !*on.peek();
                            commit(on, next);
                        }
                    },
                )
            })
            .map(self.probe, ProbeExt::probe);
        self.overrides.apply(root)
    }
}

#[derive(PartialEq)]
pub struct Checkbox {
    label: Cow<'static, str>,
    symbol: Option<Symbol>,
    checked: State<bool>,
    mixed: bool,
    disabled: bool,
    probe: Option<&'static str>,
    width: Size,
    style: Theme,
    overrides: Overrides,
}

impl Checkbox {
    pub fn new(label: impl Into<Cow<'static, str>>, checked: State<bool>) -> Self {
        Self {
            label: label.into(),
            symbol: None,
            checked,
            mixed: false,
            disabled: false,
            probe: None,
            width: Size::auto(),
            style: Theme::tengen(),
            overrides: Overrides::default(),
        }
    }

    pub fn tint(self, tint: Tint) -> Self {
        self.style(move |style: CheckboxStyle| style.tinted(tint))
    }

    pub fn style(mut self, restyle: impl Fn(CheckboxStyle) -> CheckboxStyle + 'static) -> Self {
        self.style = self.style.style(restyle);
        self
    }

    pub fn size(self, size: ControlSize) -> Self {
        self.style(move |style: CheckboxStyle| style.sized(size))
    }

    /// A symbol before the label, as a `Toggle` whose label is a `Label` with a system image.
    pub fn symbol(mut self, symbol: Symbol) -> Self {
        self.symbol = Some(symbol);
        self
    }

    pub fn mixed(mut self, mixed: bool) -> Self {
        self.mixed = mixed;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn width(mut self, width: Size) -> Self {
        self.width = width;
        self
    }
}

impl ProbeExt for Checkbox {
    fn probe(mut self, id: &'static str) -> Self {
        self.probe = Some(id);
        self
    }
}

forward_overrides!(Checkbox);

impl Component for Checkbox {
    forward_overrides!();

    fn render(&self) -> impl IntoElement {
        let checked = self.checked;
        let disabled = use_disabled(self.disabled);
        let label_text = self.label.clone();
        let interaction = use_interaction();
        let style: CheckboxStyle = resolve(&self.style);
        let state = control_state(interaction, disabled);
        let paints = Paints::current(state);
        let is_checked = *checked.read();
        let opacity = opacity_when(disabled, style.opacity, style.disabled_opacity);

        let size = style.box_size;
        let radius = style.box_shape.corner_radius(size, size, ambient());
        let mixed = self.mixed;
        let filled = is_checked || mixed;
        let paint = if filled {
            &style.fill
        } else {
            &style.box_background
        };
        let checkbox = rect()
            .width(Size::px(size))
            .height(Size::px(size))
            .corner_radius(radius)
            .painted(&paints, paint)
            .map(
                style
                    .box_border
                    .as_ref()
                    .filter(|_| !filled && !disabled && !state.pressed),
                |el, border| el.border(inner_border(&paints, border)),
            )
            .center()
            .maybe(filled, |el| {
                let (symbol, size, stroke) = if mixed {
                    (Symbol::Minus, style.mixed_mark.0, style.mixed_mark.1)
                } else {
                    (Symbol::Checkmark, style.mark_size, style.mark_stroke)
                };
                el.child(stroked_symbol(
                    symbol,
                    size,
                    stroke,
                    paints.color(style.mark.resolve(state)),
                ))
            });
        let checkbox = interaction.focus_ring(
            dimmed(shadowed(checkbox, &style.box_shadows), opacity),
            radius.top_left(),
        );

        let row = interaction
            .attach(rect(), !disabled)
            .width(self.width.clone())
            .a11y_role(AccessibilityRole::CheckBox)
            .a11y_alt(&*label_text)
            .a11y_builder(move |node| {
                node.set_toggled(if mixed {
                    accesskit::Toggled::Mixed
                } else {
                    is_checked.into()
                })
            })
            // Return goes to the default button, as in AppKit; Space toggles.
            .on_press(move |event: Event<PressEventData>| {
                let return_key = matches!(&*event, PressEventData::Keyboard(key) if key.key == Key::Named(NamedKey::Enter));
                if !disabled && !return_key {
                    let next = !*checked.peek();
                    commit(checked, next);
                }
            });
        let root = match style.label_position {
            None => row
                .direction(Direction::Horizontal)
                .cross_align(Alignment::Center)
                .child(checkbox),
            Some(edge) => labeled(
                row,
                checkbox,
                match self.symbol {
                    Some(glyph) => rect()
                        .direction(Direction::Horizontal)
                        .cross_align(Alignment::Center)
                        .spacing(style.label_gap)
                        .opacity(opacity)
                        .child(crate::symbol::symbol(
                            glyph,
                            style.label_font.size as f32 * crate::symbol::SF_POINT,
                            paints.color(style.label.resolve(state)),
                        ))
                        .child(edge_label(
                            label_text,
                            style.label_font,
                            paints.fill(&style.label),
                            1.0,
                        ))
                        .into_element(),
                    None => edge_label(
                        label_text,
                        style.label_font,
                        paints.fill(&style.label),
                        opacity,
                    ),
                },
                edge,
                style.label_gap,
            ),
        };

        self.overrides.apply(root.map(self.probe, ProbeExt::probe))
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use freya_testing::TestingRunner;
    use torin::prelude::{Area, Size2D};

    use super::*;
    use crate::platform::{KnobOutbox, KnobSupport};

    const KNOB: (f64, f64) = (30.0, 12.0);

    fn switch(reduced_motion: bool) -> (TestingRunner, KnobOutbox) {
        let view = move || {
            crate::theme::use_appearance(move |config| config.reduced_motion = reduced_motion);
            Switch::new("Wi-Fi", use_state(|| false))
        };
        let (mut window, outbox) = TestingRunner::new(
            view,
            Size2D::new(200.0, 60.0),
            |runner| {
                runner.provide_root_context(|| KnobSupport(true));
                runner.provide_root_context(KnobOutbox::default)
            },
            1.0,
        );
        window.sync_and_update();
        (window, outbox)
    }

    fn part(window: &TestingRunner, (width, height): (f32, f32)) -> (Area, Fill) {
        window
            .find(|node, element| {
                let area = node.layout().area;
                let fill = element.style().background.clone();
                (area.width() == width && area.height() == height && fill != Fill::default())
                    .then_some((area, fill))
            })
            .expect("the switch draws the part")
    }

    fn track(window: &TestingRunner) -> Fill {
        part(window, (ctdesign::SWITCH.width, ctdesign::SWITCH.height)).1
    }

    fn knob_x(window: &TestingRunner) -> f32 {
        let size = (ctdesign::SWITCH.knob_width, ctdesign::SWITCH.knob_height);
        part(window, size).0.min_x()
    }

    // Counts frames, not time: a busy machine draws few frames in the time an animation lasts.
    fn wait(window: &mut TestingRunner, ms: u32) {
        window.poll_n(Duration::from_millis(5), ms / 5);
    }

    #[test]
    fn the_track_fades_and_the_knob_slides_also_under_reduce_motion() {
        for reduced_motion in [false, true] {
            let (mut window, _) = switch(reduced_motion);
            let (off, start) = (track(&window), knob_x(&window));
            window.click_cursor(KNOB);
            let (half, middle) = (0..200)
                .find_map(|_| {
                    wait(&mut window, 5);
                    let now = (track(&window), knob_x(&window));
                    (now.0 != off && now.1 > start).then_some(now)
                })
                .expect("the knob leaves its place");
            wait(&mut window, 900);
            let (on, end) = (track(&window), knob_x(&window));
            assert!(half != off && half != on);
            assert!(start < middle && middle < end);
        }
    }

    #[test]
    fn a_held_knob_fades_into_glass_and_back() {
        let (mut window, outbox) = switch(false);
        window.press_cursor(KNOB);
        wait(&mut window, 400);
        let held = outbox.take().expect("a held knob is glass");
        assert_eq!(held.opacity, 1.0);
        window.release_cursor(KNOB);
        let released = (0..200).find_map(|_| {
            wait(&mut window, 5);
            let glass = outbox.take()?;
            let knob = glass.rects.first()?;
            (glass.opacity < 1.0 && knob.2 < held.rects[0].2).then_some(glass.opacity)
        });
        assert!(released.is_some_and(|opacity| opacity > 0.0));
        wait(&mut window, 900);
        assert!(outbox.take().is_some_and(|knobs| knobs.rects.is_empty()));
    }

    #[test]
    fn a_held_knob_stays_as_it_is_under_reduce_motion() {
        let (mut window, outbox) = switch(true);
        window.press_cursor(KNOB);
        wait(&mut window, 100);
        assert!(outbox.take().is_none());
    }
}
