//! The reader's rows (web `VerseRow.svelte`, `ReadingAyah.svelte`,
//! `IndoPakAyah.svelte`, the surah header of `ReaderHeader.svelte` and the
//! range readers' group bands). Every Quran string goes to the screen as
//! stored: tajweed runs and IndoPak word pieces are verbatim slices of the
//! row; ornaments and separators are spans beside the text, never in it.
//!
//! Seam for the verse-tools / word-view / translations slice:
//! [`verse_row`] takes `extra_lanes` (more elements under the lanes) and
//! `actions` (the row's tool strip).

use eq_core::i18n::{self, keys};
use eq_core::quran::{
    meta::{DivisionPosition, Place, SajdaKind, meta},
    types::QuranScript as Script,
    view::{
        VerseView,
        tajweed::{TajweedSegment, is_tajweed_script, parse_tajweed_segments},
    },
};
use nsh_core::LineHeight;
use nsh_core::element::{AnyElement, Text, View, WritingDirection};
use nsh_core::prelude::*;

use super::model::{LaneText, Opener, position_of};
use crate::{
    stores::{
        locale::{locale, t, t_args, tr},
        reader::ReaderStore,
    },
    ui::{
        arabic::{
            ArabicSegment, ArabicStyle, HAFS_FAMILY, QuranScript, arabic_digits, ayah_ornament,
            ayah_text,
        },
        motion,
        popups::span_card_of,
        tokens::{self, TajweedClass},
    },
};

/// The app's text script of an edition (the style only tells IndoPak apart).
pub fn ui_script(script: Script) -> QuranScript {
    match script {
        Script::SimpleClean => QuranScript::SimpleClean,
        Script::IndoPak => QuranScript::IndoPak,
        Script::Tajweed => QuranScript::Tajweed,
        Script::Uthmani | Script::Translation => QuranScript::Uthmani,
    }
}

fn segment(s: TajweedSegment) -> ArabicSegment {
    let class = s.rule.and_then(|r| TajweedClass::from_letter(r.letter()));
    ArabicSegment {
        text: s.text.into(),
        class,
    }
}

/// Runs of verbatim text: tajweed runs, or the whole text as one run.
fn runs_of(text: &str, script: Script) -> Vec<ArabicSegment> {
    if is_tajweed_script(script) {
        return parse_tajweed_segments(text)
            .into_iter()
            .map(segment)
            .collect();
    }
    vec![ArabicSegment::plain(text.to_owned())]
}

/// The ornament's whitespace and sign spacing: kept in the text, drawn
/// zero-width (`.indopak-space { font-size: 0 }`).
fn zero_width(s: String) -> Text {
    text(s).text_size(px(0.01))
}

/// One verse's Arabic with its ayah-end ornament (`ReadingAyah`).
/// IndoPak follows `IndoPakAyah`: body words, the final word, the end
/// sign's marks (their source spaces drawn zero-width), then the IndoPak
/// medallion with Urdu digits after the sign.
pub fn arabic_of(verse: &VerseView, prefs: ReaderStore) -> Text {
    let script = ui_script(verse.script);
    let style = move || prefs.style_for(script);
    let Some(ending) = verse.indopak() else {
        return ayah_text(runs_of(&verse.body, verse.script), None, style).child(ornament(
            verse.surah,
            verse.ayah,
            script,
            style,
        ));
    };
    let mut paragraph = ayah_text(
        vec![
            ArabicSegment::plain(ending.body.clone()),
            ArabicSegment::plain(ending.last_word_text.clone()),
        ],
        None,
        style,
    );
    if !ending.last_word_space.is_empty() {
        paragraph = paragraph.child(zero_width(ending.last_word_space.clone()));
    }
    let annotated: String = ending
        .annotations
        .iter()
        .map(|a| format!("{}{}", a.mark, a.space))
        .collect();
    let tail = format!("{}{}", ending.sign, ending.following);
    if annotated == tail {
        for a in &ending.annotations {
            paragraph = paragraph.child(text(a.mark.clone()));
            if !a.space.is_empty() {
                paragraph = paragraph.child(zero_width(a.space.clone()));
            }
        }
    } else if !tail.is_empty() {
        paragraph = paragraph.child(text(tail));
    }
    paragraph.child(ornament(
        verse.surah,
        verse.ayah,
        QuranScript::IndoPak,
        style,
    ))
}

/// The ayah-end ornament with its card (`AyahOrnament`): the glyph as
/// [`ayah_ornament`] draws it; the card is built only when it opens.
fn ornament(
    surah: u16,
    ayah: u16,
    script: QuranScript,
    style: impl Fn() -> ArabicStyle + Copy + 'static,
) -> Text {
    span_card_of(ayah_ornament(u32::from(ayah), script, style), move || {
        ornament_card(surah, ayah)
    })
}

