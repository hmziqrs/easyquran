//! The translation picker (`TranslationPicker.svelte`, `TranslationRow.svelte`):
//! the catalogue filtered by language, translator, id or name and grouped
//! by language; each row toggles the search selection, shows whether its
//! database is on the device and downloads it. Right-to-left translations
//! cannot be searched yet and say so.

use eq_core::{
    i18n::keys,
    quran::catalogue::{self, Direction, TranslationEntry},
};
use nsh_base::theme;
use nsh_core::prelude::*;

use super::results::Line;
use crate::{
    app::quran_store,
    shell::{nav, routes::Route, routes::SettingsSection},
    stores::{
        locale::{t, tr},
        quran::DownloadStatus,
        search::SearchStore,
    },
    ui::{
        button::{ButtonSize, ButtonVariant, button_with},
        chip::filter_chip,
        field::text_field,
        layout::pressable_card,
        motion,
        text::muted,
        tokens,
    },
};

fn matches(entry: &TranslationEntry, q: &str) -> bool {
    q.is_empty()
        || entry.language.to_lowercase().contains(q)
        || entry
            .translator
            .as_deref()
            .is_some_and(|t| t.to_lowercase().contains(q))
        || entry.id.to_lowercase().contains(q)
        || entry.name.to_lowercase().contains(q)
}

fn display_name(entry: &TranslationEntry) -> String {
    entry
        .translator
        .clone()
        .unwrap_or_else(|| entry.name.clone())
}

fn status(entry: &TranslationEntry) -> AnyElement {
    let id = entry.id.clone();
    if quran_store().is_installed(&id) {
        return muted(t(keys::SEARCH_CACHED)).into_element();
    }
    if matches!(
        quran_store().downloads().get(&id),
        Some(DownloadStatus::Running(_))
    ) {
        return muted(t(keys::SEARCH_DOWNLOADING)).into_element();
    }
    button_with(
        t(keys::SEARCH_DOWNLOAD),
        ButtonVariant::Outline,
        ButtonSize::Small,
        false,
        None,
        move || quran_store().download(&id),
    )
    .into_element()
}

fn row(entry: &TranslationEntry, selected: bool) -> AnyElement {
    let rtl = entry.direction == Direction::Rtl;
    let id = entry.id.clone();
    let name = display_name(entry);
    let mark = if selected { "✓" } else { "" };
    let card = super::results::card_feedback(pressable_card(name.clone(), move || {
        if !rtl {
            SearchStore::get().toggle(&id);
        }
    }))
    .flex_row()
    .items_center()
    .gap_3()
    .p_3()
    .selected(selected)
    .style_when(move || rtl, |s| s.opacity(0.6))
    .child(
        view()
            .size_5()
            .items_center()
            .justify_center()
            .rounded(tokens::radius_sm)
            .border_1()
            .border_color(move || theme().border)
            .bg(move || {
                if selected {
                    theme().primary
                } else {
                    tokens::surface()
                }
            })
            .child(
                text(mark)
                    .text_xs()
                    .text_color(move || theme().primary_foreground),
            ),
    )
    .child(
        view()
            .flex_1()
            .min_w(px(0.0))
            .flex_col()
            .gap_0p5()
            .child(
                text(name.clone())
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(move || theme().foreground),
            )
            // The catalogue name under the translator's (never the
            // technical id); nothing when the two are the same.
            .child((entry.name != name).then(|| {
                text(entry.name.clone())
                    .text_xs()
                    .number_of_lines(1)
                    .text_color(tokens::muted_text)
            }))
            .child(rtl.then(|| muted(t(keys::SEARCH_RTL_DISABLED)))),
    )
    .child({
        let id = entry.id.clone();
        dynamic(move || catalogue::translation(&id).map(status))
    });
    card.into_element()
}

/// The picker's frame around one of its lines: the panel's sides and
/// fill, with its 16pt inset. The top (title, filter) is in the page's
/// header, the bottom edge on [`end_line`].
fn frame() -> View {
    view()
        .w_full()
        .flex_col()
        .px_4()
        .border_x(px(1.0))
        .border_color(move || theme().border)
        .bg(tokens::surface)
}

/// The picker's top, in the search page's header: title and filter, the
/// panel's top edge. Its rows are lines of the page's list
/// ([`picker_lines`]).
pub(super) fn picker_top(filter: Signal<String>) -> AnyElement {
    // The panel opens under the controls with a short fade up.
    let enter = motion::entering();
    view()
        .bind_motion(&enter)
        .flex_col()
        .gap_3()
        .p_4()
        .pb_0()
        .rounded_t(tokens::radius_md)
        .border_x(px(1.0))
        .border_t_1()
        .border_color(move || theme().border)
        .bg(tokens::surface)
        .child(
            text(t(keys::SEARCH_FILTER_TITLE))
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || theme().foreground),
        )
        .child(text_field(filter, tr(keys::SEARCH_FILTER_PLACEHOLDER)))
        .into_element()
}

