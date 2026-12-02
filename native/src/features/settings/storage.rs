//! Storage (PARITY J4, K1; web `StorageSection.svelte`): the link to the
//! downloads screen, usage, the Arabic text the reader needs, the stored
//! translations with Remove / Remove all, and the offline pack.
//!
//! Browser-only rows have no native counterpart and are left out:
//! the quota, persistent storage, the IndexedDB note and "Clear cached
//! pages" (native caches no pages).

use eq_core::{
    i18n::keys,
    quran::{catalogue, types::ArabicSource},
};
use nsh_core::{element::AnyElement, prelude::*};

use super::{
    groups,
    kit::{Tone, action_row, control_row, disclosure_row, group, group_header, group_note},
    section_frame,
};
use crate::{
    app::quran_store,
    features::downloads::{
        model::{arabic_targets, format_bytes, is_arabic, size_of},
        pack_panel,
        rows::{caption, row_frame, translation_row, usage_block},
    },
    shell::{
        nav,
        routes::{Route, SettingsSection},
    },
    stores::locale::{locale, t, tr},
    ui::{
        button::{ButtonSize, ButtonVariant, button_with},
        layout::{BadgeTone, badge},
        toast::notify,
    },
};

fn fmt(key: eq_core::i18n::Key, args: &[(&str, eq_core::i18n::Arg<'_>)]) -> String {
    eq_core::i18n::tr_args(locale(), key, args)
}

/// The Arabic scripts on the device that this build can read (a gated
/// script's copy is not listed), each with its size; one that ships with
/// the app says "Included", as Downloads does.
fn required_rows() -> Vec<AnyElement> {
    let quran = quran_store();
    let usage = quran.usage();
    let targets = arabic_targets();
    quran
        .installed()
        .iter()
        .filter(|id| ArabicSource::from_id(id).is_some_and(|s| targets.contains(&s)))
        .map(|id| {
            let bytes = size_of(id, &usage);
            let name = crate::features::downloads::model::artifact_name(id);
            let included = catalogue::is_bundled(id)
                .then(|| badge(t(keys::NATIVE_DOWNLOADS_INCLUDED), BadgeTone::Neutral));
            let value = view()
                .flex_row()
                .items_center()
                .gap_2()
                .children(included)
                .child(caption(SharedString::from(format_bytes(bytes))).tabular_nums());
            control_row(SharedString::from(name), None, value)
        })
        .collect()
}

/// Remove all, behind a confirmation: the system's alert on phones, an
/// inline confirm row on the desktops. Says what it freed in a toast.
fn remove_all(ids: Vec<String>, total: u64) {
    let quran = quran_store();
    for id in &ids {
        quran.delete(id);
    }
    let message = if total > 0 {
        fmt(
            keys::SETTINGS_STORAGE_FREED,
            &[("size", format_bytes(total).into())],
        )
    } else {
        tr(keys::SETTINGS_STORAGE_REMOVED_ALL).to_owned()
    };
    notify(message);
}

fn confirm_remove_all(ids: Vec<String>, total: u64) {
    spawn(async move {
        let answer = nsh_base::alert_dialog()
            .title(tr(keys::SETTINGS_STORAGE_REMOVE_ALL_CONFIRM))
            .cancel("cancel", tr(keys::SETTINGS_STORAGE_REMOVE_CANCEL))
            .destructive("remove", tr(keys::SETTINGS_STORAGE_REMOVE_CONFIRM_ACTION))
            .show()
            .await;
        if answer.is_ok_and(|r| r.action.as_deref() == Some("remove")) {
            remove_all(ids, total);
        }
    });
}

fn downloads_rows(confirming_all: Signal<bool>) -> Vec<AnyElement> {
    let quran = quran_store();
    let usage = quran.usage();
    let mut stored: Vec<(String, u64)> = quran
        .installed()
        .into_iter()
        .filter(|id| !is_arabic(id))
        .map(|id| {
            let bytes = size_of(&id, &usage);
            (id, bytes)
        })
        .collect();
    stored.sort_by_key(|s| std::cmp::Reverse(s.1));
    if stored.is_empty() {
        return vec![
            row_frame()
                .child(caption(t(keys::SETTINGS_STORAGE_EMPTY)))
                .into_element(),
        ];
    }
    let removed = move |name: String| {
        notify(fmt(
            keys::SETTINGS_STORAGE_REMOVED,
            &[("name", name.into())],
        ));
    };
    let mut rows: Vec<AnyElement> = stored
        .iter()
        .map(|(id, _)| translation_row(id.clone(), removed))
        .collect();
    let total: u64 = stored.iter().map(|(_, b)| b).sum();
    let ids: Vec<String> = stored.into_iter().map(|(id, _)| id).collect();
    if !is_desktop() {
        rows.push(action_row(
            t(keys::SETTINGS_STORAGE_REMOVE_ALL),
            Tone::Danger,
            || false,
            move || confirm_remove_all(ids.clone(), total),
        ));
        return rows;
    }
    let bar = dynamic(move || {
        if confirming_all.get() {
            let ids = ids.clone();
            return view()
                .flex_row()
                .flex_wrap()
                .items_center()
                .justify_end()
                .gap_2()
                .child(
                    caption(t(keys::SETTINGS_STORAGE_REMOVE_ALL_CONFIRM))
                        .flex_1()
                        .min_w_0(),
                )
                .child(button_with(
                    t(keys::SETTINGS_STORAGE_REMOVE_CANCEL),
                    ButtonVariant::Outline,
                    ButtonSize::Small,
                    false,
                    None,
                    move || confirming_all.set(false),
                ))
                .child(button_with(
                    t(keys::SETTINGS_STORAGE_REMOVE_CONFIRM_ACTION),
                    ButtonVariant::Danger,
                    ButtonSize::Small,
                    false,
                    None,
                    move || {
                        confirming_all.set(false);
                        remove_all(ids.clone(), total);
                    },
                ))
                .into_element();
        }
        view()
            .flex_row()
            .justify_end()
            .child(button_with(
                t(keys::SETTINGS_STORAGE_REMOVE_ALL),
                ButtonVariant::Outline,
                ButtonSize::Small,
                false,
                None,
                move || confirming_all.set(true),
            ))
            .into_element()
    });
    rows.push(row_frame().child(bar).into_element());
    rows
}

pub fn section() -> AnyElement {
    let quran = quran_store();
    quran.refresh();
    let confirming_all = signal(false);
    // Desktops: a quiet link above the usage; phones: a disclosure row of
    // its own, as a settings list has.
    let link = if is_desktop() {
        view()
            .flex_row()
            .child(button_with(
                t(keys::SETTINGS_STORAGE_DOWNLOADS_LINK),
                ButtonVariant::Outline,
                ButtonSize::Small,
                false,
                None,
                || nav::push(Route::Downloads),
            ))
            .into_element()
    } else {
        group(
            None,
            vec![disclosure_row(
                t(keys::SETTINGS_STORAGE_DOWNLOADS_LINK),
                None,
                || nav::push(Route::Downloads),
            )],
            None,
        )
    };
    let usage = group(
        Some(group_header(t(keys::SETTINGS_STORAGE_USAGE))),
        vec![row_frame().child(usage_block()).into_element()],
        None,
    );
    let lists = dynamic(move || {
        groups(vec![
            group(
                Some(group_header(t(keys::SETTINGS_STORAGE_REQUIRED_GROUP))),
                required_rows(),
                Some(group_note(t(keys::SETTINGS_STORAGE_REQUIRED_NOTE))),
            ),
            group(
                Some(group_header(t(keys::SETTINGS_STORAGE_DOWNLOADS_HEADING))),
                downloads_rows(confirming_all),
                Some(group_note(t(keys::SETTINGS_STORAGE_RETENTION_NOTE))),
            ),
            group(
                None,
                vec![row_frame().child(pack_panel(false)).into_element()],
                Some(group_note(t(keys::SETTINGS_STORAGE_OFFLINE_PACK_NOTE))),
            ),
        ])
    });
    section_frame(
        SettingsSection::Storage,
        keys::SETTINGS_STORAGE_INTRO,
        groups(vec![link, usage, lists]),
    )
}
