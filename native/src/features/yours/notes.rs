//! The notes library (web `NotesLibrary.svelte` + `lib/home/notes-library.ts`,
//! PARITY F2): search (note text, `S:A`, surah name), sort (verse order,
//! recently / least recently edited), open, edit, delete with Undo. Notes
//! stay on this device. Also the Overview's notes preview.

use eq_core::i18n::keys;
use nsh_base::theme;
use nsh_core::prelude::*;

use crate::{
    features::bookmarks::{
        NOTE_ICON, divided, empty_note, fmt, medium_date, offer, open_verse, source_label,
        surah_name,
    },
    stores::{
        locale::{t, tr},
        notes::{NoteEntry, notes_store},
    },
    ui::{
        button::{ButtonSize, ButtonVariant, button_with},
        field::{multiline_field, text_field},
        layout::{framed_cell, pressable_card},
        popups::{Action, action_icon_menu, action_menu},
        text::muted,
        tokens,
    },
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum NoteSort {
    Verse,
    Newest,
    Oldest,
}

fn note_sort(value: Option<SharedString>) -> NoteSort {
    match value.as_deref() {
        Some("newest") => NoteSort::Newest,
        Some("oldest") => NoteSort::Oldest,
        _ => NoteSort::Verse,
    }
}

/// `filterNotes`: case-insensitive match on text, `S:A`, or surah name.
fn filter_notes(entries: Vec<NoteEntry>, query: &str) -> Vec<NoteEntry> {
    let needle = query.trim().to_lowercase();
    if needle.is_empty() {
        return entries;
    }
    entries
        .into_iter()
        .filter(|e| {
            e.text.to_lowercase().contains(&needle)
                || format!("{}:{}", e.surah, e.ayah).contains(&needle)
                || surah_name(e.surah).to_lowercase().contains(&needle)
        })
        .collect()
}

/// `sortNotes`: mushaf order, or by last edit (undated count as oldest;
/// the sort is stable, so ties keep mushaf order).
fn sort_notes(mut entries: Vec<NoteEntry>, sort: NoteSort) -> Vec<NoteEntry> {
    entries.sort_by_key(|a| (a.surah, a.ayah));
    match sort {
        NoteSort::Verse => {}
        NoteSort::Newest => entries.sort_by_key(|e| std::cmp::Reverse(e.updated_at.unwrap_or(0))),
        NoteSort::Oldest => entries.sort_by_key(|e| e.updated_at.unwrap_or(0)),
    }
    entries
}

fn heading(e: &NoteEntry) -> String {
    format!(
        "{} · {}",
        surah_name(e.surah),
        fmt(keys::READER_BOOKMARKS_AYAH, &[("ayah", e.ayah.into())])
    )
}

/// Optimistic delete with one Undo (restores text and timestamp).
fn remove_note(entry: &NoteEntry) {
    let (surah, ayah) = (entry.surah, entry.ayah);
    let Some(snapshot) = notes_store().remove_note(surah, ayah) else {
        return;
    };
    offer(
        tr(keys::READER_NOTES_REMOVED),
        tr(keys::READER_BOOKMARKS_UNDO),
        move || notes_store().restore_note(surah, ayah, snapshot.clone()),
    );
}

fn note_row(
    item: Memo<NoteEntry>,
    first: impl Fn() -> bool + 'static,
    editing: Signal<Option<String>>,
    draft: Signal<String>,
) -> impl IntoElement {
    let is_editing = move || editing.get().is_some_and(|k| item.with(|e| e.key == k));
    let meta_line = move || {
        item.with(|e| {
            let source = source_label(e.source_id.as_deref());
            let edited = e.updated_at.map(|ms| {
                fmt(
                    keys::READER_NOTES_EDITED,
                    &[("date", medium_date(ms).into())],
                )
            });
            SharedString::from(match edited {
                Some(edited) => format!("{source} · {edited}"),
                None => source,
            })
        })
    };
    let save = move || {
        let e = item.get_untracked();
        let text = draft.get_untracked();
        if text.trim().is_empty() {
            remove_note(&e);
        } else {
            notes_store().set_note(e.surah, e.ayah, &text, e.source_id.clone());
        }
        editing.set(None);
    };
    let start_edit = move || {
        let e = item.get_untracked();
        draft.set(e.text.clone());
        editing.set(Some(e.key));
    };
    let delete = move || {
        let e = item.get_untracked();
        if editing.get_untracked().as_deref() == Some(e.key.as_str()) {
            editing.set(None);
        }
        remove_note(&e);
    };
    divided(first)
        .flex_row()
        .items_start()
        .gap_2()
        .pl_4()
        .pr(move || px(if is_desktop() { 8.0 } else { 4.0 }))
        .py_3()
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .flex_col()
                .gap_1()
                .child(
                    pressable_card("", move || {
                        item.with_untracked(|e| {
                            open_verse(e.surah, e.ayah, e.source_id.as_deref())
                        });
                    })
                    .transition()
                    .duration(crate::ui::motion::FAST)
                    .ease_out()
                    .when(!is_desktop(), |b| b.active(crate::ui::motion::pressed))
                    .accessibility_label(move || SharedString::from(item.with(heading)))
                    .gap_0p5()
                    .p_0()
                    .border_none()
                    .bg(AdaptiveColor::TRANSPARENT)
                    .child(
                        text(move || SharedString::from(item.with(heading)))
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .truncate()
                            .text_color(move || theme().foreground),
                    )
                    .child(text(meta_line).text_xs().text_color(tokens::muted_text)),
                )
                .child(
                    when(is_editing, move || {
                        view()
                            .flex_col()
                            .gap_2()
                            .child(
                                multiline_field(draft, tr(keys::READER_NOTE_PLACEHOLDER))
                                    .label(tr(keys::READER_YOUR_NOTE))
                                    .min_h(px(88.0)),
                            )
                            .child(
                                view()
                                    .flex_row()
                                    .gap_2()
                                    .child(button_with(
                                        t(keys::READER_NOTES_SAVE),
                                        ButtonVariant::Primary,
                                        ButtonSize::Small,
                                        false,
                                        None,
                                        save,
                                    ))
                                    .child(button_with(
                                        t(keys::READER_NOTES_CANCEL),
                                        ButtonVariant::Ghost,
                                        ButtonSize::Small,
                                        false,
                                        None,
                                        move || editing.set(None),
                                    )),
                            )
                    })
                    .otherwise(move || {
                        text(move || SharedString::from(item.with(|e| e.text.clone())))
                            .number_of_lines(3)
                            .text_sm()
                            .text_color(tokens::foreground_secondary)
                    }),
                ),
        )
        // The note's commands behind one "more" button: the system's menu
        // on phones, a drawn one on the desktops.
        .child(when(
            move || !is_editing(),
            move || {
                action_icon_menu(
                    crate::ui::icons::MORE,
                    tr(keys::NATIVE_MENU_MORE),
                    move || {
                        vec![
                            Action::new(tr(keys::READER_NOTES_EDIT), start_edit),
                            Action::new(tr(keys::READER_NOTES_DELETE), delete).destructive(),
                        ]
                    },
                )
            },
        ))
}

