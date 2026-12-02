//! Result rendering (`ResultSection.svelte`, `AyahResult.svelte`): a
//! section per source with its count, rows of verbatim text with the
//! matched spans lit, load more, retry, and the gated notes. The two
//! highlighted-text builders are shared with the command palette.

use eq_core::{
    i18n::keys,
    quran::{
        catalogue::{self, Direction},
        meta::meta,
    },
    routes::{ReaderLink, ReaderScope, ReaderTarget, TranslationRef},
    search::{Highlight, HitKind, SearchHit, highlights::highlight_segments},
};
use nsh_base::theme;
use nsh_core::{LineHeight, element::WritingDirection, prelude::*};

use super::engine::{Engine, Phase, Section};
use crate::{
    shell::{nav, routes::Route},
    stores::{
        locale::{t, t_args},
        reader::ReaderStore,
    },
    ui::{
        arabic::QuranScript,
        button::{ButtonSize, ButtonVariant, button_with},
        layout::{pressable_card, skeleton_of},
        motion,
        text::{muted, section_title},
        tokens,
    },
};

/// A verse's text with the matched spans lit, set as the Quran is
/// (right to left, the reader's face). The bytes go out verbatim; the
/// spans only cut them.
pub(crate) fn highlighted_quran(text: String, highlights: &[Highlight], size: f32) -> Text {
    let style = ReaderStore::get().style_for(QuranScript::Uthmani);
    let mut paragraph = text_frame(writing(true))
        .font_family(SharedString::from(style.family()))
        .font_weight(style.font.weight())
        .text_size(px(size))
        .line_height(LineHeight::Multiple(1.9))
        .text_color(tokens::quran_foreground);
    for (piece, lit) in pieces(&text, highlights) {
        paragraph = paragraph.child(span(piece, lit));
    }
    paragraph
}

/// A translation's text with the matched spans lit, in its direction.
pub(crate) fn highlighted_text(text: String, highlights: &[Highlight], rtl: bool) -> Text {
    let mut paragraph = text_frame(writing(rtl))
        .text_sm()
        .text_color(tokens::translation_foreground);
    for (piece, lit) in pieces(&text, highlights) {
        paragraph = paragraph.child(span(piece, lit));
    }
    paragraph
}

fn writing(rtl: bool) -> WritingDirection {
    if rtl {
        WritingDirection::Rtl
    } else {
        WritingDirection::Ltr
    }
}

fn text_frame(direction: WritingDirection) -> Text {
    text("").writing_direction(direction)
}

fn pieces(text: &str, highlights: &[Highlight]) -> Vec<(String, bool)> {
    highlight_segments(text, highlights)
        .into_iter()
        .map(|s| (s.text(text).to_owned(), s.highlighted))
        .collect()
}

fn span(piece: String, lit: bool) -> Text {
    let run = text(piece);
    if !lit {
        return run;
    }
    run.text_color(move || theme().primary)
        .bg(tokens::gold_soft)
}

/// Whether translation `id` reads right to left.
pub(crate) fn is_rtl(id: &str) -> bool {
    catalogue::translation(id).is_some_and(|t| t.direction == Direction::Rtl)
}

/// The reader at `surah:ayah`, in the section's source.
pub(crate) fn verse_link(section: &str, surah: u16, ayah: u16) -> Option<ReaderLink> {
    meta().surah_local_page_for_ayah(surah, ayah)?;
    let translation = (section != super::engine::ARABIC).then(|| TranslationRef::from_id(section));
    Some(ReaderLink::new(ReaderTarget {
        scope: ReaderScope::Surah(surah),
        translation,
        ayah: Some(ayah),
    }))
}

fn open(section: &str, surah: u16, ayah: u16) {
    if let Some(link) = verse_link(section, surah, ayah) {
        nav::open(Route::Reader(link));
    }
}

fn heading(section: &Section) -> SharedString {
    if section.is_arabic() {
        return SharedString::from(crate::stores::locale::tr(keys::SEARCH_SECTION_QURAN));
    }
    match catalogue::peek_translation_name(&section.id) {
        Some(name) => SharedString::from(name),
        None => SharedString::from(section.id.clone()),
    }
}

/// A result card's feedback: the hover and press colors ease in over
/// [`motion::FAST`]; touch screens add the small press (desktops darken
/// without moving, as their controls do).
pub(super) fn card_feedback(card: nsh_base::ButtonElement) -> nsh_base::ButtonElement {
    let touch = !is_desktop();
    motion::eased(card).active(move |s| {
        if touch && !reduce_motion() {
            return motion::pressed(s);
        }
        s
    })
}

fn hit_label(hit: &SearchHit) -> String {
    let name = meta()
        .surah(hit.surah)
        .map(|s| s.name.clone())
        .unwrap_or_default();
    if hit.kind == HitKind::Opener {
        return name;
    }
    format!("{name} {}:{}", hit.surah, hit.ayah)
}

