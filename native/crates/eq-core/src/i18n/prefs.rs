use serde_json::{Map, Value};

use super::Locale;
use crate::kv::{KeyValue, KvError};

pub const LOCALE_PREF_KEY: &str = "easyquran.locale";

pub const LOCALE_SUGGEST_STORAGE_KEY: &str = "easyquran.localeSuggest";

const SCHEMA_VERSION: u64 = 1;

pub fn load_locale_pref(kv: &dyn KeyValue) -> Option<Locale> {
    kv.get(LOCALE_PREF_KEY)
        .and_then(|code| Locale::from_code(&code))
}

pub fn save_locale_pref(kv: &dyn KeyValue, locale: Locale) -> Result<(), KvError> {
    kv.set(LOCALE_PREF_KEY, locale.code())
}

pub fn clear_locale_pref(kv: &dyn KeyValue) {
    kv.remove(LOCALE_PREF_KEY);
}

pub fn locale_from_languages<'a>(languages: impl IntoIterator<Item = &'a str>) -> Option<Locale> {
    languages.into_iter().find_map(|tag| {
        Locale::from_code(tag).or_else(|| {
            let base = tag.split(['-', '_']).next().unwrap_or_default();
            Locale::from_code(base)
        })
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SuggestResolution {
    Accepted,
    Dismissed,
}

impl SuggestResolution {
    fn as_str(self) -> &'static str {
        match self {
            SuggestResolution::Accepted => "accepted",
            SuggestResolution::Dismissed => "dismissed",
        }
    }

    fn parse(value: &Value) -> Option<Self> {
        match value.as_str()? {
            "accepted" => Some(SuggestResolution::Accepted),
            "dismissed" => Some(SuggestResolution::Dismissed),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SuggestResolved {
    answers: [Option<SuggestResolution>; Locale::ALL.len()],
}

impl SuggestResolved {
    pub fn get(&self, locale: Locale) -> Option<SuggestResolution> {
        self.answers[locale.index()]
    }

    pub fn set(&mut self, locale: Locale, answer: SuggestResolution) {
        self.answers[locale.index()] = Some(answer);
    }

    pub fn decode(raw: &str) -> Self {
        let mut out = Self::default();
        let Ok(value) = serde_json::from_str::<Value>(raw) else {
            return out;
        };
        if let Some(v) = value.as_object().and_then(|o| o.get("v"))
            && v.as_u64() != Some(SCHEMA_VERSION)
        {
            return out;
        }
        let Some(resolved) = value.get("resolved").and_then(Value::as_object) else {
            return out;
        };
        for locale in Locale::ALL {
            if let Some(answer) = resolved
                .get(locale.code())
                .and_then(SuggestResolution::parse)
            {
                out.set(locale, answer);
            }
        }
        out
    }

    pub fn encode(&self) -> String {
        let mut resolved = Map::new();
        for locale in Locale::ALL {
            if let Some(answer) = self.get(locale) {
                resolved.insert(locale.code().into(), Value::from(answer.as_str()));
            }
        }
        let mut root = Map::new();
        root.insert("v".into(), Value::from(SCHEMA_VERSION));
        root.insert("resolved".into(), Value::Object(resolved));
        Value::Object(root).to_string()
    }

    pub fn load(kv: &dyn KeyValue) -> Self {
        kv.get(LOCALE_SUGGEST_STORAGE_KEY)
            .map(|raw| Self::decode(&raw))
            .unwrap_or_default()
    }

    pub fn resolve(
        kv: &dyn KeyValue,
        locale: Locale,
        answer: SuggestResolution,
    ) -> Result<Self, KvError> {
        let mut map = Self::load(kv);
        map.set(locale, answer);
        kv.set(LOCALE_SUGGEST_STORAGE_KEY, &map.encode())?;
        Ok(map)
    }
}

pub fn suggest_locale<'a>(
    system_languages: impl IntoIterator<Item = &'a str>,
    current: Locale,
    resolved: &SuggestResolved,
) -> Option<Locale> {
    let suggested = locale_from_languages(system_languages)?;
    if suggested == current || resolved.get(suggested).is_some() {
        return None;
    }
    Some(suggested)
}