/// The Notes tab's state: the search, the sort, the note being edited and
/// its draft, and the notes they show. Owned by the Yours page, so the
/// rows (cells of its list) keep none.
#[derive(Clone, Copy)]
pub(crate) struct NotesLibrary {
    query: Signal<String>,
    sort: Signal<Option<SharedString>>,
    editing: Signal<Option<String>>,
    draft: Signal<String>,
    visible: Memo<Vec<NoteEntry>>,
}

impl NotesLibrary {
    pub(crate) fn new() -> Self {
        let query = signal(String::new());
        let sort = signal(Some(SharedString::from("verse")));
        let visible = computed(move || {
            sort_notes(
                filter_notes(notes_store().entries(), &query.get()),
                note_sort(sort.get()),
            )
        });
        Self {
            query,
            sort,
            editing: signal(None::<String>),
            draft: signal(String::new()),
            visible,
        }
    }

    /// How many rows the list shows.
    pub(crate) fn count(self) -> usize {
        self.visible.with(Vec::len)
    }

    /// The rows' identities.
    pub(crate) fn keys(self) -> Vec<String> {
        self.visible
            .with(|v| v.iter().map(|e| e.key.clone()).collect())
    }
}

/// The note orders, by the value `sort` holds, and their labels.
const SORTS: [(&str, eq_core::i18n::Key); 3] = [
    ("verse", keys::READER_NOTES_SORT_VERSE),
    ("newest", keys::READER_NOTES_SORT_NEWEST),
    ("oldest", keys::READER_NOTES_SORT_OLDEST),
];

/// The sort: a menu of the orders, the current one checked (the system's
/// menu on phones); the trigger says the current order.
fn sort_menu(sort: Signal<Option<SharedString>>) -> AnyElement {
    let current = move || sort.get().unwrap_or_else(|| SharedString::from("verse"));
    action_menu(
        move || {
            let now = current();
            SORTS
                .iter()
                .find(|(id, _)| *id == now.as_ref())
                .map_or_else(|| tr(keys::READER_NOTES_SORT_VERSE), |(_, key)| tr(*key))
                .into()
        },
        move || {
            let now = current();
            SORTS
                .iter()
                .map(|(id, key)| {
                    let id = *id;
                    Action::new(tr(*key), move || sort.set(Some(SharedString::from(id))))
                        .checked(id == now.as_ref())
                })
                .collect()
        },
    )
}

