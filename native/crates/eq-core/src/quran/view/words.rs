use crate::quran::types::ArabicSource;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WordDirection {
    Ltr,
    Rtl,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WordEntry {
    pub meaning: String,
    pub transliteration: String,
}

#[derive(Debug, Clone, Copy)]
pub struct WordSource {
    pub id: &'static str,
    pub meaning_language: &'static str,
    pub meaning_direction: WordDirection,
    pub licence: &'static str,
    pub attribution: &'static str,
    pub resolve_word: Option<fn(&str) -> Option<WordEntry>>,
}

impl WordSource {
    pub fn entry_for(&self, arabic_word: &str) -> Option<WordEntry> {
        self.resolve_word.and_then(|resolve| resolve(arabic_word))
    }
}

fn resolve_transliteration(arabic_word: &str) -> Option<WordEntry> {
    let transliteration = transliterate(arabic_word);
    (!transliteration.is_empty()).then(|| WordEntry {
        meaning: String::new(),
        transliteration,
    })
}

pub const TRANSLITERATION_SOURCE: WordSource = WordSource {
    id: "eq.translit.en",
    meaning_language: "en",
    meaning_direction: WordDirection::Ltr,
    licence: "CC0-1.0",
    attribution: "EasyQuran deterministic Arabic transliteration",
    resolve_word: Some(resolve_transliteration),
};

pub const WORD_SOURCES: &[WordSource] = &[TRANSLITERATION_SOURCE];

pub fn validate_word_sources(sources: &[WordSource]) -> Result<(), String> {
    let mut seen: Vec<&str> = Vec::new();
    for source in sources {
        if source.id.trim().is_empty() {
            return Err("[words] source with empty id".to_owned());
        }
        if seen.contains(&source.id) {
            return Err(format!("[words] duplicate source id: {}", source.id));
        }
        seen.push(source.id);
        if source.licence.trim().is_empty() {
            return Err(format!("[words] {}: no licence", source.id));
        }
        if source.attribution.trim().is_empty() {
            return Err(format!("[words] {}: no attribution", source.id));
        }
        if source.meaning_language.trim().is_empty() {
            return Err(format!("[words] {}: no language", source.id));
        }
    }
    Ok(())
}

pub fn word_source_for(script: ArabicSource, sources: &[WordSource]) -> Option<&WordSource> {
    match script {
        ArabicSource::Uthmani | ArabicSource::AnnotatedUthmani | ArabicSource::SimpleClean => {
            sources.first()
        }
        ArabicSource::IndoPak | ArabicSource::Tajweed => None,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WordSlice<'a> {
    pub text: &'a str,
    pub word: Option<u32>,
    pub start: usize,
    pub end: usize,
}

pub fn slice_words(text: &str) -> Vec<WordSlice<'_>> {
    let mut out = Vec::new();
    let mut word = 0;
    let mut start = 0;
    let mut space: Option<bool> = None;
    for (i, c) in text.char_indices() {
        let is_space = c.is_whitespace();
        if space.is_some_and(|s| s != is_space) {
            out.push(slice(text, start, i, space == Some(true), &mut word));
            start = i;
        }
        space = Some(is_space);
    }
    if start < text.len() {
        out.push(slice(
            text,
            start,
            text.len(),
            space == Some(true),
            &mut word,
        ));
    }
    out
}

fn slice<'a>(
    text: &'a str,
    start: usize,
    end: usize,
    is_space: bool,
    word: &mut u32,
) -> WordSlice<'a> {
    if !is_space {
        *word += 1;
    }
    WordSlice {
        text: &text[start..end],
        word: (!is_space).then_some(*word),
        start,
        end,
    }
}

const ALIF: char = '\u{0627}';
const WASLA: char = '\u{0671}';
const ALIF_MADDA: char = '\u{0622}';
const HAMZA: char = '\u{0621}';
const ALIF_HAMZA_ABOVE: char = '\u{0623}';
const ALIF_HAMZA_BELOW: char = '\u{0625}';
const WAW_HAMZA: char = '\u{0624}';
const YA_HAMZA: char = '\u{0626}';
const TA_MARBUTA: char = '\u{0629}';
const ALIF_MAQSURA: char = '\u{0649}';
const TATWEEL: char = '\u{0640}';
const SMALL_WAW: char = '\u{06E5}';
const SMALL_YA: char = '\u{06E6}';
const LAM: char = '\u{0644}';
const HA: char = '\u{0647}';
const WAW: char = '\u{0648}';
const YA: char = '\u{064A}';
const FARSI_YA: char = '\u{06CC}';

