//! One row for every bookmark surface (web `BookmarkRow.svelte`): the
//! verse link (surah · verse, range suffix), the folder pill, the note mark
//! and "Saved …", then "Move to…" and Remove. The bulk-select checkbox shows
//! where the page passes a selection.

use std::collections::BTreeSet;

use eq_core::{i18n::keys, store::bookmarks::Bookmark};
use nsh_base::theme;
use nsh_core::prelude::*;

use super::data::{Shelf, fmt, open_verse, saved_label, surah_name};
use crate::{
    stores::{
        locale::{t, tr},
        notes::notes_store,
    },
    ui::{
        button::{ButtonSize, ButtonVariant, button_with},
        controls::checkbox_bound,
        icons::lucide,
        layout::pressable_card,
        motion,
        popups::{Action, action_icon_menu, action_menu},
        tokens,
    },
};

/// `bookmark`, stroked.
pub(crate) const BOOKMARK_ICON: &str =
    lucide!(r#"<path d="m19 21-7-4-7 4V5a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2v16z"/>"#);
/// `folder`, stroked.
pub(crate) const FOLDER_ICON: &str = lucide!(
    r#"<path d="M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z"/>"#
);
/// `x`: dismiss or remove one item.
pub(crate) const X_ICON: &str = lucide!(r#"<path d="M18 6 6 18"/><path d="m6 6 12 12"/>"#);
/// `chevron-up` / `chevron-down`: move one place up or down.
pub(crate) const UP_ICON: &str = lucide!(r#"<path d="m18 15-6-6-6 6"/>"#);
pub(crate) const DOWN_ICON: &str = lucide!(r#"<path d="m6 9 6 6 6-6"/>"#);
/// `notebook-pen`-like note mark.
pub(crate) const NOTE_ICON: &str =
    lucide!(r#"<path d="M12 20h9"/><path d="M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4Z"/>"#);

/// "–286" / "–3:1" for a range; "" for one verse.
pub(crate) fn range_suffix(b: &Bookmark) -> String {
    let Some(end_ayah) = b.end_ayah else {
        return String::new();
    };
    match b.end_surah {
        Some(end_surah) if end_surah != b.surah => format!("–{end_surah}:{end_ayah}"),
        _ if end_ayah == b.ayah => String::new(),
        _ => format!("–{end_ayah}"),
    }
}

/// "verse 255–257".
fn ayah_label(b: &Bookmark) -> String {
    format!(
        "{}{}",
        fmt(keys::READER_BOOKMARKS_AYAH, &[("ayah", b.ayah.into())]),
        range_suffix(b)
    )
}

/// "Al-Baqarah 2:255–257" (screen reader reference).
fn reference(b: &Bookmark) -> String {
    format!(
        "{} {}:{}{}",
        surah_name(b.surah),
        b.surah,
        b.ayah,
        range_suffix(b)
    )
}

/// What a row may do, from its page.
#[derive(Clone, Copy)]
pub(crate) struct RowActions {
    pub shelf: Signal<Shelf>,
    /// Show the folder pill.
    pub show_folder: Signal<bool>,
    /// Offer "Move to…".
    pub movable: bool,
    /// Bulk selection, when the page has one.
    pub selected: Option<Signal<BTreeSet<String>>>,
    pub on_move: fn(String, String),
    pub on_remove: fn(String),
}

/// The checkbox of one row, bound to the page's selection by id. It reads
/// the selection and the row where it shows them and keeps no state, so a
/// recycled cell shows its new row's value.
fn select_box(item: Memo<Bookmark>, selected: Signal<BTreeSet<String>>) -> impl IntoElement {
    let checked = move || {
        let id = item.with(|b| b.id.clone());
        selected.with(|s| s.contains(&id))
    };
    let on_change = move |on: bool| {
        let id = item.with_untracked(|b| b.id.clone());
        let has = selected.with_untracked(|s| s.contains(&id));
        if has == on {
            return;
        }
        selected.update(|s| {
            if on {
                s.insert(id);
            } else {
                s.remove(&id);
            }
        });
    };
    let label = move || {
        item.with(|b| {
            SharedString::from(fmt(
                keys::READER_BOOKMARKS_SELECT_LABEL,
                &[("reference", reference(b).into())],
            ))
        })
    };
    checkbox_bound(label, checked, on_change, is_desktop())
}

/// The "Move to…" menu of a row; rebuilt when the folders change.
fn move_menu(item: Memo<Bookmark>, actions: RowActions) -> impl IntoElement {
    action_menu(
        || SharedString::from(tr(keys::READER_BOOKMARKS_MOVE_TO)),
        move || {
            let folders = actions.shelf.with(|s| s.folders.clone());
            let current = untracked(|| item.with(|b| b.folder_id.clone()));
            folders
                .into_iter()
                .map(|f| {
                    let folder_id = f.id.clone();
                    Action::new(f.name.clone(), move || {
                        let id = item.with_untracked(|b| b.id.clone());
                        (actions.on_move)(id, folder_id.clone());
                    })
                    .checked(f.id == current)
                })
                .collect()
        },
    )
}

/// A list row's top hairline: every row of a framed list but the first
/// draws one, so the frame's own edge never doubles under the last row.
/// `first` is read in a binding, so a recycled cell reshapes.
pub(crate) fn divided(first: impl Fn() -> bool + 'static) -> nsh_core::element::View {
    view()
        .w_full()
        .border_t(move || px(if first() { 0.0 } else { 1.0 }))
        .border_color(move || theme().border)
}

/// The quiet empty card every library section shows: a tinted icon tile
/// and one line saying what will appear here.
pub(crate) fn empty_note(
    icon: &'static str,
    label: impl IntoReactive<SharedString>,
) -> nsh_core::element::View {
    crate::ui::layout::card()
        .flex_row()
        .items_center()
        .gap_3()
        .child(
            view()
                .size(px(40.0))
                .flex_none()
                .items_center()
                .justify_center()
                .rounded(tokens::radius_sm)
                .bg(move || tokens::hue_soft(2))
                .child(
                    svg(nsh_core::element::ImageSrc::svg_markup(icon))
                        .size(px(20.0))
                        .text_color(move || tokens::hue_legible(2)),
                ),
        )
        .child(
            view().flex_1().min_w(px(0.0)).child(
                text(label.into_reactive())
                    .text_sm()
                    .text_color(tokens::foreground_secondary),
            ),
        )
}

/// A bookmark row's height: the name line, the meta line and their
/// padding. Fixed, so a virtualized list can estimate it exactly.
pub(crate) const ROW_HEIGHT: f32 = 64.0;

/// One bookmark row: the verse (name line, then the folder pill, note
/// mark and "Saved …" on one meta line) and its commands. It draws no
/// divider: the list around it does ([`divided`]).
pub(crate) fn bookmark_row(item: Memo<Bookmark>, actions: RowActions) -> AnyElement {
    let name_line = move || {
        item.with(|b| SharedString::from(format!("{} · {}", surah_name(b.surah), ayah_label(b))))
    };
    let folder_name = move || {
        if !actions.show_folder.get() {
            return None;
        }
        let folder_id = item.with(|b| b.folder_id.clone());
        actions
            .shelf
            .with(|s| s.folder(&folder_id).map(|f| f.name.clone()))
    };
    let has_note = move || item.with(|b| notes_store().has_note(b.surah, b.ayah));
    // The web shows the creation day as "Saved …".
    let saved = move || item.with(|b| saved_label(&b.created_at));
    let open = move || {
        item.with_untracked(|b| open_verse(b.surah, b.ayah, b.source_id.as_deref()));
    };

    let meta = view()
        .flex_row()
        .items_center()
        .gap_2()
        .min_w(px(0.0))
        .child(dynamic(move || {
            folder_name().map(|name| {
                view()
                    .flex_none()
                    .max_w(px(160.0))
                    .px_2()
                    .py(px(1.0))
                    .rounded(tokens::radius_pill)
                    .bg(tokens::background_subtle)
                    .border_1()
                    .border_color(move || theme().border)
                    .child(
                        text(name)
                            .text_xs()
                            .truncate()
                            .text_color(tokens::foreground_secondary),
                    )
            })
        }))
        .child(when(has_note, || {
            svg(nsh_core::element::ImageSrc::svg_markup(NOTE_ICON))
                .size(px(12.0))
                .flex_none()
                .label(tr(keys::READER_BOOKMARKS_NOTE_LABEL))
                .text_color(tokens::muted_text)
        }))
        .child(
            text(move || SharedString::from(saved().unwrap_or_default()))
                .text_xs()
                .truncate()
                .text_color(tokens::muted_text),
        );

    let link = pressable_card("", open)
        .accessibility_label(move || SharedString::from(item.with(reference)))
        .flex_1()
        .min_w(px(0.0))
        .gap_0p5()
        .p_0()
        .border_none()
        .bg(AdaptiveColor::TRANSPARENT)
        // The whole row tints under the pointer; the link itself only
        // dims a touch while pressed, its fill would hug the text.
        .hover(|s| s.bg(AdaptiveColor::TRANSPARENT))
        .active(|s| s.bg(AdaptiveColor::TRANSPARENT).opacity(0.7))
        .child(
            text(name_line)
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .truncate()
                .text_color(move || theme().foreground),
        )
        .child(meta);

    let frame = motion::eased(
        view()
            .w_full()
            .min_h(px(ROW_HEIGHT))
            .flex_row()
            .items_center()
            .gap_3()
            .py_2()
            .hover(|s| s.bg(tokens::background_subtle)),
    );

    // Phones: one "more" button, the system's menu: Move to… (a second
    // list of the folders) and Remove.
    if !is_desktop() {
        let more = action_icon_menu(
            crate::ui::icons::MORE,
            tr(keys::NATIVE_MENU_MORE),
            move || {
                let mut list = Vec::new();
                if actions.movable {
                    let current = item.with(|b| b.folder_id.clone());
                    let choices = actions
                        .shelf
                        .with(|s| s.folders.clone())
                        .into_iter()
                        .map(|f| {
                            let folder_id = f.id.clone();
                            Action::new(f.name.clone(), move || {
                                let id = item.with_untracked(|b| b.id.clone());
                                (actions.on_move)(id, folder_id.clone());
                            })
                            .checked(f.id == current)
                        })
                        .collect();
                    list.push(Action::submenu(tr(keys::READER_BOOKMARKS_MOVE_TO), choices));
                }
                list.push(
                    Action::new(tr(keys::READER_BOOKMARKS_REMOVE), move || {
                        let id = item.with_untracked(|b| b.id.clone());
                        (actions.on_remove)(id);
                    })
                    .destructive(),
                );
                list
            },
        );
        return frame
            .pl_4()
            .pr_1()
            .active(|s| s.bg(tokens::background_subtle))
            .child(actions.selected.map(|sel| select_box(item, sel)))
            .child(link)
            .child(more)
            .into_element();
    }

    let remove = button_with(
        t(keys::READER_BOOKMARKS_REMOVE),
        ButtonVariant::Ghost,
        ButtonSize::Small,
        false,
        Some(tr(keys::READER_BOOKMARKS_REMOVE_LABEL)),
        move || {
            let id = item.with_untracked(|b| b.id.clone());
            (actions.on_remove)(id);
        },
    );

    frame
        .px_4()
        .child(actions.selected.map(|sel| select_box(item, sel)))
        .child(
            svg(nsh_core::element::ImageSrc::svg_markup(BOOKMARK_ICON))
                .size(px(16.0))
                .flex_none()
                .text_color(move || theme().primary),
        )
        .child(link)
        .child(
            view()
                .flex_none()
                .flex_row()
                .items_center()
                .gap_2()
                .child(actions.movable.then(|| move_menu(item, actions)))
                .child(remove),
        )
        .into_element()
}
