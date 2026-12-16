use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use ctappearance::SidebarGlass;
use ctdesign::{
    CORNER_WINDOW, MATERIAL_INSPECTOR_BLUR, MATERIAL_INSPECTOR_SATURATION,
    MATERIAL_INSPECTOR_TINT_DARK, MATERIAL_INSPECTOR_TINT_LIGHT, MATERIAL_SIDEBAR_BLEED_FAR,
    MATERIAL_SIDEBAR_BLEED_NEAR, MATERIAL_SIDEBAR_BLEED_REACH,
    MATERIAL_SIDEBAR_BLEED_SATURATION_DARK, MATERIAL_SIDEBAR_BLEED_SATURATION_LIGHT,
    MATERIAL_SIDEBAR_BLUR, MATERIAL_SIDEBAR_EDGE_NEAR_LENGTH_DARK,
    MATERIAL_SIDEBAR_EDGE_NEAR_LENGTH_LIGHT, Rgba,
};
use freya_core::data::LayoutData;
use freya_core::element::{ElementExt, RenderContext};
use freya_core::prelude::*;
use freya_core::tree::DiffModifies;
use freya_engine::prelude::{
    BlendMode, ClipOp, Paint, RRect, Rect as SkRect, SaveLayerRec, TileMode, blur, color_filters,
    image_filters,
};
use torin::prelude::{Area, Position, Size};

use crate::elements::{Overrides, forward_overrides};
use crate::theme::{SurfaceKind, color, surface_background};

use crate::glass::{layout, leaf};
use crate::platform::{GlassOutbox, GlassPanels, GlassSupport, PanelMaterial};

const BLEED_STOPS: usize = 12;

pub(crate) fn sidebar_glass() -> Option<SidebarGlass> {
    let supported = try_consume_root_context::<GlassSupport>().is_some_and(|support| support.0);
    let over_backdrop = crate::backdrop::tinted().is_some();
    crate::theme::resolved().sidebar.glass.filter(|_| {
        !over_backdrop
            && crate::glass::requests_effects(
                supported,
                crate::glass::transparency_reduced(),
                crate::platform::COMPOSITOR_DRAWS_REDUCED,
            )
    })
}

// The sidebar and the inspector are the platform's own split items, whose glass shows what lies under them.
pub(crate) fn native_pane_glass() -> bool {
    crate::platform::NATIVE_PANES && sidebar_glass().is_some() && crate::glass::native_glass()
}

fn rounded(area: Area) -> (i32, i32, i32, i32) {
    (
        area.min_x().round() as i32,
        area.min_y().round() as i32,
        area.width().round() as i32,
        area.height().round() as i32,
    )
}

pub(crate) fn use_publish_inspector(area: Option<Area>) {
    let sent = use_hook(|| Rc::new(Cell::new(None)));
    let rect = area
        .filter(|area| area.width() > 0.0 && area.height() > 0.0)
        .map(rounded);
    let outbox = use_hook(GlassOutbox::get);
    if sent.get() != rect {
        sent.set(rect);
        outbox.put_inspector(rect);
    }
    use_drop(move || {
        if sent.get().is_some() {
            outbox.put_inspector(None);
        }
    });
}

pub(crate) fn use_publish(
    glass: bool,
    radius: f32,
    area: Area,
    contents_above: bool,
    material: PanelMaterial,
) {
    let sent = use_hook(|| Rc::new(RefCell::new(GlassPanels::default())));
    let panels = if glass && area.width() > 0.0 && area.height() > 0.0 {
        GlassPanels {
            radius: radius.round() as u32,
            rects: vec![rounded(area)],
            inspector: None,
            contents_above,
            material,
        }
    } else {
        GlassPanels::default()
    };
    let outbox = use_hook(GlassOutbox::get);
    if *sent.borrow() != panels {
        *sent.borrow_mut() = panels.clone();
        outbox.put(panels);
    }
    use_drop(move || {
        if *sent.borrow() != GlassPanels::default() {
            outbox.put(GlassPanels::default());
        }
    });
}

#[derive(PartialEq)]
struct Hole {
    radius: f32,
    layout: LayoutData,
}

// The compositor draws the glass under the window, so the window must leave the panel transparent.
pub(crate) fn hole(offset: (f32, f32), size: (f32, f32), radius: f32) -> Element {
    leaf(Hole {
        radius,
        layout: layout(
            Size::px(size.0),
            Size::px(size.1),
            Position::new_absolute().left(offset.0).top(offset.1),
        ),
    })
}

impl ElementExt for Hole {
    fn changed(&self, other: &Rc<dyn ElementExt>) -> bool {
        !crate::style_diff(self, other).is_empty()
    }

    // The hole's size lives in `layout`: a style-only diff leaves it at the size it was first measured.
    fn diff(&self, other: &Rc<dyn ElementExt>) -> DiffModifies {
        let modifies = crate::style_diff(self, other);
        if modifies.is_empty() {
            modifies
        } else {
            modifies | DiffModifies::LAYOUT
        }
    }