const FATHA: char = '\u{064E}';
const KASRA: char = '\u{0650}';
const DAMMA: char = '\u{064F}';
const FATHATAN: char = '\u{064B}';
const DAMMATAN: char = '\u{064C}';
const KASRATAN: char = '\u{064D}';
const OPEN_FATHATAN: char = '\u{08F0}';
const OPEN_DAMMATAN: char = '\u{08F1}';
const OPEN_KASRATAN: char = '\u{08F2}';
const SHADDA: char = '\u{0651}';
const SUKUN: char = '\u{0652}';
const SMALL_HIGH_SUKUN: char = '\u{06E1}';
const DAGGER_ALIF: char = '\u{0670}';
const MADDA: char = '\u{0653}';
const HAMZA_ABOVE: char = '\u{0654}';
const HAMZA_BELOW: char = '\u{0655}';
const SMALL_HIGH_YA: char = '\u{06E7}';
const ROUNDED_ZERO: char = '\u{06DF}';
const RECTANGULAR_ZERO: char = '\u{06E0}';

const VOWEL_MARKS: &[(char, &str)] = &[
    (FATHA, "a"),
    (KASRA, "i"),
    (DAMMA, "u"),
    (FATHATAN, "an"),
    (DAMMATAN, "un"),
    (KASRATAN, "in"),
    (OPEN_FATHATAN, "an"),
    (OPEN_DAMMATAN, "un"),
    (OPEN_KASRATAN, "in"),
];

fn latin(c: char) -> Option<&'static str> {
    Some(match c {
        '\u{0628}' => "b",
        '\u{062A}' => "t",
        '\u{062B}' => "th",
        '\u{062C}' => "j",
        '\u{062D}' => "ḥ",
        '\u{062E}' => "kh",
        '\u{062F}' => "d",
        '\u{0630}' => "dh",
        '\u{0631}' => "r",
        '\u{0632}' => "z",
        '\u{0633}' => "s",
        '\u{0634}' => "sh",
        '\u{0635}' => "ṣ",
        '\u{0636}' => "ḍ",
        '\u{0637}' => "ṭ",
        '\u{0638}' => "ẓ",
        '\u{0639}' => "ʿ",
        '\u{063A}' => "gh",
        '\u{0641}' => "f",
        '\u{0642}' => "q",
        '\u{0643}' | '\u{06A9}' => "k",
        '\u{0644}' => "l",
        '\u{0645}' => "m",
        '\u{0646}' => "n",
        '\u{0647}' | '\u{06BE}' => "h",
        '\u{0648}' => "w",
        '\u{064A}' | '\u{06CC}' => "y",
        _ => return None,
    })
}

fn is_sun(c: char) -> bool {
    matches!(
        c,
        '\u{062A}'
            | '\u{062B}'
            | '\u{062F}'
            | '\u{0630}'
            | '\u{0631}'
            | '\u{0632}'
            | '\u{0633}'
            | '\u{0634}'
            | '\u{0635}'
            | '\u{0636}'
            | '\u{0637}'
            | '\u{0638}'
            | '\u{0644}'
            | '\u{0646}'
    )
}

fn hamza_default_vowel(c: char) -> Option<&'static str> {
    Some(match c {
        HAMZA => "",
        ALIF_HAMZA_ABOVE => "a",
        ALIF_HAMZA_BELOW | YA_HAMZA => "i",
        WAW_HAMZA => "u",
        _ => return None,
    })
}

fn long_of(short: char) -> Option<char> {
    match short {
        'a' => Some('ā'),
        'i' => Some('ī'),
        'u' => Some('ū'),
        _ => None,
    }
}

