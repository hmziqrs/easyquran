//! Search page (PARITY E1, E2, E4, E5; `routes/(application)/search/**`).
//! Contract: `pub fn page() -> impl IntoElement`. The command palette's
//! sources (E3) live in `shell::palette` over `eq_core::search::palette`.
//!
//! The query box (with voice input where the platform recognizes speech),
//! the translation picker and chips, local recents, the nav suggestions
//! ("Quick jumps"), the surah suggestions, then one result section per
//! source: Arabic first, then the selected translations in selection order.
//! A result opens the reader at its verse, in the source it was found in.

mod engine;
mod picker;
pub(crate) mod results;
mod voice;

use eq_core::{
    i18n::keys,
    quran::{
        catalogue,
        meta::{Place, meta},
    },
    routes::{ReaderLink, ReaderScope, ReaderTarget, TranslationRef},
    search::{
        latin::contains_arabic_script,
        nav::{NavMatch, NavTarget},
        normalize::MIN_QUERY_LEN,
        palette::sajda_detail,
        recents::resolve_default_selection,
    },
};
use nsh_base::theme;
use nsh_core::prelude::*;

use engine::{ARABIC, Engine};

use crate::{
    app::quran_store,
    shell::{nav, routes::Route},
    stores::{
        locale::{locale, t, tr},
        search::{SearchStore, load_resume},
    },
    ui::{
        chip::filter_chip,
        field::text_field,
        icons::MORE,
        layout::{PAGE_LIST_PAD, page_insets, page_list_end, pressable_card},
        popups::{Action, action_icon_menu},
        text::{label, page_heading},
        tokens,
    },
};

/// Debug builds on macOS: `EQ_SHOT_DIR` starts the window capture hook,
/// `EQ_SEARCH_QUERY` seeds the query and `EQ_SEARCH_T` the selection
/// (for screenshots).
fn dev_hooks() {
    #[cfg(debug_assertions)]
    {
        if let Ok(q) = std::env::var("EQ_SEARCH_QUERY") {
            SearchStore::seed(q);
        }
        // The `?t=` deep link's ids (`parseSearchUrl`).
        if let Ok(t) = std::env::var("EQ_SEARCH_T") {
            SearchStore::get().set_selection(&eq_core::search::recents::searchable_ids(&t));
        }
    }
    crate::features::downloads::dev_capture();
}

fn reader_link(ctx: &Option<TranslationRef>, scope: ReaderScope, ayah: Option<u16>) -> Route {
    Route::Reader(ReaderLink::new(ReaderTarget {
        scope,
        translation: ctx.clone(),
        ayah,
    }))
}

/// Where a nav chip goes, in the suggestions' source (`hrefFor`).
fn nav_route(m: &NavMatch, ctx: &Option<TranslationRef>) -> Option<Route> {
    match m.target {
        NavTarget::Juz(n) => Some(reader_link(ctx, ReaderScope::Juz(n), None)),
        NavTarget::Page(n) => Some(reader_link(ctx, ReaderScope::Page(n), None)),
        NavTarget::Ayah { surah, ayah } | NavTarget::Sajda { surah, ayah, .. } => {
            meta().surah_local_page_for_ayah(surah, ayah)?;
            Some(reader_link(ctx, ReaderScope::Surah(surah), Some(ayah)))
        }
        NavTarget::Surah(s) => Some(reader_link(ctx, ReaderScope::Surah(s), None)),
        NavTarget::Place { .. } => None,
    }
}

fn surah_name(n: u16) -> String {
    meta()
        .surah(n)
        .map_or_else(|| n.to_string(), |s| s.name.clone())
}

fn tr_num(key: eq_core::i18n::Key, name: &'static str, n: i64) -> String {
    eq_core::i18n::tr_args(locale(), key, &[(name, n.into())])
}

