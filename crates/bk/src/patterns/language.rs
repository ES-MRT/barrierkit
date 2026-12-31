use std::io;

use ctappearance::{language::read_language, preferences};
use freya_core::prelude::*;

use crate::binding::Binding;
use crate::elements::{Overrides, forward_overrides};
use crate::i18n::text;
use crate::popup_button::PopUpButton;

const LANGUAGES: [Option<&str>; 3] = [None, Some("es"), Some("en")];

#[derive(PartialEq)]
pub struct LanguagePicker {
    domain: String,
    overrides: Overrides,
}

impl LanguagePicker {
    pub fn app(domain: &str) -> Self {
        Self {
            domain: crate::app::migrated(domain).to_owned(),
            overrides: Overrides::default(),
        }
    }

    pub fn system() -> Self {
        Self {
            domain: "language".to_owned(),
            overrides: Overrides::default(),
        }
    }
}

forward_overrides!(LanguagePicker);

impl Component for LanguagePicker {
    forward_overrides!();

    fn render(&self) -> impl IntoElement {
        let domain = self.domain.clone();
        let mut selected = use_state(|| {
            let current = read_language(&domain);
            LANGUAGES
                .iter()
                .position(|language| *language == current.as_deref())
                .unwrap_or(0)
        });
        let domain = self.domain.clone();
        let selection = Binding::new(
            move || *selected.read(),
            move |index: usize| {
                if let Err(error) = write_language(&domain, LANGUAGES[index]) {
                    tracing::warn!(domain, %error, "could not save the language");
                }
                selected.set(index);
            },
        );
        let root = PopUpButton::new(text!("language"), selection)
            .item(text!("language-automatic"))
            .item("Español")
            .item("English");
        self.overrides.delegate(root)
    }
}

pub fn write_language(domain: &str, language: Option<&str>) -> io::Result<()> {
    match language {
        Some(language) => preferences::write(domain, "language", language.into()),
        None => preferences::delete(domain, "language"),
    }
}
