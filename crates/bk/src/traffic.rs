use std::cell::Cell;
use std::rc::Rc;

use ctappearance::traffic::{ButtonVisual, Glyph, TrafficInput, TrafficPointer};
use ctappearance::window::{TitlebarAction, WindowBehavior, green_action, read_window_behavior};
use ctdesign::{
    ButtonKind, PANEL_WINDOW_BUTTON, Rgba, TITLEBAR, TRAFFIC_LEAVE_OMEGA, TRAFFIC_MARGIN,
    TRAFFIC_RELAX_CURVE, TRAFFIC_RELAX_MS, TRAFFIC_RELEASE_OUTSIDE_CURVE,
    TRAFFIC_RELEASE_OUTSIDE_MS, TrafficHalo,
};
use freya_core::elements::image::image;
use freya_core::prelude::*;
use torin::prelude::{Direction, Position, Size};

use crate::ProbeExt;
use crate::animation::use_animated;
use crate::app::DefaultsRevision;
use crate::controls::dimmed;
use crate::elements::{Overrides, forward_overrides};
use crate::i18n::text;
use crate::interaction::{track_modifiers, use_held_modifiers};
use crate::platform::WindowControls;
use crate::styles::{Animation, ControlState, Theme, TrafficLightsStyle, per_scheme, resolve};
use crate::traffic_raster::{Layers, light};

#[derive(PartialEq)]
pub struct TrafficLights {
    input: Option<TrafficInput>,
    focused: bool,
    zoom_supported: bool,
    fixed_width: bool,
    fullscreen: bool,
    close_only: bool,
    utility: bool,
    minimizable: bool,
    style: Theme,
    on_action: Option<Callback<(ButtonKind, bool), ()>>,
    probe: Option<&'static str>,
    overrides: Overrides,
}

impl Default for TrafficLights {
    fn default() -> Self {
        Self::new()
    }
}

impl TrafficLights {
    pub fn new() -> Self {
        Self {
            input: None,
            focused: true,
            zoom_supported: true,
            fixed_width: false,
            fullscreen: false,
            close_only: false,
            utility: false,
            minimizable: true,
            style: Theme::tengen(),
            on_action: None,
            probe: None,
            overrides: Overrides::default(),
        }
    }

    pub fn input(mut self, input: TrafficInput) -> Self {
        self.input = Some(input);
        self
    }

    pub fn focused(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }

    pub fn zoom_supported(mut self, supported: bool) -> Self {
        self.zoom_supported = supported;
        self
    }

    pub fn fixed_width(mut self, fixed: bool) -> Self {
        self.fixed_width = fixed;
        self
    }

    pub fn fullscreen(mut self, fullscreen: bool) -> Self {
        self.fullscreen = fullscreen;
        self
    }

    /// AppKit's utility window: the close button alone, as Finder's View Options and Get Info panels.
    pub fn utility(mut self, utility: bool) -> Self {
        self.utility = utility;
        self
    }

    pub(crate) fn minimizable(mut self, minimizable: bool) -> Self {
        self.minimizable = minimizable;
        self
    }

    pub fn close_only(mut self, close_only: bool) -> Self {
        self.close_only = close_only;
        self
    }

    pub fn style(
        mut self,
        restyle: impl Fn(TrafficLightsStyle) -> TrafficLightsStyle + 'static,
    ) -> Self {
        self.style = self.style.style(restyle);
        self
    }

    pub fn on_action(mut self, callback: impl Into<Callback<(ButtonKind, bool), ()>>) -> Self {
        self.on_action = Some(callback.into());
        self
    }
}

impl ProbeExt for TrafficLights {
    fn probe(mut self, id: &'static str) -> Self {
        self.probe = Some(id);
        self
    }
}

fn relaxed(progress: f32) -> f32 {
    let [x1, y1, x2, y2] = TRAFFIC_RELAX_CURVE;
    ctdesign::cubic_bezier(x1, y1, x2, y2, progress)
}

fn released_outside(progress: f32) -> f32 {
    let [x1, y1, x2, y2] = TRAFFIC_RELEASE_OUTSIDE_CURVE;
    ctdesign::cubic_bezier(x1, y1, x2, y2, progress)
}