fn is_mark(c: char) -> bool {
    matches!(
        u32::from(c),
        0x064B..=0x065F
            | 0x0670
            | 0x06D6..=0x06DC
            | 0x06DF..=0x06E4
            | 0x06E7..=0x06E8
            | 0x06EA..=0x06ED
            | 0x08D3..=0x08FF
    )
}

fn is_base(c: char) -> bool {
    latin(c).is_some()
        || hamza_default_vowel(c).is_some()
        || matches!(
            c,
            ALIF | WASLA | ALIF_MADDA | TA_MARBUTA | ALIF_MAQSURA | TATWEEL | SMALL_WAW | SMALL_YA
        )
}

struct Unit {
    base: char,
    marks: Vec<char>,
}

impl Unit {
    fn has(&self, mark: char) -> bool {
        self.marks.contains(&mark)
    }

    fn vowel(&self) -> &'static str {
        if self.has(DAGGER_ALIF) {
            return "ā";
        }
        VOWEL_MARKS
            .iter()
            .find(|(mark, _)| self.has(*mark))
            .map_or("", |(_, vowel)| vowel)
    }

    fn is_quiet(&self) -> bool {
        self.has(SUKUN) || self.has(SMALL_HIGH_SUKUN)
    }

    fn is_bare(&self) -> bool {
        self.vowel().is_empty() && !self.has(SHADDA) && !self.is_quiet()
    }
}

fn units_of(word: &str) -> Vec<Unit> {
    let mut units: Vec<Unit> = Vec::new();
    let mut open = false;
    for c in word.chars() {
        if is_mark(c) {
            if open && let Some(last) = units.last_mut() {
                last.marks.push(c);
            }
            continue;
        }
        open = is_base(c);
        if open {
            units.push(Unit {
                base: c,
                marks: Vec::new(),
            });
        }
    }
    units
}

fn is_allah_from(units: &[Unit], at: usize) -> bool {
    units.len() == at + 3
        && units[at].base == LAM
        && units[at + 1].base == LAM
        && units[at + 2].base == HA
}

#[derive(Default)]
struct Writer {
    out: String,
    cap_next: bool,
}

impl Writer {
    fn push(&mut self, s: &str) {
        if s.is_empty() {
            return;
        }
        if !self.cap_next {
            self.out.push_str(s);
            return;
        }
        let mut done = false;
        for c in s.chars() {
            if !done && c != 'ʿ' && c != 'ʾ' {
                self.out.extend(c.to_uppercase());
                done = true;
            } else {
                self.out.push(c);
            }
        }
        if done {
            self.cap_next = false;
        }
    }

    fn lengthen(&mut self, short: char) -> bool {
        let Some(long) = long_of(short) else {
            return false;
        };
        let Some(last) = self.out.chars().last() else {
            return false;
        };
        let upper = last == short.to_ascii_uppercase();
        if last != short && !upper {
            return false;
        }
        self.out.pop();
        if upper {
            self.out.extend(long.to_uppercase());
        } else {
            self.out.push(long);
        }
        true
    }

    fn extend(&mut self, short: char) {
        if !self.lengthen(short)
            && let Some(long) = long_of(short)
        {
            self.push(&long.to_string());
        }
    }
}

fn article_start(units: &[Unit], w: &mut Writer) -> usize {
    let (Some(first), Some(lam), Some(next)) = (units.first(), units.get(1), units.get(2)) else {
        return 0;
    };
    if first.base != ALIF && first.base != WASLA {
        return 0;
    }
    if !first.vowel().is_empty() || lam.base != LAM {
        return 0;
    }
    if lam.has(SHADDA) {
        w.push("a");
        return 1;
    }
    if !lam.vowel().is_empty() {
        return 0;
    }
    if is_allah_from(units, 1) {
        w.push("A");
        return 1;
    }
    if is_sun(next.base) && !lam.is_quiet() {
        w.push(&format!("a{}-", latin(next.base).unwrap_or("")));
        w.cap_next = true;
        return 2;
    }
    w.push("al-");
    w.cap_next = true;
    2
}

fn hamza_base(unit: &Unit) -> char {
    if unit.base != ALIF {
        return unit.base;
    }
    if unit.has(HAMZA_ABOVE) {
        return ALIF_HAMZA_ABOVE;
    }
    if unit.has(HAMZA_BELOW) {
        return ALIF_HAMZA_BELOW;
    }
    unit.base
}

