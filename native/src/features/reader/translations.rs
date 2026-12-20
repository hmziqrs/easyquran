use std::rc::Rc;

use eq_core::{
    i18n::keys,
    quran::catalogue::{
        self, Provenance, TranslationEntry, flag_for, group_translation_authors, native_name_for,
        translation_author_key, translation_provenance_rank,
    },
    routes::{ReaderLink, ReaderScope, TranslationRef},
};
use nsh_core::element::AnyElement;
use nsh_core::prelude::*;

use super::lanes::lane_settings;
use crate::{
    stores::{
        locale::{t, t_args, tr},
        quran::{DownloadStatus, QuranStore},
        reader::ReaderStore,
        translations::{RecentsStore, STACKED_MAX_EXTRAS, StackStore},
    },
    ui::{
        button::{
            ButtonSize, ButtonVariant, IconButtonSize, IconButtonVariant, button_with,
            icon_button_with, icon_svg_button,
        },
        dialog::dialog_sheet,
        field::text_field,
        icons::lucide,
        layout::pressable_card,
        tokens,
    },
};

const CHEVRON_RIGHT: &str = lucide!(r#"<path d="m9 18 6-6-6-6"/>"#);
const CHEVRON_LEFT: &str = lucide!(r#"<path d="m15 18-6-6 6-6"/>"#);
const CHEVRON_DOWN: &str = lucide!(r#"<path d="m6 9 6 6 6-6"/>"#);
const CHEVRON_UP: &str = lucide!(r#"<path d="m18 15-6-6-6 6"/>"#);
const ARROW_UP: &str = lucide!(r#"<path d="m5 12 7-7 7 7"/><path d="M12 19V5"/>"#);
const ARROW_DOWN: &str = lucide!(r#"<path d="M12 5v14"/><path d="m19 12-7 7-7-7"/>"#);
const CLOSE: &str = lucide!(r#"<path d="M18 6 6 18"/><path d="m6 6 12 12"/>"#);

const RECENT_GROUP_MAX: usize = 5;

fn is_mark(c: char) -> bool {
    matches!(u32::from(c),
        0x0300..=0x036F
        | 0x0483..=0x0489
        | 0x0591..=0x05BD
        | 0x0610..=0x061A
        | 0x064B..=0x065F
        | 0x0670
        | 0x06D6..=0x06DC
        | 0x06DF..=0x06E4
        | 0x06E7..=0x06E8
        | 0x06EA..=0x06ED
        | 0x1AB0..=0x1AFF
        | 0x1DC0..=0x1DFF
        | 0x20D0..=0x20FF
        | 0xFE20..=0xFE2F)
}

const FOLDS: &[(&str, char)] = &[
    ("àáâãäåāăąǎ", 'a'),
    ("çćĉċč", 'c'),
    ("ďḍ", 'd'),
    ("èéêëēĕėęě", 'e'),
    ("ĝğġģ", 'g'),
    ("ĥḥ", 'h'),
    ("ìíîïĩīĭįǐ", 'i'),
    ("ĵ", 'j'),
    ("ķ", 'k'),
    ("ĺļľ", 'l'),
    ("ñńņň", 'n'),
    ("òóôõöōŏőǒ", 'o'),
    ("ŕŗř", 'r'),
    ("śŝşšṣ", 's'),
    ("ţťṭ", 't'),
    ("ùúûüũūŭůűųǔ", 'u'),
    ("ŵ", 'w'),
    ("ýÿŷ", 'y'),
    ("źżžẓ", 'z'),
];

fn fold(c: char) -> char {
    FOLDS
        .iter()
        .find(|(set, _)| set.contains(c))
        .map_or(c, |(_, base)| *base)
}

pub fn normalize(value: &str) -> String {
    value
        .to_lowercase()
        .chars()
        .filter(|c| !is_mark(*c))
        .map(fold)
        .collect()
}

fn words(value: &str) -> Vec<String> {
    normalize(value)
        .split(|c: char| c.is_whitespace() || c == '\'' || c == '\u{2019}' || c == '-')
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect()
}

const SPELLING_ALIASES: [(&str, &str); 2] = [("sahih", "saheeh"), ("pickthall", "pickthal")];

fn is_alias_of(token: &str, word: &str) -> bool {
    SPELLING_ALIASES
        .iter()
        .any(|(a, b)| (token == *a && word == *b) || (token == *b && word == *a))
}

fn edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    if a.len().abs_diff(b.len()) > 1 {
        return 2;
    }
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut curr = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            let substitution = prev[j] + usize::from(ca != cb);
            let next = (prev[j + 1] + 1).min(curr[j] + 1).min(substitution);
            curr.push(next);
        }
        prev = curr;
    }
    prev[b.len()]
}

fn token_hits_word(token: &str, word: &str) -> bool {
    if word.contains(token) || is_alias_of(token, word) {
        return true;
    }
    if token.chars().count() < 4 {
        return false;
    }
    edit_distance(token, word) <= 1
}

fn field_words(t: &TranslationEntry) -> Vec<Vec<String>> {
    let country = flag_for(&t.language_code).country;
    vec![
        words(&t.name),
        t.translator.as_deref().map(words).unwrap_or_default(),
        words(&t.language),
        words(&t.language_code),
        words(&country),
        native_name_for(&t.language_code)
            .map(words)
            .unwrap_or_default(),
    ]
}

pub fn matches_query(query: &str, t: &TranslationEntry) -> bool {
    let tokens: Vec<String> = normalize(query)
        .split_whitespace()
        .map(str::to_owned)
        .collect();
    if tokens.is_empty() {
        return true;
    }
    let fields = field_words(t);
    tokens.iter().all(|token| {
        fields
            .iter()
            .any(|fw| fw.iter().any(|w| token_hits_word(token, w)))
    })
}

const REGION_LANGUAGES_TS: &str =
    include_str!("../../../../web/src/lib/components/translation/region-languages.ts");
const REGION_TIMEZONES_TS: &str =
    include_str!("../../../../web/src/lib/components/translation/region-timezones.ts");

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

fn region_languages(country: &str) -> Vec<String> {
    ts_entries(REGION_LANGUAGES_TS)
        .find(|(k, _)| *k == country)
        .map(|(_, rest)| quoted(rest).into_iter().map(str::to_owned).collect())
        .unwrap_or_default()
}

fn country_from_time_zone(zone: &str) -> Option<String> {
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

fn region_of(tag: &str) -> Option<String> {
    tag.split(['-', '_'])
        .skip(1)
        .find(|s| s.len() == 2 && s.chars().all(|c| c.is_ascii_alphabetic()))
        .map(str::to_ascii_uppercase)
}

fn language_priority(tags: &[String], countries: &[String]) -> Vec<String> {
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
        for code in region_languages(country) {
            push_unique(&mut out, code);
        }
    }
    push_unique(&mut out, "ar".to_owned());
    out
}

fn detect_priority() -> Vec<String> {
    let tags = crate::platform::locale::system_languages();
    let zone = locale_settings().time_zone.as_str().to_owned();
    let mut countries = Vec::new();
    if let Some(c) = country_from_time_zone(&zone) {
        push_unique(&mut countries, c);
    }
    for tag in &tags {
        if let Some(r) = region_of(tag) {
            push_unique(&mut countries, r);
        }
    }
    language_priority(&tags, &countries)
}

#[derive(Clone)]
struct LanguageGroup {
    language: String,
    code: String,
    flag: String,
    autonym: Option<&'static str>,
    entries: Vec<&'static TranslationEntry>,
}

fn collate(a: &str, b: &str) -> std::cmp::Ordering {
    normalize(a).cmp(&normalize(b))
}

fn build_groups(rows: &[&'static TranslationEntry]) -> Vec<LanguageGroup> {
    let mut groups: Vec<LanguageGroup> = Vec::new();
    for t in rows {
        match groups.iter_mut().find(|g| g.code == t.language_code) {
            Some(g) => g.entries.push(t),
            None => groups.push(LanguageGroup {
                language: t.language.clone(),
                code: t.language_code.clone(),
                flag: flag_for(&t.language_code).flag,
                autonym: native_name_for(&t.language_code),
                entries: vec![t],
            }),
        }
    }
    for g in &mut groups {
        g.entries.sort_by(|a, b| collate(&a.name, &b.name));
    }
    groups.sort_by(|a, b| collate(&a.language, &b.language));
    groups
}

struct Author {
    key: String,
    representative: &'static TranslationEntry,
    rest: Vec<&'static TranslationEntry>,
}

fn recency(recents: RecentsStore, id: &str) -> usize {
    recents.rank_of(id).unwrap_or(usize::MAX)
}

fn better(
    key: &str,
    a: &TranslationEntry,
    b: &TranslationEntry,
    selected: &[String],
    recents: RecentsStore,
) -> bool {
    let sel = |id: &str| selected.iter().any(|s| s == id);
    if sel(&a.id) != sel(&b.id) {
        return sel(&a.id);
    }
    let (ra, rb) = (recency(recents, &a.id), recency(recents, &b.id));
    if ra != rb {
        return ra < rb;
    }
    if let Some(remembered) = recents.author_variant(key) {
        if a.id == remembered {
            return true;
        }
        if b.id == remembered {
            return false;
        }
    }
    translation_provenance_rank(&a.id) < translation_provenance_rank(&b.id)
}

fn authors_of(
    entries: &[&'static TranslationEntry],
    selected: &[String],
    recents: RecentsStore,
) -> Vec<Author> {
    group_translation_authors(entries.iter().copied())
        .into_iter()
        .map(|g| {
            let mut best = 0;
            for i in 1..g.variants.len() {
                if better(&g.key, g.variants[i], g.variants[best], selected, recents) {
                    best = i;
                }
            }
            let representative = g.variants[best];
            let rest = g
                .variants
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != best)
                .map(|(_, v)| *v)
                .collect();
            Author {
                key: g.key,
                representative,
                rest,
            }
        })
        .collect()
}

fn source_short(id: &str) -> &'static str {
    match catalogue::provenance_of(id) {
        Provenance::Qul => "QUL",
        Provenance::QuranEnc => "QuranEnc",
        Provenance::Tanzil => "Tanzil",
    }
}

fn format_size(bytes: u64) -> String {
    #[allow(clippy::cast_precision_loss)]
    let b = bytes as f64;
    if bytes >= 1024 * 1024 {
        return format!("{:.1} MB", b / (1024.0 * 1024.0));
    }
    format!("{} KB", (b / 1024.0).round().max(1.0))
}

fn results_label(count: usize) -> SharedString {
    if count == 1 {
        return tr(keys::READER_TRANSLATIONS_RESULTS_ONE).into();
    }
    let n = i64::try_from(count).unwrap_or(0);
    t_args(keys::READER_TRANSLATIONS_RESULTS, move || {
        vec![("count", n.into())]
    })()
}

pub fn link_for(link: &ReaderLink, id: &str, top: Option<(u16, u16)>) -> ReaderLink {
    let mut next = link.clone();
    next.target.translation = Some(TranslationRef::from_id(id));
    next.more = Vec::new();
    if let (ReaderScope::Surah(n), Some((s, a))) = (link.target.scope, top)
        && s == n
    {
        next.target.ayah = Some(a);
    }
    next
}

#[derive(Clone)]
struct Picker {
    stack: StackStore,
    recents: RecentsStore,
    quran: QuranStore,
    open: Signal<bool>,
    expanded: Signal<Vec<String>>,
    go: Rc<dyn Fn(String)>,
}

impl Picker {
    fn record(&self, id: &str) {
        let key = catalogue::translation(id).map(translation_author_key);
        self.recents.record(id, key.as_deref());
    }

    fn toggle(&self, id: &str) {
        let was = self.stack.ids().iter().any(|i| i == id);
        self.stack.toggle(id);
        if !was {
            self.stack.set_enabled(true);
            self.record(id);
            if !self.quran.is_installed(id) {
                self.quran.download(id);
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RowKind {
    Main,
    Search,
    Variant,
}

#[derive(Clone, PartialEq)]
enum Line {
    Heading {
        label: SharedString,
        selected: bool,
    },
    Language {
        flag: String,
        language: String,
        autonym: Option<&'static str>,
        count: usize,
    },
    Show,
    Selected {
        id: &'static str,
        first: bool,
        last: bool,
    },
    Display(Vec<&'static str>),
    Row {
        id: &'static str,
        kind: RowKind,
        sources: Option<(String, usize)>,
        open: bool,
    },
    Empty,
}

impl Line {
    fn key(&self) -> String {
        match self {
            Line::Heading { label, .. } => format!("h:{label}"),
            Line::Language { language, .. } => format!("l:{language}"),
            Line::Show => "show".to_owned(),
            Line::Selected { id, .. } => format!("s:{id}"),
            Line::Display(_) => "display".to_owned(),
            Line::Row { id, .. } => format!("r:{id}"),
            Line::Empty => "empty".to_owned(),
        }
    }
}

fn line_keys(lines: &[Line]) -> Vec<String> {
    let mut seen: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    lines
        .iter()
        .map(|l| {
            let key = l.key();
            let n = seen.entry(key.clone()).or_insert(0);
            *n += 1;
            if *n == 1 {
                return key;
            }
            format!("{key}#{n}")
        })
        .collect()
}

fn inset() -> f32 {
    if is_desktop() {
        return 12.0;
    }
    16.0
}

fn indicator_size() -> f32 {
    if is_desktop() {
        return 16.0;
    }
    22.0
}

fn trailing_gap() -> f32 {
    if is_desktop() {
        return 2.0;
    }
    8.0
}

fn indicator(stack: StackStore, id: &'static str) -> impl IntoElement {
    let on = move || stack.ids().iter().any(|i| i == id);
    let desktop = is_desktop();
    crate::ui::motion::eased(view())
        .size(px(indicator_size()))
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .when(desktop, |v| v.rounded(px(4.0)))
        .when(!desktop, |v| v.rounded_full())
        .border(px(if desktop { 1.0 } else { 1.5 }))
        .border_color(move || {
            if on() {
                nsh_base::theme().primary
            } else {
                tokens::border_strong()
            }
        })
        .bg(move || {
            if on() {
                nsh_base::theme().primary
            } else {
                tokens::tint_rest()
            }
        })
        .child(when(on, move || {
            svg(nsh_core::element::ImageSrc::svg_markup(CHECK_MARK))
                .size(px(if desktop { 12.0 } else { 14.0 }))
                .text_color(move || nsh_base::theme().primary_foreground)
                .into_element()
        }))
}

const CHECK_MARK: &str = crate::ui::icons::lucide!(r#"<path d="M20 6 9 17l-5-5"/>"#);

fn availability(
    quran: QuranStore,
    id: &'static str,
    size: Option<String>,
) -> impl Fn() -> Option<SharedString> + 'static {
    move || {
        if catalogue::is_bundled(id) {
            return Some(tr(keys::NATIVE_DOWNLOADS_INCLUDED).into());
        }
        if quran.is_installed(id) {
            return Some(tr(keys::READER_TOOLTIP_OFFLINE_DOWNLOADED).into());
        }
        match quran.downloads().get(id) {
            Some(DownloadStatus::Running(p)) if p.total > 0 => {
                Some(format!("{}%", p.loaded.saturating_mul(100) / p.total).into())
            }
            Some(DownloadStatus::Running(_)) => Some("…".into()),
            _ => size.clone().map(SharedString::from),
        }
    }
}

fn row_surface(row: nsh_base::ButtonElement) -> nsh_base::ButtonElement {
    crate::ui::motion::eased(row)
        .border(px(0.0))
        .bg(tokens::tint_rest)
        .hover(|s| s.bg(tokens::hover_tint))
        .active(|s| s.bg(tokens::press_tint))
        .rounded(tokens::radius_md)
}

fn translation_row(
    picker: &Picker,
    t: &'static TranslationEntry,
    kind: RowKind,
    sources: Option<(String, usize)>,
    open: bool,
) -> AnyElement {
    let id: &'static str = t.id.as_str();
    let stack = picker.stack;
    let desktop = is_desktop();
    let locked = move || !stack.ids().iter().any(|i| i == id) && stack.is_full();
    let label = t.translator.clone().unwrap_or_else(|| t.name.clone());
    let second: Option<String> = match kind {
        RowKind::Variant => Some(format_size(t.size_bytes)),
        RowKind::Search => Some(t.language.clone()),
        RowKind::Main => t
            .translator
            .clone()
            .filter(|tr| tr.trim().to_lowercase() != t.name.trim().to_lowercase()),
    };
    let meta = match second {
        Some(s) => format!("{s} · {}", source_short(id)),
        None => source_short(id).to_owned(),
    };
    let size = (kind != RowKind::Variant).then(|| format_size(t.size_bytes));
    let state = availability(picker.quran, id, size);
    let line = move || -> SharedString {
        match state() {
            Some(s) => format!("{meta} · {s}").into(),
            None => meta.clone().into(),
        }
    };
    let toggle = {
        let picker = picker.clone();
        move || picker.toggle(id)
    };
    let cover = row_surface(pressable_card(label, toggle))
        .disabled(locked)
        .flex_1()
        .min_w(px(0.0))
        .flex_row()
        .items_center()
        .gap_3()
        .px_2()
        .py(px(if desktop { 6.0 } else { 8.0 }))
        .min_h(px(if desktop { 40.0 } else { 56.0 }))
        .disabled_style(|s| s.opacity(0.5))
        .child(indicator(stack, id))
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .gap(px(2.0))
                .child(
                    text(t.name.clone())
                        .when(desktop, |t| t.text_sm())
                        .when(!desktop, |t| t.text_base())
                        .font_weight(FontWeight::MEDIUM)
                        .number_of_lines(1)
                        .text_color(move || nsh_base::theme().foreground),
                )
                .child(
                    text(line)
                        .text_xs()
                        .tabular_nums()
                        .number_of_lines(1)
                        .text_color(tokens::muted_text),
                ),
        );
    let disclosure =
        sources.map(|(key, others)| sources_disclosure(picker.expanded, key, others + 1, open));
    let go_to = (!t.is_tafsir()).then(|| {
        let go = picker.go.clone();
        let open = picker.open;
        let chevron = if crate::stores::locale::is_rtl() {
            CHEVRON_LEFT
        } else {
            CHEVRON_RIGHT
        };
        icon_button_with(
            chevron,
            tr(keys::READER_TRANSLATIONS_GO_TO),
            IconButtonVariant::Ghost,
            IconButtonSize::Small,
            move || {
                open.set(false);
                go(id.to_owned());
            },
        )
    });
    view()
        .w_full()
        .flex_row()
        .items_center()
        .gap(px(trailing_gap()))
        .px(px(inset() - 8.0))
        .when(kind == RowKind::Variant, |v| {
            v.ps(px(inset() + indicator_size() + 4.0))
        })
        .child(cover)
        .child(disclosure)
        .child(go_to)
        .into_element()
}

fn disclosure_glyph(open: bool) -> &'static str {
    if open {
        return CHEVRON_UP;
    }
    CHEVRON_DOWN
}

fn sources_disclosure(
    expanded: Signal<Vec<String>>,
    key: String,
    total: usize,
    open: bool,
) -> AnyElement {
    let n = i64::try_from(total).unwrap_or(0);
    let label = t_args(keys::NATIVE_READER_SOURCES_COUNT, move || {
        vec![("count", n.into())]
    });
    let desktop = is_desktop();
    let height = if desktop { 24.0 } else { 36.0 };
    crate::ui::motion::eased(nsh_base::button())
        .on_press(move || {
            expanded.update(|e| {
                if e.contains(&key) {
                    e.retain(|k| *k != key);
                } else {
                    e.push(key.clone());
                }
            });
        })
        .accessibility_label(tr(keys::NATIVE_READER_OTHER_SOURCES))
        .hit_slop(crate::ui::button::touch_slop(height, true))
        .flex_shrink_0()
        .flex_row()
        .items_center()
        .gap_1()
        .px_2()
        .h(px(height))
        .border(px(0.0))
        .rounded(tokens::radius_md)
        .bg(tokens::tint_rest)
        .hover(|s| s.bg(tokens::hover_tint))
        .active(|s| s.bg(tokens::press_tint))
        .child(
            text(label)
                .text_xs()
                .tabular_nums()
                .number_of_lines(1)
                .text_color(tokens::muted_text),
        )
        .child(
            svg(nsh_core::element::ImageSrc::svg_markup(disclosure_glyph(
                open,
            )))
            .size(px(if desktop { 12.0 } else { 14.0 }))
            .text_color(tokens::muted_text),
        )
        .into_element()
}

fn section_heading(label: SharedString, stack: Option<StackStore>) -> AnyElement {
    let trailing = stack.map(|stack| {
        let max = i64::try_from(STACKED_MAX_EXTRAS).unwrap_or(15);
        view()
            .flex_row()
            .items_center()
            .gap_2()
            .child(
                text(t_args(keys::READER_STACKED_COUNT, move || {
                    let n = i64::try_from(stack.ids().len()).unwrap_or(0);
                    vec![("n", n.into()), ("max", max.into())]
                }))
                .text_xs()
                .tabular_nums()
                .text_color(tokens::muted_text),
            )
            .child(button_with(
                t(keys::READER_STACKED_CLEAR),
                ButtonVariant::Ghost,
                ButtonSize::Small,
                false,
                None,
                move || stack.clear(),
            ))
    });
    view()
        .w_full()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .px(px(inset()))
        .pt(px(if is_desktop() { 16.0 } else { 20.0 }))
        .pb_1()
        .min_h(px(if is_desktop() { 28.0 } else { 44.0 }))
        .child(
            crate::ui::text::role(label, crate::ui::text::TextRole::Caption)
                .font_weight(FontWeight::MEDIUM)
                .text_color(tokens::muted_text)
                .role(nsh_core::element::AccessibilityRole::Header)
                .flex_1()
                .min_w(px(0.0))
                .number_of_lines(1),
        )
        .child(trailing)
        .into_element()
}

fn language_heading(
    flag: String,
    language: String,
    autonym: Option<&'static str>,
    count: usize,
) -> AnyElement {
    view()
        .w_full()
        .flex_row()
        .items_center()
        .gap_2()
        .px(px(inset()))
        .pt_6()
        .pb_1()
        .role(nsh_core::element::AccessibilityRole::Header)
        .child(text(flag).text_base())
        .child(
            text(language)
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .number_of_lines(1)
                .flex_shrink_0()
                .text_color(move || nsh_base::theme().foreground),
        )
        .child(autonym.map(|a| {
            text(a)
                .text_sm()
                .number_of_lines(1)
                .flex_shrink(1.0)
                .min_w(px(0.0))
                .text_color(tokens::muted_text)
        }))
        .child(view().flex_1())
        .child(
            text(results_label(count))
                .text_xs()
                .tabular_nums()
                .text_color(tokens::muted_text),
        )
        .into_element()
}

fn selected_row(stack: StackStore, id: &'static str, first: bool, last: bool) -> AnyElement {
    let Some(entry) = catalogue::translation(id) else {
        return view().into_element();
    };
    let small = |glyph: &'static str, name: &'static str, run: Box<dyn Fn()>| {
        icon_button_with(
            glyph,
            name,
            IconButtonVariant::Ghost,
            IconButtonSize::Small,
            run,
        )
    };
    let desktop = is_desktop();
    view()
        .w_full()
        .flex_row()
        .items_center()
        .gap(px(trailing_gap()))
        .px(px(inset()))
        .min_h(px(if desktop { 40.0 } else { 56.0 }))
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .gap(px(2.0))
                .child(
                    text(entry.name.clone())
                        .when(desktop, |t| t.text_sm())
                        .when(!desktop, |t| t.text_base())
                        .font_weight(FontWeight::MEDIUM)
                        .number_of_lines(1)
                        .text_color(move || nsh_base::theme().foreground),
                )
                .child(
                    text(format!("{} · {}", entry.language, source_short(id)))
                        .text_xs()
                        .number_of_lines(1)
                        .text_color(tokens::muted_text),
                ),
        )
        .child(
            small(
                ARROW_UP,
                tr(keys::READER_STACKED_MOVE_UP),
                Box::new(move || stack.reorder(id, -1)),
            )
            .disabled(first),
        )
        .child(
            small(
                ARROW_DOWN,
                tr(keys::READER_STACKED_MOVE_DOWN),
                Box::new(move || stack.reorder(id, 1)),
            )
            .disabled(last),
        )
        .child(small(
            CLOSE,
            tr(keys::READER_STACKED_REMOVE),
            Box::new(move || stack.remove(id)),
        ))
        .into_element()
}

fn show_row(stack: StackStore) -> AnyElement {
    view()
        .w_full()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .px(px(inset()))
        .min_h(px(if is_desktop() { 32.0 } else { 48.0 }))
        .child(
            text(t(keys::READER_STACKED_SHOW))
                .flex_1()
                .min_w(px(0.0))
                .text_sm()
                .text_color(move || nsh_base::theme().foreground),
        )
        .child(crate::ui::native::on_off(
            tr(keys::READER_STACKED_SHOW),
            move || {
                if stack.enabled() {
                    return tr(keys::READER_STACKED_ON).into();
                }
                tr(keys::READER_STACKED_OFF).into()
            },
            move || stack.enabled(),
            || false,
            move || stack.set_enabled(!untracked(|| stack.enabled())),
        ))
        .into_element()
}

fn display_block(stack: StackStore, prefs: ReaderStore) -> AnyElement {
    view()
        .w_full()
        .child(section_heading(
            tr(keys::READER_LANES_SETTINGS_TITLE).into(),
            None,
        ))
        .child(
            view()
                .w_full()
                .px(px(inset()))
                .child(lane_settings(stack, prefs)),
        )
        .into_element()
}

#[derive(Clone)]
struct Body {
    picker: Picker,
    prefs: ReaderStore,
    query: Signal<String>,
    priority: Rc<Vec<String>>,
}

impl Body {
    fn searching(&self) -> bool {
        !self.query.get().trim().is_empty()
    }

    fn matches(&self) -> Vec<&'static TranslationEntry> {
        let q = self.query.get();
        let q = q.trim();
        catalogue::translations()
            .iter()
            .filter(|t| q.is_empty() || (!t.is_tafsir() && matches_query(q, t)))
            .collect()
    }

    fn languages(&self) -> Vec<LanguageGroup> {
        let mut groups = build_groups(&self.matches());
        let rank = |g: &LanguageGroup| {
            self.priority
                .iter()
                .position(|c| *c == g.code)
                .unwrap_or(usize::MAX)
        };
        groups.sort_by(|a, b| {
            rank(a)
                .cmp(&rank(b))
                .then_with(|| collate(&a.language, &b.language))
        });
        groups
    }

    fn push_authors(&self, out: &mut Vec<Line>, authors: Vec<Author>, kind: RowKind) {
        let expanded = self.picker.expanded.get();
        for a in authors {
            let open = expanded.contains(&a.key);
            let sources = (!a.rest.is_empty()).then(|| (a.key.clone(), a.rest.len()));
            out.push(Line::Row {
                id: a.representative.id.as_str(),
                kind,
                sources,
                open,
            });
            if open {
                for v in a.rest {
                    out.push(Line::Row {
                        id: v.id.as_str(),
                        kind: RowKind::Variant,
                        sources: None,
                        open: false,
                    });
                }
            }
        }
    }

    fn lines(&self, inline_selection: bool) -> Vec<Line> {
        let mut out = Vec::new();
        let picker = &self.picker;
        let selected = picker.stack.ids();
        if self.searching() {
            let mut rows = self.matches();
            rows.sort_by(|a, b| {
                collate(&a.language, &b.language).then_with(|| collate(&a.name, &b.name))
            });
            let authors = authors_of(&rows, &selected, picker.recents);
            out.push(Line::Heading {
                label: results_label(authors.len()),
                selected: false,
            });
            if authors.is_empty() {
                out.push(Line::Empty);
                return out;
            }
            self.push_authors(&mut out, authors, RowKind::Search);
            return out;
        }
        if inline_selection && !selected.is_empty() {
            out.push(Line::Heading {
                label: tr(keys::READER_STACKED_SELECTED).into(),
                selected: true,
            });
            out.push(Line::Show);
            let known: Vec<&'static str> = selected
                .iter()
                .filter_map(|id| catalogue::translation(id))
                .map(|t| t.id.as_str())
                .collect();
            let last = known.len().saturating_sub(1);
            for (i, id) in known.iter().copied().enumerate() {
                out.push(Line::Selected {
                    id,
                    first: i == 0,
                    last: i == last,
                });
            }
            out.push(Line::Display(known));
        }
        self.push_recent(&mut out);
        for group in self.languages() {
            let recents = picker.recents;
            let mut entries: Vec<&'static TranslationEntry> = group
                .entries
                .iter()
                .copied()
                .filter(|t| !t.is_tafsir())
                .collect();
            entries.sort_by_key(|t| recency(recents, &t.id));
            let commentary: Vec<&'static TranslationEntry> = catalogue::translations()
                .iter()
                .filter(|t| t.is_tafsir() && t.language == group.language)
                .collect();
            let authors = authors_of(&entries, &selected, recents);
            out.push(Line::Language {
                flag: group.flag.clone(),
                language: group.language.clone(),
                autonym: group.autonym,
                count: authors.len() + commentary.len(),
            });
            self.push_authors(&mut out, authors, RowKind::Main);
            if !commentary.is_empty() {
                out.push(Line::Heading {
                    label: tr(keys::READER_TRANSLATIONS_COMMENTARY).into(),
                    selected: false,
                });
                for c in commentary {
                    out.push(Line::Row {
                        id: c.id.as_str(),
                        kind: RowKind::Main,
                        sources: None,
                        open: false,
                    });
                }
            }
        }
        out
    }

    fn push_recent(&self, out: &mut Vec<Line>) {
        let mut seen: Vec<String> = Vec::new();
        let mut rows = Vec::new();
        for id in self.picker.recents.ids() {
            if rows.len() >= RECENT_GROUP_MAX {
                break;
            }
            let Some(t) = catalogue::translation(&id).filter(|t| !t.is_tafsir()) else {
                continue;
            };
            let key = translation_author_key(t);
            if seen.contains(&key) {
                continue;
            }
            seen.push(key);
            rows.push(Line::Row {
                id: t.id.as_str(),
                kind: RowKind::Main,
                sources: None,
                open: false,
            });
        }
        if rows.is_empty() {
            return;
        }
        out.push(Line::Heading {
            label: tr(keys::READER_TRANSLATIONS_RECENT).into(),
            selected: false,
        });
        out.extend(rows);
    }

    fn line_view(&self, line: Line) -> AnyElement {
        let picker = &self.picker;
        match line {
            Line::Heading { label, selected } => {
                section_heading(label, selected.then_some(picker.stack))
            }
            Line::Language {
                flag,
                language,
                autonym,
                count,
            } => language_heading(flag, language, autonym, count),
            Line::Show => show_row(picker.stack),
            Line::Selected { id, first, last } => selected_row(picker.stack, id, first, last),
            Line::Display(_) => display_block(picker.stack, self.prefs),
            Line::Row {
                id,
                kind,
                sources,
                open,
            } => match catalogue::translation(id) {
                Some(t) => translation_row(picker, t, kind, sources, open),
                None => view().into_element(),
            },
            Line::Empty => text(t(keys::READER_TRANSLATIONS_NO_MATCHES))
                .text_sm()
                .px(px(inset()))
                .py_4()
                .text_color(tokens::muted_text)
                .into_element(),
        }
    }

    fn list(&self, inline_selection: bool) -> AnyElement {
        let body = self.clone();
        let lines = computed(move || body.lines(inline_selection));
        let body = self.clone();
        list(
            move || lines.with(Vec::len),
            move |at| {
                let line = computed(move || lines.with(|l| l.get(at.index()).cloned()));
                let body = body.clone();
                view().w_full().child(dynamic(move || {
                    let current = line.get();
                    let body = body.clone();
                    untracked(move || {
                        current.map_or_else(|| view().into_element(), |l| body.line_view(l))
                    })
                }))
            },
        )
        .keys(move || lines.with(|l| line_keys(l)))
        .label(tr(keys::READER_STACKED_TITLE))
        .estimated_item_size(px(if is_desktop() { 40.0 } else { 56.0 }))
        .content_padding_bottom(px(if is_desktop() { 12.0 } else { 24.0 }))
        .keyboard_dismiss_mode(KeyboardDismissMode::Interactive)
        .on_press(dismiss_keyboard)
        .flex_1()
        .into_element()
    }

    fn selection_column(&self) -> AnyElement {
        let stack = self.picker.stack;
        let prefs = self.prefs;
        scroll()
            .flex_1()
            .child(dynamic(move || {
                let ids = stack.ids();
                untracked(move || {
                    let mut items = vec![section_heading(
                        tr(keys::READER_STACKED_SELECTED).into(),
                        (!ids.is_empty()).then_some(stack),
                    )];
                    if ids.is_empty() {
                        items.push(
                            text(t(keys::READER_STACKED_NONE_SELECTED))
                                .text_sm()
                                .px(px(inset()))
                                .py_2()
                                .text_color(tokens::muted_text)
                                .into_element(),
                        );
                        return view().children(items).into_element();
                    }
                    items.push(show_row(stack));
                    let last = ids.len() - 1;
                    for (i, id) in ids.iter().enumerate() {
                        if let Some(t) = catalogue::translation(id) {
                            items.push(selected_row(stack, t.id.as_str(), i == 0, i == last));
                        }
                    }
                    items.push(display_block(stack, prefs));
                    view().pb_4().children(items).into_element()
                })
            }))
            .into_element()
    }
}

fn search_field(query: Signal<String>) -> AnyElement {
    let placeholder = tr(keys::READER_STACKED_SEARCH_PLACEHOLDER);
    if crate::ui::native_kit::on_ios() || crate::ui::native_kit::on_macos() {
        return crate::ui::native_kit::native_text_field(query, placeholder, true);
    }
    text_field(query, placeholder)
        .return_key_type(ReturnKeyType::Search)
        .on_submit(|_: &str| dismiss_keyboard())
        .w_full()
        .into_element()
}

fn picker_body(picker: Picker, prefs: ReaderStore) -> AnyElement {
    let body = Body {
        picker: picker.clone(),
        prefs,
        query: signal(String::new()),
        priority: Rc::new(detect_priority()),
    };
    let open = picker.open;
    let desktop = is_desktop();
    let title = text(t(keys::READER_STACKED_TITLE))
        .when(desktop, |t| t.text_base())
        .when(!desktop, |t| t.text_lg())
        .font_weight(FontWeight::SEMIBOLD)
        .number_of_lines(1)
        .role(nsh_core::element::AccessibilityRole::Header)
        .text_color(move || nsh_base::theme().foreground);
    let done = button_with(
        t(keys::READER_TRANSLATIONS_DONE),
        ButtonVariant::Ghost,
        ButtonSize::Medium,
        false,
        None,
        move || open.set(false),
    );
    if desktop {
        return view()
            .flex_1()
            .label(tr(keys::READER_STACKED_TITLE))
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .px_4()
                    .py_3()
                    .border_b_1()
                    .border_color(move || nsh_base::theme().border)
                    .child(title.flex_shrink_0())
                    .child(view().flex_1())
                    .child(view().w(px(280.0)).child(search_field(body.query)))
                    .child(done),
            )
            .child(
                view()
                    .flex_1()
                    .flex_row()
                    .child(
                        view()
                            .w(px(300.0))
                            .flex_shrink_0()
                            .border_e(px(1.0))
                            .border_e_color(move || nsh_base::theme().border)
                            .bg(tokens::background_subtle)
                            .child(body.selection_column()),
                    )
                    .child(view().flex_1().min_w(px(0.0)).child(body.list(false))),
            )
            .into_element();
    }
    view()
        .flex_1()
        .label(tr(keys::READER_STACKED_TITLE))
        .child(
            view()
                .w_full()
                .px_4()
                .pt_3()
                .pb_2()
                .gap_3()
                .on_press(dismiss_keyboard)
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .min_h(px(44.0))
                        .child(title.flex_1().min_w(px(0.0)))
                        .child(done),
                )
                .child(search_field(body.query)),
        )
        .child(body.list(true))
        .into_element()
}

#[derive(Debug, Clone, Copy)]
pub enum Trigger {
    Label,
    Icon,
    External(Signal<bool>),
}

pub const SYMBOL: &str = "character.book.closed";

const LANGUAGES: &str = lucide!(
    r#"<path d="m5 8 6 6"/><path d="m4 14 6-6 2-3"/><path d="M2 5h12"/><path d="M7 2h1"/><path d="m22 22-5-10-5 10"/><path d="M14 18h6"/>"#
);

fn hidden_badge(hidden: impl Fn() -> usize + 'static) -> AnyElement {
    dynamic(move || {
        let n = hidden();
        if n == 0 {
            return view().into_element();
        }
        view()
            .min_w(px(18.0))
            .h(px(18.0))
            .px_1()
            .items_center()
            .justify_center()
            .rounded_full()
            .bg(move || nsh_base::theme().primary)
            .child(
                text(n.to_string())
                    .text_xs()
                    .tabular_nums()
                    .text_color(move || nsh_base::theme().primary_foreground),
            )
            .into_element()
    })
    .into_element()
}

fn label_trigger(open: Signal<bool>, hidden: impl Fn() -> usize + 'static) -> AnyElement {
    super::rows::row_feedback(pressable_card(
        tr(keys::READER_TRANSLATIONS_OPEN),
        move || open.set(true),
    ))
    .flex_row()
    .items_center()
    .gap_2()
    .px_3()
    .py(move || px(if is_desktop() { 2.0 } else { 6.0 }))
    .min_h(move || px(if is_desktop() { 28.0 } else { 36.0 }))
    .border_1()
    .border_color(move || nsh_base::theme().border)
    .bg(crate::ui::tokens::surface)
    .hover(|s| s.border_color(crate::ui::tokens::border_strong))
    .child(
        text(t(keys::READER_TRANSLATIONS_OPEN))
            .text_sm()
            .font_weight(FontWeight::MEDIUM)
            .text_color(move || nsh_base::theme().foreground),
    )
    .child(hidden_badge(hidden))
    .into_element()
}

fn badge_corner(v: nsh_core::element::View) -> nsh_core::element::View {
    if crate::stores::locale::is_rtl() {
        return v.left(px(2.0));
    }
    v.right(px(2.0))
}

fn icon_trigger(open: Signal<bool>, hidden: impl Fn() -> usize + 'static) -> AnyElement {
    view()
        .child(icon_svg_button(
            LANGUAGES,
            tr(keys::READER_TRANSLATIONS_OPEN),
            move || open.set(true),
        ))
        .child(
            badge_corner(view().absolute().top(px(4.0)))
                .pointer_events(nsh_core::PointerEvents::None)
                .child(hidden_badge(hidden)),
        )
        .into_element()
}

pub fn translation_button(
    link: ReaderLink,
    top: Signal<Option<(u16, u16)>>,
    prefs: ReaderStore,
    go: impl Fn(ReaderLink) + 'static,
    trigger: Trigger,
) -> AnyElement {
    let stack = StackStore::get();
    let open = match trigger {
        Trigger::External(open) => open,
        Trigger::Label | Trigger::Icon => signal(false),
    };
    if cfg!(debug_assertions) && std::env::var_os("EQ_OPEN_TRANSLATIONS").is_some() {
        open.set(true);
    }
    let was_open = stored(false);
    effect(move || {
        let now = open.get();
        if was_open.replace(now) && !now {
            dismiss_keyboard();
        }
    });
    let route_id = link.target.translation.as_ref().map(TranslationRef::id);
    let hidden = move || {
        stack
            .active_ids()
            .iter()
            .filter(|id| Some(*id) != route_id.as_ref())
            .count()
    };
    let held = stored(link);
    let go: Rc<dyn Fn(String)> = Rc::new(move |id: String| {
        let next = held.with(|l| link_for(l, &id, top.get_untracked()));
        go(next);
    });
    let picker = Picker {
        stack,
        recents: RecentsStore::get(),
        quran: crate::app::quran_store(),
        open,
        expanded: signal(Vec::new()),
        go,
    };
    let shown = match trigger {
        Trigger::Label => Some(label_trigger(open, hidden)),
        Trigger::Icon => Some(icon_trigger(open, hidden)),
        Trigger::External(_) => None,
    };
    view()
        .flex_shrink_0()
        .child(shown)
        .child(dialog_sheet(
            open,
            move || open.set(false),
            move || picker_body(picker.clone(), prefs),
        ))
        .into_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_folds_diacritics_and_typos() {
        assert_eq!(normalize("García"), "garcia");
        assert!(token_hits_word("englsh", "english"));
        assert!(token_hits_word("sahih", "saheeh"));
        assert!(!token_hits_word("eng", "german"));
    }

    #[test]
    fn region_tables_parse() {
        assert_eq!(region_languages("PK"), vec!["ur", "pa", "sd", "ps"]);
        assert_eq!(country_from_time_zone("Asia/Kabul").as_deref(), Some("AF"));
        let p = language_priority(&["ur-PK".into()], &["PK".into()]);
        assert_eq!(&p[..3], &["ur", "en", "pa"]);
        assert_eq!(p.last().map(String::as_str), Some("ar"));
    }
}