fn relaxing(rest: ButtonVisual, pressed: ButtonVisual, held: f32) -> ButtonVisual {
    let held = held.clamp(0.0, 1.0);
    ButtonVisual {
        scale: rest.scale + (pressed.scale - rest.scale) * held,
        dodge: rest.dodge + (pressed.dodge - rest.dodge) * held,
        ..rest
    }
}

fn light_images(
    style: &TrafficLightsStyle,
    visual: &ButtonVisual,
    halo: TrafficHalo,
    (index, fixed_width, fullscreen): (usize, bool, bool),
    exit_mix: f32,
    fading: Option<(ButtonVisual, f32)>,
) -> Vec<Element> {
    let side = style.diameter + 2.0 * TRAFFIC_MARGIN;
    let layer_of = |visual: &ButtonVisual, glyph, layers, opacity: f32| {
        light(
            visual,
            halo,
            style.backdrop,
            style.ring_width,
            style.diameter,
            glyph,
            layers,
        )
        .map(|handle| {
            rect()
                .position(
                    Position::new_absolute()
                        .top(-TRAFFIC_MARGIN)
                        .left(-TRAFFIC_MARGIN),
                )
                .width(Size::px(side))
                .height(Size::px(side))
                .opacity(opacity)
                .child(image(handle).width(Size::px(side)).height(Size::px(side)))
                .into_element()
        })
    };
    let layer = |glyph, layers, opacity| layer_of(visual, glyph, layers, opacity);
    let crossing = index == 2 && visual.glyph.is_some() && visual.dodge == 0.0;
    let crossing = crossing && exit_mix > 0.0 && exit_mix < 1.0;
    if crossing {
        [
            layer(Glyph::ZoomEnter, Layers::Disc, 1.0),
            layer(
                Glyph::of(index, fixed_width, false),
                Layers::GlyphOnly,
                1.0 - exit_mix,
            ),
            layer(Glyph::ZoomExit, Layers::GlyphOnly, exit_mix),
        ]
        .into_iter()
        .flatten()
        .collect()
    } else {
        let glyph = Glyph::of(index, fixed_width, fullscreen);
        let fading =
            fading.and_then(|(hovered, shown)| layer_of(&hovered, glyph, Layers::GlyphOnly, shown));
        layer(glyph, Layers::All, 1.0)
            .into_iter()
            .chain(fading)
            .collect()
    }
}

forward_overrides!(TrafficLights);

impl Component for TrafficLights {
    forward_overrides!();

