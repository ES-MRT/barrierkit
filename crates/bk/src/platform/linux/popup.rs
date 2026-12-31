use freya_core::integration::AppComponent;
use sctk::{
    delegate_xdg_popup,
    reexports::{
        client::{Connection, Proxy, QueueHandle, protocol::wl_surface::WlSurface},
        protocols::xdg::shell::client::xdg_positioner::{
            Anchor as SctkAnchorPos, ConstraintAdjustment as SctkConstraint, Gravity as SctkGravity,
        },
    },
    shell::xdg::{
        XdgPositioner, XdgShell, XdgSurface,
        popup::{Popup, PopupConfigure, PopupHandler},
    },
};
use std::{cell::Cell, rc::Rc, time::Duration, time::Instant};

use crate::platform::calloop::{
    LoopHandle,
    timer::{TimeoutAction, Timer},
};

use crate::platform::{
    ObjectId,
    app::{AppInstance, InstanceRole},
    linux::{
        effects::{BlendingMode, Effects, GlassStyle, LimitlessVisualEffectV1, Material},
        glass::packed,
        window_style::wire,
    },
    popup::{
        PopupAnchor, PopupClose, PopupCommand, PopupConstraintAdjustment, PopupFrame, PopupGravity,
        PopupId, PopupSpec, PopupSurface, close_fade,
    },
    runtime::Runtime,
    surface::{SurfaceRole, SurfaceWindow, buffer_size},
    window_style::PopoverShape,
};

const FADE_STEP: Duration = Duration::from_millis(8);

pub(crate) struct FadingPopup {
    window: SurfaceWindow,
    started: Instant,
    duration_ms: u32,
    curve: [f32; 4],
}

fn faded(progress: f32, [x1, y1, x2, y2]: [f32; 4]) -> f32 {
    1.0 - ctdesign::cubic_bezier(x1, y1, x2, y2, progress.clamp(0.0, 1.0))
}

pub(crate) struct PopupInfo {
    pub(crate) id: PopupId,
    parent: Option<PopupId>,
    on_dismissed: Option<Rc<dyn Fn()>>,
    placed: Rc<Cell<(i32, i32)>>,
    grabbed: bool,
    owner: ObjectId,
    /// The clear band the kit's shadow takes around the popup's window geometry; 0 when the system frames it.
    pub(crate) margin: u32,
    kind: PopupSurface,
    panel: (u32, (i32, i32, i32, i32)),
}

fn anchor_to_sctk(anchor: PopupAnchor) -> SctkAnchorPos {
    match anchor {
        PopupAnchor::TopLeft => SctkAnchorPos::TopLeft,
        PopupAnchor::Top => SctkAnchorPos::Top,
        PopupAnchor::TopRight => SctkAnchorPos::TopRight,
        PopupAnchor::Left => SctkAnchorPos::Left,
        PopupAnchor::Right => SctkAnchorPos::Right,
        PopupAnchor::BottomLeft => SctkAnchorPos::BottomLeft,
        PopupAnchor::Bottom => SctkAnchorPos::Bottom,
        PopupAnchor::BottomRight => SctkAnchorPos::BottomRight,
    }
}
fn gravity_to_sctk(gravity: PopupGravity) -> SctkGravity {
    match gravity {
        PopupGravity::TopLeft => SctkGravity::TopLeft,
        PopupGravity::Top => SctkGravity::Top,
        PopupGravity::TopRight => SctkGravity::TopRight,
        PopupGravity::Left => SctkGravity::Left,
        PopupGravity::Right => SctkGravity::Right,
        PopupGravity::BottomLeft => SctkGravity::BottomLeft,
        PopupGravity::Bottom => SctkGravity::Bottom,
        PopupGravity::BottomRight => SctkGravity::BottomRight,
    }
}
fn constraint_to_sctk(c: PopupConstraintAdjustment) -> SctkConstraint {
    [
        (c.flip_x, SctkConstraint::FlipX),
        (c.flip_y, SctkConstraint::FlipY),
        (c.slide_x, SctkConstraint::SlideX),
        (c.slide_y, SctkConstraint::SlideY),
        (c.resize_y, SctkConstraint::ResizeY),
    ]
    .into_iter()
    .filter(|(on, _)| *on)
    .fold(SctkConstraint::empty(), |all, (_, flag)| all | flag)
}