    fn layout(&'_ self) -> Cow<'_, LayoutData> {
        Cow::Borrowed(&self.layout)
    }

    fn render(&self, context: RenderContext) {
        let area = context.layout_node.visible_area();
        let bounds = SkRect::new(area.min_x(), area.min_y(), area.max_x(), area.max_y());
        let radius = self.radius * context.scale_factor as f32;
        let mut paint = Paint::default();
        paint.set_anti_alias(true);
        paint.set_blend_mode(BlendMode::Clear);
        context
            .canvas
            .draw_rrect(RRect::new_rect_xy(bounds, radius, radius), &paint);
    }
}

#[derive(PartialEq)]
pub struct WindowGlass {
    content: Element,
    overrides: Overrides,
}

impl WindowGlass {
    pub fn new(content: impl IntoElement) -> Self {
        Self {
            content: content.into_element(),
            overrides: Overrides::default(),
        }
    }
}

forward_overrides!(WindowGlass);

impl Component for WindowGlass {
    fn render(&self) -> impl IntoElement {
        // Under Reduce Transparency the panel is the window's solid, not the sidebar's, as Quick Look's.
        let glass = sidebar_glass().filter(|_| !crate::glass::transparency_reduced());
        let radius = CORNER_WINDOW.fitted;
        let mut area = use_state(Area::default);
        use_publish(
            glass.is_some(),
            radius,
            *area.read(),
            false,
            PanelMaterial::Window,
        );
        // The panel wraps its content, so a window sized to its content keeps that size.
        let root = rect()
            .on_sized(move |event: Event<SizedEventData>| area.set_if_modified(event.area))
            .map(
                glass.is_none().then(crate::theme::resolved),
                |el, resolved| {
                    el.background(color(surface_background(&resolved, SurfaceKind::Toplevel)))
                },
            )
            .maybe_child(glass.map(|_| {
                let size = area.read().size;
                hole((0.0, 0.0), (size.width, size.height), radius)
            }))
            .child(self.content.clone());
        self.overrides.apply(root)
    }
}

#[derive(PartialEq)]
struct PaneMaterial {
    tint: Rgba,
    layout: LayoutData,
}

// Finder's preview pane over the content laid out under it: the content blurred and saturated, a third of it
// through a grey, uniform, in the active and the inactive window (fushi/docs/finder-behavior/content-under-pane.md §2).
pub(crate) fn pane_material(size: (f32, f32), position: Position) -> Element {
    let dark = crate::theme::resolved().scheme.is_dark();
    rect()
        .position(position)
        .width(Size::px(size.0))
        .height(Size::px(size.1))
        .interactive(false)
        .child(leaf(PaneMaterial {
            tint: if dark {
                MATERIAL_INSPECTOR_TINT_DARK
            } else {
                MATERIAL_INSPECTOR_TINT_LIGHT
            },
            layout: layout(Size::px(size.0), Size::px(size.1), Position::default()),
        }))
        .into_element()
}

impl ElementExt for PaneMaterial {
    fn changed(&self, other: &Rc<dyn ElementExt>) -> bool {
        !crate::style_diff(self, other).is_empty()
    }

    fn diff(&self, other: &Rc<dyn ElementExt>) -> DiffModifies {
        let modifies = crate::style_diff(self, other);
        if modifies.is_empty() {
            modifies
        } else {
            modifies | DiffModifies::LAYOUT
        }
    }