/// `labelFor`.
fn nav_label(m: &NavMatch) -> String {
    match m.target {
        NavTarget::Juz(n) => tr_num(keys::SEARCH_NAV_JUZ, "num", i64::from(n)),
        NavTarget::Page(n) => tr_num(keys::SEARCH_NAV_PAGE, "num", i64::from(n)),
        NavTarget::Ayah { surah, ayah } => format!("{} {surah}:{ayah}", surah_name(surah)),
        NavTarget::Sajda {
            surah, ayah, kind, ..
        } => format!(
            "{} {surah}:{ayah} · {}",
            surah_name(surah),
            sajda_detail(kind)
        ),
        NavTarget::Surah(s) => format!("{s}. {}", surah_name(s)),
        NavTarget::Place { place, surah_count } => {
            let name = match place {
                Place::Meccan => tr(keys::SEARCH_NAV_PLACE_MECCAN),
                Place::Medinan => tr(keys::SEARCH_NAV_PLACE_MEDINAN),
            };
            let count = tr_num(keys::SEARCH_NAV_PLACE_COUNT, "count", surah_count as i64);
            format!("{name} · {count}")
        }
    }
}

/// The translation search falls back to: the English one the app ships,
/// so an English query has a text to search from the first launch.
pub(super) const PREFERRED_ENGLISH: &str = "en.sahih";

/// A translation's short name on a chip: its translator, else its name.
fn chip_name(id: &str) -> Option<String> {
    let entry = catalogue::translation(id)?;
    Some(
        entry
            .translator
            .clone()
            .unwrap_or_else(|| entry.name.clone()),
    )
}

/// The query row (the field and the microphone), the voice status under
/// it while there is one, then the selected translations as chips with
/// the picker's toggle at their end (iOS: the toggle is the navigation
/// bar's own button). One row of compact chips, not a column of pills.
fn controls(engine: Engine, picker_open: Signal<bool>) -> impl IntoElement {
    let query = signal(String::new());
    // The box follows the engine (recents, voice, the seed) and drives it.
    effect(move || {
        let input = engine.input.get();
        if query.get_untracked() != input {
            query.set(input);
        }
    });
    effect(move || {
        let typed = query.get();
        if engine.input.get_untracked() != typed {
            engine.run(typed);
        }
    });
    let store = SearchStore::get();
    // iOS: the system search field across the row, and the translation
    // filter as the navigation bar's own button.
    let ios = crate::ui::native_kit::on_ios() && !is_desktop();
    if ios {
        crate::shell::page::set_header_items(move || {
            vec![
                nsh_core::element::header::HeaderItem::symbol("line.3.horizontal.decrease.circle")
                    .key("search-translations")
                    .label(tr(keys::SEARCH_FILTER_OPEN))
                    .on_press(move || picker_open.update(|o| *o = !*o)),
            ]
        });
    }
    let voice = voice::voice(move |q| engine.run_whole(q));
    let field = if ios {
        view()
            .flex_1()
            .min_w(px(0.0))
            .label(t(keys::SEARCH_INPUT_LABEL))
            .child(crate::ui::native_kit::native_text_field(
                query,
                tr(keys::SEARCH_PLACEHOLDER),
                true,
            ))
            .into_element()
    } else {
        text_field(query, tr(keys::SEARCH_PLACEHOLDER))
            .flex_1()
            .min_w(px(0.0))
            .label(t(keys::SEARCH_INPUT_LABEL))
            .into_element()
    };
    let chips = dynamic(move || {
        let ids = store.selection();
        if ids.is_empty() && ios {
            return None;
        }
        let selected = ids.into_iter().filter_map(|id| {
            let name = chip_name(&id)?;
            Some(
                filter_chip(
                    SharedString::from(format!("{name}  ✕")),
                    tr(keys::SEARCH_FILTER_OPEN),
                    || true,
                    move || store.remove(&id),
                )
                .accessibility_label(SharedString::from(eq_core::i18n::tr_args(
                    locale(),
                    keys::NATIVE_SEARCH_REMOVE_TRANSLATION,
                    &[("name", name.into())],
                )))
                .into_element(),
            )
        });
        let toggle = (!ios).then(|| {
            filter_chip(
                t(keys::SEARCH_FILTER_OPEN),
                tr(keys::SEARCH_FILTER_OPEN),
                move || picker_open.get(),
                move || picker_open.update(|o| *o = !*o),
            )
            .into_element()
        });
        Some(
            view()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap_2()
                .children(selected)
                .child(toggle)
                .into_element(),
        )
    });
    view()
        .flex_col()
        .gap_3()
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(field)
                .child(voice.mic),
        )
        .child(voice.status)
        .child(chips)
}

