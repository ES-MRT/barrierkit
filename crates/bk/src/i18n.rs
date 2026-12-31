use std::sync::{LazyLock, OnceLock};

use ctappearance::language::{read_language, requested_languages, select};
use i18n_embed::I18nAssets;
use i18n_embed::fluent::{FluentLanguageLoader, fluent_language_loader};
use rust_embed::RustEmbed;

static APP_LANGUAGE: OnceLock<Option<String>> = OnceLock::new();

pub fn use_app_language(domain: &str) {
    let _ = APP_LANGUAGE.set(read_language(crate::app::migrated(domain)));
}

pub(crate) fn languages() -> Vec<String> {
    if cfg!(test) {
        return Vec::new();
    }
    requested_languages(
        APP_LANGUAGE.get().cloned().flatten().as_deref(),
        crate::platform::preferred_languages,
    )
}

pub fn load(loader: FluentLanguageLoader, assets: &dyn I18nAssets) -> FluentLanguageLoader {
    select(loader, assets, &languages())
}

#[doc(hidden)]
pub use ctappearance::localize as with_load;

#[macro_export]
macro_rules! localize {
    () => {
        $crate::i18n::with_load!(@with $crate::i18n::load; $);
    };
}

#[derive(RustEmbed)]
#[folder = "i18n/"]
struct Localizations;

pub(crate) static LOADER: LazyLock<FluentLanguageLoader> =
    LazyLock::new(|| load(fluent_language_loader!(), &Localizations));

macro_rules! text {
    ($($args:tt)*) => { $crate::tr!($crate::i18n::LOADER, $($args)*) };
}
pub(crate) use text;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spanish_has_the_ids_of_english_and_no_locale_has_more() {
        let unmatched =
            ctappearance::language::unmatched_ids(|| fluent_language_loader!(), &Localizations);
        assert!(unmatched.is_empty(), "{unmatched:?}");
    }
}
