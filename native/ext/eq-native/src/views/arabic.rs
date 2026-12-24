use nsh_base::theme;
use nsh_core::LineHeight;
use nsh_core::element::WritingDirection;
use nsh_core::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TajweedClass {
    HamzatWasl,
    Silent,
    LamShamsiyyah,
    MaddaNormal,
    MaddaPermissible,
    MaddaNecessary,
    MaddaObligatory,
    Qalqalah,
    IkhfaShafawi,
    Ikhfa,
    IdghamShafawi,
    Iqlab,
    IdghamGhunnah,
    IdghamNoGhunnah,
    IdghamMutajanisayn,
    IdghamMutaqaribayn,
    Ghunnah,
}

impl TajweedClass {
    pub fn from_letter(letter: char) -> Option<TajweedClass> {
        Some(match letter {
            'h' => TajweedClass::HamzatWasl,
            's' => TajweedClass::Silent,
            'l' => TajweedClass::LamShamsiyyah,
            'n' => TajweedClass::MaddaNormal,
            'p' => TajweedClass::MaddaPermissible,
            'm' => TajweedClass::MaddaNecessary,
            'o' => TajweedClass::MaddaObligatory,
            'q' => TajweedClass::Qalqalah,
            'c' => TajweedClass::IkhfaShafawi,
            'f' => TajweedClass::Ikhfa,
            'w' => TajweedClass::IdghamShafawi,
            'i' => TajweedClass::Iqlab,
            'a' => TajweedClass::IdghamGhunnah,
            'u' => TajweedClass::IdghamNoGhunnah,
            'd' => TajweedClass::IdghamMutajanisayn,
            'b' => TajweedClass::IdghamMutaqaribayn,
            'g' => TajweedClass::Ghunnah,
            _ => return None,
        })
    }

    fn token(self) -> &'static str {
        match self {
            TajweedClass::HamzatWasl => "tajweed-h",
            TajweedClass::Silent => "tajweed-s",
            TajweedClass::LamShamsiyyah => "tajweed-l",
            TajweedClass::MaddaNormal => "tajweed-n",
            TajweedClass::MaddaPermissible => "tajweed-p",
            TajweedClass::MaddaNecessary => "tajweed-m",
            TajweedClass::MaddaObligatory => "tajweed-o",
            TajweedClass::Qalqalah => "tajweed-q",
            TajweedClass::IkhfaShafawi => "tajweed-c",
            TajweedClass::Ikhfa => "tajweed-f",
            TajweedClass::IdghamShafawi => "tajweed-w",
            TajweedClass::Iqlab => "tajweed-i",
            TajweedClass::IdghamGhunnah => "tajweed-a",
            TajweedClass::IdghamNoGhunnah => "tajweed-u",
            TajweedClass::IdghamMutajanisayn => "tajweed-d",
            TajweedClass::IdghamMutaqaribayn => "tajweed-b",
            TajweedClass::Ghunnah => "tajweed-g",
        }
    }
}

mod tokens {
    use super::{TajweedClass, theme};
    use nsh_core::prelude::AdaptiveColor;

    pub fn quran_foreground() -> AdaptiveColor {
        theme()
            .color("quran-foreground")
            .unwrap_or(theme().foreground)
    }

    pub fn tajweed(class: TajweedClass) -> AdaptiveColor {
        theme()
            .color(class.token())
            .unwrap_or_else(quran_foreground)
    }
}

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

    fn file(self) -> Option<&'static str> {
        match self {
            ArabicFont::KfgqpcHafs => Some("uthmanic-hafs-v22.ttf"),
            ArabicFont::KfgqpcTahaV1 => Some("uthman-taha-naskh-v1.ttf"),
            ArabicFont::KfgqpcTahaV1Bold => Some("uthman-taha-naskh-v1-bold.ttf"),
            ArabicFont::DigitalKhattIndopak => Some("digitalkhatt-indopak.otf"),
            ArabicFont::Amiri | ArabicFont::ScheherazadeNew | ArabicFont::NotoNaskhArabic => None,
        }
    }

    pub fn shipped(self) -> bool {
        let Some(file) = self.file() else {
            return false;
        };
        assets!()
            .iter()
            .any(|asset| asset.uri.rsplit('/').next() == Some(file))
    }

    pub fn usable(id: &str) -> ArabicFont {
        ArabicFont::from_id(id)
            .filter(|font| font.shipped())
            .unwrap_or_default()
    }
}

pub const HAFS_FAMILY: &str = "kfgqpc_hafs_uthmanic_script";
pub const TAHA_FAMILY: &str = "KFGQPC Uthman Taha Naskh";
pub const INDOPAK_FAMILY: &str = "IndoPak Reader Compat";
pub const ORNAMENT_FAMILY: &str = "Ayah Ornament";
pub const DIGITALKHATT_INDOPAK_FAMILY: &str = "DigitalKhatt IndoPak";
pub const NASTALIQ_URDU_FAMILY: &str = "Noto Nastaliq Urdu";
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
    format!("\u{00A0}\u{06DD}{numerals}")
}

