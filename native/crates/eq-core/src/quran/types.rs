use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ArabicSource {
    #[serde(rename = "uthmani")]
    Uthmani,
    #[serde(rename = "uthmani-annotated")]
    AnnotatedUthmani,
    #[serde(rename = "simple-clean")]
    SimpleClean,
    #[serde(rename = "indopak")]
    IndoPak,
    #[serde(rename = "tajweed")]
    Tajweed,
}

impl ArabicSource {
    pub const ALL: [ArabicSource; 5] = [
        ArabicSource::Uthmani,
        ArabicSource::AnnotatedUthmani,
        ArabicSource::SimpleClean,
        ArabicSource::IndoPak,
        ArabicSource::Tajweed,
    ];

    pub fn id(self) -> &'static str {
        match self {
            ArabicSource::Uthmani => "uthmani",
            ArabicSource::AnnotatedUthmani => "uthmani-annotated",
            ArabicSource::SimpleClean => "simple-clean",
            ArabicSource::IndoPak => "indopak",
            ArabicSource::Tajweed => "tajweed",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.id() == id)
    }

    pub fn script(self) -> QuranScript {
        match self {
            ArabicSource::Uthmani | ArabicSource::AnnotatedUthmani => QuranScript::Uthmani,
            ArabicSource::SimpleClean => QuranScript::SimpleClean,
            ArabicSource::IndoPak => QuranScript::IndoPak,
            ArabicSource::Tajweed => QuranScript::Tajweed,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum SourceRef {
    Arabic(ArabicSource),
    Translation(String),
}

impl SourceRef {
    pub fn from_id(id: &str) -> Self {
        match ArabicSource::from_id(id) {
            Some(source) => SourceRef::Arabic(source),
            None => SourceRef::Translation(id.to_owned()),
        }
    }

    pub fn id(&self) -> &str {
        match self {
            SourceRef::Arabic(source) => source.id(),
            SourceRef::Translation(id) => id,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum QuranScript {
    Uthmani,
    SimpleClean,
    #[serde(rename = "indopak")]
    IndoPak,
    Tajweed,
    Translation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum OpenerKind {
    Verse,
    Header,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum OpenerPackaging {
    NumberedAyah,
    EmbeddedPrefix,
    ChapterFlag,
    SeparateRow,
    Absent,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SurahNormalization {
    pub surah: u16,
    pub source_id: String,
    pub script: QuranScript,
    pub source_profile: String,
    pub packaging: OpenerPackaging,
    pub opener_kind: OpenerKind,
    pub opener_text: Option<String>,
    pub opener_end_scalar: u32,
    pub body_start_scalar: u32,
}

impl SurahNormalization {
    pub fn translation(source_id: &str, surah: u16) -> Self {
        Self {
            surah,
            source_id: source_id.to_owned(),
            script: QuranScript::Translation,
            source_profile: format!("translation:{source_id}"),
            packaging: OpenerPackaging::Absent,
            opener_kind: OpenerKind::None,
            opener_text: None,
            opener_end_scalar: 0,
            body_start_scalar: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Ayah {
    pub key: String,
    pub surah: u16,
    pub ayah: u16,
    pub global_index: u32,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct RangeText {
    pub ayahs: Vec<Ayah>,
    pub normalizations: Vec<SurahNormalization>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SurahText {
    pub source_id: String,
    pub script: QuranScript,
    pub verses: Vec<String>,
    pub normalization: SurahNormalization,
}

pub fn verse_key(surah: u16, ayah: u16) -> String {
    format!("{surah}:{ayah}")
}

pub fn parse_verse_key(key: &str) -> Option<(u16, u16)> {
    let (s, a) = key.split_once(':')?;
    if s.is_empty() || a.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if !a.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some((s.parse().ok()?, a.parse().ok()?))
}

pub fn to_arabic_digits(n: impl ToString) -> String {
    map_digits(&n.to_string(), '\u{0660}')
}

pub fn to_eastern_digits(n: impl ToString) -> String {
    map_digits(&n.to_string(), '\u{06F0}')
}

fn map_digits(s: &str, zero: char) -> String {
    s.chars()
        .map(|c| match c.to_digit(10) {
            Some(d) => char::from_u32(zero as u32 + d).unwrap_or(c),
            None => c,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verse_keys_round_trip_and_reject_malformed() {
        assert_eq!(verse_key(2, 255), "2:255");
        assert_eq!(parse_verse_key("2:255"), Some((2, 255)));
        for bad in ["not-a-key", "2", "2:", ":5", "a:1"] {
            assert_eq!(parse_verse_key(bad), None, "{bad}");
        }
    }

    #[test]
    fn digits() {
        assert_eq!(to_arabic_digits(0), "٠");
        assert_eq!(to_arabic_digits(123), "١٢٣");
        assert_eq!(to_eastern_digits(101), "۱۰۱");
    }

    #[test]
    fn source_ids_round_trip() {
        for s in ArabicSource::ALL {
            assert_eq!(ArabicSource::from_id(s.id()), Some(s));
            assert_eq!(
                serde_json::to_string(&s).unwrap(),
                format!("\"{}\"", s.id())
            );
        }
        assert_eq!(
            SourceRef::from_id("en.sahih"),
            SourceRef::Translation("en.sahih".into())
        );
    }
}