    fn layout(&'_ self) -> Cow<'_, LayoutData> {
        Cow::Borrowed(&self.layout)
    }

    fn render(&self, context: RenderContext) {
        let area = context.layout_node.visible_area();
        let pane = SkRect::new(area.min_x(), area.min_y(), area.max_x(), area.max_y());
        let sigma = MATERIAL_INSPECTOR_BLUR * context.scale_factor as f32;
        let Some(filter) = image_filters::color_filter(
            color_filters::matrix_row_major(
                &saturated(MATERIAL_INSPECTOR_SATURATION),
                color_filters::Clamp::Yes,
            ),
            blur(
                (sigma, sigma),
                TileMode::Clamp,
                image_filters::crop(pane, TileMode::Clamp, None),
                None,
            ),
            None,
        ) else {
            return;
        };
        // The material takes the content's place: the content's own background may be the window's, not drawn here.
        let mut replace = Paint::default();
        replace.set_blend_mode(BlendMode::Src);
        let canvas = context.canvas;
        let outer = canvas.save();
        canvas.clip_rect(pane, ClipOp::Intersect, false);
        canvas.save_layer(
            &SaveLayerRec::default()
                .bounds(&pane)
                .backdrop(&filter)
                .paint(&replace),
        );
        let mut tint = Paint::default();
        tint.set_color(color(self.tint));
        canvas.draw_rect(pane, &tint);
        canvas.restore_to_count(outer);
    }
}

#[derive(PartialEq)]
struct Bleed {
    content_after: bool,
    dark: bool,
    layout: LayoutData,
}

// macOS lets the content a view draws beside a pane into the pane's glass, stronger towards the divider.
pub(crate) fn bleed(size: (f32, f32), position: Position, content_after: bool) -> Element {
    // Freya paints deeper nodes later: the layer puts this after the pane's hole and the content it reads.
    rect()
        .position(position)
        .width(Size::px(size.0))
        .height(Size::px(size.1))
        .layer(crate::titlebar::TITLEBAR_OVERLAY_LAYER - 1)
        .interactive(false)
        .child(leaf(Bleed {
            content_after,
            dark: crate::theme::resolved().scheme.is_dark(),
            layout: layout(Size::px(size.0), Size::px(size.1), Position::default()),
        }))
        .into_element()
}

fn saturated(amount: f32) -> [f32; 20] {
    let [red, green, blue] = Rgba::LUMA.map(|luma| luma * (1.0 - amount));
    #[rustfmt::skip]
    let matrix = [
        red + amount, green, blue, 0.0, 0.0,
        red, green + amount, blue, 0.0, 0.0,
        red, green, blue + amount, 0.0, 0.0,
        0.0, 0.0, 0.0, 1.0, 0.0,
    ];
    matrix
}

impl ElementExt for Bleed {
    fn changed(&self, other: &Rc<dyn ElementExt>) -> bool {
        !crate::style_diff(self, other).is_empty()
    }

    fn diff(&self, other: &Rc<dyn ElementExt>) -> DiffModifies {
        let modifies = crate::style_diff(self, other);
        if modifies.is_empty() {
            modifies
        } else {
            modifies | DiffModifies::LAYOUT
        }
    }

    fn layout(&'_ self) -> Cow<'_, LayoutData> {
        Cow::Borrowed(&self.layout)
    }

    fn render(&self, context: RenderContext) {
        let area = context.layout_node.visible_area();
        let pane = SkRect::new(area.min_x(), area.min_y(), area.max_x(), area.max_y());
        let (width, scale) = (pane.width(), context.scale_factor as f32);
        // The strip of content beside the divider and past its line, its edge repeated into the pane.
        let (divider, inward, strip) = if self.content_after {
            (pane.right, -1.0, pane.with_offset((width + scale, 0.0)))
        } else {
            (pane.left, 1.0, pane.with_offset((-width - scale, 0.0)))
        };
        let (saturation, near_length) = if self.dark {
            (
                MATERIAL_SIDEBAR_BLEED_SATURATION_DARK,
                MATERIAL_SIDEBAR_EDGE_NEAR_LENGTH_DARK,
            )
        } else {
            (
                MATERIAL_SIDEBAR_BLEED_SATURATION_LIGHT,
                MATERIAL_SIDEBAR_EDGE_NEAR_LENGTH_LIGHT,
            )
        };
        let sigma = MATERIAL_SIDEBAR_BLUR * scale;
        let Some(filter) = image_filters::color_filter(
            color_filters::matrix_row_major(&saturated(saturation), color_filters::Clamp::Yes),
            blur(
                (sigma, sigma),
                TileMode::Clamp,
                image_filters::crop(strip, TileMode::Clamp, None),
                None,
            ),
            None,
        ) else {
            return;
        };
        let stops: Vec<(f32, Rgba)> = (0..=BLEED_STOPS)
            .map(|stop| {
                let offset = stop as f32 / BLEED_STOPS as f32;
                let distance = offset * width;
                let through = MATERIAL_SIDEBAR_BLEED_NEAR
                    * (-distance / (near_length * scale)).exp()
                    + MATERIAL_SIDEBAR_BLEED_FAR
                        * (-distance / (MATERIAL_SIDEBAR_BLEED_REACH * width)).exp();
                (
                    offset,
                    Rgba {
                        a: through,
                        ..Rgba::TRANSPARENT
                    },
                )
            })
            .collect();
        let mut mask = Paint::default();
        mask.set_blend_mode(BlendMode::DstIn);
        mask.set_shader(crate::style::linear(
            (divider, pane.top),
            (divider + inward * width, pane.top),
            &stops,
        ));
        // Under what the pane already holds, so its rows stay as they are.
        let mut under = Paint::default();
        under.set_blend_mode(BlendMode::DstOver);
        let canvas = context.canvas;
        let outer = canvas.save();
        // The layer spans the strip too, so the filter can read it; over the content it changes nothing.
        let both = SkRect::new(
            pane.left.min(strip.left),
            pane.top,
            pane.right.max(strip.right),
            pane.bottom,
        );
        canvas.clip_rect(both, ClipOp::Intersect, false);
        canvas.save_layer(
            &SaveLayerRec::default()
                .bounds(&both)
                .backdrop(&filter)
                .paint(&under),
        );
        canvas.draw_rect(pane, &mask);
        canvas.restore_to_count(outer);
    }
}
