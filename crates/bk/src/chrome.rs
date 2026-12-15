use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use freya_core::prelude::*;
use torin::prelude::{Gaps, Position, Size};

use crate::{
    platform::{PopupFrame, PopupSurface, Timers, WindowControls},
    style::{concentric, continuous_corner},
    styles::{FullscreenBarStyle, Theme, resolve, use_provide_theme},
};

fn use_focus_bar_reveal() {
    let controls = try_consume_root_context::<WindowControls>();
    let fallback = use_state(|| false);
    let shown = controls
        .as_ref()
        .map_or(fallback, |controls| controls.focus_bar);
    let style: FullscreenBarStyle = resolve(&Theme::tengen());
    let progress = crate::animation::use_switch_progress(shown, style.animation);
    if let Some(controls) = controls {
        let mut state = controls.focus_bar_progress;
        state.set_if_modified(progress);
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum EdgeReveal {
    Hidden,
    Arming,
    Shown,
}

// Where no compositor brings the bar down in full screen: the pointer held at the window's top shows it after the
// delay, as Malaysia's menu bar, and it goes once the pointer is `hide_below` past the bar.
fn edge_reveal(state: EdgeReveal, y: f32, bar_bottom: f32) -> EdgeReveal {
    let bar = ctdesign::FULLSCREEN_BAR;
    match state {
        EdgeReveal::Shown if y > bar_bottom + bar.hide_below => EdgeReveal::Hidden,
        EdgeReveal::Shown => EdgeReveal::Shown,
        _ if y <= bar.reveal_edge => EdgeReveal::Arming,
        _ => EdgeReveal::Hidden,
    }
}

fn use_edge_reveal() -> impl FnOnce(Rect) -> Rect {
    let controls = try_consume_root_context::<WindowControls>()
        .filter(|controls| controls.edge_reveal && controls.status.read().fullscreen);
    let state = use_hook(|| Rc::new(Cell::new(EdgeReveal::Hidden)));
    let arms = use_hook(|| Rc::new(Cell::new(0u64)));
    move |root: Rect| {
        let Some(controls) = controls else {
            return root;
        };
        root.on_global_pointer_move(move |event: Event<PointerEventData>| {
            let bar_bottom = *controls.bar_height.peek();
            let was = state.get();
            let next = edge_reveal(was, event.global_location().y as f32, bar_bottom);
            state.set(next);
            let mut shown = controls.focus_bar;
            if next == EdgeReveal::Hidden {
                shown.set_if_modified(false);
            }
            if next == EdgeReveal::Arming && was != EdgeReveal::Arming {
                arms.set(arms.get() + 1);
                let (arm, arms, state) = (arms.get(), arms.clone(), state.clone());
                Timers::get().after(
                    Duration::from_millis(ctdesign::FULLSCREEN_BAR.reveal_delay_ms as u64),
                    move || {
                        if arms.get() == arm && state.get() == EdgeReveal::Arming {
                            let mut shown = shown;
                            state.set(EdgeReveal::Shown);
                            shown.set_if_modified(true);
                        }
                    },
                );
            }
        })
    }
}

// A file drag held over a window that is not the active one brings it to the front after the spring delay, as Finder's
// windows spring to the front.
fn use_spring_to_front() -> impl FnOnce(Rect) -> Rect {
    let controls = try_consume_root_context::<WindowControls>();
    let hovers = use_hook(|| Rc::new(Cell::new(0u64)));
    let mut over = use_state(|| false);
    move |root: Rect| {
        let Some(controls) = controls else {
            return root;
        };
        let springs = hovers.clone();
        root.on_global_file_hover(move |_| {
            if *over.peek() {
                return;
            }
            over.set(true);
            hovers.set(hovers.get() + 1);
            if controls.status.peek().activated {
                return;
            }
            let (hover, hovers, controls) = (hovers.get(), hovers.clone(), controls.clone());
            Timers::get().after(
                Duration::from_millis(ctdesign::DRAG.spring_delay_ms as u64),
                move || {
                    if hovers.get() == hover {
                        controls.make_key_and_order_front();
                    }
                },
            );
        })
        .on_global_file_hover_cancelled(move |_| {
            over.set_if_modified(false);
            springs.set(springs.get() + 1);
        })
    }
}

pub(crate) fn themed_root(theme: Theme, app: impl IntoElement) -> Rect {
    use_provide_theme(theme);
    use_focus_bar_reveal();
    let edge_reveal = use_edge_reveal();
    let spring_to_front = use_spring_to_front();
    if try_consume_root_context::<WindowControls>().is_some_and(|controls| controls.hud) {
        crate::theme::use_appearance(|config| {
            config.color_scheme = ctappearance::ColorScheme::Dark
        });
    }
    if let Some(frame) = try_consume_root_context::<PopupFrame>() {
        return popup_surface(frame, app);
    }
    let lines = frame_lines();
    edge_reveal(spring_to_front(rect()))
        .expanded()
        .child(app)
        .child(crate::views::feedback::SheetVeil)
        .maybe(lines.is_some(), |root| {
            let resolved = crate::theme::resolved();
            let background =
                crate::theme::surface_background(&resolved, crate::theme::SurfaceKind::Toplevel);
            root.background(crate::theme::color(background))
                .corner_radius(continuous_corner(ctdesign::CORNER_WINDOW.fitted))
                .overflow(Overflow::Clip)
        })
        .maybe_child(lines)
}

// The surface under a popup the system does not frame: inside the shadow's margin, the content clipped to the
// popup's corner, the window's frame lines and the shadow AppKit gives a panel that is not main. A sheet paints its own.
fn popup_surface(frame: PopupFrame, app: impl IntoElement) -> Rect {
    let root = rect()
        .expanded()
        .padding(Gaps::new_all(frame.margin() as f32));
    if frame.0 == PopupSurface::Sheet {
        return root.child(app);
    }
    let corner = continuous_corner(frame.0.corner());
    let shadow = crate::theme::resolved()
        .scheme
        .pick([
            ctdesign::WINDOW_SHADOW_LIGHT,
            ctdesign::WINDOW_SHADOW_DARK,
            ctdesign::WINDOW_SHADOW_DARK,
        ])
        .inactive;
    let shadow_color = ctdesign::Rgba {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: shadow.opacity,
    };
    root.child(
        rect()
            .expanded()
            .corner_radius(corner)
            .shadow(
                Shadow::new()
                    .y(shadow.y_offset)
                    .blur(2.0 * shadow.sigma)
                    .spread(ctdesign::WINDOW_SHADOW_SPREAD)
                    .color(crate::theme::color(shadow_color)),
            )
            .child(
                rect()
                    .expanded()
                    .corner_radius(corner)
                    .overflow(Overflow::Clip)
                    .child(app),
            )
            .child(lines(corner, true)),
    )
}

fn frame_lines() -> Option<Rect> {
    let controls =
        try_consume_root_context::<WindowControls>().filter(WindowControls::draws_frame)?;
    let activated = controls.status.read().activated;
    Some(lines(
        continuous_corner(ctdesign::CORNER_WINDOW.fitted),
        activated,
    ))
}

fn lines(corner: CornerRadius, activated: bool) -> Rect {
    let lines = crate::theme::resolved().scheme.pick([
        ctdesign::FRAME_LINES_LIGHT,
        ctdesign::FRAME_LINES_DARK,
        ctdesign::FRAME_LINES_DARK_TINT,
    ]);
    let (outer, inner) = if activated {
        (lines.outer, lines.inner)
    } else {
        (lines.outer_inactive, lines.inner_inactive)
    };
    let scale = *Platform::get().current_window().scale_factor.read() as f32;
    let width = (ctdesign::FRAME_LINE_WIDTH * scale).round().max(1.0) / scale;
    let line = |fill| {
        Border::new()
            .fill(crate::theme::color(fill))
            .width(width)
            .alignment(BorderAlignment::Inner)
    };
    rect()
        .position(Position::new_absolute().top(0.0).left(0.0))
        .width(Size::percent(100.0))
        .height(Size::percent(100.0))
        .layer(Layer::OverlayLevel(16))
        .interactive(Interactive::No)
        .corner_radius(corner)
        .border(line(outer))
        .padding(width)
        .child(
            rect()
                .expanded()
                .corner_radius(concentric(corner, width))
                .border(line(inner)),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pointer_at_the_top_arms_the_bar_which_stays_until_the_pointer_is_well_below_it() {
        let (edge, below) = (
            ctdesign::FULLSCREEN_BAR.reveal_edge,
            ctdesign::FULLSCREEN_BAR.hide_below,
        );
        assert_eq!(
            edge_reveal(EdgeReveal::Hidden, 300.0, 52.0),
            EdgeReveal::Hidden
        );
        assert_eq!(
            edge_reveal(EdgeReveal::Hidden, edge, 52.0),
            EdgeReveal::Arming
        );
        assert_eq!(
            edge_reveal(EdgeReveal::Arming, 20.0, 52.0),
            EdgeReveal::Hidden
        );
        assert_eq!(
            edge_reveal(EdgeReveal::Shown, 52.0 + below, 52.0),
            EdgeReveal::Shown
        );
        assert_eq!(
            edge_reveal(EdgeReveal::Shown, 53.0 + below, 52.0),
            EdgeReveal::Hidden
        );
    }
}