/// The card's content: "Al-Baqarah 2:255 The Cow", "البقرة · ٢:٢٥٥",
/// "Medinan · Page 42 · Juz 3 · Hizb 5", and the sajda's kind when the
/// verse has one.
fn ornament_card(surah: u16, ayah: u16) -> AnyElement {
    let key = format!("{surah}:{ayah}");
    let Some(entry) = meta().surah(surah) else {
        return text(key)
            .text_size(px(12.5))
            .text_color(tokens::muted_text)
            .into_element();
    };
    let place = place_label(entry.place);
    let position = position_of(surah, ayah);
    let sajda = meta().sajda_at(surah, ayah).map(|s| sajda_label(s.kind));
    view()
        .items_start()
        .gap(px(6.0))
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .items_baseline()
                .gap_x(px(8.0))
                .child(
                    text(entry.name.clone())
                        .text_size(px(13.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(move || nsh_base::theme().foreground),
                )
                .child(
                    text(key)
                        .text_size(px(12.5))
                        .tabular_nums()
                        .text_color(tokens::muted_text),
                )
                .child(
                    text(entry.meaning.clone())
                        .text_xs()
                        .text_color(tokens::muted_text),
                ),
        )
        .child(
            text(format!(
                "{} · {}:{}",
                entry.arabic,
                arabic_digits(u32::from(surah)),
                arabic_digits(u32::from(ayah))
            ))
            .font_family(HAFS_FAMILY)
            .writing_direction(WritingDirection::Rtl)
            .text_size(px(15.0))
            .text_color(move || nsh_base::theme().foreground),
        )
        .child(
            text(move || {
                let mut out = tr(place).to_owned();
                if let Some(p) = position {
                    out.push_str(" · ");
                    out.push_str(&position_label(p));
                }
                SharedString::from(out)
            })
            .text_size(px(11.5))
            .text_color(tokens::muted_text),
        )
        .child(sajda.map(|label| {
            view()
                .mt(px(2.0))
                .px_2()
                .py_1()
                .rounded(tokens::radius_sm)
                .bg(tokens::primary_soft)
                .child(
                    text(t(label))
                        .text_size(px(11.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(move || nsh_base::theme().foreground),
                )
        }))
        .into_element()
}

/// "Page 42 · Juz 3 · Hizb 5" in the current locale (`positionLabel`).
fn position_label(p: DivisionPosition) -> String {
    let l = locale();
    let part = |key, name, n: u16| i18n::tr_args(l, key, &[(name, i64::from(n).into())]);
    format!(
        "{} · {} · {}",
        part(keys::READER_POSITION_PAGE, "page", p.global_page),
        part(keys::READER_POSITION_JUZ, "juz", u16::from(p.juz)),
        part(keys::READER_POSITION_HIZB, "hizb", u16::from(p.hizb)),
    )
}

fn sajda_label(kind: SajdaKind) -> eq_core::i18n::Key {
    match kind {
        SajdaKind::Obligatory => keys::SEARCH_NAV_SAJDA_OBLIGATORY,
        SajdaKind::Recommended => keys::SEARCH_NAV_SAJDA_RECOMMENDED,
    }
}

/// A translation lane (`StackedLanes`): verbatim text in the reader's
/// translation size, its declared direction, 1.85 line height.
pub fn lane(lane: &LaneText, prefs: ReaderStore, labelled: bool) -> View {
    let rtl = lane.rtl;
    let size = move || {
        let base = prefs.translation_size();
        px(if rtl { base * 1.2 } else { base })
    };
    let line = if rtl { 2.05 } else { 1.85 };
    view()
        .gap_1()
        .when(labelled, |v| {
            v.child(
                text(lane.name.clone())
                    .text_xs()
                    .text_color(tokens::muted_text),
            )
        })
        .child(
            text(lane.text.clone())
                .writing_direction(if rtl {
                    WritingDirection::Rtl
                } else {
                    WritingDirection::Ltr
                })
                .text_size(size)
                .line_height(LineHeight::Multiple(line))
                .text_color(tokens::translation_foreground),
        )
}

/// A pressable list row's feedback in the reader's pickers: colors ease
/// over [`motion::FAST`]; desktops tint under the pointer and darken while
/// pressed, without moving; touch screens give the small press.
pub fn row_feedback(row: nsh_base::ButtonElement) -> nsh_base::ButtonElement {
    let row = motion::eased(row);
    if is_desktop() {
        return row
            .hover(|s| s.bg(tokens::surface_hover))
            .active(|s| s.bg(tokens::primary_soft));
    }
    row.active(|s| {
        if reduce_motion() {
            return s;
        }
        motion::pressed(s)
    })
}

/// The verse row's hover fill: half the quiet hover tint, so a long
/// verse never reads as selected.
fn verse_hover() -> AdaptiveColor {
    tokens::surface_hover().opacity(0.5)
}

/// One verse (Ayah-by-Ayah). `actions` is the row's tool strip (verse
/// tools slice), `extra_lanes` more content under the lanes (word view,
/// stacked-lane states).
pub fn verse_row(
    verse: &VerseView,
    lanes: &[LaneText],
    prefs: ReaderStore,
    actions: Option<AnyElement>,
    extra_lanes: Vec<AnyElement>,
) -> View {
    let labelled = lanes.len() > 1;
    // The verse under the pointer lifts a shade so the eye keeps its
    // place and its tools read as its own. Style only: the reader's cells
    // are recycled. Touch rows take no press (the row itself is not a
    // control; its tools are).
    motion::eased(view())
        .w_full()
        .px_4()
        .pt_3()
        .pb_6()
        .gap_4()
        .border_b_1()
        .border_color(tokens::reader_divider)
        .hover(|s| s.bg(verse_hover))
        .label(verse.key.clone())
        .child(
            // The verse's number leading, its tools trailing, on one line.
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .min_h(px(if is_desktop() { 28.0 } else { 44.0 }))
                .child(
                    text(verse.key.clone())
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .tabular_nums()
                        .flex_shrink_0()
                        .text_color(tokens::foreground_secondary),
                )
                .child(actions),
        )
        .child(arabic_of(verse, prefs).w_full())
        .children(lanes.iter().map(|l| lane(l, prefs, labelled)))
        .children(extra_lanes)
}

/// Reading: the verses of one page as one justified paragraph, each with
/// its ornament, a space between them.
pub fn flow_row(verses: &[VerseView], prefs: ReaderStore) -> View {
    let script = verses
        .first()
        .map_or(QuranScript::Uthmani, |v| ui_script(v.script));
    let style = move || prefs.style_for(script);
    let mut paragraph = text("")
        .writing_direction(WritingDirection::Rtl)
        .text_size(move || px(style().drawn_size()))
        .line_height(move || LineHeight::Multiple(style().line_height))
        .text_color(tokens::quran_foreground);
    for (i, verse) in verses.iter().enumerate() {
        if i > 0 {
            paragraph = paragraph.child(text(" "));
        }
        paragraph = paragraph.child(arabic_of(verse, prefs));
    }
    view().w_full().px_4().py_3().child(paragraph.w_full())
}

fn place_label(place: Place) -> eq_core::i18n::Key {
    match place {
        Place::Meccan => keys::SEARCH_NAV_PLACE_MECCAN,
        Place::Medinan => keys::SEARCH_NAV_PLACE_MEDINAN,
    }
}

/// The opener (bismillah) above verse 1, verbatim from the source's
/// normalization; tajweed keeps its colours.
fn opener_view(opener: &Opener, prefs: ReaderStore) -> View {
    let script = ui_script(opener.normalization.script);
    let style = move || ArabicStyle {
        ..prefs.style_for(script)
    };
    view().w_full().items_center().py_4().child(ayah_text(
        runs_of(&opener.raw, opener.normalization.script),
        None,
        style,
    ))
}

/// A surah's band (`ReaderHeader` strip): number, name, Arabic name,
/// "Meccan · 286 ayahs" (and Play surah on phones), then the opener when
/// the run starts at verse 1.
pub fn surah_header(surah: u16, opener: Option<&Opener>, prefs: ReaderStore) -> View {
    let Some(s) = meta().surah(surah) else {
        return view();
    };
    let count = s.ayah_count;
    let place = place_label(s.place);
    let meta_line = t_args(keys::READER_INDEX_AYAH_COUNT, move || {
        vec![("count", i64::from(count).into())]
    });
    // The surah's number in a quiet disc, its name over "Medinan · 286
    // ayahs", the Arabic name trailing; a phone's Play surah under them
    // (the desktops' toolbar has it).
    let play = (!is_desktop())
        .then(|| {
            crate::features::audio::surah_action_with(
                crate::ui::button::ButtonVariant::Secondary,
                move || Some(surah),
            )
        })
        .flatten();
    view()
        .w_full()
        .px_4()
        .pt_6()
        .pb_4()
        .gap_4()
        .border_b_1()
        .border_color(tokens::reader_divider)
        .child(
            view()
                .w_full()
                .flex_row()
                .items_center()
                .gap_3()
                .child(
                    view()
                        .size(px(36.0))
                        .flex_shrink_0()
                        .rounded_full()
                        .items_center()
                        .justify_center()
                        .bg(tokens::primary_soft)
                        .child(
                            text(surah.to_string())
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .tabular_nums()
                                .text_color(move || nsh_base::theme().primary),
                        ),
                )
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .gap(px(2.0))
                        .child(
                            // The header for screen readers is the name
                            // alone: a header band would swallow Play.
                            text(s.name.clone())
                                .text_lg()
                                .font_weight(FontWeight::SEMIBOLD)
                                .number_of_lines(1)
                                .role(AccessibilityRole::Header)
                                .text_color(move || nsh_base::theme().foreground),
                        )
                        .child(
                            text(move || {
                                format!("{} · {}", crate::stores::locale::tr(place), meta_line())
                            })
                            .text_sm()
                            .number_of_lines(1)
                            .text_color(tokens::muted_text),
                        ),
                )
                .child(
                    text(s.arabic.clone())
                        .writing_direction(WritingDirection::Rtl)
                        .font_family(HAFS_FAMILY)
                        .text_2xl()
                        .flex_shrink_0()
                        .text_color(move || nsh_base::theme().foreground),
                ),
        )
        .child(play.map(|p| view().flex_row().child(p)))
        .child(opener.map(|o| opener_view(o, prefs)))
}