// A child's anchor comes in its parent's surface coordinates; xdg_positioner wants the parent's window geometry.
fn within_geometry(spec: PopupSpec, parent_margin: u32) -> PopupSpec {
    let (x, y, width, height) = spec.anchor_rect;
    let margin = parent_margin as i32;
    PopupSpec {
        anchor_rect: (x - margin, y - margin, width, height),
        ..spec
    }
}

fn turned(spec: PopupSpec) -> (PopupSpec, (u32, u32)) {
    let material = spec.size;
    if spec.turn == 0.0 {
        return (spec, material);
    }
    let (sin, cos) = spec.turn.to_radians().sin_cos();
    let (width, height) = (material.0 as f32, material.1 as f32);
    let size = (
        (width * cos.abs() + height * sin.abs() - 0.01).ceil() as u32,
        (width * sin.abs() + height * cos.abs() - 0.01).ceil() as u32,
    );
    let x_side = match spec.gravity {
        PopupGravity::TopLeft | PopupGravity::Left | PopupGravity::BottomLeft => -1,
        PopupGravity::TopRight | PopupGravity::Right | PopupGravity::BottomRight => 1,
        _ => 0,
    };
    let y_side = match spec.gravity {
        PopupGravity::TopLeft | PopupGravity::Top | PopupGravity::TopRight => -1,
        PopupGravity::BottomLeft | PopupGravity::Bottom | PopupGravity::BottomRight => 1,
        _ => 0,
    };
    let grown = |size: u32, material: u32| (size as i32 - material as i32) / 2;
    let offset = (
        spec.offset.0 - x_side * grown(size.0, material.0),
        spec.offset.1 - y_side * grown(size.1, material.1),
    );
    (
        PopupSpec {
            size,
            offset,
            ..spec
        },
        material,
    )
}

fn material_of(kind: PopupSurface) -> Material {
    match kind {
        PopupSurface::Menu
        | PopupSurface::MenuBarExtra
        | PopupSurface::PointingMenu(_)
        | PopupSurface::Label(_)
        | PopupSurface::Capsule
        | PopupSurface::ControlCenter => Material::Menu,
        // Finder's Customize Toolbar sheet blurs what lies behind it; the sheet material does not.
        PopupSurface::Popover | PopupSurface::Sheet | PopupSurface::SearchSuggestions => {
            Material::Popover
        }
        PopupSurface::Alert => Material::Alert,
        PopupSurface::Tooltip => Material::ToolTip,
    }
}

// The material's corner and panel in surface coordinates: inside the kit's shadow margin, or the whole surface.
fn turned_panel(
    kind: PopupSurface,
    margin: u32,
    size: (u32, u32),
    material_size: (u32, u32),
) -> (u32, (i32, i32, i32, i32)) {
    let (corner, (x, y, width, height)) = panel_shape(kind, margin, material_size);
    let room = |size: u32, material: u32| (size as i32 - material as i32) / 2;
    (
        corner,
        (
            x + room(size.0, material_size.0),
            y + room(size.1, material_size.1),
            width,
            height,
        ),
    )
}

fn popup_material(
    effects: &Effects,
    surface: &WlSurface,
    kind: PopupSurface,
    (corner, panel): (u32, (i32, i32, i32, i32)),
) -> LimitlessVisualEffectV1 {
    let material = effects.visual(surface);
    material.set_material(material_of(kind));
    material.set_blending_mode(BlendingMode::BehindWindow);
    material.set_shape(corner, packed(&[panel]));
    material
}

