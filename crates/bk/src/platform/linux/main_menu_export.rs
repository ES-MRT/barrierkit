use std::sync::atomic::Ordering;

use crate::{lock, main_menu::MenuHandle, platform::runtime::Runtime};

impl MenuHandle {
    pub(crate) fn set_path(&self, path: impl Into<String>) {
        *lock(&self.path) = Some(path.into());
    }

    pub(crate) fn path(&self) -> Option<String> {
        lock(&self.path).clone()
    }

    pub(crate) fn push_action(&self, action_id: String) -> bool {
        let Some(wake) = &self.wake else {
            return false;
        };
        lock(&self.action_queue).push(action_id);
        wake.wake();
        true
    }

    pub(crate) fn drain_actions(&self) -> Vec<String> {
        let mut guard = lock(&self.action_queue);
        std::mem::take(&mut *guard)
    }

    pub(crate) fn set_field_focused(&self, focused: bool) {
        if self.field_focused.swap(focused, Ordering::Relaxed) != focused {
            self.publish();
        }
    }
}

impl Runtime {
    pub(super) fn process_pending_menu_addresses(&mut self) {
        let Ok(mut pending) = self.pending_menu_addresses.lock() else {
            return;
        };
        let pending = std::mem::take(&mut *pending);
        for (surface_id, address) in pending {
            // Each tab keeps its menu's address; the window's appmenu takes the one of the tab it shows.
            let Some(index) = self.tab_host(&surface_id) else {
                continue;
            };
            let window = &mut self.surfaces[index];
            for context in window
                .context
                .iter_mut()
                .chain(
                    window
                        .parked
                        .iter_mut()
                        .filter_map(|tab| tab.context.as_mut()),
                )
                .filter(|context| context.controls.surface_id == surface_id)
            {
                context.menu_address = Some(address.clone());
            }
            if window.shown_id() != Some(&surface_id) {
                continue;
            }
            let window = &mut self.surfaces[index];
            if window.appmenu.is_none()
                && let Some(manager) = &self.appmenu_manager
            {
                window.appmenu = Some(manager.create(&window.surface, &self.qh, ()));
            }
            if let Some(appmenu) = &window.appmenu {
                appmenu.set_address(address.service.clone(), address.path.clone());
            }
        }
    }

    pub(super) fn process_menu_actions(&mut self) {
        for surface in &mut self.surfaces {
            // What was chosen from a tab's menu while the tab was going away would act by surprise once it is back.
            for menu in surface
                .parked
                .iter()
                .filter_map(|tab| tab.menu_handle.as_ref())
            {
                menu.drain_actions();
            }
            let action_ids: Vec<String> = surface
                .menu_handle
                .iter()
                .chain(&surface.status_handle)
                .flat_map(|handle| handle.drain_actions())
                .collect();
            for id in action_ids {
                if !surface.app.edit_focused_field(&id) {
                    surface.app.menu_actions.dispatch(&id);
                }
            }
        }
    }
}
