use super::*;
use crate::platform::{Timers, calloop, timer::Wake};

impl WindowControls {
    /// The controls and timers of a window no system window backs, for a test runner: what they ask goes nowhere, and
    /// no timer fires.
    pub(crate) fn detached(options: &WindowOptions) -> (Self, Timers) {
        let (ping, source) =
            calloop::ping::make_ping().expect("a test window gets a pipe for its ping");
        // Nothing reads the ping in a test; its reading end stays open so a write never fails.
        std::mem::forget(source);
        let timers = Timers {
            queue: Default::default(),
            ping: ping.clone(),
            wake: Wake {
                ping: ping.clone(),
                callbacks: Default::default(),
            },
        };
        let controls = Self::new(
            options,
            DecorationResponse::Client,
            false,
            ObjectId::null(),
            ping,
        );
        (controls, timers)
    }
}