    fn render(&self) -> impl IntoElement {
        let style: TrafficLightsStyle = resolve(&self.style);
        // AppKit's utility panel draws a smaller close button (Finder's View Options, 10 pt).
        let style = match self.utility {
            true => TrafficLightsStyle {
                diameter: ctdesign::TRAFFIC_UTILITY_SIZE,
                ..style
            },
            false => style,
        };
        let mut pointer = use_state(TrafficPointer::default);
        let held = use_held_modifiers();
        let input = self.input.unwrap_or_else(|| {
            let pointer = pointer.read();
            TrafficInput {
                focused: self.focused,
                group_hovered: pointer.hovered(),
                pressed: pointer.pressed_visual(),
                zoom_supported: self.zoom_supported,
                fullscreen: self.fullscreen,
                close_blocked: crate::platform::backdrop::OpenSheets::any(),
            }
        });
        let veiled = crate::sheet::use_sheet_veil() > 0.0;
        let exit_mix = use_animated(f32::from(u8::from(input.fullscreen)), style.animation);
        let leave = Animation::Spring {
            duration_ms: (std::f32::consts::TAU / TRAFFIC_LEAVE_OMEGA * 1000.0).round() as u64,
            bounce: 0.0,
        };
        let glyphs_shown = use_animated(
            f32::from(u8::from(input.group_hovered)),
            if input.group_hovered {
                Animation::None
            } else {
                leave
            },
        );
        let last_pressed = use_hook(|| Rc::new(Cell::new(None::<ButtonKind>)));
        if input.pressed.is_some() {
            last_pressed.set(input.pressed);
        }
        let relax = match pointer.read().armed() {
            Some(_) => Animation::Custom {
                duration_ms: u64::from(TRAFFIC_RELEASE_OUTSIDE_MS),
                curve: released_outside,
            },
            None => Animation::Custom {
                duration_ms: u64::from(TRAFFIC_RELAX_MS),
                curve: relaxed,
            },
        };
        let press_held = use_animated(
            f32::from(u8::from(input.pressed.is_some())),
            if input.pressed.is_some() {
                Animation::None
            } else {
                relax
            },
        );
        let last_pressed = last_pressed.get();
        let zoom_shown = input.zoom_supported || self.fixed_width;
        let close_only = self.close_only;
        let interactive = self.input.is_none();
        let action = self.on_action.clone();
        let fixed_width = self.fixed_width;
        let zoom_instead =
            held.read().contains(Modifiers::ALT) && input.group_hovered && !input.fullscreen;
        let plus = fixed_width || zoom_instead;
        let diameter = style.diameter;

        let utility = self.utility;
        let lights = TITLEBAR
            .buttons
            .order
            .iter()
            .enumerate()
            .filter(|(_, button)| !utility || !close_only || button.kind == ButtonKind::Close)
            .map(|(index, button)| {
                let kind = button.kind;
                let admitted = if close_only {
                    kind == ButtonKind::Close
                } else {
                    (zoom_shown || kind != ButtonKind::Maximize)
                        && (!input.fullscreen && self.minimizable || kind != ButtonKind::Minimize)
                } && !(input.close_blocked && kind == ButtonKind::Close);
                let state = ControlState {
                    hovered: input.group_hovered,
                    pressed: input.pressed == Some(kind) && (input.focused || input.group_hovered),
                    focused: input.focused,
                    disabled: !admitted,
                };
                let look = &style.looks[index];
                let visual = *look.resolve(state);
                let visual = match !state.pressed && last_pressed == Some(kind) {
                    true => relaxing(
                        visual,
                        *look.resolve(ControlState {
                            pressed: true,
                            ..state
                        }),
                        press_held,
                    ),
                    false => visual,
                };
                let fading =
                    (!input.group_hovered && visual.lit && glyphs_shown > 0.0).then(|| {
                        let hovered = ControlState {
                            hovered: true,
                            ..state
                        };
                        (*look.resolve(hovered), glyphs_shown)
                    });
                let halo = if visual.lit {
                    style.halo
                } else {
                    TrafficHalo {
                        color: Rgba::TRANSPARENT,
                        ..style.halo
                    }
                };
                let mut hover = pointer;
                let mut press = pointer;
                let mut release = pointer;
                let mut leave = pointer;
                let action = action.clone();
                let asked = action.clone().filter(|_| interactive && admitted);
                let child_probe = self.probe.map(|base| match kind {
                    ButtonKind::Close => format!("{base}.close").into_boxed_str(),
                    ButtonKind::Minimize => format!("{base}.minimize").into_boxed_str(),
                    ButtonKind::Maximize => format!("{base}.zoom").into_boxed_str(),
                });
                let name = match kind {
                    ButtonKind::Close => text!("window-close"),
                    ButtonKind::Minimize => text!("window-minimize"),
                    ButtonKind::Maximize if input.fullscreen => text!("exit-full-screen"),
                    ButtonKind::Maximize => text!("window-zoom"),
                };
                rect()
                    .a11y_role(AccessibilityRole::Button)
                    .a11y_alt(name)
                    .maybe(!admitted, |light| {
                        light.a11y_builder(|node| node.set_disabled())
                    })
                    // Not `on_press`: the mouse has its own way in below, and both would act on one click.
                    .map(asked, |light, action| {
                        light
                            .a11y_builder(|node| node.add_action(AccessibilityAction::Click))
                            .on_accessibility_action(
                                move |event: Event<AccessibilityActionEventData>| {
                                    if event.action == AccessibilityAction::Click {
                                        action.call((kind, false));
                                    }
                                },
                            )
                    })
                    .width(Size::px(diameter))
                    .height(Size::px(diameter))
                    .children(light_images(
                        &style,
                        &visual,
                        halo,
                        (index, plus, input.fullscreen),
                        exit_mix,
                        fading,
                    ))
                    .maybe(interactive, |light| {
                        light
                            .on_pointer_enter(move |_| {
                                let mut p = *hover.read();
                                if p.on_button_enter(kind) {
                                    hover.set(p);
                                }
                            })
                            .on_pointer_leave(move |_| {
                                let mut p = *leave.read();
                                if p.on_leave_button() {
                                    leave.set(p);
                                }
                            })
                            .on_mouse_down(move |event: Event<MouseEventData>| {
                                event.stop_propagation();
                                if event.button == Some(MouseButton::Left) && admitted {
                                    let mut p = *press.read();
                                    p.on_press(Some(kind), true);
                                    press.set(p);
                                }
                            })
                            .on_mouse_up(move |event: Event<MouseEventData>| {
                                if event.button != Some(MouseButton::Left) {
                                    return;
                                }
                                let mut p = *release.read();
                                let fired = p.on_release(Some(kind), true);
                                release.set(p);
                                if let (Some(kind), Some(action)) = (fired, &action) {
                                    action.call((kind, zoom_instead));
                                }
                            })
                    })
                    .map(child_probe, |light, id| {
                        light.a11y_builder(move |node| node.set_author_id(id))
                    })
                    .into_element()
            });

        let root = rect()
            .width(Size::px(style.length()))
            .height(Size::px(diameter))
            .direction(Direction::Horizontal)
            .spacing(style.spacing)
            .maybe(interactive, |group| {
                group
                    .on_pointer_over(move |_| {
                        let mut p = *pointer.read();
                        if p.on_group_enter() {
                            pointer.set(p);
                        }
                    })
                    .on_pointer_leave(move |_| {
                        let mut p = *pointer.read();
                        if p.on_leave() {
                            pointer.set(p);
                        }
                    })
                    .on_mouse_up(move |event: Event<MouseEventData>| {
                        let mut p = *pointer.read();
                        p.on_release(None, true);
                        if event.button == Some(MouseButton::Left) && p != *pointer.read() {
                            pointer.set(p);
                        }
                    })
            })
            .children(lights)
            .maybe(input.close_blocked || veiled, |group| {
                group.layer(crate::sheet::SHEET_TRAFFIC_LIGHTS)
            })
            .maybe(veiled, |group| {
                group.child(crate::platform::backdrop::Declared::lifted())
            });
        let root = if interactive {
            track_modifiers(root, held)
        } else {
            root
        };
        let root = dimmed(root, style.opacity).map(self.probe, ProbeExt::probe);
        self.overrides.apply(root)
    }
}

