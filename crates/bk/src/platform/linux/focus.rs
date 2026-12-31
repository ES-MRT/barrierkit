use std::iter::successors;

use accesskit::Role;
use freya_core::integration::{
    MouseEventName, NavigationMode, NodeId, PlatformEvent, WritableUtils,
};
use freya_core::prelude::{AccessibilityFocusStrategy, Focusable, MouseButton};
use sctk::reexports::client::backend::ObjectId;
use sctk::reexports::client::{Connection, Dispatch, Proxy, QueueHandle, WEnum};

use super::runtime::Runtime;
use super::surface::SurfaceWindow;
use crate::platform::app::AppInstance;

pub(crate) use limitless::client::focus::limitless_focus_v1::limitless_focus_manager_v1::LimitlessFocusManagerV1;
pub(crate) use limitless::client::focus::limitless_focus_v1::limitless_focus_surface_v1::LimitlessFocusSurfaceV1;
use limitless::client::focus::limitless_focus_v1::limitless_focus_surface_v1::{self, Part};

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
            if let Some(context) = state.surfaces[index].context.as_mut() {
                context.wallpaper = Some(ctdesign::Rgba::rgb8(r, g, b));
                context.restyle(global);
                state.request_redraw_all = true;
                state.ping.ping();
            }
            return;
        }
        if let limitless_focus_surface_v1::Event::MoveFocus { part } = event {
            match part {
                WEnum::Value(Part::Toolbar) => state.focus_into(surface_id, Role::Toolbar),
                WEnum::Value(Part::ContextualMenu) => {
                    state.surfaces[index].app.open_focused_menu();
                    state.surfaces[index].needs_redraw = true;
                }
                _ => {}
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
    /// Focuses the surface's first control inside an element with the role `container`, if there is one.
    pub fn focus_into(&mut self, surface: &ObjectId, container: Role) {
        if let Some(index) = self.surface_index_by_id(surface) {
            self.surfaces[index].app.focus_into(container);
            self.surfaces[index].needs_redraw = true;
        }
    }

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

impl AppInstance {
    pub(crate) fn focus_into(&mut self, container: Role) {
        let tree = &self.tree;
        let is_container = |node: NodeId| {
            (tree.elements.get(&node))
                .is_some_and(|element| element.accessibility().builder.role() == container)
        };
        let mut first = None;
        tree.traverse_depth_cancel(|node| {
            first = (tree.accessibility_state.get(&node))
                .filter(|state| state.a11y_focusable == Focusable::Enabled)
                .filter(|_| {
                    successors(Some(node), |node| tree.parents.get(node).copied()).any(is_container)
                })
                .map(|state| state.a11y_id);
            first.is_some()
        });
        if let Some(control) = first {
            self.platform.navigation_mode.set(NavigationMode::Keyboard);
            self.requested_focus = Some(AccessibilityFocusStrategy::Node(control));
            self.waker.wake_by_ref();
        }
    }

    /// A right click on the focused element; false when none has the focus, or an open menu does: a row takes any click.
    pub(crate) fn open_focused_menu(&mut self) -> bool {
        if self.focused_role() == Role::Menu {
            return false;
        }
        let focused = self.accessibility.focused_node_id();
        let Some(focused) = focused.filter(|node| *node != NodeId::ROOT) else {
            return false;
        };
        let area = |node: NodeId| Some(self.tree.layout.get(&node)?.visible_area());
        let Some(shown) = area(focused) else {
            return false;
        };
        let mut nodes = vec![focused];
        let mut selected = None;
        while let Some(node) = nodes.pop().filter(|_| selected.is_none()) {
            nodes.extend(self.tree.children.get(&node).into_iter().flatten().rev());
            selected = (self.tree.elements.get(&node))
                .filter(|element| element.accessibility().builder.is_selected() == Some(true))
                .and_then(|_| area(node))
                .filter(|area| shown.contains(area.center()));
        }
        let at = selected.unwrap_or(shown).center();
        for name in [MouseEventName::MouseDown, MouseEventName::MouseUp] {
            self.push(PlatformEvent::Mouse {
                name,
                cursor: (f64::from(at.x), f64::from(at.y)).into(),
                button: Some(MouseButton::Right),
            });
        }
        self.platform.navigation_mode.set(NavigationMode::Keyboard);
        true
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

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use freya_core::integration::AppComponent;
    use freya_core::prelude::IntoElement;

    use super::*;
    use crate::menu::{MenuItem, MenuView};
    use crate::platform::app::instance_tests::instance;

    thread_local!(static CHOSEN: Cell<bool> = const { Cell::new(false) });

    #[test]
    fn the_menu_key_chooses_nothing_from_an_open_menu() {
        let menu = || {
            let rows = vec![MenuItem::action("trash", "Move to Trash")];
            AppComponent::new(MenuView::new(rows, |_| CHOSEN.set(true), || {})).into_element()
        };
        let mut app = instance(menu, (240, 40), 1.0);
        assert_eq!(app.focused_role(), Role::Menu);
        assert!(!app.open_focused_menu());
        app.settle();
        assert!(!CHOSEN.get());
    }
}
