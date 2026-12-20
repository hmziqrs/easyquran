pub mod indopak;
pub mod source_view;
pub mod tajweed;
pub mod text_marks;
pub mod words;

use crate::quran::{
    meta::{QuranMeta, SajdaKind},
    types::{Ayah, OpenerKind, QuranScript, SurahNormalization},
};

pub use source_view::{SourceView, ViewError, body_text, canonical_opener_kind};

pub fn header_text(normalization: &SurahNormalization) -> Option<String> {
    if normalization.opener_kind != OpenerKind::Header {
        return None;
    }
    normalization
        .opener_text
        .as_deref()
        .map(tajweed::strip_tajweed_markup)
}

pub fn header_raw(normalization: &SurahNormalization) -> Option<&str> {
    if normalization.opener_kind != OpenerKind::Header {
        return None;
    }
    normalization.opener_text.as_deref()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerseView {
    pub key: String,
    pub surah: u16,
    pub ayah: u16,
    pub global_index: u32,
    pub raw: String,
    pub body: String,
    pub script: QuranScript,
    pub sajda: Option<SajdaKind>,
}

impl VerseView {
    pub fn tajweed_segments(&self) -> Vec<tajweed::TajweedSegment> {
        if tajweed::is_tajweed_script(self.script) {
            return tajweed::parse_tajweed_segments(&self.body);
        }
        vec![tajweed::TajweedSegment {
            text: self.body.clone(),
            rule: None,
        }]
    }

    pub fn indopak(&self) -> Option<indopak::IndoPakEnding> {
        (self.script == QuranScript::IndoPak).then(|| indopak::indopak_ending(&self.body))
    }

    pub fn plain_text(&self) -> String {
        if tajweed::is_tajweed_script(self.script) {
            return tajweed::strip_tajweed_markup(&self.body);
        }
        self.body.clone()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RangeGroup {
    pub surah: u16,
    pub verses: Vec<VerseView>,
    pub normalization: SurahNormalization,
    pub opener: Option<String>,
}

pub fn group_range(
    ayahs: &[Ayah],
    normalizations: &[SurahNormalization],
    meta: &QuranMeta,
) -> Result<Vec<RangeGroup>, String> {
    let mut groups: Vec<RangeGroup> = Vec::new();
    for ayah in ayahs {
        let starts_new = groups.last().is_none_or(|g| g.surah != ayah.surah);
        if starts_new {
            let normalization = normalizations
                .iter()
                .find(|n| n.surah == ayah.surah)
                .ok_or(format!(
                    "Missing Quran normalization for surah {}",
                    ayah.surah
                ))?
                .clone();
            let opener = if ayah.ayah == 1 {
                header_text(&normalization)
            } else {
                None
            };
            groups.push(RangeGroup {
                surah: ayah.surah,
                verses: Vec::new(),
                normalization,
                opener,
            });
        }
        let group = groups.last_mut().expect("pushed above");
        group.verses.push(VerseView {
            key: ayah.key.clone(),
            surah: ayah.surah,
            ayah: ayah.ayah,
            global_index: ayah.global_index,
            raw: ayah.text.clone(),
            body: body_text(&ayah.text, ayah.ayah, &group.normalization).to_owned(),
            script: group.normalization.script,
            sajda: meta.sajda_at(ayah.surah, ayah.ayah).map(|s| s.kind),
        });
    }
    Ok(groups)
}