fn hit_row(section_id: String, hit: SearchHit) -> AnyElement {
    let label = hit_label(&hit);
    let (surah, ayah) = (hit.surah, hit.ayah);
    let arabic = section_id == super::engine::ARABIC;
    let rtl = arabic || is_rtl(&section_id);
    let body = if arabic {
        highlighted_quran(hit.text.clone(), &hit.highlights, 26.0)
    } else {
        highlighted_text(hit.text.clone(), &hit.highlights, rtl)
    };
    let id = section_id.clone();
    card_feedback(pressable_card(label.clone(), move || {
        open(&id, surah, ayah)
    }))
    .gap_2()
    .child(
        text(label)
            .text_xs()
            .font_weight(FontWeight::MEDIUM)
            .text_color(tokens::muted_text),
    )
    .child(body.w_full())
    .into_element()
}

fn count_line(total: usize) -> impl IntoElement {
    muted(t_args(keys::SEARCH_COUNT, move || {
        vec![("count", (total as i64).into())]
    }))
}

/// One line of the results, flattened so the search page is one
/// `virtual_list`: a prompt (why nothing shows yet), or per section its
/// heading, then its state's lines (skeletons, the gated note, the hits,
/// no results, the retry line, load more).
#[derive(Clone, PartialEq)]
pub(super) enum Line {
    /// The picker's language heading (the picker's top is in the header).
    PickLang {
        language: String,
    },
    /// One translation of the picker, ticked when selected.
    PickEntry {
        id: String,
        selected: bool,
    },
    /// The picker's filter matched nothing.
    PickNone,
    /// The picker's foot: Manage storage, and the frame's bottom edge.
    PickEnd,
    /// Recents and the nav and surah suggestions (each its own block).
    Suggestions {
        recents: usize,
        nav: usize,
        surahs: usize,
    },
    /// An English query with no translation to search: the offer of one,
    /// `picked` the selection, `downloading` while one is being fetched.
    Offer {
        picked: Vec<String>,
        downloading: bool,
    },
    Prompt(eq_core::i18n::Key),
    Head {
        id: String,
        title: SharedString,
        count: Option<usize>,
        first: bool,
    },
    Skeleton {
        id: String,
        at: u8,
    },
    Gated {
        id: String,
    },
    Hit {
        section: String,
        at: usize,
        hit: SearchHit,
    },
    NoResults {
        id: String,
    },
    Failed {
        id: String,
    },
    More {
        id: String,
        loading: bool,
    },
}

impl Line {
    /// The line's identity: hits by their place in their section (pages
    /// only append), the rest by their section.
    pub(super) fn key(&self) -> String {
        match self {
            Self::PickLang { language } => format!("pl:{language}"),
            Self::PickEntry { id, .. } => format!("pe:{id}"),
            Self::PickNone => "pn".to_owned(),
            Self::PickEnd => "pend".to_owned(),
            Self::Suggestions {
                recents,
                nav,
                surahs,
            } => format!("suggest:{recents}:{nav}:{surahs}"),
            Self::Offer { .. } => "offer".to_owned(),
            Self::Prompt(_) => "prompt".to_owned(),
            Self::Head { id, .. } => format!("h:{id}"),
            Self::Skeleton { id, at } => format!("s:{id}:{at}"),
            Self::Gated { id } => format!("g:{id}"),
            Self::Hit { section, at, .. } => format!("r:{section}:{at}"),
            Self::NoResults { id } => format!("n:{id}"),
            Self::Failed { id } => format!("f:{id}"),
            Self::More { id, .. } => format!("m:{id}"),
        }
    }
}

/// `section`'s lines, in the order its body shows them.
fn section_lines(section: &Section, first: bool, out: &mut Vec<Line>) {
    let done = section.phase == Phase::Done || section.phase == Phase::More;
    out.push(Line::Head {
        id: section.id.clone(),
        title: heading(section),
        count: done.then_some(section.total),
        first,
    });
    let hits = |out: &mut Vec<Line>| {
        out.extend(section.hits.iter().enumerate().map(|(at, hit)| Line::Hit {
            section: section.id.clone(),
            at,
            hit: hit.clone(),
        }));
    };
    match section.phase {
        Phase::Loading => {
            out.extend((0..3).map(|at| Line::Skeleton {
                id: section.id.clone(),
                at,
            }));
        }
        Phase::Gated => out.push(Line::Gated {
            id: section.id.clone(),
        }),
        Phase::Error => {
            hits(out);
            out.push(Line::Failed {
                id: section.id.clone(),
            });
        }
        Phase::Done | Phase::More => {
            if section.hits.is_empty() {
                out.push(Line::NoResults {
                    id: section.id.clone(),
                });
            } else {
                hits(out);
            }
            let loading = section.phase == Phase::More;
            if section.can_load_more() || loading {
                out.push(Line::More {
                    id: section.id.clone(),
                    loading,
                });
            }
        }
    }
}

