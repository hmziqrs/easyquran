use eq_core::i18n::{self, Arg, Key, Locale, plural_category};
use nsh_core::{JsonValue, prelude::*};

#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct LocaleInfo {
    pub code: String,
    pub endonym: String,
    pub rtl: bool,
}

fn locale(code: &str) -> Locale {
    Locale::from_code(code).unwrap_or_default()
}

fn arg_of(value: &JsonValue) -> Arg<'static> {
    match value {
        JsonValue::String(s) => Arg::from(s.clone()),
        JsonValue::Number(n) => n
            .as_i64()
            .map_or_else(|| Arg::Num(n.as_f64().unwrap_or(f64::NAN)), Arg::Int),
        JsonValue::Bool(b) => Arg::from(b.to_string()),
        JsonValue::Null => Arg::from(String::new()),
        other => Arg::from(other.to_string()),
    }
}

#[module]
pub struct EqI18n;

#[module]
impl EqI18n {
    pub fn locales() -> Vec<LocaleInfo> {
        Locale::ALL
            .into_iter()
            .map(|l| LocaleInfo {
                code: l.code().to_owned(),
                endonym: l.endonym().to_owned(),
                rtl: l.is_rtl(),
            })
            .collect()
    }

    pub fn default_locale() -> String {
        Locale::default().code().to_owned()
    }

    pub fn is_rtl(locale_code: String) -> bool {
        locale(&locale_code).is_rtl()
    }

    pub fn resolve(locale_code: String) -> Option<String> {
        Locale::from_code(&locale_code).map(|l| l.code().to_owned())
    }

    pub fn from_languages(tags: Vec<String>) -> Option<String> {
        i18n::locale_from_languages(tags.iter().map(String::as_str)).map(|l| l.code().to_owned())
    }

    pub fn has(key: String) -> bool {
        Key::from_name(&key).is_some()
    }

    pub fn t(locale_code: String, key: String) -> String {
        i18n::tr_name(locale(&locale_code), &key).map_or(key, str::to_owned)
    }

    pub fn t_args(locale_code: String, key: String, args: JsonValue) -> String {
        let Some(k) = Key::from_name(&key) else {
            return key;
        };
        let pairs: Vec<(String, Arg<'static>)> = args
            .as_object()
            .map(|o| {
                o.iter()
                    .map(|(name, v)| (name.clone(), arg_of(v)))
                    .collect()
            })
            .unwrap_or_default();
        let borrowed: Vec<(&str, Arg<'static>)> = pairs
            .iter()
            .map(|(name, a)| (name.as_str(), a.clone()))
            .collect();
        i18n::tr_args(locale(&locale_code), k, &borrowed)
    }

    pub fn catalogue(locale_code: String) -> JsonValue {
        let l = locale(&locale_code);
        let map: serde_json::Map<String, JsonValue> = Key::all()
            .map(|k| (k.name().to_owned(), JsonValue::from(i18n::tr(l, k))))
            .collect();
        JsonValue::Object(map)
    }

    pub fn keys() -> Vec<String> {
        Key::all().map(|k| k.name().to_owned()).collect()
    }

    pub fn plural(locale_code: String, n: f64) -> String {
        plural_category(locale(&locale_code), n).as_str().to_owned()
    }

    pub fn ar_missing() -> Vec<String> {
        i18n::ar_missing().iter().map(|s| (*s).to_owned()).collect()
    }
}
