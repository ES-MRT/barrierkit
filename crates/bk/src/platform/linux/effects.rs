use sctk::reexports::client::{
    Connection, Dispatch, Proxy, QueueHandle, globals::GlobalList, protocol::wl_surface::WlSurface,
};

use crate::platform::{
    PanelMaterial,
    backdrop::Requests,
    linux::{glass::packed, window_style::wire},
    runtime::Runtime,
    window_style::WireMaterial,
};

pub(crate) use limitless::client::effects::limitless_effects_v1::{
    limitless_effects_v1::LimitlessEffectsV1,
    limitless_glass_container_v1::LimitlessGlassContainerV1,
    limitless_glass_effect_v1::{LimitlessGlassEffectV1, Place, Style as GlassStyle},
    limitless_scroll_edge_effect_v1::LimitlessScrollEdgeEffectV1,
    limitless_visual_effect_v1::{BlendingMode, LimitlessVisualEffectV1, Material},
};

macro_rules! no_events {
    ($($proxy:ty),+) => {$(
        impl Dispatch<$proxy, ()> for Runtime {
            fn event(
                _: &mut Self,
                _: &$proxy,
                _: <$proxy as Proxy>::Event,
                _: &(),
                _: &Connection,
                _: &QueueHandle<Self>,
            ) {
            }
        }
    )+};
}

no_events!(
    LimitlessEffectsV1,
    LimitlessVisualEffectV1,
    LimitlessGlassEffectV1,
    LimitlessGlassContainerV1,
    LimitlessScrollEdgeEffectV1
);

#[derive(Clone)]
pub(crate) struct Effects {
    manager: LimitlessEffectsV1,
    pub(crate) queue: QueueHandle<Runtime>,
}

impl Effects {
    pub(crate) fn bind(globals: &GlobalList, queue: &QueueHandle<Runtime>) -> Option<Self> {
        let manager = globals
            .bind::<LimitlessEffectsV1, _, _>(queue, 1..=6, ())
            .ok()?;
        Some(Self {
            manager,
            queue: queue.clone(),
        })
    }

    pub(crate) fn visual(&self, surface: &WlSurface) -> LimitlessVisualEffectV1 {
        self.manager.create_visual_effect(surface, &self.queue, ())
    }

    pub(crate) fn glass(&self, surface: &WlSurface) -> LimitlessGlassEffectV1 {
        self.manager.create_glass_effect(surface, &self.queue, ())
    }

    pub(crate) fn panel_material(&self, material: PanelMaterial) -> Material {
        match material {
            PanelMaterial::Sidebar | PanelMaterial::Window => Material::Sidebar,
            PanelMaterial::Sheet => Material::Sheet,
            // A compositor before version 2 has no alert material: the alert keeps the sheet's.
            PanelMaterial::Alert if self.manager.version() < 2 => Material::Sheet,
            PanelMaterial::Alert => Material::Alert,
        }
    }
}

enum Kind {
    Visual(LimitlessVisualEffectV1),
    Glass(LimitlessGlassEffectV1, Option<LimitlessGlassContainerV1>),
}

struct Backdrop {
    key: (WireMaterial, u32, bool),
    kind: Kind,
}

impl Backdrop {
    fn open(effects: &Effects, surface: &WlSurface, key: (WireMaterial, u32, bool)) -> Self {
        let (material, spacing, toolbar) = key;
        let inspector_material = effects.manager.version() >= 2;
        let glass = match material {
            WireMaterial::GlassRegular => Some(GlassStyle::Regular),
            WireMaterial::GlassClear => Some(GlassStyle::Clear),
            // A compositor before version 2 has no inspector material: the pane stays a square regular glass.
            WireMaterial::Inspector if !inspector_material => Some(GlassStyle::Regular),
            _ => None,
        };
        let kind = match glass {
            Some(style) => {
                let glass = effects
                    .manager
                    .create_glass_effect(surface, &effects.queue, ());
                glass.set_style(style);
                if toolbar && glass.version() >= 2 {
                    glass.set_place(Place::ToolbarGroup);
                }
                let container = (spacing > 0).then(|| {
                    let container = effects.manager.create_glass_container(&effects.queue, ());
                    container.set_spacing(spacing);
                    glass.set_container(Some(&container));
                    container
                });
                Kind::Glass(glass, container)
            }
            None => {
                let visual = effects.visual(surface);
                match material {
                    WireMaterial::Inspector => visual.set_material(Material::Inspector),
                    _ => visual.set_material(wire(material as u32)),
                }
                visual.set_blending_mode(BlendingMode::WithinWindow);
                Kind::Visual(visual)
            }
        };
        Self { key, kind }
    }