/// A panel's own close or full-screen button, a gray disc with its glyph cut out, as Quick Look's in place of traffic lights.
#[derive(PartialEq)]
pub struct WindowButton {
    kind: ButtonKind,
}

impl WindowButton {
    pub fn close() -> Self {
        Self {
            kind: ButtonKind::Close,
        }
    }

    pub fn full_screen() -> Self {
        Self {
            kind: ButtonKind::Maximize,
        }
    }
}

impl Component for WindowButton {
    fn render(&self) -> impl IntoElement {
        let controls = WindowControls::get();
        let fullscreen = controls.status.read().fullscreen;
        let diameter = TITLEBAR.buttons.diameter as f32;
        let side = diameter + 2.0 * TRAFFIC_MARGIN;
        let (glyph, name) = match (self.kind, fullscreen) {
            (ButtonKind::Close, _) => (Glyph::Close, text!("window-close")),
            (_, true) => (Glyph::ZoomExit, text!("exit-full-screen")),
            _ => (Glyph::ZoomEnter, text!("enter-full-screen")),
        };
        let visual = ButtonVisual {
            fill: [per_scheme(PANEL_WINDOW_BUTTON); 4],
            ring: [Rgba::TRANSPARENT; 3],
            glow: [Rgba::TRANSPARENT; 2],
            glyph: Some(Rgba::TRANSPARENT),
            glyph_darker: Rgba::TRANSPARENT,
            scale: 1.0,
            dodge: 0.0,
            lit: false,
        };
        let halo = TrafficHalo {
            color: Rgba::TRANSPARENT,
            blur: 0.0,
            dy: 0.0,
        };
        let disc = light(
            &visual,
            halo,
            Rgba::TRANSPARENT,
            0.0,
            diameter,
            glyph,
            Layers::All,
        );
        let kind = self.kind;
        rect()
            .a11y_role(AccessibilityRole::Button)
            .a11y_alt(name)
            .width(Size::px(diameter))
            .height(Size::px(diameter))
            .maybe_child(disc.map(|handle| {
                rect()
                    .position(
                        Position::new_absolute()
                            .top(-TRAFFIC_MARGIN)
                            .left(-TRAFFIC_MARGIN),
                    )
                    .child(image(handle).width(Size::px(side)).height(Size::px(side)))
            }))
            .on_mouse_down(|event: Event<MouseEventData>| event.stop_propagation())
            .on_press(move |_| match kind {
                ButtonKind::Close => controls.close(),
                _ => controls.toggle_fullscreen(),
            })
    }
}