/// The picker's lines: the catalogue filtered by `filter` and grouped by
/// language, each entry ticked when selected, then the foot.
pub(super) fn picker_lines(filter: &str, selection: &[String], out: &mut Vec<Line>) {
    let q = filter.trim().to_lowercase();
    let mut groups: Vec<(String, Vec<&'static TranslationEntry>)> = Vec::new();
    for entry in catalogue::translations().iter().filter(|e| matches(e, &q)) {
        match groups.iter_mut().find(|(l, _)| *l == entry.language) {
            Some((_, list)) => list.push(entry),
            None => groups.push((entry.language.clone(), vec![entry])),
        }
    }
    if groups.is_empty() {
        out.push(Line::PickNone);
    }
    for (language, entries) in groups {
        out.push(Line::PickLang { language });
        out.extend(entries.into_iter().map(|e| Line::PickEntry {
            id: e.id.clone(),
            selected: selection.contains(&e.id),
        }));
    }
    out.push(Line::PickEnd);
}

/// A language's heading: 12pt below the group above, 6pt above its rows.
pub(super) fn lang_line(language: String) -> AnyElement {
    frame()
        .pt_3()
        .child(
            text(language)
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(tokens::muted_text),
        )
        .into_element()
}

/// One translation, 6pt below the line above. Its download state follows
/// the store.
pub(super) fn entry_line(id: &str, selected: bool) -> AnyElement {
    let Some(entry) = catalogue::translation(id) else {
        return frame().into_element();
    };
    frame().pt_1p5().child(row(entry, selected)).into_element()
}

/// The filter matched nothing.
pub(super) fn none_line() -> AnyElement {
    frame()
        .pt_3()
        .child(muted(t(keys::SEARCH_FILTER_NONE)))
        .into_element()
}

/// The picker's foot: Manage storage, and the panel's bottom edge.
pub(super) fn end_line() -> AnyElement {
    frame()
        .pt_3()
        .pb_4()
        .border_b_1()
        .rounded_b(tokens::radius_md)
        .child(
            button_with(
                t(keys::SEARCH_MANAGE_STORAGE),
                ButtonVariant::Ghost,
                ButtonSize::Small,
                false,
                None,
                || nav::open(Route::Settings(SettingsSection::Storage)),
            )
            .self_start(),
        )
        .into_element()
}

/// The offer an English query gets when no translation is there to
/// search: what it is for, the English translations as one-tap chips (the
/// one the app ships first), and the full picker. `picked` is the
/// selection; `downloading` while a picked one is on its way.
pub(super) fn offer(picked: &[String], downloading: bool, picker_open: Signal<bool>) -> AnyElement {
    let chips = super::offer_candidates().into_iter().filter_map(|id| {
        let entry = catalogue::translation(id)?;
        let on = picked.iter().any(|p| p == id);
        Some(
            filter_chip(
                SharedString::from(display_name(entry)),
                tr(keys::NATIVE_SEARCH_OFFER_TITLE),
                move || on,
                move || super::pick_offered(id),
            )
            .accessibility_label(SharedString::from(display_name(entry)))
            .into_element(),
        )
    });
    let more = filter_chip(
        t(keys::NATIVE_SEARCH_OFFER_MORE),
        tr(keys::NATIVE_SEARCH_OFFER_MORE),
        || false,
        move || picker_open.set(true),
    );
    let enter = motion::entering();
    view()
        .w_full()
        .bind_motion(&enter)
        .flex_col()
        .gap_3()
        .p_4()
        .rounded(tokens::radius_md)
        .border_1()
        .border_color(move || theme().border)
        .bg(tokens::surface)
        .child(
            view()
                .flex_col()
                .gap_1()
                .child(
                    text(t(keys::NATIVE_SEARCH_OFFER_TITLE))
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(move || theme().foreground),
                )
                .child(
                    text(t(keys::NATIVE_SEARCH_OFFER_BODY))
                        .text_xs()
                        .text_color(tokens::muted_text),
                ),
        )
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap_2()
                .children(chips)
                .child(more),
        )
        .child(downloading.then(|| muted(t(keys::SEARCH_DOWNLOADING))))
        .into_element()
}
