mod plural;
mod prefs;
mod relative_time;
pub mod static_copy;
mod table;
#[cfg(test)]
mod tests;

use std::borrow::Cow;

pub use plural::{PluralCategory, plural_category};
pub use prefs::{
    LOCALE_PREF_KEY, LOCALE_SUGGEST_STORAGE_KEY, SuggestResolution, SuggestResolved,
    clear_locale_pref, load_locale_pref, locale_from_languages, save_locale_pref, suggest_locale,
};
pub use relative_time::{TimeUnit, format_past, time_ago, time_ago_ms};
pub use table::keys;

use table::{AR, AR_MISSING, EN, KEY_COUNT, KEY_NAMES, Msg};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Locale {
    #[default]
    En,
    Ar,
}

impl Locale {
    pub const ALL: [Locale; 2] = [Locale::En, Locale::Ar];

    pub fn code(self) -> &'static str {
        match self {
            Locale::En => "en",
            Locale::Ar => "ar",
        }
    }

    pub fn from_code(code: &str) -> Option<Locale> {
        Locale::ALL
            .into_iter()
            .find(|l| l.code().eq_ignore_ascii_case(code.trim()))
    }

    pub fn is_rtl(self) -> bool {
        matches!(self, Locale::Ar)
    }

    pub fn endonym(self) -> &'static str {
        match self {
            Locale::En => "English",
            Locale::Ar => "العربية",
        }
    }

    fn index(self) -> usize {
        match self {
            Locale::En => 0,
            Locale::Ar => 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Key(pub(crate) u16);

impl Key {
    pub fn from_name(name: &str) -> Option<Key> {
        KEY_NAMES
            .binary_search(&name)
            .ok()
            .and_then(|i| u16::try_from(i).ok())
            .map(Key)
    }

    pub fn name(self) -> &'static str {
        KEY_NAMES[usize::from(self.0)]
    }

    pub fn all() -> impl Iterator<Item = Key> {
        (0..KEY_COUNT)
            .filter_map(|i| u16::try_from(i).ok())
            .map(Key)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Arg<'a> {
    Str(Cow<'a, str>),
    Int(i64),
    Num(f64),
}

impl Arg<'_> {
    fn number(&self) -> f64 {
        match self {
            Arg::Int(n) => *n as f64,
            Arg::Num(n) => *n,
            Arg::Str(s) => js_number(s),
        }
    }

    fn render(&self, out: &mut String) {
        match self {
            Arg::Str(s) => out.push_str(s),
            Arg::Int(n) => out.push_str(&n.to_string()),
            Arg::Num(n) => out.push_str(&js_number_string(*n)),
        }
    }
}

impl<'a> From<&'a str> for Arg<'a> {
    fn from(s: &'a str) -> Self {
        Arg::Str(Cow::Borrowed(s))
    }
}

impl From<String> for Arg<'_> {
    fn from(s: String) -> Self {
        Arg::Str(Cow::Owned(s))
    }
}

impl<'a> From<&'a String> for Arg<'a> {
    fn from(s: &'a String) -> Self {
        Arg::Str(Cow::Borrowed(s.as_str()))
    }
}

macro_rules! int_arg {
    ($($t:ty),*) => {$(
        impl From<$t> for Arg<'_> {
            fn from(n: $t) -> Self {
                Arg::Int(i64::from(n))
            }
        }
    )*};
}
int_arg!(i8, i16, i32, i64, u8, u16, u32);

impl From<usize> for Arg<'_> {
    fn from(n: usize) -> Self {
        i64::try_from(n).map_or(Arg::Num(n as f64), Arg::Int)
    }
}

impl From<u64> for Arg<'_> {
    fn from(n: u64) -> Self {
        i64::try_from(n).map_or(Arg::Num(n as f64), Arg::Int)
    }
}

impl From<f64> for Arg<'_> {
    fn from(n: f64) -> Self {
        Arg::Num(n)
    }
}

impl From<f32> for Arg<'_> {
    fn from(n: f32) -> Self {
        Arg::Num(f64::from(n))
    }
}

fn js_number(s: &str) -> f64 {
    let t = s.trim();
    if t.is_empty() {
        return 0.0;
    }
    t.parse().unwrap_or(f64::NAN)
}

fn js_number_string(n: f64) -> String {
    if n.is_nan() {
        return "NaN".into();
    }
    if n.is_infinite() {
        return if n > 0.0 { "Infinity" } else { "-Infinity" }.into();
    }
    if n.fract() == 0.0 && n.abs() < 1e21 {
        return format!("{n:.0}");
    }
    n.to_string()
}

fn message(locale: Locale, key: Key) -> &'static Msg {
    let i = usize::from(key.0);
    match locale {
        Locale::En => &EN[i],
        Locale::Ar => AR[i].as_ref().unwrap_or(&EN[i]),
    }
}

pub fn tr(locale: Locale, key: Key) -> &'static str {
    match message(locale, key) {
        Msg::Text(text) => text,
        Msg::Match(m) => m
            .variants
            .iter()
            .find(|v| v.when.iter().all(|w| *w == "other" || *w == "*"))
            .or(m.variants.last())
            .map_or("", |v| v.text),
    }
}

pub fn tr_args(locale: Locale, key: Key, args: &[(&str, Arg<'_>)]) -> String {
    let pattern = match message(locale, key) {
        Msg::Text(text) => *text,
        Msg::Match(m) => match select(locale, m, args) {
            Some(text) => text,
            None => return key.name().to_owned(),
        },
    };
    substitute(pattern, args)
}

fn select(locale: Locale, m: &table::Match, args: &[(&str, Arg<'_>)]) -> Option<&'static str> {
    let values: Vec<Cow<'_, str>> = m
        .selectors
        .iter()
        .map(|selector| {
            let arg = args
                .iter()
                .find(|(name, _)| *name == selector.input)
                .map(|(_, a)| a);
            selector_value(locale, selector.plural, arg)
        })
        .collect();
    m.variants
        .iter()
        .find(|v| {
            v.when
                .iter()
                .zip(&values)
                .all(|(want, have)| *want == "*" || *want == have.as_ref())
        })
        .map(|v| v.text)
}

fn selector_value<'a>(locale: Locale, plural: bool, arg: Option<&'a Arg<'a>>) -> Cow<'a, str> {
    if plural {
        let n = arg.map_or(f64::NAN, Arg::number);
        return Cow::Borrowed(plural_category(locale, n).as_str());
    }
    match arg {
        Some(Arg::Str(s)) => Cow::Borrowed(s.as_ref()),
        Some(other) => {
            let mut out = String::new();
            other.render(&mut out);
            Cow::Owned(out)
        }
        None => Cow::Borrowed("undefined"),
    }
}

fn substitute(pattern: &str, args: &[(&str, Arg<'_>)]) -> String {
    let mut out = String::with_capacity(pattern.len() + 16);
    let mut rest = pattern;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let Some(close) = after.find('}') else {
            out.push_str(&rest[open..]);
            return out;
        };
        let name = &after[..close];
        match args.iter().find(|(n, _)| *n == name) {
            Some((_, arg)) => arg.render(&mut out),
            None => {
                out.push('{');
                out.push_str(name);
                out.push('}');
            }
        }
        rest = &after[close + 1..];
    }
    out.push_str(rest);
    out
}

pub fn tr_name(locale: Locale, name: &str) -> Option<&'static str> {
    Key::from_name(name).map(|key| tr(locale, key))
}

pub fn ar_missing() -> &'static [&'static str] {
    &AR_MISSING
}
