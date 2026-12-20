use eq_core::i18n::{Locale, locale_from_languages};
use nsh_core::prelude::*;

pub fn system_languages() -> Vec<String> {
    locale_settings()
        .languages
        .iter()
        .map(|l| l.as_str().to_owned())
        .collect()
}

pub fn system_locale() -> Option<Locale> {
    let languages = system_languages();
    locale_from_languages(languages.iter().map(String::as_str))
}
