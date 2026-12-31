use freya_core::prelude::Callback;

use crate::rich_text::FontChoice;

// Linux has no system panel: `false` opens the kit's.
pub(crate) fn show(_initial: &FontChoice, _on_change: &Callback<FontChoice, ()>) -> bool {
    false
}
