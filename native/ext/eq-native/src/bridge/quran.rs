use std::{
    cell::RefCell,
    collections::HashMap,
    path::PathBuf,
    rc::Rc,
    sync::{Arc, Mutex, OnceLock},
};

use eq_core::{
    net::Transport,
    quran::{
        catalogue::{
            self, ARABIC_PROFILES, BUNDLED_IDS, BUNDLED_TRANSLATION, DEFAULT_READER_SOURCE,
            TranslationEntry,
        },
        meta::{QuranMeta, RangeEntry, RangeKind, Surah, SurahSort, meta},
        online::{ApiAvailability, QuranApi, api_serves},
        read::{DataEnvironment, OpenSources, enabled_scripts, scope_range},
        store::{ArtifactBase, ArtifactState, ArtifactStore},
        types::{ArabicSource, RangeText, SourceRef, to_arabic_digits, verse_key},
        view::{
            RangeGroup, group_range,
            tajweed::{parse_tajweed_segments, strip_tajweed_markup},
            text_marks::{TAFSIR_TRANSLATION_IDS, is_tafsir_translation},
            words::{WORD_SOURCES, slice_words, transliterate, word_source_for},
        },
    },
    search::{ArabicCorpus, SearchPage, TranslationCorpus},
};
use nsh_core::{JsonValue, prelude::*};
use serde_json::json;

use super::{
    common::{BridgeTransport, err, json, now_ms, off_thread, read_asset},
    routes::ScopeKind,
};
use crate::views::arabic::ArabicFont;

const REGION_LANGUAGES_TS: &str =
    include_str!("../../../../../web/src/lib/components/translation/region-languages.ts");
const REGION_TIMEZONES_TS: &str =
    include_str!("../../../../../web/src/lib/components/translation/region-timezones.ts");
const SEARCH_MATCH_SOURCE: ArabicSource = ArabicSource::SimpleClean;

static STORE: OnceLock<Arc<ArtifactStore>> = OnceLock::new();
static SOURCES: OnceLock<Arc<OpenSources>> = OnceLock::new();
static ARABIC_CORPORA: OnceLock<Mutex<HashMap<String, Arc<ArabicCorpus>>>> = OnceLock::new();
static TRANSLATION_CORPORA: OnceLock<Mutex<HashMap<String, Arc<TranslationCorpus>>>> =
    OnceLock::new();

thread_local! {
    static AVAILABILITY: Rc<RefCell<ApiAvailability>> = Rc::new(RefCell::new(ApiAvailability::default()));
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PropEnum)]
pub enum DivisionKind {
    #[default]
    Page,
    Juz,
    Hizb,
    HizbQuarter,
    Ruku,
    Manzil,
}

#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct DownloadProgress {
    pub id: String,
    pub loaded: f64,
    pub total: f64,
}

fn quran_root() -> PathBuf {
    nsh_core::data_dir()
        .map(|d| d.join("quran"))
        .unwrap_or_else(|| std::env::temp_dir().join("easyquran").join("quran"))
}

fn dev_base() -> Option<PathBuf> {
    if !cfg!(debug_assertions) {
        return None;
    }
    let dir = PathBuf::from(std::env::var_os("EQ_QURAN_DIR")?);
    dir.join("arabic").is_dir().then_some(dir)
}

fn store() -> Arc<ArtifactStore> {
    STORE
        .get_or_init(|| {
            let base = dev_base().map_or_else(ArtifactBase::default, ArtifactBase::Directory);
            Arc::new(ArtifactStore::new(quran_root(), base))
        })
        .clone()
}

fn sources() -> Arc<OpenSources> {
    SOURCES.get_or_init(|| Arc::new(OpenSources::new())).clone()
}

fn arabic_corpora() -> &'static Mutex<HashMap<String, Arc<ArabicCorpus>>> {
    ARABIC_CORPORA.get_or_init(|| Mutex::new(HashMap::new()))
}

fn translation_corpora() -> &'static Mutex<HashMap<String, Arc<TranslationCorpus>>> {
    TRANSLATION_CORPORA.get_or_init(|| Mutex::new(HashMap::new()))
}