/// A block of the suggestions: its small heading (with `end` at the
/// trailing edge, when given) over its content, 24pt below what is above.
fn block(
    heading: eq_core::i18n::Key,
    end: Option<AnyElement>,
    content: impl IntoElement,
) -> AnyElement {
    view()
        .flex_col()
        .gap_2()
        .pt_6()
        .child(
            view()
                .min_h(px(28.0))
                .flex_row()
                .items_center()
                .justify_between()
                .gap_3()
                .child(label(t(heading)))
                .child(end),
        )
        .child(content)
        .into_element()
}

fn recents(engine: Engine, page: Owner) -> impl IntoElement {
    let store = SearchStore::get();
    dynamic(move || {
        let queries = store.recents();
        if !engine.input.get().is_empty() || queries.is_empty() {
            return None;
        }
        // Pause and clear are secondary: one "more" menu at the heading's
        // end (the system menu on phones), not two long buttons.
        let menu = action_icon_menu(MORE, tr(keys::SEARCH_RECENTS_HEADING), move || {
            let paused = untracked(|| store.paused());
            let pause = if paused {
                keys::SEARCH_RECENTS_RESUME
            } else {
                keys::SEARCH_RECENTS_PAUSE
            };
            vec![
                Action::new(tr(pause), move || store.set_paused(!paused)),
                Action::new(tr(keys::SEARCH_RECENTS_CLEAR), move || {
                    store.clear_recents();
                })
                .destructive(),
            ]
        });
        let chips = view()
            .flex_row()
            .flex_wrap()
            .gap_2()
            .children(queries.into_iter().map(|q| {
                let spoken = SharedString::from(q.clone());
                filter_chip(
                    SharedString::from(q.clone()),
                    tr(keys::SEARCH_RECENTS_HEADING),
                    || false,
                    // The press refills the box and hides this block, so
                    // the debounced search runs under the page, not the chip.
                    move || page.run(|| engine.run_whole(q.clone())),
                )
                // The query itself, not the section's name, on every chip.
                .accessibility_label(spoken)
                .into_element()
            }));
        Some(block(keys::SEARCH_RECENTS_HEADING, Some(menu), chips))
    })
}

fn nav_suggestions(engine: Engine, ctx: Signal<Option<TranslationRef>>) -> impl IntoElement {
    dynamic(move || {
        let matches = engine.nav.get();
        if matches.is_empty() {
            return None;
        }
        let ctx = ctx.get();
        let chips = matches.into_iter().map(move |m| {
            let route = nav_route(&m, &ctx);
            let dead = route.is_none();
            let label = nav_label(&m);
            filter_chip(
                SharedString::from(label.clone()),
                tr(keys::SEARCH_SECTION_NAV),
                || false,
                move || {
                    if let Some(r) = route.clone() {
                        nav::open(r);
                    }
                },
            )
            .accessibility_label(SharedString::from(label))
            .disabled(dead)
            .into_element()
        });
        Some(block(
            keys::SEARCH_SECTION_NAV,
            None,
            view().flex_row().flex_wrap().gap_2().children(chips),
        ))
    })
}

fn surah_suggestions(engine: Engine, ctx: Signal<Option<TranslationRef>>) -> impl IntoElement {
    dynamic(move || {
        let list = engine.surahs.get();
        if list.is_empty() {
            return None;
        }
        let ctx = ctx.get();
        let rows = list.into_iter().filter_map(move |s| {
            let surah = meta().surah(s.num)?;
            let route = reader_link(&ctx, ReaderScope::Surah(s.num), None);
            let arabic = surah.arabic.clone();
            Some(
                results::card_feedback(pressable_card(surah.name.clone(), move || {
                    nav::open(route.clone())
                }))
                .flex_row()
                .items_center()
                .gap_3()
                .px_4()
                .py_3()
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .flex_col()
                        .gap_0p5()
                        .child(
                            text(format!("{}. {}", surah.num, surah.name))
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .number_of_lines(1)
                                .text_color(move || theme().foreground),
                        )
                        .child(
                            text(format!("{} · {}", surah.transliteration, surah.meaning))
                                .text_xs()
                                .number_of_lines(1)
                                .text_color(tokens::muted_text),
                        ),
                )
                .child(crate::features::index::arabic_name(
                    move || SharedString::from(arabic.clone()),
                    18.0,
                ))
                .into_element(),
            )
        });
        Some(block(
            keys::SEARCH_SECTION_SURAHS,
            None,
            view().flex_col().gap_2().children(rows),
        ))
    })
}

