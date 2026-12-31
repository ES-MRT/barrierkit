use freya_core::prelude::*;
use torin::prelude::{Gaps, Position, Size};

use crate::platform::{
    WindowControls,
    backdrop::{Declared, NativeSheets, OpenSheets},
};
use crate::styles::{ControlState, LayoutDirection, Painted, Paints, SheetStyle, Theme, resolve};
use crate::theme::color;

// A sheet drawn in its window's own tree holds the keyboard its window gave up.
#[derive(Clone, PartialEq)]
pub(crate) struct InSheet;

// AppKit: under a sheet the window still drags by its title bar and minimizes and zooms.
pub(crate) const SHEET_TITLEBAR: Layer = Layer::OverlayLevel(2);
pub(crate) const SHEET_TRAFFIC_LIGHTS: Layer = Layer::OverlayLevel(3);

// How much of the veil shows, 0 where the platform draws its own.
pub(crate) fn use_sheet_veil() -> f32 {
    let open = OpenSheets::any();
    let veiled = crate::animation::use_animated_opacity(
        f32::from(u8::from(open)),
        crate::styles::Animation::Custom {
            duration_ms: u64::from(ctdesign::GLASS_SHEET_DIM_MS),
            curve: if open { veil_shown } else { veil_hidden },
        },
    );
    let veiled_by_platform = try_consume_root_context::<NativeSheets>()
        .is_some_and(|sheets| sheets.0)
        || try_consume_root_context::<WindowControls>().is_none_or(|window| window.desktop);
    if veiled_by_platform { 0.0 } else { veiled }
}

#[derive(PartialEq)]
pub(crate) struct SheetVeil;

impl Component for SheetVeil {
    fn render(&self) -> impl IntoElement {
        let open = OpenSheets::any();
        let veiled = use_sheet_veil();
        if veiled <= 0.0 {
            return rect();
        }
        let style: SheetStyle = resolve(&Theme::tengen());
        let paints = Paints::current(ControlState::default());
        rect()
            .position(Position::new_absolute().left(0.0).top(0.0))
            .width(Size::fill())
            .height(Size::percent(100.0))
            .layer(Layer::Overlay)
            .painted(&paints, &style.scrim)
            .opacity(veiled)
            // The bars and the glass stand on surfaces above the window's: the veil covers them from one of its own.
            .child(Declared::layer())
            .maybe(open, |veil| {
                veil.on_mouse_down(|event: Event<MouseEventData>| event.stop_propagation())
            })
    }
}

fn veil_shown(progress: f32) -> f32 {
    let [x1, y1, x2, y2] = ctdesign::GLASS_SHEET_SLIDE_IN_CURVE;
    ctdesign::cubic_bezier(x1, y1, x2, y2, progress)
}

fn veil_hidden(progress: f32) -> f32 {
    let [x1, y1, x2, y2] = ctdesign::GLASS_SHEET_SLIDE_OUT_CURVE;
    ctdesign::cubic_bezier(x1, y1, x2, y2, progress)
}

// A sheet's own surface: its padding, shape, background, border and shadow.
pub(crate) fn sheet_panel(content: impl IntoElement, style: &SheetStyle) -> Element {
    let paints = Paints::current(ControlState::default());
    crate::controls::shadowed(
        rect()
            .a11y_role(AccessibilityRole::Dialog)
            .padding(Gaps::new_all(style.padding))
            .corner_radius(
                style
                    .shape
                    .corner_radius(0.0, 0.0, LayoutDirection::LeftToRight),
            )
            .painted(&paints, &style.background)
            .map(style.border.as_ref(), |el, (paint, width)| {
                el.border(
                    Border::new()
                        .width(*width)
                        .alignment(BorderAlignment::Outer)
                        .fill(color(paints.color(paint))),
                )
            })
            .child(content),
        &style.shadows,
    )
    .into_element()
}