fn emit_alif(unit: &Unit, w: &mut Writer) {
    if unit.base == ALIF_MADDA || unit.has(MADDA) {
        if w.lengthen('a') {
            return;
        }
        let s = if w.out.is_empty() { "ā" } else { "ʾā" };
        w.push(s);
        return;
    }
    let vowel = unit.vowel();
    if !vowel.is_empty() {
        w.push(vowel);
        return;
    }
    if w.out.is_empty() {
        w.push("a");
        return;
    }
    w.lengthen('a');
}

fn emit_hamza(base: char, unit: &Unit, w: &mut Writer) {
    let mut vowel = unit.vowel();
    if vowel.is_empty() && !unit.is_quiet() {
        vowel = hamza_default_vowel(base).unwrap_or("");
    }
    if w.out.is_empty() {
        w.push(vowel);
    } else {
        w.push(&format!("ʾ{vowel}"));
    }
}

fn emit_consonant(latin: &str, unit: &Unit, single: bool, w: &mut Writer) {
    let doubled = unit.has(SHADDA) && !single;
    let mut s = String::from(latin);
    if doubled {
        s.push_str(latin);
    }
    s.push_str(unit.vowel());
    w.push(&s);
}

fn emit_glide(unit: &Unit, short: char, consonant: &str, w: &mut Writer) {
    if unit.is_bare() && w.lengthen(short) {
        return;
    }
    emit_consonant(consonant, unit, false, w);
}

fn emit_maqsura(unit: &Unit, w: &mut Writer) {
    let vowel = unit.vowel();
    if !vowel.is_empty() && vowel != "ā" {
        w.push(&format!("y{vowel}"));
        return;
    }
    if w.lengthen('a') || w.lengthen('i') {
        return;
    }
    w.push("ā");
}

fn emit_lam(units: &[Unit], at: usize, single: bool, w: &mut Writer) {
    let unit = &units[at];
    let next = units.get(at + 1);
    if !w.out.is_empty() && unit.is_bare() && next.is_some_and(|n| n.has(SHADDA)) {
        return;
    }
    let after_lam = at > 0 && units[at - 1].base == LAM;
    let allah_tail = after_lam && next.is_some_and(|n| n.base == HA) && at + 2 == units.len();
    let vowel = unit.vowel();
    if allah_tail && (vowel == "a" || vowel.is_empty()) {
        let doubled = unit.has(SHADDA) && !single;
        w.push(if doubled { "llā" } else { "lā" });
        return;
    }
    emit_consonant("l", unit, single, w);
}

fn emit_unit(units: &[Unit], at: usize, single: bool, w: &mut Writer) {
    let unit = &units[at];
    if unit.has(ROUNDED_ZERO) || unit.has(RECTANGULAR_ZERO) {
        return;
    }
    let base = hamza_base(unit);
    match base {
        ALIF | ALIF_MADDA => emit_alif(unit, w),
        WASLA => {
            if w.out.is_empty() {
                w.push("i");
            }
        }
        TATWEEL => {
            if unit.has(DAGGER_ALIF) {
                w.extend('a');
            }
            if unit.has(SMALL_HIGH_YA) {
                w.extend('i');
            }
        }
        SMALL_WAW => w.extend('u'),
        SMALL_YA => w.extend('i'),
        TA_MARBUTA => {
            let vowel = unit.vowel();
            if vowel.is_empty() {
                w.push("h");
            } else {
                w.push(&format!("t{vowel}"));
            }
        }
        ALIF_MAQSURA => emit_maqsura(unit, w),
        WAW => emit_glide(unit, 'u', "w", w),
        YA | FARSI_YA => emit_glide(unit, 'i', "y", w),
        LAM => emit_lam(units, at, single, w),
        _ if hamza_default_vowel(base).is_some() => emit_hamza(base, unit, w),
        _ => {
            emit_consonant(latin(base).unwrap_or(""), unit, single, w);
            if unit.has(SMALL_HIGH_YA) {
                w.extend('i');
            }
        }
    }
}

