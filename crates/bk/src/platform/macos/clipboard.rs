use freya_clipboard::copypasta::{
    ClipboardContext, ClipboardProvider, nop_clipboard::NopClipboardContext,
};

#[derive(Clone)]
pub(crate) struct Clipboard;

impl Clipboard {
    pub(crate) fn system() -> Self {
        Self
    }

    pub(crate) fn provider(&self) -> Box<dyn ClipboardProvider> {
        match ClipboardContext::new() {
            Ok(context) => Box::new(context),
            _ => Box::new(NopClipboardContext::new().expect("the nop clipboard cannot fail")),
        }
    }
}
