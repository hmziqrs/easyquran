use nsh_core::LineHeight;
use nsh_core::element::WritingDirection;
use nsh_core::prelude::*;

use crate::ui::tokens::{self, TajweedClass};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum QuranScript {
    #[default]
    Uthmani,
    UthmaniAnnotated,
    SimpleClean,
    IndoPak,
    Tajweed,
}

impl QuranScript {
    pub const ALL: [QuranScript; 5] = [
        QuranScript::Uthmani,
        QuranScript::UthmaniAnnotated,
        QuranScript::SimpleClean,
        QuranScript::IndoPak,
        QuranScript::Tajweed,
    ];

    pub fn source_id(self) -> &'static str {
        match self {
            QuranScript::Uthmani => "uthmani",
            QuranScript::UthmaniAnnotated => "uthmani-annotated",
            QuranScript::SimpleClean => "simple-clean",
            QuranScript::IndoPak => "indopak",
            QuranScript::Tajweed => "tajweed",
        }
    }

    pub fn from_source_id(id: &str) -> Option<QuranScript> {
        QuranScript::ALL.into_iter().find(|s| s.source_id() == id)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ArabicFont {
    #[default]
    KfgqpcHafs,
    KfgqpcTahaV1,
    KfgqpcTahaV1Bold,
    Amiri,
    ScheherazadeNew,
    NotoNaskhArabic,
    DigitalKhattIndopak,
}

impl ArabicFont {
    pub const ALL: [ArabicFont; 7] = [
        ArabicFont::Amiri,
        ArabicFont::ScheherazadeNew,
        ArabicFont::NotoNaskhArabic,
        ArabicFont::KfgqpcHafs,
        ArabicFont::KfgqpcTahaV1,
        ArabicFont::KfgqpcTahaV1Bold,
        ArabicFont::DigitalKhattIndopak,
    ];

    pub fn id(self) -> &'static str {
        match self {
            ArabicFont::KfgqpcHafs => "kfgqpc-hafs",
            ArabicFont::KfgqpcTahaV1 => "kfgqpc-taha-v1",
            ArabicFont::KfgqpcTahaV1Bold => "kfgqpc-taha-v1-bold",
            ArabicFont::Amiri => "amiri",
            ArabicFont::ScheherazadeNew => "scheherazade-new",
            ArabicFont::NotoNaskhArabic => "noto-naskh-arabic",
            ArabicFont::DigitalKhattIndopak => "digitalkhatt-indopak",
        }
    }

    pub fn from_id(id: &str) -> Option<ArabicFont> {
        ArabicFont::ALL.into_iter().find(|f| f.id() == id)
    }

    pub fn family(self) -> &'static str {
        match self {
            ArabicFont::KfgqpcHafs => HAFS_FAMILY,
            ArabicFont::KfgqpcTahaV1 | ArabicFont::KfgqpcTahaV1Bold => TAHA_FAMILY,
            ArabicFont::Amiri => "Amiri",
            ArabicFont::ScheherazadeNew => "Scheherazade New",
            ArabicFont::NotoNaskhArabic => "Noto Naskh Arabic",
            ArabicFont::DigitalKhattIndopak => DIGITALKHATT_INDOPAK_FAMILY,
        }
    }

    pub fn weight(self) -> FontWeight {
        match self {
            ArabicFont::KfgqpcTahaV1Bold => FontWeight::BOLD,
            _ => FontWeight::NORMAL,
        }
    }

    pub fn shipped(self) -> bool {
        matches!(
            self,
            ArabicFont::KfgqpcHafs
                | ArabicFont::KfgqpcTahaV1
                | ArabicFont::KfgqpcTahaV1Bold
                | ArabicFont::DigitalKhattIndopak
        )
    }
}

pub const HAFS_FAMILY: &str = "kfgqpc_hafs_uthmanic_script";
pub const TAHA_FAMILY: &str = "KFGQPC Uthman Taha Naskh";
pub const INDOPAK_FAMILY: &str = "IndoPak Reader Compat";
pub const ORNAMENT_FAMILY: &str = "Ayah Ornament";
pub const DIGITALKHATT_INDOPAK_FAMILY: &str = "DigitalKhatt IndoPak";
pub const NASTALIQ_URDU_FAMILY: &str = "Noto Nastaliq Urdu";

pub fn dev_font_files() -> Vec<Vec<u8>> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/fonts");
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut paths: Vec<_> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "ttf" || x == "otf"))
        .collect();
    paths.sort();
    paths
        .into_iter()
        .filter_map(|p| std::fs::read(p).ok())
        .collect()
}