fn panel_shape(
    kind: PopupSurface,
    margin: u32,
    (width, height): (u32, u32),
) -> (u32, (i32, i32, i32, i32)) {
    let inset = margin as i32;
    (
        kind.corner().round() as u32,
        (inset, inset, width as i32, height as i32),
    )
}

fn positioner(xdg_shell: &XdgShell, spec: &PopupSpec) -> Option<XdgPositioner> {
    let positioner = XdgPositioner::new(xdg_shell)
        .inspect_err(|error| tracing::error!(%error, "BarrierKit: could not create xdg_positioner"))
        .ok()?;
    // xdg_positioner.invalid_input: a size or an anchor rectangle below 1 is a fatal protocol error.
    let side = |length: u32| length.clamp(1, i32::MAX as u32) as i32;
    let (ax, ay, aw, ah) = spec.anchor_rect;
    positioner.set_anchor_rect(ax, ay, side(aw), side(ah));
    positioner.set_anchor(anchor_to_sctk(spec.anchor));
    positioner.set_gravity(gravity_to_sctk(spec.gravity));
    positioner.set_offset(spec.offset.0, spec.offset.1);
    positioner.set_size(side(spec.size.0), side(spec.size.1));
    positioner.set_constraint_adjustment(constraint_to_sctk(spec.constraint_adjustment));
    Some(positioner)
}
impl Runtime {
    fn popup_index(&self, id: PopupId) -> Option<usize> {
        self.surfaces
            .iter()
            .position(|surface| surface.popup.as_ref().is_some_and(|info| info.id == id))
    }