impl TrafficLights {
    pub fn for_window(focused: bool, fixed: bool) -> Self {
        let fixed = fixed
            || try_consume_root_context::<WindowControls>()
                .is_some_and(|controls| controls.fixed_width);
        let green = green_action(window_behavior().green_button, fixed);
        let fullscreen = try_consume_root_context::<WindowControls>()
            .is_some_and(|controls| controls.status.read().fullscreen);
        // An NSPanel is not `.miniaturizable`: its minimize light, when shown, is greyed.
        let minimizable = try_consume_root_context::<WindowControls>()
            .is_none_or(|controls| controls.panel_behavior.is_none());
        TrafficLights::new()
            .focused(focused)
            .minimizable(minimizable)
            .fullscreen(fullscreen)
            .zoom_supported(green != TitlebarAction::None)
            .fixed_width(fixed)
            .on_action(move |(kind, option_held)| {
                let controls = WindowControls::get();
                match kind {
                    ButtonKind::Close if option_held => controls.close_all(),
                    ButtonKind::Close => controls.close(),
                    ButtonKind::Minimize if option_held => controls.minimize_all(),
                    ButtonKind::Minimize => controls.minimize(),
                    ButtonKind::Maximize if option_held && green == TitlebarAction::Focus => {
                        run_action(&controls, TitlebarAction::Maximize)
                    }
                    ButtonKind::Maximize => run_action(&controls, green),
                }
            })
    }
}

pub(crate) fn window_behavior() -> WindowBehavior {
    thread_local! {
        static LOADED: Cell<Option<(u64, WindowBehavior)>> = const { Cell::new(None) };
    }
    let revision = try_consume_root_context::<DefaultsRevision>()
        .map_or(0, |DefaultsRevision(revision)| *revision.read());
    LOADED.with(|loaded| match loaded.get() {
        Some((seen, behavior)) if seen == revision => behavior,
        _ => {
            let behavior = read_window_behavior();
            loaded.set(Some((revision, behavior)));
            behavior
        }
    })
}

pub(crate) fn run_action(controls: &WindowControls, action: TitlebarAction) {
    match action {
        TitlebarAction::Maximize => controls.toggle_maximize(),
        TitlebarAction::Minimize => controls.minimize(),
        TitlebarAction::Focus => controls.toggle_fullscreen(),
        TitlebarAction::None => {}
    }
}

#[cfg(test)]
mod tests {
    use freya_testing::TestingRunner;
    use torin::prelude::Size2D;

    use super::*;

    #[test]
    fn an_assistive_app_can_press_the_lights_that_act() {
        let lights = || TrafficLights::new().close_only(true).on_action(|_| {});
        let (mut window, ()) = TestingRunner::new(lights, Size2D::new(100.0, 40.0), |_| {}, 1.0);
        window.sync_and_update();
        let lights = window.find_many(|_, element| {
            let node = element.accessibility().builder.clone();
            (node.role() == AccessibilityRole::Button).then(|| {
                (
                    node.supports_action(AccessibilityAction::Click),
                    node.is_disabled(),
                )
            })
        });
        assert_eq!(lights, [(true, false), (false, true), (false, true)]);
    }
}