/// What the results area shows: a prompt (why there is nothing to show
/// yet) or the sections, Arabic first, then the selection's order.
#[derive(Clone, PartialEq)]
enum Shown {
    Prompt(eq_core::i18n::Key),
    Sections(Vec<String>),
}

fn shown(engine: Engine, store: SearchStore) -> Shown {
    let committed = engine.committed.get();
    let input_empty = engine.input.get().is_empty();
    let too_short = committed.chars().count() < MIN_QUERY_LEN && engine.nav.get().is_empty();
    if too_short {
        if input_empty {
            // The web's idle line points "below" at its picker; here the
            // translations sit above the results.
            return Shown::Prompt(keys::NATIVE_SEARCH_IDLE);
        }
        return Shown::Prompt(keys::SEARCH_TOO_SHORT);
    }
    let ids: Vec<String> = engine
        .sections
        .with(|l| l.iter().map(|s| s.id.clone()).collect());
    let mut ordered: Vec<String> = ids.iter().filter(|id| *id == ARABIC).cloned().collect();
    for id in store.selection() {
        if ids.contains(&id) {
            ordered.push(id);
        }
    }
    if ordered.is_empty() {
        return Shown::Prompt(keys::SEARCH_PICK_PROMPT);
    }
    Shown::Sections(ordered)
}

/// The page's lines: the open picker's, the suggestions, then the
/// results (the prompt, or the shown sections' lines).
fn page_lines(
    engine: Engine,
    state: Memo<Shown>,
    picker_open: Signal<bool>,
    filter: Signal<String>,
) -> Vec<results::Line> {
    let mut out = Vec::new();
    if picker_open.get() {
        let selection = SearchStore::get().selection();
        filter.with(|f| picker::picker_lines(f, &selection, &mut out));
    }
    out.push(results::Line::Suggestions {
        recents: if engine.input.get().is_empty() {
            SearchStore::get().recents().len()
        } else {
            0
        },
        nav: engine.nav.get().len(),
        surahs: engine.surahs.get().len(),
    });
    match state.get() {
        Shown::Prompt(message) => out.push(results::Line::Prompt(message)),
        Shown::Sections(ids) => {
            if !picker_open.get()
                && let Some(offer) = translation_offer(engine)
            {
                out.push(offer);
            }
            out.extend(results::lines(engine, &ids));
        }
    }
    out
}

/// A query in Latin letters with no selected translation on the device
/// would search the Arabic text alone and dead-end on "no results": the
/// page offers English translations to search too, one tap each (the
/// one the app ships first), above the sections.
fn translation_offer(engine: Engine) -> Option<results::Line> {
    let committed = engine.committed.get();
    // Only a query with Latin letters: Arabic is searched as is, and a
    // reference ("2:255") or a number has nothing a translation adds.
    let latin = committed.chars().any(char::is_alphabetic);
    if !latin || contains_arabic_script(&committed) {
        return None;
    }
    let store = SearchStore::get();
    let quran = quran_store();
    let selection = store.selection();
    let _ = quran.installed();
    if selection.iter().any(|id| quran.is_installed(id)) {
        return None;
    }
    let downloads = quran.downloads();
    let downloading = selection.iter().any(|id| {
        matches!(
            downloads.get(id),
            Some(crate::stores::quran::DownloadStatus::Running(_))
        )
    });
    Some(results::Line::Offer {
        picked: selection,
        downloading,
    })
}

/// The English translations the offer suggests: the shipped one first,
/// then the catalogue's next two English ones.
pub(super) fn offer_candidates() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    if catalogue::translation(PREFERRED_ENGLISH).is_some() {
        out.push(PREFERRED_ENGLISH);
    }
    out.extend(
        catalogue::translations()
            .iter()
            .filter(|e| {
                e.language_code == "en"
                    && e.direction == catalogue::Direction::Ltr
                    && e.id != PREFERRED_ENGLISH
            })
            .map(|e| e.id.as_str())
            .take(3 - out.len()),
    );
    out
}

/// One tap on an offered translation: selects it and fetches its text
/// when it is not on the device yet (the running search picks it up as
/// it lands).
pub(super) fn pick_offered(id: &str) {
    let store = SearchStore::get();
    if untracked(|| store.selection()).iter().any(|s| s == id) {
        store.remove(id);
        return;
    }
    store.toggle(id);
    if !untracked(|| quran_store().is_installed(id)) {
        quran_store().download(id);
    }
}

