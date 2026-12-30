use std::rc::Rc;

use freya_core::node_id::NodeId;
use sctk::{
    compositor::Region,
    reexports::{
        client::{
            Proxy,
            protocol::{wl_subsurface::WlSubsurface, wl_surface::WlSurface},
        },
        protocols::wp::viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter},
    },
    subcompositor::SubcompositorState,
};

use super::{
    runtime::Runtime,
    surface::{SurfaceRole, SurfaceWindow, buffer_size},
    vulkan::{Graphics, GraphicsShared},
};
use crate::platform::{
    RunError,
    backdrop::{Chrome, Placement, Requests},
    linux::effects::{Applied, Effects},
};

#[derive(Clone)]
pub(crate) struct ChromeHost {
    pub(crate) subcompositor: Rc<SubcompositorState>,
    pub(crate) effects: Effects,
    pub(crate) viewporter: Option<WpViewporter>,
    // Empty: the pointer passes through a chrome surface to the window, which hit-tests the same nodes.
    pub(crate) no_input: Rc<Region>,
}

// Synchronized: its commit waits for the parent's, so the material and the content below it change in one frame (ADR 0091).
pub(crate) struct ChromeSurface {
    root: NodeId,
    pub(crate) nodes: Rc<[NodeId]>,
    surface: WlSurface,
    subsurface: WlSubsurface,
    viewport: Option<WpViewport>,
    pub(crate) graphics: Option<Graphics>,
    pub(crate) placement: Placement,
    configured: Option<((u32, u32), f64)>,
    sent: Requests,
    applied: Applied,
}

impl ChromeSurface {
    fn open(
        host: &ChromeHost,
        parent: &WlSurface,
        chrome: &Chrome,
        scaled_by_viewport: bool,
    ) -> Self {
        let (subsurface, surface) = host
            .subcompositor
            .create_subsurface(parent.clone(), &host.effects.queue);
        surface.set_input_region(Some(host.no_input.wl_region()));
        let viewport = host
            .viewporter
            .as_ref()
            .filter(|_| scaled_by_viewport)
            .map(|viewporter| viewporter.get_viewport(&surface, &host.effects.queue, surface.id()));
        Self {
            root: chrome.root,
            nodes: Rc::default(),
            surface,
            subsurface,
            viewport,
            graphics: None,
            placement: Placement {
                origin: (0, 0),
                size: (0, 0),
            },
            configured: None,
            sent: Requests::default(),
            applied: Applied::default(),
        }
    }

    fn configure(
        &mut self,
        shared: &Rc<GraphicsShared>,
        size: (u32, u32),
        scale: f64,
    ) -> Result<(), RunError> {
        let graphics = self
            .graphics
            .get_or_insert_with(|| Graphics::new(shared.clone()));
        graphics.configure(&self.surface, buffer_size(size, scale))?;
        match &self.viewport {
            Some(viewport) => {
                self.surface.set_buffer_scale(1);
                viewport.set_destination(size.0 as i32, size.1 as i32);
            }
            None => self.surface.set_buffer_scale(scale.round().max(1.0) as i32),
        }
        self.configured = Some((size, scale));
        Ok(())
    }

    fn update(
        &mut self,
        host: &ChromeHost,
        shared: &Rc<GraphicsShared>,
        chrome: &Chrome,
        scale: f64,
    ) -> bool {
        let placement = chrome.placement(scale as f32);
        self.nodes.clone_from(&chrome.nodes);
        if placement.origin != self.placement.origin {
            self.subsurface
                .set_position(placement.origin.0, placement.origin.1);
        }
        self.placement = placement;
        if self.configured != Some((placement.size, scale))
            && let Err(error) = self.configure(shared, placement.size, scale)
        {
            tracing::error!("BarrierKit: the chrome surface: {error}");
            return false;
        }
        let requests = Requests::of(chrome, scale as f32);
        self.applied
            .send(&host.effects, &self.surface, &self.sent, &requests);
        self.sent = requests;
        true
    }

    // Applies with the parent's commit, which may wait for its buffer; destroying the subsurface would not wait.
    fn hide(&self) {
        self.surface.attach(None, 0, 0);
        self.surface.commit();
    }
}

impl Drop for ChromeSurface {
    fn drop(&mut self) {
        self.applied.destroy();
        // The swapchain must go before the wl_surface (vkCreateWaylandSurfaceKHR).
        self.graphics = None;
        if let Some(viewport) = self.viewport.take() {
            viewport.destroy();
        }
        self.subsurface.destroy();
        self.surface.destroy();
    }
}

impl SurfaceWindow {
    pub(crate) fn sync_chromes(&mut self) {
        let Some(host) = self.chrome_host.clone() else {
            return;
        };
        let scale = self.scale;
        let scaled_by_viewport = self.fractional.is_some() && self.viewport.is_some();
        let declared = &self.app.chromes;
        for left in self.chromes.extract_if(.., |open| {
            !declared.iter().any(|chrome| chrome.root == open.root)
        }) {
            left.hide();
            self.leaving.push(left);
        }
        let mut opened = false;
        for chrome in declared {
            let index = match self
                .chromes
                .iter()
                .position(|open| open.root == chrome.root)
            {
                Some(index) => index,
                None => {
                    tracing::debug!(
                        target: "bk::chrome",
                        placement = ?chrome.placement(scale as f32),
                        effects = chrome.effects.len(),
                        "chrome surface opened"
                    );
                    self.chromes.push(ChromeSurface::open(
                        &host,
                        &self.surface,
                        chrome,
                        scaled_by_viewport,
                    ));
                    opened = true;
                    self.chromes.len() - 1
                }
            };
            if !self.chromes[index].update(&host, &self.shared, chrome, scale) {
                self.chromes.remove(index);
            }
        }
        // A new subsurface goes on top of its siblings: restack every chrome in the declared order, the pane's first.
        if opened {
            let order: Vec<NodeId> = declared.iter().map(|chrome| chrome.root).collect();
            self.chromes
                .sort_by_key(|open| stack_position(&order, open.root));
            let mut below = self.surface.clone();
            for open in &self.chromes {
                open.subsurface.place_above(&below);
                below = open.surface.clone();
            }
        }
    }

    pub(crate) fn close_chromes(&mut self) {
        self.chromes.clear();
        self.leaving.clear();
        self.closing.clear();
    }

    // A frame event may answer a commit from before the chromes left: they close at the second one.
    pub(crate) fn close_left_chromes(&mut self) {
        self.closing = std::mem::take(&mut self.leaving);
    }
}

fn stack_position(order: &[NodeId], root: NodeId) -> usize {
    order
        .iter()
        .position(|declared| *declared == root)
        .unwrap_or(order.len())
}

impl Runtime {
    pub(crate) fn chrome_host(&self, role: &SurfaceRole) -> Option<ChromeHost> {
        matches!(role, SurfaceRole::Window(_)).then_some(())?;
        Some(ChromeHost {
            subcompositor: self.subcompositor.clone()?,
            effects: self.effects.clone()?,
            viewporter: self.viewporter.clone(),
            no_input: Rc::new(Region::new(&self.compositor).ok()?),
        })
    }
}