const INDOPAK_SIZE_ADJUST: f32 = 1.25;
const ORNAMENT_SCALE: f32 = 0.86;
const INDOPAK_ORNAMENT_SCALE: f32 = 0.68;

#[derive(Clone, Debug, PartialEq)]
pub struct ArabicSegment {
    pub text: SharedString,
    pub class: Option<TajweedClass>,
}

impl ArabicSegment {
    pub fn plain(text: impl Into<SharedString>) -> Self {
        Self {
            text: text.into(),
            class: None,
        }
    }

    pub fn rule(text: impl Into<SharedString>, class: TajweedClass) -> Self {
        Self {
            text: text.into(),
            class: Some(class),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArabicStyle {
    pub script: QuranScript,
    pub font: ArabicFont,
    pub size: f32,
    pub line_height: f32,
}

impl Default for ArabicStyle {
    fn default() -> Self {
        Self {
            script: QuranScript::Uthmani,
            font: ArabicFont::KfgqpcHafs,
            size: 33.0,
            line_height: 2.15,
        }
    }
}

impl ArabicStyle {
    pub fn of(script: QuranScript) -> Self {
        Self {
            script,
            ..Self::default()
        }
    }

    fn indopak(&self) -> bool {
        self.script == QuranScript::IndoPak
    }

    pub fn family(&self) -> &'static str {
        if self.indopak() {
            INDOPAK_FAMILY
        } else {
            self.font.family()
        }
    }

    pub fn drawn_size(&self) -> f32 {
        if self.indopak() {
            self.size * INDOPAK_SIZE_ADJUST
        } else {
            self.size
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Digits {
    Arabic,
    Urdu,
}

pub fn arabic_digits(n: u32) -> String {
    map_digits(n, '\u{0660}')
}

pub fn urdu_digits(n: u32) -> String {
    map_digits(n, '\u{06F0}')
}

fn map_digits(n: u32, zero: char) -> String {
    n.to_string()
        .chars()
        .map(|d| {
            d.to_digit(10)
                .and_then(|v| char::from_u32(zero as u32 + v))
                .unwrap_or(d)
        })
        .collect()
}

pub fn ornament_text(number: u32, digits: Digits) -> String {
    let numerals = match digits {
        Digits::Arabic => arabic_digits(number),
        Digits::Urdu => urdu_digits(number),
    };
    format!("\u{06DD}{numerals}")
}

pub fn ayah_text(
    segments: Vec<ArabicSegment>,
    number: Option<u32>,
    style: impl Fn() -> ArabicStyle + Copy + 'static,
) -> Text {
    let initial = untracked(style);
    let script = initial.script;
    let mut paragraph = text("")
        .writing_direction(WritingDirection::Rtl)
        .font_family(move || SharedString::from(style().family()))
        .font_weight(initial.font.weight())
        .text_size(move || px(style().drawn_size()))
        .line_height(move || LineHeight::Multiple(style().line_height))
        .text_color(tokens::quran_foreground);
    for segment in cluster_runs(segments) {
        paragraph = paragraph.child(run(segment));
    }
    if let Some(number) = number {
        paragraph = paragraph.child(ayah_ornament(number, script, style));
    }
    paragraph
}

pub fn plain_ayah(
    verse: impl Into<SharedString>,
    number: Option<u32>,
    style: impl Fn() -> ArabicStyle + Copy + 'static,
) -> Text {
    ayah_text(vec![ArabicSegment::plain(verse)], number, style)
}

fn is_combining_mark(c: char) -> bool {
    matches!(
        c,
        '\u{0300}'..='\u{036F}'
            | '\u{0610}'..='\u{061A}'
            | '\u{064B}'..='\u{065F}'
            | '\u{0670}'
            | '\u{06D6}'..='\u{06DC}'
            | '\u{06DF}'..='\u{06E4}'
            | '\u{06E7}'..='\u{06E8}'
            | '\u{06EA}'..='\u{06ED}'
            | '\u{08D3}'..='\u{08E1}'
            | '\u{08E3}'..='\u{08FF}'
            | '\u{FE20}'..='\u{FE2F}'
    )
}

pub fn cluster_runs(segments: Vec<ArabicSegment>) -> Vec<ArabicSegment> {
    let mut out: Vec<(String, Option<TajweedClass>)> = Vec::with_capacity(segments.len());
    for segment in segments {
        let mut text = segment.text.to_string();
        let lead = text
            .find(|c: char| !is_combining_mark(c))
            .unwrap_or(text.len());
        if lead > 0 && !out.is_empty() {
            if lead == text.len() && segment.class.is_some() {
                pull_cluster(&mut out, &mut text);
            } else if let Some((last, _)) = out.last_mut() {
                last.extend(text.drain(..lead));
            }
        }
        if !text.is_empty() {
            out.push((text, segment.class));
        }
    }
    out.into_iter()
        .map(|(text, class)| ArabicSegment {
            text: text.into(),
            class,
        })
        .collect()
}

fn pull_cluster(out: &mut Vec<(String, Option<TajweedClass>)>, text: &mut String) {
    while let Some((last, _)) = out.last_mut() {
        let base = last.rfind(|c: char| !is_combining_mark(c));
        let from = base.unwrap_or(0);
        text.insert_str(0, &last[from..]);
        last.truncate(from);
        if last.is_empty() {
            out.pop();
        }
        if base.is_some() {
            return;
        }
    }
}

fn run(segment: ArabicSegment) -> Text {
    let span = text(segment.text);
    match segment.class {
        Some(class) => span.text_color(move || tokens::tajweed(class)),
        None => span,
    }
}

pub fn ayah_ornament(
    number: u32,
    script: QuranScript,
    style: impl Fn() -> ArabicStyle + Copy + 'static,
) -> Text {
    if script == QuranScript::IndoPak {
        return text(ornament_text(number, Digits::Urdu))
            .font_family(INDOPAK_FAMILY)
            .font_weight(FontWeight::NORMAL)
            .text_size(move || px(style().drawn_size() * INDOPAK_ORNAMENT_SCALE));
    }
    text(ornament_text(number, Digits::Arabic))
        .font_family(ORNAMENT_FAMILY)
        .font_weight(FontWeight::NORMAL)
        .text_size(move || px(style().size * ORNAMENT_SCALE))
        .text_color(move || nsh_base::theme().primary)
}

#[cfg(test)]
mod tests {
    use super::*;
    use eq_core::quran::db::QuranDb;
    use eq_core::quran::view::tajweed::parse_tajweed_segments;

    fn segments_of(text: &str) -> Vec<ArabicSegment> {
        parse_tajweed_segments(text)
            .into_iter()
            .map(|s| ArabicSegment {
                text: s.text.into(),
                class: s.rule.and_then(|r| TajweedClass::from_letter(r.letter())),
            })
            .collect()
    }

    fn joined(segments: &[ArabicSegment]) -> String {
        segments.iter().map(|s| s.text.as_str()).collect()
    }

    #[test]
    fn leading_marks_join_the_letter_before() {
        let runs = cluster_runs(vec![
            ArabicSegment::plain("صِر"),
            ArabicSegment::rule("\u{064E}\u{0672}", TajweedClass::MaddaNormal),
            ArabicSegment::plain("\u{0651}طَ"),
        ]);
        assert_eq!(
            runs,
            vec![
                ArabicSegment::plain("صِر\u{064E}"),
                ArabicSegment::rule("\u{0672}\u{0651}", TajweedClass::MaddaNormal),
                ArabicSegment::plain("طَ"),
            ]
        );
        let runs = cluster_runs(vec![
            ArabicSegment::plain("بِسْ"),
            ArabicSegment::rule("\u{0650}", TajweedClass::MaddaNormal),
        ]);
        assert_eq!(
            runs,
            vec![
                ArabicSegment::plain("بِ"),
                ArabicSegment::rule("سْ\u{0650}", TajweedClass::MaddaNormal),
            ]
        );
    }

    #[test]
    fn tajweed_corpus_runs_keep_text_verbatim() {
        let root = std::env::var_os("EQ_QURAN_DB")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::PathBuf::from("/Users/hmziq/os/easyquran/db/quran"));
        let path = root.join("arabic/quran-tajweed.sqlite");
        if !path.is_file() {
            eprintln!(
                "NOTICE: {} absent; tajweed run guard skipped",
                path.display()
            );
            return;
        }
        let rows = QuranDb::open(&path).unwrap().all().unwrap();
        assert_eq!(rows.len(), 6236);
        for row in &rows {
            let parsed = segments_of(&row.text);
            let runs = cluster_runs(parsed.clone());
            assert_eq!(joined(&runs), joined(&parsed), "{}", row.key);
            for run in runs.iter().skip(1) {
                assert!(!run.text.is_empty(), "{} empty run", row.key);
                let first = run.text.chars().next().unwrap_or(' ');
                assert!(
                    !is_combining_mark(first),
                    "{} run starts with a mark",
                    row.key
                );
            }
        }
    }
}
