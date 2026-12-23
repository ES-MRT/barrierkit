use freya_core::prelude::WritableUtils;
use sctk::reexports::client::backend::ObjectId;
use sctk::reexports::client::{Connection, Dispatch, Proxy, QueueHandle};

use super::runtime::Runtime;
use super::surface::SurfaceWindow;

pub(crate) use limitless::client::focus::limitless_focus_v1::limitless_focus_manager_v1::LimitlessFocusManagerV1;
use limitless::client::focus::limitless_focus_v1::limitless_focus_surface_v1;
pub(crate) use limitless::client::focus::limitless_focus_v1::limitless_focus_surface_v1::LimitlessFocusSurfaceV1;

impl Dispatch<LimitlessFocusManagerV1, ()> for Runtime {
    fn event(
        _: &mut Self,
        _: &LimitlessFocusManagerV1,
        _: <LimitlessFocusManagerV1 as Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<LimitlessFocusSurfaceV1, ObjectId> for Runtime {
    fn event(
        state: &mut Self,
        _: &LimitlessFocusSurfaceV1,
        event: limitless_focus_surface_v1::Event,
        surface_id: &ObjectId,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let Some(index) = state.surface_index_by_id(surface_id) else {
            return;
        };
        if let limitless_focus_surface_v1::Event::Glass { luma } = event {
            let mut glass_luma = state.surfaces[index].app.glass_luma;
            let luma = Some(luma as f32 / ctdesign::THOUSANDTHS);
            if *glass_luma.peek() != luma {
                glass_luma.set(luma);
                state.request_redraw_all = true;
                state.ping.ping();
            }
            return;
        }
        if let limitless_focus_surface_v1::Event::Wallpaper { rgb } = event {
            let [_, r, g, b] = rgb.to_be_bytes();
            let global = state.appearance;
            if let Some(context) = state.surfaces[index]
                .context
                .as_mut()
                .filter(|context| !context.modal)
            {
                context.wallpaper = Some(ctdesign::Rgba::rgb8(r, g, b));
                context.restyle(global);
                state.request_redraw_all = true;
                state.ping.ping();
            }
            return;
        }
        let Some(context) = state.surfaces[index].context.as_ref() else {
            return;
        };
        let revealed = match event {
            limitless_focus_surface_v1::Event::Bar { revealed } => revealed,
            limitless_focus_surface_v1::Event::BarHeight { height } => {
                let mut bar_height = context.controls.focus_bar_height;
                if *bar_height.peek() != height as f32 {
                    bar_height.set(height as f32);
                    state.request_redraw_all = true;
                    state.ping.ping();
                }
                return;
            }
            _ => return,
        };
        tracing::debug!(target: "bk::focus", revealed, "focus bar");
        let mut focus_bar = context.controls.focus_bar;
        if *focus_bar.peek() != (revealed != 0) {
            focus_bar.set(revealed != 0);
            state.request_redraw_all = true;
            state.ping.ping();
        }
    }
}

impl Runtime {
    pub(super) fn click_wallpaper(&self, id: &ObjectId) {
        let notice = self
            .surface_index_by_id(id)
            .and_then(|index| self.surfaces[index].context.as_ref()?.focus_notice.as_ref());
        if let Some(notice) = notice
            && notice.version() >= limitless_focus_surface_v1::REQ_CLICK_WALLPAPER_SINCE
        {
            notice.click_wallpaper();
        }
    }
}

impl SurfaceWindow {
    pub(crate) fn send_bar_top(&self) {
        let Some(context) = &self.context else {
            return;
        };
        let since = limitless_focus_surface_v1::REQ_SET_BAR_TOP_SINCE;
        if let Some(notice) = &context.focus_notice
            && notice.version() >= since
            && context.controls.titlebar_overlaid()
        {
            let top = context.controls.titlebar_overlay_top().unwrap_or(0.0);
            notice.set_bar_top(top.round() as i32);
        }
    }
}