/// Recents and the nav and surah suggestions, one line of the page's
/// list; each block sits 24pt below what is above it.
fn suggestions(engine: Engine, ctx: Signal<Option<TranslationRef>>, page: Owner) -> AnyElement {
    view()
        .w_full()
        .flex_col()
        .child(recents(engine, page))
        .child(nav_suggestions(engine, ctx))
        .child(surah_suggestions(engine, ctx))
        .into_element()
}

/// The search page.
pub fn page() -> impl IntoElement {
    dev_hooks();
    let engine = Engine::new();
    // The page's owner: what a press that hides its own block starts (a
    // recent's search) must outlive that block.
    let page_owner = Owner::current();
    let picker_open = signal(false);
    // The suggestions open in the last-read source, else Arabic.
    let suggest_ctx = signal(None::<TranslationRef>);
    let store = SearchStore::get();
    quran_store().refresh();
    load_resume(move |resume| {
        let last = resume.and_then(|r| r.source_id);
        if let Some(id) = &last {
            suggest_ctx.set(Some(TranslationRef::from_id(id)));
        }
        // With nothing picked or last read, the English translation the
        // app ships, so an English query searches a text at once. The baked
        // bundle list is the authority, not the store's inventory: that scan
        // is async and may still be empty when this callback runs.
        let shipped: Vec<String> = catalogue::is_bundled(PREFERRED_ENGLISH)
            .then(|| PREFERRED_ENGLISH.to_owned())
            .into_iter()
            .collect();
        store.set_selection(&resolve_default_selection(
            &[],
            &untracked(|| store.selection()),
            last.as_deref(),
            &shipped,
        ));
    });
    if let Some(q) = SearchStore::take_seed() {
        engine.run_whole(q);
    }
    // A selection change re-runs the committed query.
    let last_selection = signal(None::<Vec<String>>);
    effect(move || {
        let ids = store.selection();
        let previous = last_selection.get_untracked();
        last_selection.set(Some(ids.clone()));
        if previous.is_some_and(|p| p != ids) {
            let q = engine.committed.get_untracked();
            if q.chars().count() >= MIN_QUERY_LEN {
                engine.run(q);
            }
        }
    });
    // A translation landing on the device joins the running search.
    effect(move || {
        let _ = quran_store().installed();
        untracked(|| engine.artifacts_changed());
    });
    let state = computed(move || shown(engine, store));
    // The picker's filter: page state, its rows are lines of the list.
    let filter = signal(String::new());
    // Each opening starts unfiltered, as the panel made afresh did.
    effect(move || {
        if !picker_open.get() && !filter.with_untracked(String::is_empty) {
            filter.set(String::new());
        }
    });
    let lines = computed(move || page_lines(engine, state, picker_open, filter));
    // One virtualized list owns the page's scroll: the query box, picker,
    // recents and suggestions are its header, the results its rows. A tap
    // on the page outside a control, or a drag, puts the keyboard away
    // (controls take their own presses first).
    let header = view()
        .w_full()
        .flex_col()
        .text_color(move || theme().foreground)
        .on_press(dismiss_keyboard)
        .gap_4()
        .child(page_heading(t(keys::SEARCH_TITLE)))
        .child(controls(engine, picker_open))
        .child(when(
            move || picker_open.get(),
            move || picker::picker_top(filter),
        ));
    virtual_list(
        move || lines.with(Vec::len),
        move |at| {
            results::line_cell(engine, lines, at, picker_open, move || {
                suggestions(engine, suggest_ctx, page_owner)
            })
        },
    )
    .keys(move || lines.with(|l| l.iter().map(results::Line::key).collect::<Vec<_>>()))
    .header(header)
    .label(t(keys::SEARCH_RESULTS_LABEL))
    // A result card: its reference, then two or three lines of text.
    .estimated_item_size(px(120.0))
    .content_padding_x(px(PAGE_LIST_PAD))
    .content_padding_top(px(PAGE_LIST_PAD))
    .content_padding_bottom(page_list_end)
    .content_inset(page_insets(0.0))
    .keyboard_dismiss_mode(KeyboardDismissMode::Interactive)
    .on_press(dismiss_keyboard)
    .flex_1()
}