    pub(crate) fn process_popup_commands(&mut self) {
        let commands = std::mem::take(&mut *self.popup_commands.borrow_mut());
        for command in commands {
            match command {
                PopupCommand::Open {
                    owner,
                    parent,
                    id,
                    spec,
                    content,
                    serial,
                    popover,
                    surface,
                } => {
                    let on_dismissed = spec.on_dismissed.clone();
                    let opened = self.open_popup(owner, parent, id, spec, content, serial, surface);
                    if !opened && let Some(on_dismissed) = on_dismissed {
                        on_dismissed();
                    }
                    if let Some(popover) = popover {
                        self.mark_popover(id, popover.shape);
                    }
                }
                PopupCommand::Reposition { id, spec } => {
                    self.reposition_popup(id, spec);
                }
                PopupCommand::Glass { id, shapes } => {
                    self.glass_popup(id, &shapes);
                }
                PopupCommand::ContentShape { id, rects } => {
                    self.shape_popup_input(id, &rects);
                }
                PopupCommand::Close { id, close } => {
                    self.close_popup(id, close);
                }
            }
        }
    }
    /// False when the popup did not open, so its opener hears that it is closed.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn open_popup(
        &mut self,
        owner: ObjectId,
        parent: Option<PopupId>,
        id: PopupId,
        spec: PopupSpec,
        content: AppComponent,
        serial: u32,
        kind: PopupSurface,
    ) -> bool {
        if spec.grab {
            self.fading_popups.clear();
        }
        let Some(owner_index) = self.surface_index_by_id(&owner) else {
            return false;
        };
        let Some(xdg_shell) = self.xdg_shell.as_ref() else {
            return false;
        };
        let scale = self.surfaces[owner_index].scale;

        let parent_popup = parent.and_then(|parent_id| {
            self.surfaces
                .iter()
                .find_map(|s| match (&s.role, &s.popup) {
                    (SurfaceRole::Popup(popup), Some(info)) if info.id == parent_id => {
                        Some((popup.xdg_surface().clone(), info.grabbed, info.margin))
                    }
                    _ => None,
                })
        });
        let parent_grabbed = parent_popup.as_ref().is_none_or(|(_, grabbed, _)| *grabbed);
        let (spec, material_size) = turned(within_geometry(
            spec,
            parent_popup.as_ref().map_or(0, |(.., margin)| *margin),
        ));
        let parent_xdg_surface = parent_popup.map(|(surface, ..)| surface).or_else(|| {
            if parent.is_none()
                && let SurfaceRole::Window(window) = &self.surfaces[owner_index].role
            {
                Some(window.xdg_surface().clone())
            } else {
                None
            }
        });

        let Some(positioner) = positioner(xdg_shell, &spec) else {
            return false;
        };

        let surface = match sctk::compositor::Surface::new(&self.compositor, &self.qh) {
            Ok(surface) => surface,
            Err(error) => {
                tracing::error!(%error, "BarrierKit: could not create popup surface");
                return false;
            }
        };
        let wl_surface = surface.wl_surface().clone();
        let popup = match Popup::from_surface(
            parent_xdg_surface.as_ref(),
            &positioner,
            &self.qh,
            surface,
            xdg_shell,
        ) {
            Ok(popup) => popup,
            Err(error) => {
                tracing::error!(%error, "BarrierKit: could not create xdg_popup");
                return false;
            }
        };

        let attached = parent_xdg_surface.is_some()
            || parent.is_none()
                && self.surfaces[owner_index]
                    .role
                    .parent_popup(popup.xdg_popup());
        // xdg_popup: a null parent must be set by another protocol before the first commit.
        if !attached {
            return false;
        }
        if parent_xdg_surface.is_none() {
            self.surfaces[owner_index].surface.commit();
        }

        // xdg_popup.grab: a popup whose parent popup took no grab may not grab either.
        let grabbed = spec.grab && parent_grabbed && self.seat_handle.is_some();
        if grabbed && let Some(seat) = self.seat_handle.as_ref() {
            popup.xdg_popup().grab(seat, serial);
        }
        let frame = PopupFrame::new(self.popup_frames_supported(), kind);
        let margin = frame.map_or(0, PopupFrame::margin);
        let size = (spec.size.0 + 2 * margin, spec.size.1 + 2 * margin);
        if margin > 0 {
            // The positioner places the window geometry; the shadow around it takes no input.
            let (x, y, width, height) = (
                margin as i32,
                margin as i32,
                spec.size.0 as i32,
                spec.size.1 as i32,
            );
            popup.xdg_surface().set_window_geometry(x, y, width, height);
            if let Ok(region) = sctk::compositor::Region::new(&self.compositor) {
                region.add(x, y, width, height);
                wl_surface.set_input_region(Some(region.wl_region()));
            }
        }
        if matches!(kind, PopupSurface::Label(_))
            && let Ok(region) = sctk::compositor::Region::new(&self.compositor)
        {
            wl_surface.set_input_region(Some(region.wl_region()));
        }
        wl_surface.commit();

        let placed = Rc::new(Cell::new((0, 0)));
        let app = AppInstance::new(
            &self.host(),
            wl_surface.id(),
            content,
            scale,
            buffer_size(size, scale),
            InstanceRole::Popup {
                id,
                placed: placed.clone(),
                frame,
                speaks: kind.speaks(),
            },
            |runner| self.provide_extension_contexts(runner),
        );

        // The compositor draws every popup's material, under the kit's frame or its own, as AppKit's
        // NSVisualEffectView (chapter 7).
        let panel = turned_panel(kind, margin, spec.size, material_size);
        let material = self.effects.as_ref().map(|effects| {
            let material = popup_material(effects, &wl_surface, kind, panel);
            if spec.turn != 0.0 && material.version() >= 5 {
                material.set_rotation(f64::from(spec.turn));
            }
            material
        });
        let output = self.surfaces[owner_index].output.clone();
        let mut window = self.surface_window(wl_surface, SurfaceRole::Popup(popup), app);
        window.behind_window = material;
        window.popup = Some(PopupInfo {
            id,
            parent,
            on_dismissed: spec.on_dismissed,
            placed,
            grabbed,
            owner,
            margin,
            kind,
            panel,
        });
        window.logical_size = size;
        window.scale = scale;
        window.output = output;
        if kind == PopupSurface::Alert {
            window.app.set_focused(true);
        }
        window.glass_notice = self
            .focus_manager
            .as_ref()
            .filter(|manager| manager.version() >= 5)
            .map(|manager| {
                manager.get_focus_surface(&window.surface, &self.qh, window.surface.id())
            });
        self.surfaces.push(window);
        true
    }
    // An alert takes no grab, which a click outside would dismiss, so its parent's surface keeps the keyboard: the
    // keys go to the alert, as they do to a modal window.
    pub(super) fn alert_over(&self, index: usize) -> Option<usize> {
        let covered = &self.surfaces[index];
        let parent = covered.popup.as_ref().map(|info| info.id);
        let owner = covered
            .popup
            .as_ref()
            .map_or_else(|| covered.surface.id(), |info| info.owner.clone());
        self.surfaces.iter().position(|surface| {
            surface.popup.as_ref().is_some_and(|info| {
                info.kind == PopupSurface::Alert && info.parent == parent && info.owner == owner
            })
        })
    }

    fn mark_popover(&self, id: PopupId, shape: PopoverShape) {
        let Some(style) = self.window_style.as_ref() else {
            return;
        };
        let Some(window) = self.popup_index(id).map(|index| &self.surfaces[index]) else {
            return;
        };
        if style.version() >= 7 {
            style.set_popover_shape(&window.surface, wire(shape as u32));
        } else if style.version() >= 2 && shape == PopoverShape::Popover {
            style.set_popover(&window.surface);
        }
    }
    // The compositor keeps one effect per surface: the glass replaces the popup's material, and an empty list brings
    // the material back.
    fn glass_popup(&mut self, id: PopupId, shapes: &[crate::platform::popup::GlassShape]) {
        let Some(window) = self.popup_index(id).map(|index| &mut self.surfaces[index]) else {
            return;
        };
        let (Some(effects), Some(info)) = (window.effects.as_ref(), window.popup.as_ref()) else {
            return;
        };
        match shapes.is_empty() {
            true => {
                if let Some(glass) = window.glass.take() {
                    glass.destroy();
                }
                if window.behind_window.is_none() {
                    window.behind_window = Some(popup_material(
                        effects,
                        &window.surface,
                        info.kind,
                        info.panel,
                    ));
                }
            }
            false => {
                if let Some(material) = window.behind_window.take() {
                    material.destroy();
                }
                let glass = window.glass.get_or_insert_with(|| {
                    let glass = effects.glass(&window.surface);
                    glass.set_style(GlassStyle::Regular);
                    glass
                });
                let rects: Vec<_> = shapes.iter().map(|shape| shape.rect).collect();
                let corner = shapes.iter().map(|shape| shape.radius).max();
                glass.set_shape(corner.unwrap_or(0), packed(&rects));
                if glass.version() >= 6 {
                    let clips: Vec<_> = shapes
                        .iter()
                        .map(|shape| shape.clip.unwrap_or_default())
                        .collect();
                    glass.set_radii(
                        shapes
                            .iter()
                            .flat_map(|shape| shape.radius.to_ne_bytes())
                            .collect(),
                    );
                    glass.set_clips(packed(&clips));
                }
                if glass.version() >= 9 {
                    glass.set_styles(
                        shapes
                            .iter()
                            .map(|shape| match shape.clear {
                                true => GlassStyle::Clear,
                                false => GlassStyle::Regular,
                            } as u32)
                            .flat_map(u32::to_ne_bytes)
                            .collect(),
                    );
                }
            }
        }
        window.surface.commit();
    }

    fn shape_popup_input(&mut self, id: PopupId, rects: &[(i32, i32, i32, i32)]) {
        let Some(window) = self.popup_index(id).map(|index| &self.surfaces[index]) else {
            return;
        };
        let (Some(info), Ok(region)) = (
            window.popup.as_ref(),
            sctk::compositor::Region::new(&self.compositor),
        ) else {
            return;
        };
        let whole = [info.panel.1];
        let rects = if rects.is_empty() { &whole[..] } else { rects };
        for &(x, y, width, height) in rects {
            region.add(x, y, width, height);
        }
        window.surface.set_input_region(Some(region.wl_region()));
        window.surface.commit();
    }

    pub(crate) fn reposition_popup(&mut self, id: PopupId, spec: PopupSpec) {
        let Some(index) = self.popup_index(id) else {
            return;
        };
        let Some(xdg_shell) = self.xdg_shell.as_ref() else {
            return;
        };
        let parent_margin = self.surfaces[index]
            .popup
            .as_ref()
            .and_then(|info| info.parent)
            .and_then(|parent| {
                self.surfaces
                    .iter()
                    .find_map(|s| s.popup.as_ref().filter(|info| info.id == parent))
            })
            .map_or(0, |info| info.margin);
        let (spec, material_size) = turned(within_geometry(spec, parent_margin));
        let window = &mut self.surfaces[index];
        if let Some(info) = window.popup.as_mut() {
            info.panel = turned_panel(info.kind, info.margin, spec.size, material_size);
            if let Some(material) = window.behind_window.as_ref() {
                material.set_shape(info.panel.0, packed(&[info.panel.1]));
            }
        }
        let popup = match &self.surfaces[index].role {
            SurfaceRole::Popup(popup) => popup,
            _ => return,
        };

        let Some(positioner) = positioner(xdg_shell, &spec) else {
            return;
        };

        popup.reposition(&positioner, 0);
        self.surfaces[index].surface.commit();
    }
    // True when a grabbed popup was open, which it then closes; a tab's popups belong to its window, and
    // those of a layer surface to the app, which has one on each display.
    pub(crate) fn dismiss_grabbed_popups_of(&mut self, surface: usize) -> bool {
        let on_window = matches!(self.surfaces[surface].role, SurfaceRole::Window(_));
        let grabbed: Vec<PopupId> = self
            .surfaces
            .iter()
            .filter_map(|s| s.popup.as_ref().filter(|info| info.grabbed))
            .filter(|info| !on_window || self.surface_index_by_id(&info.owner) == Some(surface))
            .map(|info| info.id)
            .collect();
        for id in &grabbed {
            self.close_popup(*id, PopupClose::Dismissed);
        }
        !grabbed.is_empty()
    }

    pub(crate) fn close_popups_of(&mut self, owner: &ObjectId, close: PopupClose) {
        let owned: Vec<PopupId> = self
            .surfaces
            .iter()
            .filter_map(|s| s.popup.as_ref().filter(|info| info.owner == *owner))
            .map(|info| info.id)
            .collect();
        for id in owned {
            self.close_popup(id, close);
        }
    }

    pub(crate) fn close_popup(&mut self, id: PopupId, close: PopupClose) {
        let children: Vec<PopupId> = self
            .surfaces
            .iter()
            .filter_map(|s| {
                s.popup
                    .as_ref()
                    .filter(|info| info.parent == Some(id))
                    .map(|info| info.id)
            })
            .collect();
        for child in children {
            self.close_popup(child, close);
        }

        let Some(index) = self.popup_index(id) else {
            return;
        };
        let info = self.surfaces[index].popup.take();
        let fade = info
            .as_ref()
            .and_then(|info| close_fade(info.kind, close))
            .filter(|_| {
                self.surfaces[index]
                    .behind_window
                    .as_ref()
                    .is_some_and(|material| material.version() >= 4)
            });
        if fade.is_none() {
            self.fading_popups.clear();
        }
        if let Some(callback) = info.and_then(|info| info.on_dismissed) {
            callback();
        }
        let mut window = self.remove_surface(index);
        if let Some((duration_ms, curve)) = fade
            && let Ok(region) = sctk::compositor::Region::new(&self.compositor)
        {
            window.surface.set_input_region(Some(region.wl_region()));
            if !window.needs_redraw || !window.draw(&self.compositor) {
                window.surface.commit();
            }
            self.fading_popups.push(FadingPopup {
                window,
                started: Instant::now(),
                duration_ms,
                curve,
            });
            self.ping.ping();
        }
    }

    pub(crate) fn install_popup_fades(&mut self, handle: &LoopHandle<Runtime>) {
        if self.fading_popups.is_empty() || self.popup_fades_ticking {
            return;
        }
        self.popup_fades_ticking = true;
        let _ = handle.insert_source(Timer::immediate(), |_, _, shell: &mut Runtime| {
            if shell.step_popup_fades() {
                TimeoutAction::ToDuration(FADE_STEP)
            } else {
                shell.popup_fades_ticking = false;
                TimeoutAction::Drop
            }
        });
    }

    fn step_popup_fades(&mut self) -> bool {
        let now = Instant::now();
        self.fading_popups.retain(|fading| {
            let progress = now.duration_since(fading.started).as_secs_f32() * 1000.0
                / fading.duration_ms.max(1) as f32;
            if progress >= 1.0 {
                return false;
            }
            if let Some(material) = &fading.window.behind_window {
                material.set_opacity(f64::from(faded(progress, fading.curve)));
            }
            fading.window.surface.commit();
            true
        });
        !self.fading_popups.is_empty()
    }
}