/// The lines of the sections `ids`, in that order.
pub(super) fn lines(engine: Engine, ids: &[String]) -> Vec<Line> {
    let mut out = Vec::new();
    engine.sections.with(|list| {
        for id in ids {
            if let Some(section) = list.iter().find(|s| &s.id == id) {
                section_lines(section, out.is_empty(), &mut out);
            }
        }
    });
    out
}

/// The idle and empty states, faded up as they come in. Remade only when
/// the message changes, so typing does not replay it.
fn prompt(message: eq_core::i18n::Key) -> AnyElement {
    let enter = motion::entering();
    view()
        .w_full()
        .bind_motion(&enter)
        .child(crate::ui::layout::empty_state(
            Some(crate::ui::icons::SEARCH),
            t(keys::SEARCH_TITLE),
            t(message),
            None,
        ))
        .into_element()
}

fn retry_line(engine: Engine, id: String) -> AnyElement {
    view()
        .flex_row()
        .items_center()
        .gap_3()
        .child(muted(t(keys::SEARCH_ERROR_SECTION)))
        .child(button_with(
            t(keys::SEARCH_RETRY),
            ButtonVariant::Outline,
            ButtonSize::Small,
            false,
            None,
            move || engine.retry(&id),
        ))
        .into_element()
}

fn more_button(engine: Engine, id: String, loading: bool) -> AnyElement {
    let label = if loading {
        keys::SEARCH_LOADING_MORE
    } else {
        keys::SEARCH_LOAD_MORE
    };
    view()
        .flex_row()
        .child(button_with(
            t(label),
            ButtonVariant::Outline,
            ButtonSize::Small,
            loading,
            None,
            move || engine.load_more(&id),
        ))
        .into_element()
}

/// What one line draws. Hits differ in their spans, so a cell is remade
/// when its line changes (the list keeps cells by key, so a line that
/// stays keeps its cell).
fn line_view(
    engine: Engine,
    line: Line,
    picker_open: Signal<bool>,
    suggestions: impl Fn() -> AnyElement,
) -> AnyElement {
    match line {
        Line::PickLang { language } => super::picker::lang_line(language),
        Line::PickEntry { id, selected } => super::picker::entry_line(&id, selected),
        Line::PickNone => super::picker::none_line(),
        Line::PickEnd => super::picker::end_line(),
        Line::Suggestions { .. } => suggestions(),
        Line::Offer {
            picked,
            downloading,
        } => view()
            .pt_6()
            .child(super::picker::offer(&picked, downloading, picker_open))
            .into_element(),
        Line::Prompt(message) => view().pt_6().child(prompt(message)).into_element(),
        Line::Head {
            title,
            count,
            first,
            ..
        } => view()
            .flex_row()
            .items_center()
            .justify_between()
            .gap_3()
            // 24pt above the first section, 32pt between sections.
            .style_when(first, |s| s.pt_6())
            .style_when(!first, |s| s.pt_8())
            .child(section_title(title))
            .child(count.map(count_line))
            .into_element(),
        Line::Skeleton { .. } => view().pt_3().child(skeleton_of(64.0)).into_element(),
        Line::Gated { .. } => view()
            .pt_3()
            .child(muted(t(keys::SEARCH_ARABIC_ONLY_NOTE)))
            .into_element(),
        Line::Hit { section, at, hit } => view()
            .style_when(at == 0, |s| s.pt_3())
            .style_when(at > 0, |s| s.pt_2())
            .child(hit_row(section, hit))
            .into_element(),
        Line::NoResults { .. } => view()
            .pt_3()
            .child(muted(t(keys::SEARCH_NO_RESULTS)))
            .into_element(),
        Line::Failed { id } => view().pt_3().child(retry_line(engine, id)).into_element(),
        Line::More { id, loading } => view()
            .pt_3()
            .child(more_button(engine, id, loading))
            .into_element(),
    }
}

/// The cell at one position of the results list.
pub(super) fn line_cell(
    engine: Engine,
    lines: Memo<Vec<Line>>,
    at: Position,
    picker_open: Signal<bool>,
    suggestions: impl Fn() -> AnyElement + Copy + 'static,
) -> impl IntoElement {
    let line = computed(move || lines.with(|l| l.get(at.index()).cloned()));
    view()
        .w_full()
        .text_color(move || theme().foreground)
        .child(dynamic(move || {
            let current = line.get();
            untracked(|| {
                current.map_or_else(
                    || view().into_element(),
                    |l| line_view(engine, l, picker_open, suggestions),
                )
            })
        }))
}
