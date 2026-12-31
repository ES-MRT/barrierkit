use accesskit::Role;
use freya_core::prelude::AccessibilityId;
use sctk::reexports::client::protocol::wl_seat::WlSeat;
use sctk::reexports::client::{Connection, Dispatch, Proxy, QueueHandle};
use wayland_protocols::wp::text_input::zv3::client::zwp_text_input_manager_v3::ZwpTextInputManagerV3;
use wayland_protocols::wp::text_input::zv3::client::zwp_text_input_v3::{
    self, ContentHint, ContentPurpose, ZwpTextInputV3,
};

use super::runtime::Runtime;

type Content = (
    AccessibilityId,
    ContentHint,
    ContentPurpose,
    Option<(i32, i32, i32, i32)>,
);

#[derive(Default)]
pub(crate) struct Ime {
    pub(crate) input: Option<ZwpTextInputV3>,
    entered: bool,
    content: Option<Content>,
    preedit: Option<String>,
    commit: Option<String>,
}

impl Dispatch<ZwpTextInputManagerV3, ()> for Runtime {
    fn event(
        _: &mut Self,
        _: &ZwpTextInputManagerV3,
        _: <ZwpTextInputManagerV3 as Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZwpTextInputV3, ()> for Runtime {
    fn event(
        runtime: &mut Self,
        input: &ZwpTextInputV3,
        event: zwp_text_input_v3::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            zwp_text_input_v3::Event::Enter { .. } => {
                runtime.ime.entered = true;
                runtime.sync_ime();
            }
            zwp_text_input_v3::Event::Leave { .. } => {
                if runtime.ime.content.take().is_some() {
                    input.disable();
                    input.commit();
                }
                runtime.ime.entered = false;
                runtime.end_composition();
            }
            zwp_text_input_v3::Event::PreeditString { text, .. } => {
                runtime.ime.preedit = Some(text.unwrap_or_default());
            }
            zwp_text_input_v3::Event::CommitString { text } => runtime.ime.commit = text,
            zwp_text_input_v3::Event::Done { .. } => runtime.finish_ime(),
            _ => {}
        }
    }
}

impl Runtime {
    // sctk only reports seats added after start-up, so the initial seat attaches here too.
    pub(crate) fn attach_text_input(&mut self, seat: &WlSeat) {
        if let (Some(manager), None) = (&self.text_input_manager, &self.ime.input) {
            self.ime.input = Some(manager.get_text_input(seat, &self.qh, ()));
        }
    }

    fn focused_surface(&self) -> Option<usize> {
        self.surface_for(self.keyboard_focus.as_ref()?)
    }

    // text-input-v3 «enable» follows the text focus: only a focused field takes input method text.
    fn wanted_content(&self) -> Option<Content> {
        let app = &self.surfaces[self.focused_surface()?].app;
        let (hint, purpose) = match app.focused_role() {
            Role::PasswordInput => (
                ContentHint::SensitiveData | ContentHint::HiddenText,
                ContentPurpose::Password,
            ),
            Role::MultilineTextInput => (ContentHint::Multiline, ContentPurpose::Normal),
            Role::TextInput | Role::SearchInput => (ContentHint::None, ContentPurpose::Normal),
            _ => return None,
        };
        Some((app.accessibility.focused_id, hint, purpose, app.ime_area))
    }

    pub(crate) fn sync_ime(&mut self) {
        let wanted = self.wanted_content().filter(|_| self.ime.entered);
        if wanted == self.ime.content {
            return;
        }
        let Some(input) = self.ime.input.clone() else {
            return;
        };
        match wanted {
            Some((field, hint, purpose, cursor)) => {
                // The protocol asks for it whenever another field takes the focus, in one surface too.
                if self.ime.content.is_none_or(|content| content.0 != field) {
                    input.enable();
                }
                input.set_content_type(hint, purpose);
                if let Some((x, y, width, height)) = cursor {
                    input.set_cursor_rectangle(x, y, width, height);
                }
            }
            None => {
                input.disable();
                self.end_composition();
            }
        }
        input.commit();
        self.ime.content = wanted;
    }

    fn finish_ime(&mut self) {
        let preedit = self.ime.preedit.take().unwrap_or_default();
        let commit = self.ime.commit.take();
        if let Some(index) = self.focused_surface() {
            let app = &mut self.surfaces[index].app;
            if let Some(text) = commit {
                app.commit_text(text, 0);
            }
            app.compose(preedit);
        }
        self.poll_all();
        self.redraw_all();
    }

    // A tab switch gives the keyboard to another view, so the input method starts over in it.
    pub(super) fn restart_ime(&mut self) {
        if self.ime.content.take().is_some()
            && let Some(input) = &self.ime.input
        {
            input.disable();
            input.commit();
        }
        self.ime.preedit = None;
    }

    // The keyboard may already be on another surface when the input method leaves the one it composed in.
    fn end_composition(&mut self) {
        for surface in &mut self.surfaces {
            surface.app.compose(String::new());
        }
    }
}