impl PopupHandler for Runtime {
    fn configure(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        popup: &Popup,
        config: PopupConfigure,
    ) {
        let surface = popup.wl_surface();
        let Some(index) = self.surface_for(surface) else {
            return;
        };
        let scale = self.surfaces[index].scale;
        let mut size = (config.width.max(0) as u32, config.height.max(0) as u32);
        if let Some(info) = self.surfaces[index].popup.as_ref() {
            info.placed.set(config.position);
            size = (size.0 + 2 * info.margin, size.1 + 2 * info.margin);
        }
        self.surfaces[index].configure(size, scale);
        self.surfaces[index].draw_after_configure(&self.compositor, qh);
    }

    fn done(&mut self, _: &Connection, _: &QueueHandle<Self>, popup: &Popup) {
        if crate::platform::popup::blinking() {
            return;
        }
        let surface = popup.wl_surface();
        if let Some(index) = self.surface_for(surface)
            && let Some(info) = self.surfaces[index].popup.as_ref()
        {
            let id = info.id;
            self.close_popup(id, PopupClose::Dismissed);
        }
    }
}
delegate_xdg_popup!(Runtime);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_turned_popup_grows_to_hold_its_turned_material_and_keeps_its_centre() {
        let spec = PopupSpec {
            size: (100, 20),
            gravity: PopupGravity::BottomRight,
            turn: 90.0,
            ..PopupSpec::default()
        };
        let (grown, material) = turned(spec.clone());
        assert_eq!(
            (grown.size, material, grown.offset),
            ((20, 100), (100, 20), (40, -40))
        );
        let (grown, _) = turned(PopupSpec { turn: 10.0, ..spec });
        assert_eq!((grown.size, grown.offset), ((102, 38), (-1, -9)));
    }

    #[test]
    fn a_popup_takes_its_material_inside_the_kits_margin_or_over_the_whole_system_framed_surface() {
        let popover = ctdesign::POPOVER.radius.round() as u32;
        assert_eq!(
            panel_shape(PopupSurface::Popover, 0, (226, 225)),
            (popover, (0, 0, 226, 225))
        );
        let margin = PopupFrame(PopupSurface::Menu).margin();
        assert_eq!(
            panel_shape(PopupSurface::Menu, margin, (200, 100)).1,
            (31, 31, 200, 100)
        );
    }
}
