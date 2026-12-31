use std::any::Any;
use std::borrow::Cow;
use std::rc::Rc;

use ctappearance::material::Material;
use ctdesign::{HAIRLINE, Rgba, Rgba8};
use freya_core::data::LayoutData;
use freya_core::element::{Element, ElementExt, RenderContext};
use freya_core::integration::RenderPipeline;
use freya_core::layers::Layers;
use freya_core::node_id::NodeId;
use freya_core::prelude::{BorderAlignment, Color, State, try_consume_root_context};
use freya_core::tree::{DiffModifies, Tree};
use freya_engine::prelude::{
    Canvas, Color4f, FontCollection, FontMgr, Paint, PaintStyle, RRect, Rect as SkRect,
};
use torin::prelude::{Area, Gaps, Point2D, Position, Size, Size2D};

use crate::modifiers::VerticalEdge;

use super::MOST_CHROMES;
use super::glass::Rects;
use super::window_style::{Edge, ScrollEdgeEffectStyle, WireMaterial};

#[derive(Clone, Copy)]
pub(crate) struct BackdropSupport(pub(crate) bool);

#[derive(Clone, Copy)]
pub(crate) struct NativeGlass(pub(crate) bool);

#[derive(Clone, Copy)]
pub(crate) struct NativeSheets(pub(crate) bool);

// A window-modal sheet leaves minimize and zoom working but disables close, as in AppKit.
#[derive(Clone, Copy)]
pub(crate) struct OpenSheets(pub(crate) State<u32>);

impl OpenSheets {
    pub(crate) fn any() -> bool {
        try_consume_root_context::<OpenSheets>().is_some_and(|OpenSheets(open)| *open.read() > 0)
    }
}

#[derive(Clone, Copy)]
pub(crate) struct NativePopovers(pub(crate) bool);

#[derive(Clone, Copy)]
pub(crate) struct SystemWindowBackground(pub(crate) bool);

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Effect {
    ScrollEdge {
        edge: Edge,
        style: ScrollEdgeEffectStyle,
        fill: Option<Rgba8>,
    },
    Material {
        material: Material,
        radius: u32,
    },
    Glass {
        radius: u32,
        clear: bool,
        spacing: u32,
        tint: Option<Rgba>,
        rim: Option<Rgba>,
        toolbar: bool,
        // The layout node that declares it, stable while its capsule lives; 0 until `collect` reads it.
        id: u32,
        overflow: bool,
    },
    // The platform's own pane glass lies under the container, so the content beside it shows through the glass.
    Pane,
    // Finder's preview pane, the inspector material, where the compositor draws it.
    Inspector,
    // The platform's own title bar lies under this strip: AppKit's titlebar material and separator.
    Titlebar,
    // Nothing native lies under it; the layer of its own lets the title ride with the full-screen bar.
    Layer,
    // A layer that leaves the chrome around it: the window's buttons, which a sheet's veil does not cover.
    Lifted,
}

// How a glass looks: SwiftUI's `Glass.clear` and `Glass.tint`, and how near two glasses of one container merge.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct GlassLook {
    pub(crate) clear: bool,
    pub(crate) spacing: f32,
    pub(crate) tint: Option<Rgba>,
    // A capsule of the window's toolbar, which the compositor draws in Finder's toolbar look.
    pub(crate) toolbar: bool,
    // The toolbar's «»» capsule, whose edge the compositor moves on Finder's overflow spring.
    pub(crate) overflow: bool,
}

#[derive(PartialEq)]
pub(crate) struct Declared {
    pub(crate) effect: Effect,
    pub(crate) layout: LayoutData,
}

impl ElementExt for Declared {
    fn changed(&self, other: &std::rc::Rc<dyn ElementExt>) -> bool {
        !crate::style_diff(self, other).is_empty()
    }