/// The Notes tab above its rows: search and sort, then why there are no
/// rows when there are none.
pub(crate) fn notes_controls(lib: NotesLibrary) -> impl IntoElement {
    let all_count = move || notes_store().count();
    view()
        .w_full()
        .flex_col()
        .gap_3()
        .child(
            view()
                .w_full()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    text_field(lib.query, tr(keys::READER_NOTES_SEARCH_PLACEHOLDER))
                        .label(tr(keys::READER_NOTES_SEARCH_LABEL))
                        .flex_1()
                        .min_w(px(0.0)),
                )
                .child(sort_menu(lib.sort)),
        )
        .child(dynamic(move || {
            if all_count() == 0 {
                return Some(
                    empty_note(NOTE_ICON, t(keys::READER_WIDGET_NOTES_EMPTY)).into_element(),
                );
            }
            if lib.count() == 0 {
                return Some(muted(t(keys::READER_NOTES_EMPTY_SEARCH)).into_element());
            }
            None
        }))
}

/// One note of the Notes tab, a cell of the Yours page's list: it reads its
/// note by position, so a recycled cell rebinds to its new row.
pub(crate) fn note_cell(lib: NotesLibrary, at: Position) -> impl IntoElement {
    let entry = computed(move || lib.visible.with(|v| v.get(at.index()).cloned()));
    let shown = computed(move || entry.with(Option::is_some));
    let place = move || (at.index() == 0, at.index() + 1 >= at.count());
    view()
        .w_full()
        .text_color(move || theme().foreground)
        .child(dynamic(move || {
            if !shown.get() {
                return None;
            }
            // Made once per cell while it shows a note; the note stands in
            // for the moment the list empties, before the cell goes.
            let initial = untracked(|| entry.get())?;
            let item = computed(move || entry.get().unwrap_or_else(|| initial.clone()));
            Some(
                framed_cell(move || place().0, move || place().1, move || theme().border)
                    .child(note_row(item, move || place().0, lib.editing, lib.draft))
                    .into_element(),
            )
        }))
}

/// Below the Notes tab's rows: notes stay on this device.
pub(crate) fn notes_footer() -> impl IntoElement {
    text(t(keys::READER_NOTES_DEVICE))
        .text_xs()
        .text_color(tokens::muted_text)
}

/// The Overview's notes preview: the count, "View all" (and the widget's
/// edit controls), then the first five, first line each.
pub(crate) fn notes_preview(
    on_view_all: impl Fn() + Copy + 'static,
    controls: Option<AnyElement>,
) -> impl IntoElement {
    let rows = move || {
        notes_store()
            .entries()
            .into_iter()
            .take(5)
            .collect::<Vec<_>>()
    };
    let trailing = view()
        .flex_row()
        .items_center()
        .gap_1()
        .child(when(
            move || notes_store().count() > 0,
            move || super::view_all(keys::READER_NOTES_VIEW_ALL, on_view_all),
        ))
        .child(controls)
        .into_element();
    view()
        .w_full()
        .flex_col()
        .gap_2()
        .child(super::section_head(
            t(keys::READER_WIDGET_NOTES_TITLE),
            Some(Box::new(move || notes_store().count())),
            Some(trailing),
        ))
        .child(
            when(
                move || notes_store().count() == 0,
                || empty_note(NOTE_ICON, t(keys::READER_WIDGET_NOTES_EMPTY)),
            )
            .otherwise(move || {
                view()
                    .w_full()
                    .flex_col()
                    .overflow_hidden()
                    .rounded(tokens::radius_md)
                    .border_1()
                    .border_color(move || theme().border)
                    .bg(tokens::surface)
                    .child(each(
                        rows,
                        |e| e.key.clone(),
                        |item, index| {
                            let first_line = move || {
                                item.with(|e| {
                                    e.text.split('\n').next().unwrap_or_default().to_owned()
                                })
                            };
                            let link = pressable_card("", move || {
                                // The web opens notes from the overview in the Arabic reader.
                                item.with_untracked(|e| open_verse(e.surah, e.ayah, None));
                            })
                            .transition()
                            .duration(crate::ui::motion::FAST)
                            .ease_out()
                            .when(!is_desktop(), |b| b.active(crate::ui::motion::pressed))
                            .accessibility_label(move || SharedString::from(item.with(heading)))
                            .gap_0p5()
                            .px_4()
                            .py_3()
                            .rounded(px(0.0))
                            .border_none()
                            .bg(AdaptiveColor::TRANSPARENT)
                            .child(
                                text(move || SharedString::from(item.with(heading)))
                                    .text_sm()
                                    .font_weight(FontWeight::MEDIUM)
                                    .truncate()
                                    .text_color(move || theme().foreground),
                            )
                            .child(
                                text(move || SharedString::from(first_line()))
                                    .text_xs()
                                    .truncate()
                                    .text_color(tokens::foreground_secondary),
                            );
                            divided(move || index.get() == 0).child(link)
                        },
                    ))
            }),
        )
}
