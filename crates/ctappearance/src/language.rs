use std::path::Path;

use i18n_embed::I18nAssets;
use i18n_embed::fluent::FluentLanguageLoader;
use i18n_embed::unic_langid::LanguageIdentifier;
use serde::Deserialize;

#[derive(Default, Deserialize)]
#[serde(default)]
struct LanguageSetting {
    language: String,
}

pub fn read_language(path: &Path) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    let setting: LanguageSetting = toml::from_str(&text).ok()?;
    Some(setting.language).filter(|language| !language.is_empty())
}

pub fn system_language() -> Option<String> {
    read_language(&crate::config_dir().join("language.domain"))
}

pub fn requested_languages(
    app_language: Option<&str>,
    preferred: impl FnOnce() -> Vec<String>,
) -> Vec<String> {
    let chosen = app_language.map(str::to_owned).or_else(system_language);
    chosen.map_or_else(preferred, |language| vec![language])
}

/// Selects the first of `languages` that `assets` translate into `loader`, else its fallback.
pub fn select(
    loader: FluentLanguageLoader,
    assets: &dyn I18nAssets,
    languages: &[String],
) -> FluentLanguageLoader {
    let requested: Vec<LanguageIdentifier> = languages
        .iter()
        .filter_map(|tag| tag.parse().ok())
        .collect();
    if let Err(error) = i18n_embed::select(&loader, assets, &requested) {
        tracing::warn!(%error, "could not load the translations");
    }
    loader.set_use_isolating(false);
    loader
}

/// `select` with the system's language, else the locale's: what a process without an app language reads.
pub fn load(loader: FluentLanguageLoader, assets: &dyn I18nAssets) -> FluentLanguageLoader {
    select(loader, assets, &requested_languages(None, locale_languages))
}

#[macro_export]
macro_rules! tr {
    ($loader:expr, $id:literal) => {{
        static TEXT: ::std::sync::OnceLock<&'static str> = ::std::sync::OnceLock::new();
        *TEXT.get_or_init(|| ::i18n_embed_fl::fl!($loader, $id).leak())
    }};
    ($loader:expr, $id:literal, $($args:tt)*) => {
        ::i18n_embed_fl::fl!($loader, $id, $($args)*)
    };
}

// Expands in the caller's crate: `crate`, the `i18n/` folder and the package name are the caller's.
#[allow(clippy::crate_in_macro_def)]
#[macro_export]
macro_rules! localize {
    () => {
        $crate::localize!(@with $crate::language::load; $);
    };
    (@with $load:path; $d:tt) => {
        #[derive(::rust_embed::RustEmbed)]
        #[folder = "i18n/"]
        struct Localizations;

        pub static LOADER: ::std::sync::LazyLock<::i18n_embed::fluent::FluentLanguageLoader> =
            ::std::sync::LazyLock::new(|| {
                $load(::i18n_embed::fluent::fluent_language_loader!(), &Localizations)
            });

        macro_rules! tr {
            ($d($d args:tt)*) => { $crate::tr!(crate::localize::LOADER, $d($d args)*) };
        }
        pub(crate) use tr;

        #[cfg(test)]
        #[test]
        fn english_has_every_id_of_every_locale() {
            use ::i18n_embed::LanguageLoader;
            let load = |languages: &[String]| {
                let loader = ::i18n_embed::fluent::fluent_language_loader!();
                $crate::language::select(loader, &Localizations, languages)
            };
            let english = load(&[]);
            for language in english.available_languages(&Localizations).unwrap() {
                let missing = load(&[language.to_string()]).with_message_iter(&language, |messages| {
                    messages
                        .map(|message| message.id.name.to_owned())
                        .filter(|id| !english.has(id))
                        .collect::<Vec<_>>()
                });
                assert!(missing.is_empty(), "{language} ids missing from English: {missing:?}");
            }
        }
    };
}

pub fn locale_languages() -> Vec<String> {
    let var = |name: &str| std::env::var(name).ok();
    let Some(locale) = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .find_map(|name| var(name).filter(|value| !value.is_empty()))
        .filter(|locale| !is_posix(locale))
    else {
        return Vec::new();
    };
    // gettext order: LANGUAGE wins over the locale, but only when the locale is not C.
    let mut languages: Vec<String> = var("LANGUAGE")
        .unwrap_or_default()
        .split(':')
        .filter(|entry| !entry.is_empty())
        .map(tag)
        .collect();
    languages.push(tag(&locale));
    languages
}

fn tag(locale: &str) -> String {
    locale
        .split(['.', '@'])
        .next()
        .unwrap_or_default()
        .replace('_', "-")
}

fn is_posix(locale: &str) -> bool {
    matches!(tag(locale).as_str(), "C" | "POSIX")
}
