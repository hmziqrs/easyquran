use eq_core::{
    i18n::{
        self, Arg, Key, Locale, SuggestResolution, SuggestResolved, clear_locale_pref,
        load_locale_pref, save_locale_pref,
    },
    kv::{KeyValue, KvError},
};
use nsh_core::{prelude::*, storage::Storage};

use crate::platform::locale::{system_languages, system_locale};

#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Pref(Option<Locale>);

#[derive(Debug, Clone, Default, PartialEq)]
struct SystemLanguages(Vec<String>);

struct NshKv;

impl KeyValue for NshKv {
    fn get(&self, key: &str) -> Option<String> {
        Storage::get_item(key)
    }

    fn set(&self, key: &str, value: &str) -> Result<(), KvError> {
        Storage::set_item(key, value).map_err(|e| KvError::Write(e.to_string()))
    }

    fn remove(&self, key: &str) {
        Storage::remove_item(key);
    }

    fn keys(&self) -> Vec<String> {
        Storage::get_all_keys()
    }
}

pub fn install() {
    global::<SystemLanguages>().set(SystemLanguages(untracked(system_languages)));
    let pref = load_locale_pref(&NshKv);
    global::<Pref>().set(Pref(pref));
    apply(pref);
}

pub fn locale() -> Locale {
    match global::<Pref>().get().0 {
        Some(locale) => locale,
        None => system_locale().unwrap_or_default(),
    }
}

pub fn explicit_locale() -> Option<Locale> {
    global::<Pref>().get().0
}

pub fn set_locale(locale: Locale) {
    if let Err(e) = save_locale_pref(&NshKv, locale) {
        log::warn!("locale preference not saved: {e}");
    }
    global::<Pref>().set(Pref(Some(locale)));
    apply(Some(locale));
}

pub fn follow_system() {
    clear_locale_pref(&NshKv);
    global::<Pref>().set(Pref(None));
    apply(None);
}

fn apply(pref: Option<Locale>) {
    nsh_core::i18n::set_locale(pref.and_then(|l| nsh_core::platform::Locale::parse(l.code())));
}

pub fn is_rtl() -> bool {
    locale().is_rtl()
}

pub fn layout_direction() -> LayoutDirection {
    if is_rtl() {
        return LayoutDirection::Rtl;
    }
    LayoutDirection::Ltr
}

pub fn tr(key: Key) -> &'static str {
    i18n::tr(locale(), key)
}

pub fn t(key: Key) -> impl Fn() -> SharedString + Copy + 'static {
    move || SharedString::from(i18n::tr(locale(), key))
}

pub fn t_args<F>(key: Key, args: F) -> impl Fn() -> SharedString + 'static
where
    F: Fn() -> Vec<(&'static str, Arg<'static>)> + 'static,
{
    move || SharedString::from(i18n::tr_args(locale(), key, &args()))
}

pub fn time_ago(iso: &str, now_ms: i64) -> String {
    i18n::time_ago(iso, locale(), now_ms)
}

pub fn suggestion() -> Option<Locale> {
    let live;
    let snapshot;
    let languages: &[String] = match explicit_locale() {
        None => {
            live = system_languages();
            &live
        }
        Some(_) => {
            snapshot = global::<SystemLanguages>().get();
            &snapshot.0
        }
    };
    i18n::suggest_locale(
        languages.iter().map(String::as_str),
        locale(),
        &SuggestResolved::load(&NshKv),
    )
}

pub fn resolve_suggestion(target: Locale, answer: SuggestResolution) {
    if let Err(e) = SuggestResolved::resolve(&NshKv, target, answer) {
        log::warn!("locale suggestion answer not saved: {e}");
    }
    if answer == SuggestResolution::Accepted {
        set_locale(target);
    }
}