fn entry_json(t: &TranslationEntry) -> JsonValue {
    let flag = catalogue::flag_for(&t.language_code);
    json!({
        "id": t.id,
        "language": t.language,
        "languageCode": t.language_code,
        "direction": t.direction,
        "name": t.name,
        "translator": t.translator,
        "filePath": t.file_path,
        "sizeBytes": t.size_bytes,
        "isTafsir": t.is_tafsir(),
        "bundled": catalogue::is_bundled(&t.id),
        "nativeName": catalogue::native_name_for(&t.language_code),
        "flag": flag.flag,
        "country": flag.country,
        "provenanceRank": catalogue::translation_provenance_rank(&t.id),
        "authorKey": catalogue::translation_author_key(t),
    })
}

fn surah_json(s: &Surah) -> JsonValue {
    json!({
        "num": s.num,
        "slug": s.slug,
        "name": s.name,
        "arabic": s.arabic,
        "arabicPlain": s.arabic_plain,
        "transliteration": s.transliteration,
        "meaning": s.meaning,
        "place": s.place,
        "ayahCount": s.ayah_count,
        "revelationOrder": s.revelation_order,
        "rukus": s.rukus,
        "bismillah": s.bismillah,
        "startGlobal": s.start_global,
        "endGlobal": s.end_global(),
    })
}

fn range_json(r: &RangeEntry) -> JsonValue {
    json!({
        "index": r.index,
        "startGlobal": r.start_global,
        "endGlobal": r.end_global,
        "first": { "surah": r.first.0, "ayah": r.first.1 },
        "last": { "surah": r.last.0, "ayah": r.last.1 },
    })
}

fn ranges_of(m: &QuranMeta, kind: DivisionKind) -> Vec<RangeEntry> {
    match kind {
        DivisionKind::Page => m.ranges(RangeKind::Page),
        DivisionKind::Juz => m.ranges(RangeKind::Juz),
        DivisionKind::HizbQuarter => m.ranges(RangeKind::HizbQuarter),
        DivisionKind::Ruku => m.ranges(RangeKind::Ruku),
        DivisionKind::Manzil => m.ranges(RangeKind::Manzil),
        DivisionKind::Hizb => (1..=eq_core::quran::meta::HIZB_COUNT)
            .filter_map(|h| m.hizb_range(h))
            .collect(),
    }
}

fn group_json(g: &RangeGroup) -> JsonValue {
    json!({
        "surah": g.surah,
        "opener": g.opener,
        "normalization": json(&g.normalization),
        "verses": g.verses.iter().map(|v| json!({
            "key": v.key,
            "surah": v.surah,
            "ayah": v.ayah,
            "globalIndex": v.global_index,
            "raw": v.raw,
            "body": v.body,
            "script": v.script,
            "sajda": v.sajda,
        })).collect::<Vec<_>>(),
    })
}

