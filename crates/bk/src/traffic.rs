use ctappearance::traffic::{ButtonVisual, Glyph, TrafficInput, TrafficPointer};
use ctdesign::{ButtonKind, PANEL_WINDOW_BUTTON, Rgba, TITLEBAR, TRAFFIC_MARGIN, TrafficHalo};
use freya_core::elements::image::image;
use freya_core::prelude::*;
use torin::prelude::{Direction, Position, Size};

use crate::ProbeExt;
use crate::animation::use_animated;
use crate::controls::dimmed;
use crate::elements::{Overrides, forward_overrides};
use crate::i18n::text;
use crate::interaction::{track_modifiers, use_held_modifiers};
use crate::platform::WindowControls;
use crate::styles::{ControlState, Theme, TrafficLightsStyle, per_scheme, resolve};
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

fn light_images(
    style: &TrafficLightsStyle,
    visual: &ButtonVisual,
    halo: TrafficHalo,
    (index, fixed_width, fullscreen): (usize, bool, bool),
    exit_mix: f32,
) -> Vec<Element> {
    let side = style.diameter + 2.0 * TRAFFIC_MARGIN;
    let layer = |glyph, layers, opacity: f32| {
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
        layer(Glyph::of(index, fixed_width, fullscreen), Layers::All, 1.0)
            .into_iter()
            .collect()
    }
}

forward_overrides!(TrafficLights);

impl Component for TrafficLights {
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
            }
        });
        let exit_mix = use_animated(f32::from(u8::from(input.fullscreen)), style.animation);
        let zoom_shown = input.zoom_supported || self.fixed_width;
        let close_blocked = crate::views::feedback::OpenSheets::any();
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
                } && !(close_blocked && kind == ButtonKind::Close);
                let state = ControlState {
                    hovered: input.group_hovered,
                    pressed: input.pressed == Some(kind) && (input.focused || input.group_hovered),
                    focused: input.focused,
                    disabled: !admitted,
                };
                let visual = *style.looks[index].resolve(state);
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
                let child_probe = self.probe.map(|base| match kind {
                    ButtonKind::Close => format!("{base}.close").into_boxed_str(),
                    ButtonKind::Minimize => format!("{base}.minimize").into_boxed_str(),
                    ButtonKind::Maximize => format!("{base}.zoom").into_boxed_str(),
                });
                let name = match kind {
                    ButtonKind::Close => text!("window-close"),
                    ButtonKind::Minimize => text!("window-minimize"),
                    ButtonKind::Maximize => text!("window-zoom"),
                };
                rect()
                    .a11y_role(AccessibilityRole::Button)
                    .a11y_alt(name)
                    .width(Size::px(diameter))
                    .height(Size::px(diameter))
                    .children(light_images(
                        &style,
                        &visual,
                        halo,
                        (index, plus, input.fullscreen),
                        exit_mix,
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
            .maybe(close_blocked, |group| {
                group.layer(crate::views::feedback::SHEET_TRAFFIC_LIGHTS)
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
            glyph: Some(Rgba::TRANSPARENT),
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