    fn set_shape(&self, radius: u32, rects: Vec<u8>) {
        match &self.kind {
            Kind::Visual(visual) => visual.set_shape(radius, rects),
            Kind::Glass(glass, _) => glass.set_shape(radius, rects),
        }
    }

    // Version 3 lets the compositor tell a capsule that keeps living from one that splits off, and spot the «»» one.
    fn set_ids(&self, ids: &[u32], overflow: u32) {
        if let Kind::Glass(glass, _) = &self.kind
            && glass.version() >= 3
        {
            glass.set_ids(ids.iter().flat_map(|id| id.to_ne_bytes()).collect());
            glass.set_overflow(overflow);
        }
    }

    fn destroy(self) {
        match self.kind {
            Kind::Visual(visual) => visual.destroy(),
            Kind::Glass(glass, container) => {
                glass.destroy();
                if let Some(container) = container {
                    container.destroy();
                }
            }
        }
    }
}

#[derive(Default)]
pub(crate) struct Applied {
    backdrop: Option<Backdrop>,
    scroll_edge: Option<LimitlessScrollEdgeEffectV1>,
}

impl Applied {
    // The requests go out before the buffer they describe, so both land in the parent's next commit.
    pub(crate) fn send(
        &mut self,
        effects: &Effects,
        surface: &WlSurface,
        old: &Requests,
        new: &Requests,
    ) {
        if old.backdrop != new.backdrop || old.glass_spacing != new.glass_spacing {
            self.send_backdrop(effects, surface, new);
        }
        if old.scroll_edge != new.scroll_edge {
            self.send_scroll_edge(effects, surface, new);
        }
    }

    fn send_backdrop(&mut self, effects: &Effects, surface: &WlSurface, new: &Requests) {
        let Some(material) = new.backdrop.material else {
            if let Some(open) = self.backdrop.take() {
                open.destroy();
            }
            return;
        };
        let glass = matches!(
            material,
            WireMaterial::GlassRegular | WireMaterial::GlassClear
        );
        let key = (
            material,
            if glass { new.glass_spacing } else { 0 },
            glass && new.backdrop.toolbar,
        );
        if self.backdrop.as_ref().is_none_or(|open| open.key != key) {
            if let Some(open) = self.backdrop.take() {
                open.destroy();
            }
            self.backdrop = Some(Backdrop::open(effects, surface, key));
        }
        if let Some(open) = &self.backdrop {
            open.set_shape(new.backdrop.radius, packed(&new.backdrop.rects));
            open.set_ids(&new.backdrop.ids, new.backdrop.overflow);
        }
    }

    fn send_scroll_edge(&mut self, effects: &Effects, surface: &WlSurface, new: &Requests) {
        let Some(edge) = new.scroll_edge else {
            if let Some(open) = self.scroll_edge.take() {
                open.destroy();
            }
            return;
        };
        let open = self.scroll_edge.get_or_insert_with(|| {
            effects
                .manager
                .create_scroll_edge_effect(surface, &effects.queue, ())
        });
        open.set_edge(wire(edge.edge as u32));
        open.set_style(wire(edge.style as u32));
        open.set_depth(edge.depth);
    }

    pub(crate) fn destroy(&mut self) {
        if let Some(open) = self.backdrop.take() {
            open.destroy();
        }
        if let Some(open) = self.scroll_edge.take() {
            open.destroy();
        }
    }
}