fn page_json(page: &SearchPage) -> JsonValue {
    json!({
        "total": page.total,
        "limit": page.limit,
        "offset": page.offset,
        "results": page.results.iter().map(|h| json!({
            "key": h.key(),
            "kind": format!("{:?}", h.kind).to_lowercase(),
            "surah": h.surah,
            "ayah": h.ayah,
            "globalIndex": h.global_index,
            "text": h.text,
            "highlights": h.highlights.iter().map(|x| json!({ "start": x.start, "end": x.end })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
    })
}

fn scope_of(kind: ScopeKind, number: u16) -> Option<eq_core::routes::ReaderScope> {
    use eq_core::routes::ReaderScope;
    match kind {
        ScopeKind::Surah => Some(ReaderScope::Surah(number)),
        ScopeKind::Page => Some(ReaderScope::Page(number)),
        ScopeKind::Juz => u8::try_from(number).ok().map(ReaderScope::Juz),
        ScopeKind::Hizb => u8::try_from(number).ok().map(ReaderScope::Hizb),
    }
}

fn ts_entries(ts: &str) -> impl Iterator<Item = (&str, &str)> {
    ts.lines().filter_map(|line| {
        let (key, rest) = line.trim().split_once(':')?;
        let ok = key.len() == 2 && key.chars().all(|c| c.is_ascii_uppercase());
        ok.then_some((key, rest.trim().trim_end_matches(',')))
    })
}

fn quoted(rest: &str) -> Vec<&str> {
    rest.split('"')
        .skip(1)
        .step_by(2)
        .filter(|s| !s.is_empty())
        .collect()
}

fn region_languages_of(country: &str) -> Vec<String> {
    ts_entries(REGION_LANGUAGES_TS)
        .find(|(k, _)| *k == country)
        .map(|(_, rest)| quoted(rest).into_iter().map(str::to_owned).collect())
        .unwrap_or_default()
}

fn country_of_zone(zone: &str) -> Option<String> {
    if zone.is_empty() {
        return None;
    }
    ts_entries(REGION_TIMEZONES_TS)
        .find(|(_, rest)| {
            quoted(rest)
                .first()
                .is_some_and(|z| z.split(' ').any(|x| x == zone))
        })
        .map(|(k, _)| k.to_owned())
}

fn push_unique(out: &mut Vec<String>, value: String) {
    if !out.contains(&value) {
        out.push(value);
    }
}

fn region_of_tag(tag: &str) -> Option<String> {
    tag.split(['-', '_'])
        .skip(1)
        .find(|s| s.len() == 2 && s.chars().all(|c| c.is_ascii_alphabetic()))
        .map(str::to_ascii_uppercase)
}

fn priority(tags: &[String], countries: &[String]) -> Vec<String> {
    let mut browser = Vec::new();
    for tag in tags {
        let base = tag
            .split(['-', '_'])
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        if !base.is_empty() {
            push_unique(&mut browser, base);
        }
    }
    let mut out = Vec::new();
    for code in browser.iter().take(1) {
        push_unique(&mut out, code.clone());
    }
    push_unique(&mut out, "en".to_owned());
    for code in browser.iter().skip(1) {
        push_unique(&mut out, code.clone());
    }
    for country in countries {
        for code in region_languages_of(country) {
            push_unique(&mut out, code);
        }
    }
    push_unique(&mut out, "ar".to_owned());
    out
}

fn region_map(ts: &str) -> JsonValue {
    let map: serde_json::Map<String, JsonValue> = ts_entries(ts)
        .map(|(k, rest)| {
            let values: Vec<JsonValue> = quoted(rest).into_iter().map(JsonValue::from).collect();
            (k.to_owned(), JsonValue::Array(values))
        })
        .collect();
    JsonValue::Object(map)
}

async fn read_local(source_id: String, from: u32, to: u32) -> Result<Option<RangeText>, String> {
    let (store, sources) = (store(), sources());
    off_thread(move || sources.read_local(&store, meta(), &source_id, from, to))
        .await?
        .map_err(err)
}

fn online_allowed(source_id: &str) -> bool {
    match SourceRef::from_id(source_id) {
        SourceRef::Arabic(s) => api_serves(s),
        SourceRef::Translation(_) => true,
    }
}

async fn read_range_any(
    source_id: &str,
    from: u32,
    to: u32,
) -> Result<(RangeText, &'static str), String> {
    if let Some(text) = read_local(source_id.to_owned(), from, to).await? {
        return Ok((text, "local"));
    }
    if !online_allowed(source_id) {
        return Err(format!(
            "not on device and no online fallback for {source_id}"
        ));
    }
    let availability = AVAILABILITY.with(Rc::clone);
    let transport = BridgeTransport;
    let text = QuranApi::default()
        .read_range_guarded(
            &transport,
            &availability,
            now_ms(),
            source_id,
            from,
            to,
            meta(),
        )
        .await
        .map_err(err)?;
    Ok((text, "api"))
}

async fn full_text(source_id: String) -> Result<RangeText, String> {
    let to = eq_core::quran::meta::AYAH_COUNT;
    read_range_any(&source_id, 1, to).await.map(|(t, _)| t)
}

async fn seed_one(id: &'static str) -> Result<bool, String> {
    let Some(file) = catalogue::bundled_file(id) else {
        return Ok(false);
    };
    let s = store();
    let present = off_thread(move || s.path_for(id).is_some()).await?;
    if present {
        return Ok(false);
    }
    let bytes = read_asset(&format!("quran/{file}")).await?;
    let s = store();
    off_thread(move || s.seed(id, &bytes)).await?.map_err(err)?;
    Ok(true)
}

async fn remember_selection(ids: Vec<String>) {
    if ids.is_empty() {
        return;
    }
    let s = store();
    let _ = off_thread(move || s.remember_selection(&ids)).await;
}

fn state_json(state: ArtifactState) -> JsonValue {
    match state {
        ArtifactState::Absent => json!({ "state": "absent" }),
        ArtifactState::Partial { bytes } => json!({ "state": "partial", "bytes": bytes }),
        ArtifactState::Present { bytes } => json!({ "state": "present", "bytes": bytes }),
    }
}

#[module]
pub struct EqQuran;

#[module]
impl EqQuran {
    pub const BUNDLED_TRANSLATION: &'static str = BUNDLED_TRANSLATION;

    pub fn catalogue() -> JsonValue {
        JsonValue::Array(catalogue::translations().iter().map(entry_json).collect())
    }

    pub fn translation(id: String) -> JsonValue {
        catalogue::translation(&id).map_or(JsonValue::Null, entry_json)
    }

    pub fn peek_translation_name(id: String) -> Option<String> {
        catalogue::peek_translation_name(&id).map(str::to_owned)
    }

    pub fn bundled_ids() -> Vec<String> {
        BUNDLED_IDS.iter().map(|id| (*id).to_owned()).collect()
    }

    pub fn is_bundled(id: String) -> bool {
        catalogue::is_bundled(&id)
    }

    pub fn default_source() -> String {
        DEFAULT_READER_SOURCE.id().to_owned()
    }

    pub fn source_profiles() -> JsonValue {
        JsonValue::Array(
            ARABIC_PROFILES
                .iter()
                .map(|p| {
                    let artifact = p.artifact();
                    json!({
                        "source": p.source.id(),
                        "profileId": p.profile_id,
                        "script": p.script(),
                        "r2Path": p.r2_path,
                        "sizeBytes": p.size_bytes,
                        "rowCount": p.canonical_row_count,
                        "variant": p.variant,
                        "artifactId": artifact.id,
                        "apiServes": api_serves(p.source),
                    })
                })
                .collect(),
        )
    }

    pub fn enabled_scripts(local: Option<bool>) -> Vec<String> {
        let env = match local.unwrap_or(false) {
            true => DataEnvironment::Local,
            false => DataEnvironment::Production,
        };
        enabled_scripts(env)
            .into_iter()
            .map(|s| s.id().to_owned())
            .collect()
    }

    pub fn shipped_arabic_fonts() -> Vec<String> {
        ArabicFont::ALL
            .into_iter()
            .filter(|font| font.shipped())
            .map(|font| font.id().to_owned())
            .collect()
    }

    pub fn rendered_arabic_font(id: String) -> String {
        ArabicFont::usable(&id).id().to_owned()
    }

    pub fn tafsir_ids() -> Vec<String> {
        TAFSIR_TRANSLATION_IDS
            .iter()
            .map(|s| (*s).to_owned())
            .collect()
    }

    pub fn is_tafsir(id: String) -> bool {
        is_tafsir_translation(&id)
    }

    pub fn tafsirs() -> JsonValue {
        JsonValue::Array(
            catalogue::translations()
                .iter()
                .filter(|t| t.is_tafsir())
                .map(entry_json)
                .collect(),
        )
    }

    pub fn surahs(revelation_order: Option<bool>) -> JsonValue {
        let sort = match revelation_order.unwrap_or(false) {
            true => SurahSort::Revelation,
            false => SurahSort::Mushaf,
        };
        JsonValue::Array(
            meta()
                .surahs_in_order(sort)
                .into_iter()
                .map(surah_json)
                .collect(),
        )
    }

    pub fn surah(num: u16) -> JsonValue {
        meta().surah(num).map_or(JsonValue::Null, surah_json)
    }

    pub fn surah_by_slug(slug: String) -> JsonValue {
        meta()
            .surah_by_slug(&slug)
            .map_or(JsonValue::Null, surah_json)
    }

    pub fn divisions(kind: DivisionKind) -> JsonValue {
        JsonValue::Array(ranges_of(meta(), kind).iter().map(range_json).collect())
    }

    pub fn surah_pages(surah: u16) -> JsonValue {
        JsonValue::Array(
            meta()
                .surah_local_pages(surah)
                .iter()
                .map(|p| {
                    json!({
                        "surah": p.surah,
                        "localPage": p.local_page,
                        "globalPage": p.global_page,
                        "startGlobal": p.start_global,
                        "endGlobal": p.end_global,
                        "startAyah": p.start_ayah,
                        "endAyah": p.end_ayah,
                    })
                })
                .collect(),
        )
    }

    pub fn position(surah: u16, ayah: u16) -> JsonValue {
        let m = meta();
        let Some(global) = m.global_index_of(surah, ayah) else {
            return JsonValue::Null;
        };
        let p = m.position_for_global(global);
        json!({
            "global": global,
            "page": p.global_page,
            "juz": p.juz,
            "hizb": p.hizb,
            "quarter": m.quarter_of_global(global),
            "key": verse_key(surah, ayah),
            "sajda": m.sajda_at(surah, ayah).map(|s| s.kind),
        })
    }

    pub fn verse_at(global: u32) -> JsonValue {
        meta().verse_at_global(global).map_or(
            JsonValue::Null,
            |(surah, ayah)| json!({ "surah": surah, "ayah": ayah }),
        )
    }

    pub fn scope_range(kind: ScopeKind, number: u16) -> Option<Vec<u32>> {
        let scope = scope_of(kind, number)?;
        scope_range(meta(), &scope).map(|(a, b)| vec![a, b])
    }

    pub fn sajdas() -> JsonValue {
        JsonValue::Array(
            meta()
                .sajdas()
                .iter()
                .map(|s| json!({ "index": s.index, "surah": s.surah, "ayah": s.ayah, "global": s.global_index, "kind": s.kind }))
                .collect(),
        )
    }

    pub fn arabic_digits(n: f64) -> String {
        to_arabic_digits(n as i64)
    }

    pub fn region_languages(country: String) -> Vec<String> {
        region_languages_of(&country.to_ascii_uppercase())
    }

    pub fn country_from_time_zone(zone: String) -> Option<String> {
        country_of_zone(&zone)
    }

    pub fn region_of(tag: String) -> Option<String> {
        region_of_tag(&tag)
    }

    pub fn language_priority(tags: Vec<String>, time_zone: Option<String>) -> Vec<String> {
        let mut countries = Vec::new();
        if let Some(c) = time_zone.as_deref().and_then(country_of_zone) {
            push_unique(&mut countries, c);
        }
        for tag in &tags {
            if let Some(r) = region_of_tag(tag) {
                push_unique(&mut countries, r);
            }
        }
        priority(&tags, &countries)
    }

    pub fn region_language_map() -> JsonValue {
        region_map(REGION_LANGUAGES_TS)
    }

    pub fn region_time_zone_map() -> JsonValue {
        region_map(REGION_TIMEZONES_TS)
    }

    pub fn words(text: String, source_id: Option<String>) -> JsonValue {
        let source = source_id
            .as_deref()
            .and_then(ArabicSource::from_id)
            .unwrap_or(DEFAULT_READER_SOURCE);
        let words = word_source_for(source, WORD_SOURCES);
        JsonValue::Array(
            slice_words(&text)
                .iter()
                .map(|w| {
                    let entry = w.word.and(words).and_then(|s| s.entry_for(w.text));
                    json!({
                        "text": w.text,
                        "word": w.word,
                        "start": w.start,
                        "end": w.end,
                        "meaning": entry.as_ref().map(|e| e.meaning.clone()),
                        "transliteration": entry.as_ref().map(|e| e.transliteration.clone()),
                    })
                })
                .collect(),
        )
    }

    pub fn word_sources() -> JsonValue {
        JsonValue::Array(
            WORD_SOURCES
                .iter()
                .map(|s| json!({ "id": s.id, "meaningLanguage": s.meaning_language, "licence": s.licence, "attribution": s.attribution }))
                .collect(),
        )
    }

    pub fn transliterate(word: String) -> String {
        transliterate(&word)
    }

    pub fn tajweed_segments(text: String) -> JsonValue {
        JsonValue::Array(
            parse_tajweed_segments(&text)
                .iter()
                .map(|s| json!({ "text": s.text, "rule": s.rule.map(|r| r.letter().to_string()) }))
                .collect(),
        )
    }

    pub fn strip_tajweed(text: String) -> String {
        strip_tajweed_markup(&text)
    }

    pub async fn read_range(source_id: String, from: u32, to: u32) -> Result<JsonValue, String> {
        let (text, by) = read_range_any(&source_id, from, to).await?;
        Ok(
            json!({ "servedBy": by, "ayahs": json(&text.ayahs), "normalizations": json(&text.normalizations) }),
        )
    }

    pub async fn read_scope(
        kind: ScopeKind,
        number: u16,
        arabic: Option<String>,
        translations: Option<Vec<String>>,
    ) -> Result<JsonValue, String> {
        let scope = scope_of(kind, number).ok_or("out of range")?;
        let (from, to) = scope_range(meta(), &scope).ok_or("out of range")?;
        let arabic = arabic.unwrap_or_else(|| DEFAULT_READER_SOURCE.id().to_owned());
        let arabic_json = match read_range_any(&arabic, from, to).await {
            Ok((text, by)) => match group_range(&text.ayahs, &text.normalizations, meta()) {
                Ok(groups) => {
                    json!({ "servedBy": by, "groups": groups.iter().map(group_json).collect::<Vec<_>>() })
                }
                Err(e) => json!({ "error": e }),
            },
            Err(e) => json!({ "error": e }),
        };
        let translations = translations.unwrap_or_default();
        remember_selection(translations.clone()).await;
        let mut lanes = Vec::new();
        for id in translations {
            let lane = match read_range_any(&id, from, to).await {
                Ok((text, by)) => {
                    json!({ "sourceId": id, "servedBy": by, "ayahs": json(&text.ayahs) })
                }
                Err(e) => json!({ "sourceId": id, "error": e }),
            };
            lanes.push(lane);
        }
        Ok(json!({ "from": from, "to": to, "arabic": arabic_json, "translations": lanes }))
    }

    pub async fn read_surah(source_id: String, surah: u16) -> Result<JsonValue, String> {
        let s = meta().surah(surah).ok_or("unknown surah")?;
        let (text, by) = read_range_any(&source_id, s.start_global, s.end_global()).await?;
        Ok(
            json!({ "servedBy": by, "ayahs": json(&text.ayahs), "normalizations": json(&text.normalizations) }),
        )
    }

    pub async fn read_ayah(source_id: String, surah: u16, ayah: u16) -> Result<JsonValue, String> {
        let global = meta().global_index_of(surah, ayah).ok_or("out of range")?;
        if is_tafsir_translation(&source_id) {
            remember_selection(vec![source_id.clone()]).await;
        }
        let (text, _) = read_range_any(&source_id, global, global).await?;
        Ok(text.ayahs.first().map_or(JsonValue::Null, json))
    }

    pub async fn search(
        query: String,
        display_source: Option<String>,
        limit: Option<u32>,
        offset: Option<u32>,
    ) -> Result<JsonValue, String> {
        let display = display_source.unwrap_or_else(|| DEFAULT_READER_SOURCE.id().to_owned());
        let cached = arabic_corpora().lock().map_err(err)?.get(&display).cloned();
        let corpus = match cached {
            Some(c) => c,
            None => {
                let matching = full_text(SEARCH_MATCH_SOURCE.id().to_owned()).await?;
                let shown = full_text(display.clone()).await?;
                let built = off_thread(move || ArabicCorpus::build(&matching, &shown))
                    .await?
                    .map_err(err)?;
                let built = Arc::new(built);
                arabic_corpora()
                    .lock()
                    .map_err(err)?
                    .insert(display, built.clone());
                built
            }
        };
        let (limit, offset) = (limit.unwrap_or(20) as usize, offset.unwrap_or(0) as usize);
        let page = off_thread(move || corpus.search(&query, limit, offset)).await?;
        Ok(page_json(&page))
    }

    pub async fn search_translation(
        source_id: String,
        query: String,
        limit: Option<u32>,
        offset: Option<u32>,
    ) -> Result<JsonValue, String> {
        let cached = translation_corpora()
            .lock()
            .map_err(err)?
            .get(&source_id)
            .cloned();
        let corpus = match cached {
            Some(c) => c,
            None => {
                let rows = full_text(source_id.clone()).await?;
                let id = source_id.clone();
                let built = off_thread(move || TranslationCorpus::build(&id, &rows))
                    .await?
                    .map_err(|e| format!("{e:?}"))?;
                let built = Arc::new(built);
                translation_corpora()
                    .lock()
                    .map_err(err)?
                    .insert(source_id, built.clone());
                built
            }
        };
        let (limit, offset) = (limit.unwrap_or(20) as usize, offset.unwrap_or(0) as usize);
        let page = off_thread(move || corpus.search(&query, limit, offset)).await?;
        Ok(page_json(&page))
    }

    pub async fn installed() -> Result<Vec<String>, String> {
        let s = store();
        off_thread(move || s.installed()).await
    }

    pub async fn usage() -> Result<JsonValue, String> {
        let s = store();
        let usage = off_thread(move || s.usage()).await?;
        Ok(json!({
            "artifacts": usage.artifacts.iter().map(|(id, bytes)| json!({ "id": id, "bytes": bytes })).collect::<Vec<_>>(),
            "partialBytes": usage.partial_bytes,
            "totalBytes": usage.total_bytes,
        }))
    }

    pub async fn state(id: String) -> Result<JsonValue, String> {
        let s = store();
        off_thread(move || state_json(s.state(&id))).await
    }

    pub async fn seed_bundled() -> Result<Vec<String>, String> {
        let mut seeded = Vec::new();
        for id in BUNDLED_IDS {
            if seed_one(id).await? {
                seeded.push(id.to_owned());
            }
        }
        Ok(seeded)
    }

    pub async fn download(
        id: String,
        #[args(progress)] on_progress: Option<Callback<DownloadProgress>>,
    ) -> Result<String, String> {
        let s = store();
        let begin_id = id.clone();
        let job = off_thread(move || s.begin(&begin_id)).await?.map_err(err)?;
        let Some(mut job) = job else {
            let s = store();
            let path_id = id.clone();
            return off_thread(move || s.path_for(&path_id))
                .await?
                .map(|p| p.to_string_lossy().into_owned())
                .ok_or_else(|| format!("unknown artifact {id}"));
        };
        let report = |job_progress: eq_core::quran::store::Progress| {
            if let Some(cb) = &on_progress {
                cb.post(DownloadProgress {
                    id: id.clone(),
                    loaded: job_progress.loaded as f64,
                    total: job_progress.total as f64,
                });
            }
        };
        report(job.progress());
        let transport = BridgeTransport;
        while let Some(request) = job.next_request() {
            let response = transport.send(request).await.map_err(err)?;
            let chunk = match job.accept(response) {
                Ok(chunk) => chunk,
                Err(e) => {
                    let s = store();
                    let discard_id = id.clone();
                    let _ = off_thread(move || s.discard(&discard_id)).await;
                    return Err(err(e));
                }
            };
            let s = store();
            let step = job.clone();
            off_thread(move || s.write_chunk(&step, &chunk))
                .await?
                .map_err(err)?;
            report(job.progress());
        }
        let s = store();
        let done = off_thread(move || s.finish(&job)).await?.map_err(err)?;
        sources().forget(&id);
        Ok(done.to_string_lossy().into_owned())
    }

    pub async fn delete(id: String) -> Result<(), String> {
        sources().forget(&id);
        let s = store();
        off_thread(move || s.delete(&id)).await?.map_err(err)
    }

    pub async fn prune(pinned: Vec<String>) -> Result<Vec<String>, String> {
        let s = store();
        let now = now_ms();
        let evicted = off_thread(move || s.prune(now, &pinned)).await?;
        for id in &evicted {
            sources().forget(id);
        }
        Ok(evicted)
    }
}