    // The size lives in `layout`: a style-only diff leaves it at the size it was first measured.
    fn diff(&self, other: &std::rc::Rc<dyn ElementExt>) -> DiffModifies {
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

    // AppKit's glass draws its HAIRLINE rim just outside its frame; where the system draws none, the kit does.
    fn render(&self, context: RenderContext) {
        let Effect::Glass {
            radius,
            rim: Some(rim),
            ..
        } = self.effect
        else {
            return;
        };
        let area = context.layout_node.visible_area();
        let width = HAIRLINE * context.scale_factor as f32;
        let bounds = SkRect::new(area.min_x(), area.min_y(), area.max_x(), area.max_y())
            .with_outset((width / 2.0, width / 2.0));
        let corner = radius as f32 * context.scale_factor as f32 + width / 2.0;
        let mut paint = Paint::default();
        paint.set_style(PaintStyle::Stroke);
        paint.set_stroke_width(width);
        paint.set_anti_alias(true);
        paint.set_color4f(Color4f::new(rim.r, rim.g, rim.b, rim.a), None);
        context
            .canvas
            .draw_rrect(RRect::new_rect_xy(bounds, corner, corner), &paint);
    }
}

impl Declared {
    fn scroll_edge(
        edge: Edge,
        style: ScrollEdgeEffectStyle,
        fill: Option<Rgba8>,
        layout: LayoutData,
    ) -> Element {
        crate::glass::leaf(Self {
            effect: Effect::ScrollEdge { edge, style, fill },
            layout,
        })
    }

    // SwiftUI's bar over a scroll view's edge: an even blur behind the whole bar that stops sharp at its inner side, as Finder's toolbar and path bar (measured 2026-11-27).
    // The leaf runs `trailing` past its holder by its own margin: the holder must stay the bar, whose subtree is the chrome drawn above the edge.
    pub(crate) fn hard_edge(
        edge: VerticalEdge,
        depth: f32,
        trailing: f32,
        fill: Option<Rgba8>,
    ) -> Element {
        Self::scroll_edge(
            match edge {
                VerticalEdge::Top => Edge::Top,
                VerticalEdge::Bottom => Edge::Bottom,
            },
            ScrollEdgeEffectStyle::Hard,
            fill,
            torin::node::Node {
                width: Size::fill(),
                height: Size::px(depth),
                position: Position::new_absolute(),
                margin: Gaps::new(0.0, -trailing, 0.0, 0.0),
                ..Default::default()
            }
            .into(),
        )
    }

    pub(crate) fn soft_top_edge(depth: f32) -> Element {
        Self::scroll_edge(
            Edge::Top,
            ScrollEdgeEffectStyle::Soft,
            None,
            crate::glass::layout(Size::fill(), Size::px(depth), Position::new_absolute()),
        )
    }

    pub(crate) fn glass(
        radius: f32,
        (width, height): (f32, f32),
        (left, top): (f32, f32),
        look: GlassLook,
    ) -> Element {
        crate::glass::leaf(Self {
            effect: Effect::Glass {
                radius: radius.round() as u32,
                clear: look.clear,
                spacing: look.spacing.round() as u32,
                tint: look.tint,
                rim: (!crate::platform::SYSTEM_GLASS_RIM)
                    .then(|| crate::theme::resolved().toolgroup.palette.rim),
                toolbar: look.toolbar,
                id: 0,
                overflow: look.overflow,
            },
            layout: crate::glass::layout(
                Size::px(width),
                Size::px(height),
                Position::new_absolute().top(top).left(left),
            ),
        })
    }

    pub(crate) fn pane() -> Element {
        crate::glass::leaf(Self {
            effect: Effect::Pane,
            layout: crate::glass::layout(Size::fill(), Size::fill(), Position::new_absolute()),
        })
    }

    // The inspector's own pane where the compositor draws it: Finder's inspector material, square, with no lens or rim.
    pub(crate) fn pane_glass((left, top): (f32, f32), (width, height): (f32, f32)) -> Element {
        crate::glass::leaf(Self {
            effect: Effect::Inspector,
            layout: crate::glass::layout(
                Size::px(width),
                Size::px(height),
                Position::new_absolute().top(top).left(left),
            ),
        })
    }

    pub(crate) fn titlebar(height: f32) -> Element {
        crate::glass::leaf(Self {
            effect: Effect::Titlebar,
            layout: crate::glass::layout(Size::fill(), Size::px(height), Position::new_absolute()),
        })
    }

    pub(crate) fn layer() -> Element {
        crate::glass::leaf(Self {
            effect: Effect::Layer,
            layout: crate::glass::layout(Size::px(0.0), Size::px(0.0), Position::new_absolute()),
        })
    }

