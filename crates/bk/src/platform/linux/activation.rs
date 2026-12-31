use std::sync::Mutex;

use futures_channel::oneshot;
use sctk::reexports::client::protocol::wl_surface::WlSurface;
use sctk::reexports::client::{Connection, Dispatch, QueueHandle};
use sctk::reexports::protocols::xdg::activation::v1::client::xdg_activation_token_v1::{
    self, XdgActivationTokenV1,
};

use crate::platform::KitSender;
use crate::platform::runtime::Runtime;

pub(crate) struct ActivateSurface(WlSurface);

impl Dispatch<XdgActivationTokenV1, ActivateSurface> for Runtime {
    fn event(
        state: &mut Self,
        token: &XdgActivationTokenV1,
        event: xdg_activation_token_v1::Event,
        request: &ActivateSurface,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_activation_token_v1::Event::Done { token: value } = event {
            if let Some(activation) = &state.activation {
                activation.activate(value, &request.0);
            }
            token.destroy();
        }
    }
}

pub(crate) struct TokenRequest {
    app_id: String,
    reply: oneshot::Sender<String>,
}

pub(crate) struct LaunchToken(Mutex<Option<oneshot::Sender<String>>>);

impl Dispatch<XdgActivationTokenV1, LaunchToken> for Runtime {
    fn event(
        _: &mut Self,
        token: &XdgActivationTokenV1,
        event: xdg_activation_token_v1::Event,
        request: &LaunchToken,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_activation_token_v1::Event::Done { token: value } = event {
            if let Some(reply) = request.0.lock().ok().and_then(|mut reply| reply.take()) {
                let _ = reply.send(value);
            }
            token.destroy();
        }
    }
}

/// A token from the latest key press or click that lets the app `app_id` this app launches take the focus; `None`
/// when the compositor has no xdg-activation.
pub fn activation_token(app_id: &str) -> impl Future<Output = Option<String>> + use<> {
    let (reply, token) = oneshot::channel();
    KitSender::get().send(TokenRequest {
        app_id: app_id.to_owned(),
        reply,
    });
    async move { token.await.ok() }
}

impl Runtime {
    // xdg-activation-v1: the launching surface and its latest input serial are what let the compositor focus another app.
    pub(crate) fn request_launch_token(&self, surface: Option<&WlSurface>, request: TokenRequest) {
        let Some(activation) = &self.activation else {
            return;
        };
        let token =
            activation.get_activation_token(&self.qh, LaunchToken(Mutex::new(Some(request.reply))));
        if let Some(seat) = &self.seat_handle {
            token.set_serial(self.last_input_serial.get(), seat);
        }
        if let Some(surface) = surface {
            token.set_surface(surface);
        }
        token.set_app_id(request.app_id);
        token.commit();
    }

    // xdg-activation-v1: a token without a serial lets the compositor decide between focus and attention.
    pub(crate) fn request_activation(&self, surface: &WlSurface) {
        let Some(activation) = &self.activation else {
            return;
        };
        let token = activation.get_activation_token(&self.qh, ActivateSurface(surface.clone()));
        token.set_surface(surface);
        token.commit();
    }

    // Malaysia gives the keyboard only for a token that carries the latest key or button press.
    pub(crate) fn request_activation_after_press(&self, surface: &WlSurface) {
        let (Some(activation), Some(seat)) = (&self.activation, &self.seat_handle) else {
            return;
        };
        let token = activation.get_activation_token(&self.qh, ActivateSurface(surface.clone()));
        token.set_serial(self.last_input_serial.get(), seat);
        token.set_surface(surface);
        token.commit();
    }

    // A key-only-if-needed panel never gets the keyboard from a press; it asks with the press's
    // token, which Malaysia accepts while the keyboard stays on the same client.
    pub(crate) fn request_keyboard(&self, index: usize, serial: u32) {
        let surface = &self.surfaces[index].surface;
        let asks = self.surfaces[index]
            .context
            .as_ref()
            .is_some_and(|context| context.key_only_if_needed);
        if !asks || self.keyboard_focus.as_ref() == Some(surface) {
            return;
        }
        let (Some(activation), Some(seat)) = (&self.activation, &self.seat_handle) else {
            return;
        };
        let token = activation.get_activation_token(&self.qh, ActivateSurface(surface.clone()));
        token.set_serial(serial, seat);
        token.set_surface(surface);
        token.commit();
    }
}