#[derive(Clone, Debug, PartialEq)]
pub enum AyahPiece {
    Run(ArabicSegment),
    Ornament(SharedString),
}

pub const ORNAMENT_CLASS: &str = "ornament";

pub fn ayah_text(
    segments: Vec<ArabicSegment>,
    number: Option<u32>,
    style: impl Fn() -> ArabicStyle + Copy + 'static,
) -> Text {
    ayah_pieces(
        segments.into_iter().map(AyahPiece::Run).collect(),
        number,
        style,
    )
}

pub fn ayah_pieces(
    pieces: Vec<AyahPiece>,
    number: Option<u32>,
    style: impl Fn() -> ArabicStyle + Copy + 'static,
) -> Text {
    let initial = untracked(style);
    let script = initial.script;
    let mut paragraph = text("")
        .w_full()
        .text_right()
        .writing_direction(WritingDirection::Rtl)
        .font_family(move || SharedString::from(style().family()))
        .font_weight(initial.font.weight())
        .text_size(move || px(style().drawn_size()))
        .line_height(move || LineHeight::Multiple(style().line_height))
        .text_color(tokens::quran_foreground);
    let mut pending = Vec::new();
    for piece in pieces {
        match piece {
            AyahPiece::Run(segment) => pending.push(segment),
            AyahPiece::Ornament(mark) => {
                paragraph = with_runs(paragraph, std::mem::take(&mut pending));
                paragraph = paragraph.child(ornament_span(mark, script, style));
            }
        }
    }
    paragraph = with_runs(paragraph, pending);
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

fn with_runs(mut paragraph: Text, segments: Vec<ArabicSegment>) -> Text {
    for segment in cluster_runs(segments) {
        paragraph = paragraph.child(run(segment));
    }
    paragraph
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
    ornament_span(
        ornament_text(number, digits_for(script)).into(),
        script,
        style,
    )
}

fn ornament_mark(raw: &str, script: QuranScript) -> SharedString {
    let Ok(number) = raw.trim().parse::<u32>() else {
        return SharedString::from(raw.to_string());
    };
    ornament_text(number, digits_for(script)).into()
}

fn digits_for(script: QuranScript) -> Digits {
    if script == QuranScript::IndoPak {
        return Digits::Urdu;
    }
    Digits::Arabic
}

fn ornament_span(
    mark: SharedString,
    script: QuranScript,
    style: impl Fn() -> ArabicStyle + Copy + 'static,
) -> Text {
    if script == QuranScript::IndoPak {
        return text(mark)
            .font_family(INDOPAK_FAMILY)
            .font_weight(FontWeight::NORMAL)
            .text_size(move || px(style().drawn_size() * INDOPAK_ORNAMENT_SCALE));
    }
    text(mark)
        .font_family(ORNAMENT_FAMILY)
        .font_weight(FontWeight::NORMAL)
        .text_size(move || px(style().size * ORNAMENT_SCALE))
        .text_color(move || nsh_base::theme().primary)
}

#[derive(Debug, Clone, PartialEq, Props)]
pub struct ArabicAyahProps {
    pub segments: Prop<Vec<String>>,
    #[prop(default)]
    pub classes: Prop<Vec<String>>,
    pub number: Prop<Option<f64>>,
    #[prop(default)]
    pub script: Prop<SharedString>,
    #[prop(default)]
    pub font: Prop<SharedString>,
    #[prop(default = 33.0)]
    pub size: Prop<f32>,
    #[prop(default = 2.15)]
    pub line_height: Prop<f32>,
}

fn class_of(letter: Option<&String>) -> Option<TajweedClass> {
    let mut chars = letter?.chars();
    let first = chars.next()?;
    if chars.next().is_some() {
        return None;
    }
    TajweedClass::from_letter(first)
}

#[component]
pub fn ArabicAyah(props: ArabicAyahProps) -> impl IntoElement {
    dynamic(move || {
        let classes = props.classes.get();
        let script = QuranScript::from_source_id(&props.script.get()).unwrap_or_default();
        let pieces = props
            .segments
            .get()
            .into_iter()
            .enumerate()
            .map(|(at, text)| {
                if classes.get(at).map(String::as_str) == Some(ORNAMENT_CLASS) {
                    return AyahPiece::Ornament(ornament_mark(&text, script));
                }
                AyahPiece::Run(ArabicSegment {
                    text: text.into(),
                    class: class_of(classes.get(at)),
                })
            })
            .collect();
        let style = ArabicStyle {
            script,
            font: ArabicFont::usable(&props.font.get()),
            size: props.size.get(),
            line_height: props.line_height.get(),
        };
        let number = props.number.get().filter(|n| *n >= 1.0).map(|n| n as u32);
        ayah_pieces(pieces, number, move || style)
    })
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
    fn declared_font_files_are_bundled() {
        assert!(ArabicFont::default().shipped());
        for font in ArabicFont::ALL {
            assert_eq!(font.shipped(), font.file().is_some(), "{}", font.id());
        }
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