    pub(crate) fn lifted() -> Element {
        crate::glass::leaf(Self {
            effect: Effect::Lifted,
            layout: crate::glass::layout(Size::px(0.0), Size::px(0.0), Position::new_absolute()),
        })
    }

    // A chrome holds its holder's whole area, so ink that overhangs a bar is not clipped to the bar.
    pub(crate) fn filled_layer() -> Element {
        crate::glass::leaf(Self {
            effect: Effect::Layer,
            layout: crate::glass::layout(Size::fill(), Size::fill(), Position::new_absolute()),
        })
    }

    pub(crate) fn material(material: Material, radius: f32) -> Element {
        crate::glass::leaf(Self {
            effect: Effect::Material {
                material,
                radius: radius.round() as u32,
            },
            layout: crate::glass::layout(Size::fill(), Size::fill(), Position::new_absolute()),
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Chrome {
    pub(crate) root: NodeId,
    pub(crate) nodes: Rc<[NodeId]>,
    pub(crate) area: Area,
    pub(crate) effects: Vec<(Effect, Area)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Placement {
    pub(crate) origin: (i32, i32),
    pub(crate) size: (u32, u32),
}

fn subtree(tree: &Tree, root: NodeId) -> Vec<NodeId> {
    let mut nodes = vec![root];
    let mut next = 0;
    while let Some(&node) = nodes.get(next) {
        nodes.extend(tree.children.get(&node).into_iter().flatten().copied());
        next += 1;
    }
    nodes
}

// A focus ring is a border outside the holder: a chrome of the holder's own size would cut it.
fn area_with_borders(element: &dyn ElementExt, area: Area, scale: f32) -> Area {
    let outside = element
        .style()
        .borders
        .iter()
        .filter(|border| border.alignment == BorderAlignment::Outer)
        .flat_map(|border| {
            let width = border.width;
            [width.top, width.right, width.bottom, width.left]
        })
        .fold(0.0, f32::max)
        * scale;
    area.inflate(outside, outside)
}

pub(crate) fn collect(tree: &Tree, window: Size2D, scale: f32) -> Vec<Chrome> {
    let bounds = Area::new(Point2D::zero(), window);
    let mut chromes: Vec<Chrome> = Vec::new();
    let mut alone: Vec<NodeId> = Vec::new();
    for (id, element) in &tree.elements {
        let Some(declared) = (element.as_ref() as &dyn Any).downcast_ref::<Declared>() else {
            continue;
        };
        let Some(&root) = tree.parents.get(id).filter(|root| !alone.contains(root)) else {
            continue;
        };
        let (Some(leaf), Some(holder), Some(holder_element)) = (
            tree.layout.get(id),
            tree.layout.get(&root),
            tree.elements.get(&root),
        ) else {
            continue;
        };
        if leaf.hidden || holder.hidden {
            continue;
        }
        let leaf = leaf.visible_area();
        let mut effect = declared.effect;
        if let Effect::Glass { id: glass, .. } = &mut effect {
            *glass = u32::try_from(id.0.get()).unwrap_or(0);
        }
        match chromes.iter_mut().find(|chrome| chrome.root == root) {
            Some(chrome) => chrome.effects.push((effect, leaf)),
            None => {
                let nodes = subtree(tree, root);
                let ancestors = tree
                    .heights
                    .get(&root)
                    .map_or(0, |height| usize::from(*height));
                if nodes.len() + ancestors >= tree.elements.len() {
                    alone.push(root);
                    continue;
                }
                chromes.push(Chrome {
                    root,
                    nodes: nodes.into(),
                    area: area_with_borders(&**holder_element, holder.visible_area(), scale),
                    effects: vec![(effect, leaf)],
                });
            }
        }
    }
    chromes.sort_by_key(|chrome| std::cmp::Reverse(chrome.nodes.len()));
    let mut outer: Vec<Chrome> = Vec::new();
    for chrome in chromes {
        let ancestors =
            std::iter::successors(tree.parents.get(&chrome.root), |id| tree.parents.get(id));
        match outer
            .iter_mut()
            .find(|other| ancestors.clone().any(|ancestor| *ancestor == other.root))
        {
            Some(other)
                if chrome
                    .effects
                    .iter()
                    .any(|(effect, _)| *effect == Effect::Lifted) =>
            {
                other.nodes = other
                    .nodes
                    .iter()
                    .copied()
                    .filter(|node| !chrome.nodes.contains(node))
                    .collect();
                outer.push(chrome);
            }
            Some(other) => other.effects.extend(chrome.effects),
            None => outer.push(chrome),
        }
    }
    for chrome in &mut outer {
        let reached = chrome
            .effects
            .iter()
            .fold(chrome.area, |area, (_, leaf)| area.union(leaf));
        chrome.area = reached.intersection(&bounds).unwrap_or_default();
    }
    outer.retain(|chrome| !chrome.area.is_empty());
    // A pane's chrome goes first, so that every other chrome lies above its glass.
    let not_pane = |chrome: &Chrome| {
        !chrome
            .effects
            .iter()
            .any(|(effect, _)| *effect == Effect::Pane)
    };
    // Then Freya's paint order: the full-screen band revealed over a scope bar lies above it, though higher.
    let layer = |chrome: &Chrome| {
        tree.layer_state
            .get(&chrome.root)
            .map_or(0, |state| state.layer)
    };
    outer.sort_by(|a, b| {
        (not_pane(a), layer(a), a.area.min_y(), a.area.min_x())
            .partial_cmp(&(not_pane(b), layer(b), b.area.min_y(), b.area.min_x()))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    outer.truncate(MOST_CHROMES);
    outer
}

fn floor(value: f32, scale: f32) -> i32 {
    (value / scale).floor() as i32
}

fn ceil(value: f32, scale: f32) -> i32 {
    (value / scale).ceil() as i32
}

impl Chrome {
    pub(crate) fn placement(&self, scale: f32) -> Placement {
        let (x, y) = (
            floor(self.area.min_x(), scale),
            floor(self.area.min_y(), scale),
        );
        Placement {
            origin: (x, y),
            size: (
                (ceil(self.area.max_x(), scale) - x).max(1) as u32,
                (ceil(self.area.max_y(), scale) - y).max(1) as u32,
            ),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Backdrop {
    pub(crate) material: Option<WireMaterial>,
    pub(crate) radius: u32,
    pub(crate) rects: Rects,
    // One id per rect, 0 where it has none (`limitless_glass_effect_v1.set_ids`).
    pub(crate) ids: Vec<u32>,
    pub(crate) toolbar: bool,
    // The id of the toolbar's «»» capsule among `ids`, 0 when it has none.
    pub(crate) overflow: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ScrollEdge {
    pub(crate) edge: Edge,
    pub(crate) style: ScrollEdgeEffectStyle,
    pub(crate) depth: u32,
    // The tinted surface a platform paints its hard edge with; None keeps the system's.
    pub(crate) fill: Option<Rgba8>,
}

// One backdrop and one scroll edge per surface: the protocol keeps one of each.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Requests {
    pub(crate) backdrop: Backdrop,
    pub(crate) scroll_edge: Option<ScrollEdge>,
    // How near the glasses of one chrome merge; only a platform with its own container uses it.
    pub(crate) glass_spacing: u32,
}

pub(crate) fn wire(material: Material) -> WireMaterial {
    match material {
        Material::Titlebar => WireMaterial::Titlebar,
        Material::Selection => WireMaterial::Selection,
        Material::Menu => WireMaterial::Menu,
        Material::Popover => WireMaterial::Popover,
        Material::Sidebar => WireMaterial::Sidebar,
        Material::HeaderView => WireMaterial::HeaderView,
        Material::Sheet => WireMaterial::Sheet,
        Material::WindowBackground => WireMaterial::WindowBackground,
        Material::HudWindow => WireMaterial::HudWindow,
        Material::FullScreenUi => WireMaterial::FullScreenUi,
        Material::ToolTip => WireMaterial::ToolTip,
        Material::ContentBackground => WireMaterial::ContentBackground,
        Material::UnderWindowBackground => WireMaterial::UnderWindowBackground,
        Material::UnderPageBackground => WireMaterial::UnderPageBackground,
    }
}

impl Requests {
    pub(crate) fn of(chrome: &Chrome, scale: f32) -> Self {
        let placement = chrome.placement(scale);
        let (x, y) = placement.origin;
        let mut requests = Self::default();
        for (effect, area) in &chrome.effects {
            match *effect {
                // Of a chrome's edges on one side the deepest holds, as a full screen bar revealed below the resting one.
                Effect::ScrollEdge { edge, style, fill }
                    if requests.scroll_edge.is_none_or(|kept| kept.edge == edge) =>
                {
                    let depth = (ceil(area.max_y(), scale) - y).max(0) as u32;
                    if requests.scroll_edge.is_none_or(|kept| depth > kept.depth) {
                        requests.scroll_edge = Some(ScrollEdge {
                            edge,
                            style,
                            depth,
                            fill,
                        });
                    }
                }
                Effect::Material { material, radius } => {
                    requests.add_backdrop(wire(material), radius, (area, 0), (x, y), scale);
                }
                Effect::Glass {
                    radius,
                    clear,
                    spacing,
                    toolbar,
                    id,
                    overflow,
                    ..
                } => {
                    let material = if clear {
                        WireMaterial::GlassClear
                    } else {
                        WireMaterial::GlassRegular
                    };
                    let first = requests.backdrop.material.is_none();
                    let same_place = first || requests.backdrop.toolbar == toolbar;
                    if same_place
                        && requests.add_backdrop(material, radius, (area, id), (x, y), scale)
                    {
                        requests.backdrop.toolbar = toolbar;
                        if overflow {
                            requests.backdrop.overflow = id;
                        }
                        requests.glass_spacing = requests.glass_spacing.max(spacing);
                    }
                }
                Effect::Inspector => {
                    requests.add_backdrop(WireMaterial::Inspector, 0, (area, 0), (x, y), scale);
                }
                Effect::ScrollEdge { .. }
                | Effect::Pane
                | Effect::Titlebar
                | Effect::Layer
                | Effect::Lifted => {}
            }
        }
        requests
    }

    fn add_backdrop(
        &mut self,
        material: WireMaterial,
        radius: u32,
        (area, id): (&Area, u32),
        (x, y): (i32, i32),
        scale: f32,
    ) -> bool {
        let backdrop = &mut self.backdrop;
        let same = *backdrop.material.get_or_insert(material) == material
            && (backdrop.rects.is_empty() || backdrop.radius == radius);
        if same {
            backdrop.radius = radius;
            backdrop.rects.push(strip_rect(area, (x, y), scale));
            backdrop.ids.push(id);
        }
        same
    }
}

pub(super) fn strip_rect(area: &Area, (x, y): (i32, i32), scale: f32) -> (i32, i32, i32, i32) {
    let (left, top) = (
        floor(area.min_x(), scale) - x,
        floor(area.min_y(), scale) - y,
    );
    (
        left,
        top,
        ceil(area.max_x(), scale) - x - left,
        ceil(area.max_y(), scale) - y - top,
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pass {
    Content,
    Chrome(usize),
}

pub(crate) fn render_passes(
    tree: &mut Tree,
    chromes: &[Rc<[NodeId]>],
    mut render: impl FnMut(Pass, &Tree),
) {
    let members: Vec<Vec<(NodeId, i16)>> = chromes
        .iter()
        .map(|nodes| {
            nodes
                .iter()
                .filter_map(|id| Some((*id, tree.layer_state.get(id)?.layer)))
                .collect()
        })
        .collect();
    let mut all = std::mem::take(&mut tree.layers);
    for (id, layer) in members.iter().flatten() {
        all.remove_node_from_layer(id, *layer);
    }
    tree.layers = all;
    render(Pass::Content, tree);
    let mut all = std::mem::take(&mut tree.layers);
    for (index, nodes) in members.iter().enumerate() {
        for (id, layer) in nodes {
            tree.layers.insert_node_in_layer(*id, *layer);
        }
        render(Pass::Chrome(index), tree);
        tree.layers = Layers::default();
    }
    for (id, layer) in members.iter().flatten() {
        all.insert_node_in_layer(*id, *layer);
    }
    tree.layers = all;
}

pub(crate) fn render_pass(
    font_collection: &mut FontCollection,
    font_manager: &FontMgr,
    tree: &Tree,
    canvas: &Canvas,
    scale: f64,
    origin: (i32, i32),
    background: Color,
) {
    canvas.save();
    canvas.translate((
        -(origin.0 as f64 * scale) as f32,
        -(origin.1 as f64 * scale) as f32,
    ));
    crate::group::render(RenderPipeline {
        font_collection,
        font_manager,
        canvas,
        tree,
        scale_factor: scale,
        background,
    });
    canvas.restore();
}

#[cfg(test)]
mod stacking_tests {
    use freya_core::integration::Runner;
    use freya_core::prelude::*;
    use ragnarok::NodesState;

    use super::*;
    use crate::sheet::SHEET_TRAFFIC_LIGHTS;
    use crate::titlebar::TITLEBAR_OVERLAY_LAYER;

    fn laid_out(view: impl Fn() -> Element + 'static, window: Size2D, scale: f32) -> Tree {
        let mut runner = Runner::new(view);
        let mut tree = Tree::default();
        tree.apply_mutations(runner.sync_and_update(), scale);
        tree.measure_layout(
            window,
            &mut FontCollection::new(),
            &FontMgr::default(),
            &futures_channel::mpsc::unbounded().0,
            &mut NodesState::default(),
            f64::from(scale),
            &[],
        );
        tree
    }

    #[test]
    fn a_chrome_holds_the_focus_ring_around_its_glass() {
        let field = || {
            let field = rect()
                .margin(20.0)
                .width(Size::px(100.0))
                .height(Size::px(28.0))
                .child(Declared::glass(
                    14.0,
                    (100.0, 28.0),
                    (0.0, 0.0),
                    GlassLook::default(),
                ));
            let ringed = crate::interaction::ring(field, 14.0, Rgba::TRANSPARENT);
            rect().expanded().child(ringed).child(rect()).into_element()
        };
        let ring = ctdesign::FOCUS_RING.width;
        for scale in [1.0, 2.0] {
            let window = Size2D::new(300.0, 200.0) * scale;
            let chromes = collect(&laid_out(field, window, scale), window, scale);
            let expected = Placement {
                origin: ((20.0 - ring) as i32, (20.0 - ring) as i32),
                size: ((100.0 + 2.0 * ring) as u32, (28.0 + 2.0 * ring) as u32),
            };
            assert_eq!(chromes[0].placement(scale), expected);
            let glass = Requests::of(&chromes[0], scale).backdrop.rects;
            assert_eq!(glass, [(ring as i32, ring as i32, 100, 28)]);
        }
    }

    #[test]
    fn a_sheets_veil_covers_the_bar_and_leaves_the_windows_buttons_above_it() {
        let covering = || {
            rect()
                .position(Position::new_absolute().top(0.0).left(0.0))
                .width(Size::fill())
        };
        let view = move || {
            let buttons = rect()
                .width(Size::px(52.0))
                .height(Size::px(12.0))
                .layer(SHEET_TRAFFIC_LIGHTS)
                .child(Declared::lifted());
            let bar = covering()
                .height(Size::px(52.0))
                .layer(TITLEBAR_OVERLAY_LAYER)
                .child(Declared::soft_top_edge(52.0))
                .child(buttons);
            let veil = covering()
                .height(Size::fill())
                .layer(Layer::Overlay)
                .child(Declared::layer());
            rect().expanded().child(veil).child(bar).into_element()
        };
        let window = Size2D::new(600.0, 400.0);
        let chromes = collect(&laid_out(view, window, 1.0), window, 1.0);
        let sizes: Vec<_> = chromes
            .iter()
            .map(|chrome| chrome.placement(1.0).size)
            .collect();
        assert_eq!(sizes, [(600, 52), (600, 400), (52, 12)]);
        assert!(
            !chromes[0]
                .nodes
                .iter()
                .any(|node| chromes[2].nodes.contains(node))
        );
    }
}

#[cfg(test)]
mod requests_tests {
    use super::*;

    #[test]
    fn a_chrome_with_two_top_edges_sends_the_deepest() {
        let edge = Effect::ScrollEdge {
            edge: Edge::Top,
            style: ScrollEdgeEffectStyle::Hard,
            fill: None,
        };
        let area = |y: f32, height: f32| Area::new((0.0, y).into(), (100.0, height).into());
        let chrome = Chrome {
            root: NodeId(std::num::NonZeroU64::new(1).unwrap()),
            nodes: Rc::from([]),
            area: area(0.0, 82.0),
            effects: vec![(edge, area(0.0, 52.0)), (edge, area(30.0, 52.0))],
        };
        let sent = Requests::of(&chrome, 1.0)
            .scroll_edge
            .map(|edge| edge.depth);
        assert_eq!(sent, Some(82));
    }
}
