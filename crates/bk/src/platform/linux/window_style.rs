use crate::platform::PanelBehavior;

pub(crate) use limitless::client::style::limitless_window_style_v1::limitless_window_style_v1::{
    LimitlessWindowStyleV1, Panel,
};

pub(crate) fn wire<T: TryFrom<u32, Error = ()>>(value: u32) -> T {
    T::try_from(value).expect("crate::platform::window_style declares the protocol's values")
}

impl PanelBehavior {
    pub(super) fn flags(self) -> Panel {
        [
            (self.hides_on_deactivate, Panel::HidesOnDeactivate),
            (self.floating, Panel::Floating),
            (self.key_only_if_needed, Panel::KeyOnlyIfNeeded),
        ]
        .into_iter()
        .filter(|(on, _)| *on)
        .fold(Panel::empty(), |flags, (_, flag)| flags | flag)
    }
}
