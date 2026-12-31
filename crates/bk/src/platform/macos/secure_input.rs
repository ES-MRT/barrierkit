use accesskit::Role;
use objc2_app_kit::NSAllRomanInputSourcesLocaleIdentifier;
use objc2_foundation::NSArray;

use super::Runtime;

// HIToolbox, CarbonEventsCore.h; the status each returns leaves nothing to do.
#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn EnableSecureEventInput() -> i32;
    fn DisableSecureEventInput() -> i32;
}

impl Runtime {
    /// While a password is typed no other process reads the keys and no input method composes, as in
    /// `NSSecureTextField`. The switch is the whole session's, so it goes off when the window leaves the keyboard
    /// (https://developer.apple.com/library/archive/technotes/tn2150/_index.html).
    pub(super) fn sync_secure_input(&mut self) {
        let typing = self
            .windows
            .iter()
            .find(|window| {
                window.app.focused_role() == Role::PasswordInput && window.window.isKeyWindow()
            })
            .map(|window| window.id);
        let before = std::mem::replace(&mut self.password_window, typing);
        if before == typing {
            return;
        }
        // SAFETY: neither takes an argument, and `password_window` pairs each enable with its disable.
        unsafe {
            match (before, typing) {
                (None, Some(_)) => EnableSecureEventInput(),
                (Some(_), None) => DisableSecureEventInput(),
                _ => 0,
            }
        };
        // SAFETY: AppKit's own constant.
        let roman = NSArray::from_slice(&[unsafe { NSAllRomanInputSourcesLocaleIdentifier }]);
        for (id, sources) in [(before, None), (typing, Some(&*roman))] {
            let context = id
                .and_then(|id| self.window(id))
                .and_then(|window| window.view.inputContext());
            if let Some(context) = context {
                context.setAllowedInputSourceLocales(sources);
            }
        }
    }
}