pub fn transliterate(word: &str) -> String {
    let units = units_of(word);
    let mut w = Writer::default();
    let start = article_start(&units, &mut w);
    for at in start..units.len() {
        emit_unit(&units, at, at == 2 && start == 2, &mut w);
    }
    w.out
}

#[cfg(test)]
mod tests {
    use super::*;

    const FATIHAH_1_1: &str = "بِسْمِ ٱللَّهِ ٱلرَّحْمَٰنِ ٱلرَّحِيمِ";

    const CASES: &[(&str, &str)] = &[
        ("ٱلْحَمْدُ", "al-Ḥamdu"),
        ("لِلَّهِ", "lillāhi"),
        ("رَبِّ", "rabbi"),
        ("ٱلْعَٰلَمِينَ", "al-ʿĀlamīna"),
        ("مَٰلِكِ", "māliki"),
        ("يَوْمِ", "yawmi"),
        ("ٱلدِّينِ", "ad-Dīni"),
        ("إِيَّاكَ", "iyyāka"),
        ("نَسْتَعِينُ", "nastaʿīnu"),
        ("ٱهْدِنَا", "ihdinā"),
        ("ٱلصِّرَٰطَ", "aṣ-Ṣirāṭa"),
        ("ٱلَّذِينَ", "alladhīna"),
        ("أَنْعَمْتَ", "anʿamta"),
        ("عَلَيْهِمْ", "ʿalayhim"),
        ("ٱلضَّآلِّينَ", "aḍ-Ḍāllīna"),
        ("قَالُوا۟", "qālū"),
        ("إِنَّهُۥ", "innahū"),
        ("عَلَىٰ", "ʿalā"),
        ("بِٱللَّهِ", "billāhi"),
        ("رَحْمَةً", "raḥmatan"),
        ("ٱلسَّمَآءِ", "as-Samāʾi"),
        ("الله", "Allāh"),
        ("۞", ""),
    ];

    #[test]
    fn words_fatihah_1_1_reads_word_by_word() {
        let words: Vec<String> = slice_words(FATIHAH_1_1)
            .iter()
            .filter(|s| s.word.is_some())
            .map(|s| transliterate(s.text))
            .collect();
        assert_eq!(words, ["bismi", "Allāhi", "ar-Raḥmāni", "ar-Raḥīmi"]);
    }

    #[test]
    fn words_transliteration_cases_match_web() {
        for (arabic, latin) in CASES {
            assert_eq!(transliterate(arabic), *latin, "{arabic}");
        }
    }

    #[test]
    fn words_slices_join_back_verbatim() {
        let text = "بِسْمِ  ٱللَّهِ\u{a0}ٱلرَّحْمَٰنِ ";
        let slices = slice_words(text);
        assert_eq!(slices.iter().map(|s| s.text).collect::<String>(), text);
        assert_eq!(slices.iter().filter_map(|s| s.word).max(), Some(3));
        for s in &slices {
            assert_eq!(&text[s.start..s.end], s.text);
        }
        assert_eq!(
            slice_words(FATIHAH_1_1)
                .iter()
                .map(|s| s.text)
                .collect::<String>(),
            FATIHAH_1_1
        );
    }

    #[test]
    fn words_sources_validate_and_resolve() {
        assert!(validate_word_sources(WORD_SOURCES).is_ok());
        assert_eq!(
            word_source_for(ArabicSource::Uthmani, WORD_SOURCES).map(|s| s.id),
            Some("eq.translit.en")
        );
        assert!(word_source_for(ArabicSource::Tajweed, WORD_SOURCES).is_none());
        assert!(word_source_for(ArabicSource::IndoPak, WORD_SOURCES).is_none());
        assert_eq!(
            TRANSLITERATION_SOURCE.entry_for("بِسْمِ"),
            Some(WordEntry {
                meaning: String::new(),
                transliteration: "bismi".to_owned(),
            })
        );
        assert_eq!(TRANSLITERATION_SOURCE.entry_for("۞"), None);
        let blank = WordSource {
            licence: " ",
            ..TRANSLITERATION_SOURCE
        };
        assert!(validate_word_sources(&[blank]).is_err());
        assert!(validate_word_sources(&[TRANSLITERATION_SOURCE, TRANSLITERATION_SOURCE]).is_err());
    }
}
