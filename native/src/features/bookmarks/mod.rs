//! Bookmarks, folders, sync indicator and notices (PARITY F1, F4), and the
//! verse-level pieces the reader mounts (bookmark toggle, note editor, pins
//! drawer). Contract: `pub fn page() -> impl IntoElement`.
//!
//! Mirrors `web/src/routes/(application)/bookmarks/+page.svelte`: header
//! with the sync line (signed in) or "Saved on this device"; the empty
//! state; the folders panel; the bulk-selection bar; sort (date / folder /
//! surah) and folder filter; rows grouped by folder or flat; the sign-in
//! note when signed out. Removals and folder deletes are optimistic with
//! one Undo (the feedback bar stands in for the web's action toast).
//!
//! Public API for the reader:
//! - [`bookmark_toggle`] / [`bookmark_toggle_in`]: the verse's bookmark button
//!   with the "Save to…" folder picker.
//! - [`note_editor`] / [`note_editor_in`] / [`note_sheet`]: the verse note.
//! - [`pins_drawer`]: the pinned verses trigger + sheet.
//! - [`feedback_bar`]: mount once per surface that toggles bookmarks.
//! - [`sync_notices`]: the app-wide sync notices.

mod data;
mod folders;
mod note;
mod pins;
mod row;
mod sync_status;
mod toggle;

use std::collections::BTreeSet;

use eq_core::{
    api::AuthPhase,
    i18n::{Key, keys},
    store::bookmarks::{self, Bookmark},
};
use nsh_base::theme;
use nsh_core::prelude::*;

pub(crate) use data::{
    Shelf, ayah_count, fmt, medium_date, now_ms, offer, open_verse, shelf, source_label, store,
    surah_name, write,
};
pub use data::{feedback_bar, feedback_toast};
pub use note::{follow_notes_owner, note_editor, note_editor_in, note_sheet};
pub use pins::pins_drawer;
pub(crate) use row::{BOOKMARK_ICON, RowActions, bookmark_row};
pub use sync_status::sync_notices;
pub use toggle::{bookmark_toggle, bookmark_toggle_in};

use crate::{
    app::auth_store,
    shell::{nav, routes::Route},
    stores::locale::{t, tr},
    ui::{
        button::{ButtonSize, ButtonVariant, button_with},
        layout::{PAGE_LIST_PAD, framed_cell, page_insets, page_list_end, skeleton_of},
        popups::{Action, action_menu},
        text::{body, muted, page_heading},
        tokens,
    },
};

/// Authed with nothing yet: the skeleton waits at most this long for the
/// first round.
const FIRST_SYNC_SKELETON: std::time::Duration = std::time::Duration::from_secs(10);

#[derive(Clone, Copy, PartialEq, Eq)]
enum SortMode {
    Date,
    Folder,
    Surah,
}

fn sort_mode(value: Option<SharedString>) -> SortMode {
    match value.as_deref() {
        Some("date") => SortMode::Date,
        Some("surah") => SortMode::Surah,
        _ => SortMode::Folder,
    }
}

/// One folder's section in the grouped view.
#[derive(Clone, PartialEq)]
struct Group {
    id: String,
    label: String,
    rows: Vec<Bookmark>,
}

fn by_newest(a: &Bookmark, b: &Bookmark) -> std::cmp::Ordering {
    b.updated_at.cmp(&a.updated_at)
}

fn by_verse(a: &Bookmark, b: &Bookmark) -> std::cmp::Ordering {
    (a.surah, a.ayah).cmp(&(b.surah, b.ayah))
}

/// Optimistic removal with one Undo (rapid removes share it).
pub(crate) fn remove_rows(ids: Vec<String>) {
    write(
        move |s| bookmarks::remove_many(s, &ids),
        |removed| {
            if removed.is_empty() {
                return;
            }
            let message = if removed.len() == 1 {
                tr(keys::READER_BOOKMARKS_REMOVED).to_owned()
            } else {
                fmt(
                    keys::READER_BOOKMARKS_REMOVED_MANY,
                    &[("count", removed.len().into())],
                )
            };
            offer(message, tr(keys::READER_BOOKMARKS_UNDO), move || {
                let rows = removed.clone();
                write(move |s| bookmarks::restore(s, &rows), |_| ());
            });
        },
    );
}

fn move_one(id: String, folder_id: String) {
    write(
        move |s| bookmarks::move_to_folder(s, &id, &folder_id),
        |_| (),
    );
}

fn remove_one(id: String) {
    remove_rows(vec![id]);
}

/// Bulk move with one Undo: Undo puts every moved row back in its folder.
fn move_selected(selected: Signal<BTreeSet<String>>, folder_id: String, folder_name: String) {
    let ids: Vec<String> = selected.get_untracked().into_iter().collect();
    selected.set(BTreeSet::new());
    write(
        move |s| bookmarks::move_many(s, &ids, &folder_id),
        move |moved| {
            if moved.is_empty() {
                return;
            }
            let message = fmt(
                keys::READER_BOOKMARKS_MOVED_MANY,
                &[
                    ("count", moved.len().into()),
                    ("folder", folder_name.into()),
                ],
            );
            offer(message, tr(keys::READER_BOOKMARKS_UNDO), move || {
                let rows = moved.clone();
                write(move |s| bookmarks::restore(s, &rows), |_| ());
            });
        },
    );
}

/// The sort orders, by the value `sort` holds, and their labels.
const SORTS: [(&str, Key); 3] = [
    ("date", keys::READER_BOOKMARKS_SORT_DATE),
    ("folder", keys::READER_BOOKMARKS_SORT_FOLDER),
    ("surah", keys::READER_BOOKMARKS_SORT_SURAH),
];

/// The sort picker: a menu of the orders, the current one checked (the
/// system's menu on the iPhone).
fn sort_menu(sort: Signal<Option<SharedString>>) -> AnyElement {
    let current = move || sort.get().unwrap_or_else(|| SharedString::from("folder"));
    action_menu(
        move || {
            let now = current();
            SORTS
                .iter()
                .find(|(id, _)| *id == now.as_ref())
                .map_or_else(
                    || tr(keys::READER_BOOKMARKS_SORT_FOLDER),
                    |(_, key)| tr(*key),
                )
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

/// The bulk-selection bar: count, "Move selected to…", remove, clear.
fn selection_bar(shelf: Signal<Shelf>, selected: Signal<BTreeSet<String>>) -> impl IntoElement {
    view()
        .w_full()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap_2()
        .px_4()
        .py(px(10.0))
        .rounded(tokens::radius_xl)
        .border_1()
        .border_color(tokens::border_strong)
        .bg(tokens::background_subtle)
        .child(
            text(move || {
                SharedString::from(fmt(
                    keys::READER_BOOKMARKS_SELECTED,
                    &[("count", selected.with(BTreeSet::len).into())],
                ))
            })
            .text_sm()
            .text_color(tokens::foreground_secondary),
        )
        .child(action_menu(
            || SharedString::from(tr(keys::READER_BOOKMARKS_MOVE_SELECTED_TO)),
            move || {
                shelf.with(|s| {
                    s.folders
                        .iter()
                        .map(|f| {
                            let (id, name) = (f.id.clone(), f.name.clone());
                            Action::new(f.name.clone(), move || {
                                move_selected(selected, id.clone(), name.clone());
                            })
                        })
                        .collect()
                })
            },
        ))
        .child(button_with(
            t(keys::READER_BOOKMARKS_REMOVE_SELECTED),
            ButtonVariant::Danger,
            ButtonSize::Small,
            false,
            None,
            move || {
                let ids: Vec<String> = selected.get_untracked().into_iter().collect();
                selected.set(BTreeSet::new());
                remove_rows(ids);
            },
        ))
        .child(button_with(
            t(keys::READER_BOOKMARKS_CLEAR_SELECTION),
            ButtonVariant::Ghost,
            ButtonSize::Small,
            false,
            None,
            move || selected.set(BTreeSet::new()),
        ))
}

/// One line of the bookmarks list, flattened so the page is one
/// `virtual_list`: a folder's heading and its empty note (grouped view),
/// or a bookmark row with its place in its framed card.
#[derive(Clone, PartialEq)]
enum Line {
    Head {
        id: String,
        label: String,
        count: usize,
        first: bool,
    },
    FolderEmpty {
        id: String,
    },
    Row {
        bookmark: Bookmark,
        first: bool,
        last: bool,
    },
}

/// What a cell draws: it is rebuilt only when this changes, and rebinds
/// in place while it holds.
#[derive(Clone, Copy, PartialEq, Eq)]
enum LineKind {
    Head,
    FolderEmpty,
    Row,
}

impl Line {
    fn kind(&self) -> LineKind {
        match self {
            Self::Head { .. } => LineKind::Head,
            Self::FolderEmpty { .. } => LineKind::FolderEmpty,
            Self::Row { .. } => LineKind::Row,
        }
    }

    /// The line's identity, stable across sorts and filters.
    fn key(&self) -> String {
        match self {
            Self::Head { id, .. } => format!("h:{id}"),
            Self::FolderEmpty { id } => format!("e:{id}"),
            Self::Row { bookmark, .. } => format!("r:{}", bookmark.id),
        }
    }
}

/// `rows` as one framed card's lines.
fn row_lines(rows: Vec<Bookmark>, out: &mut Vec<Line>) {
    let last = rows.len().saturating_sub(1);
    out.extend(
        rows.into_iter()
            .enumerate()
            .map(|(at, bookmark)| Line::Row {
                bookmark,
                first: at == 0,
                last: at == last,
            }),
    );
}

/// The grouped view's lines: each folder's heading, then its rows or its
/// empty note.
fn group_lines(groups: Vec<Group>) -> Vec<Line> {
    let mut out = Vec::new();
    for (at, group) in groups.into_iter().enumerate() {
        out.push(Line::Head {
            id: group.id.clone(),
            label: group.label,
            count: group.rows.len(),
            first: at == 0,
        });
        if group.rows.is_empty() {
            out.push(Line::FolderEmpty { id: group.id });
            continue;
        }
        row_lines(group.rows, &mut out);
    }
    out
}

/// A folder's heading in the grouped view: its name and count, 24pt
/// above every group but the first, 8pt above its card.
fn head_cell(line: Memo<Option<Line>>) -> AnyElement {
    let field = move |f: fn(&str, usize) -> SharedString| {
        line.with(|l| match l {
            Some(Line::Head { label, count, .. }) => f(label, *count),
            _ => SharedString::default(),
        })
    };
    let first = move || line.with(|l| matches!(l, Some(Line::Head { first: true, .. })));
    view()
        .w_full()
        .flex_row()
        .items_center()
        .gap_1()
        .pb_2()
        .style_when(move || !first(), |s| s.pt_6())
        .child(
            text(move || field(|label, _| SharedString::from(label.to_owned())))
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .text_color(tokens::muted_text),
        )
        .child(
            text(move || field(|_, count| SharedString::from(count.to_string())))
                .text_xs()
                .text_color(tokens::muted_text),
        )
        .into_element()
}

/// A bookmark row in its framed card. The row reads its bookmark from the
/// line, so a recycled cell rebinds to its new row.
fn row_cell(line: Memo<Option<Line>>, actions: RowActions) -> AnyElement {
    let place = move |f: fn(bool, bool) -> bool| {
        line.with(|l| match l {
            Some(Line::Row { first, last, .. }) => f(*first, *last),
            _ => false,
        })
    };
    // Built while the line is a row: that row stands in for the moment the
    // cell turns into another kind, before it is rebuilt.
    let Some(Line::Row {
        bookmark: initial, ..
    }) = line.get_untracked()
    else {
        return view().into_element();
    };
    let bookmark = computed(move || {
        line.with(|l| match l {
            Some(Line::Row { bookmark, .. }) => bookmark.clone(),
            _ => initial.clone(),
        })
    });
    framed_cell(
        move || place(|first, _| first),
        move || place(|_, last| last),
        tokens::border_strong,
    )
    .child(bookmark_row(bookmark, actions))
    .into_element()
}

/// The cell at one position of the page's list.
fn line_cell(lines: Memo<Vec<Line>>, at: Position, actions: RowActions) -> impl IntoElement {
    let line = computed(move || lines.with(|l| l.get(at.index()).cloned()));
    let kind = computed(move || line.with(|l| l.as_ref().map(Line::kind)));
    view()
        .w_full()
        .text_color(move || theme().foreground)
        .child(dynamic(move || {
            let kind = kind.get();
            untracked(|| match kind {
                Some(LineKind::Head) => head_cell(line),
                Some(LineKind::FolderEmpty) => {
                    muted(t(keys::READER_BOOKMARKS_FOLDER_EMPTY)).into_element()
                }
                Some(LineKind::Row) => row_cell(line, actions),
                None => view().into_element(),
            })
        }))
}

/// The folder filter: "All folders" or one folder.
fn filter_menu(
    shelf: Signal<Shelf>,
    filter: Signal<Option<String>>,
    selected: Signal<BTreeSet<String>>,
) -> impl IntoElement {
    let label = move || {
        let current = filter.get();
        shelf
            .with(|s| {
                s.folders
                    .iter()
                    .find(|f| Some(&f.id) == current.as_ref())
                    .map(|f| f.name.clone())
            })
            .map_or_else(
                || SharedString::from(tr(keys::READER_BOOKMARKS_FILTER_ALL)),
                SharedString::from,
            )
    };
    action_menu(label, move || {
        let folders = shelf.with(|s| s.folders.clone());
        let current = filter.get_untracked();
        // Selection is for the rows on screen: a new filter starts clean.
        let mut actions = vec![
            Action::new(tr(keys::READER_BOOKMARKS_FILTER_ALL), move || {
                filter.set(None);
                selected.set(BTreeSet::new());
            })
            .checked(current.is_none()),
        ];
        actions.extend(folders.into_iter().map(|f| {
            let id = f.id.clone();
            let on = current.as_ref() == Some(&f.id);
            Action::new(f.name, move || {
                filter.set(Some(id.clone()));
                selected.set(BTreeSet::new());
            })
            .checked(on)
        }));
        actions
    })
}

pub fn page() -> impl IntoElement {
    follow_notes_owner();
    let auth = auth_store();
    let sync = crate::features::bookmarks::store();
    let shelf = shelf();
    let sort = signal(Some(SharedString::from("folder")));
    let filter = signal(None::<String>);
    let selected = signal(BTreeSet::<String>::new());
    let window_over = signal(false);
    set_timeout(FIRST_SYNC_SKELETON, move || {
        let _ = window_over.try_set(true);
    });

    let auth_unknown = move || matches!(auth.phase(), AuthPhase::Unknown);
    let authed = move || auth.user().is_some();
    let has_any = move || shelf.with(|s| !s.bookmarks.is_empty());
    let loading = move || {
        let waiting_first_sync =
            authed() && sync.status().last_sync_at.is_none() && !has_any() && !window_over.get();
        auth_unknown() || !shelf.with(|s| s.loaded) || waiting_first_sync
    };

    let filtered = move || {
        let f = filter.get();
        shelf.with(|s| {
            s.bookmarks
                .iter()
                .filter(|b| f.as_ref().is_none_or(|id| b.folder_id == *id))
                .cloned()
                .collect::<Vec<_>>()
        })
    };
    let flat_rows = move || {
        let mut rows = filtered();
        match sort_mode(sort.get()) {
            SortMode::Date => rows.sort_by(by_newest),
            SortMode::Surah => rows.sort_by(by_verse),
            SortMode::Folder => rows.clear(),
        }
        rows
    };
    let groups = move || {
        let f = filter.get();
        let rows = filtered();
        shelf.with(|s| {
            s.folders
                .iter()
                .filter(|folder| f.as_ref().is_none_or(|id| folder.id == *id))
                .map(|folder| {
                    let mut in_folder: Vec<Bookmark> = rows
                        .iter()
                        .filter(|b| b.folder_id == folder.id)
                        .cloned()
                        .collect();
                    in_folder.sort_by(by_newest);
                    Group {
                        id: folder.id.clone(),
                        label: folder.name.clone(),
                        rows: in_folder,
                    }
                })
                .collect::<Vec<_>>()
        })
    };

    // The folder pill shows on flat lists over every folder.
    let show_folder = signal(false);
    effect(move || {
        show_folder.set(filter.get().is_none() && sort_mode(sort.get()) != SortMode::Folder);
    });
    let actions = RowActions {
        shelf,
        show_folder,
        movable: true,
        selected: Some(selected),
        on_move: move_one,
        on_remove: remove_one,
    };

    // A Mac window shows the sync state in its toolbar, beside the title.
    let in_toolbar = crate::shell::page::system_window();
    let status = move || -> Option<AnyElement> {
        if auth_unknown() {
            return None;
        }
        if authed() {
            return Some(sync_status::sync_indicator(shelf).into_element());
        }
        Some(muted(t(keys::READER_BOOKMARKS_LOCAL_ONLY)).into_element())
    };
    if in_toolbar {
        crate::shell::page::set_toolbar_items(move || {
            dynamic(move || status().unwrap_or_else(|| view().into_element())).into_element()
        });
    }
    let header = view()
        .w_full()
        .flex_row()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_3()
        .child(page_heading(t(keys::READER_BOOKMARKS_TITLE)))
        .child(dynamic(move || {
            if auth_unknown() {
                return None;
            }
            if authed() {
                return Some(sync_status::sync_indicator(shelf).into_element());
            }
            Some(muted(t(keys::READER_BOOKMARKS_LOCAL_ONLY)).into_element())
        }));

    let empty = move || {
        when(
            move || !has_any(),
            || {
                view()
                    .flex_row()
                    .items_center()
                    .gap(px(14.0))
                    .child(
                        view()
                            .size(px(44.0))
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .rounded(tokens::radius_sm)
                            .bg(move || tokens::hue_soft(2))
                            .child(
                                svg(nsh_core::element::ImageSrc::svg_markup(BOOKMARK_ICON))
                                    .size(px(20.0))
                                    .text_color(move || tokens::hue_legible(2)),
                            ),
                    )
                    .child(
                        view()
                            .flex_1()
                            .child(body(t(keys::READER_BOOKMARKS_EMPTY_PAGE))),
                    )
            },
        )
    };

    let controls = move || {
        view()
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap_3()
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .gap_1p5()
                    .child(muted(t(keys::READER_BOOKMARKS_SORT_LABEL)))
                    .child(sort_menu(sort)),
            )
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .gap_1p5()
                    .child(muted(t(keys::READER_BOOKMARKS_FILTER_LABEL)))
                    .child(filter_menu(shelf, filter, selected)),
            )
    };

    // The list's lines: the grouped view's headings and rows, or the flat
    // rows. None while loading or with nothing saved (the header holds the
    // skeleton and the empty state then).
    let lines = computed(move || {
        if loading() || !has_any() {
            return Vec::new();
        }
        if sort_mode(sort.get()) == SortMode::Folder {
            return group_lines(groups());
        }
        let mut out = Vec::new();
        row_lines(flat_rows(), &mut out);
        out
    });
    let has_lines = move || lines.with(|l| !l.is_empty());

    let sign_in_note = || {
        view()
            .w_full()
            .flex_row()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_3()
            .px_4()
            .py(px(14.0))
            .rounded(tokens::radius_xl)
            .border_1()
            .border_color(tokens::border_strong)
            .bg(tokens::background_subtle)
            .child(
                text(t(keys::READER_BOOKMARKS_SIGN_IN_NOTE))
                    .text_sm()
                    .flex_1()
                    .text_color(tokens::foreground_secondary),
            )
            .child(button_with(
                t(keys::READER_BOOKMARKS_SIGN_IN),
                ButtonVariant::Primary,
                ButtonSize::Small,
                false,
                None,
                || nav::push(Route::Login),
            ))
    };

    let content = move || {
        view()
            .w_full()
            .flex_col()
            .gap_6()
            .child(empty())
            .child(folders::folders_panel(shelf, move |id| {
                if filter.get_untracked().as_deref() == Some(id) {
                    filter.set(None);
                }
            }))
            .child(when(
                move || selected.with(|s| !s.is_empty()),
                move || selection_bar(shelf, selected),
            ))
            .child(when(has_any, controls))
    };

    // One virtualized list owns the page's scroll: what sits above the
    // rows is its header, the sign-in note its footer.
    let list_header = view()
        .w_full()
        .flex_col()
        .gap_6()
        // The page's 24pt section gap before the first row.
        .style_when(has_lines, |s| s.pb_6())
        .text_color(move || theme().foreground)
        .on_press(|| dismiss_keyboard())
        .child(sync_notices())
        .child((!in_toolbar).then_some(header))
        .child(feedback_bar())
        .child(
            when(loading, || {
                view()
                    .flex_col()
                    .gap_3()
                    .label(tr(keys::READER_BOOKMARKS_LOADING))
                    .child(skeleton_of(64.0))
                    .child(skeleton_of(64.0))
                    .child(skeleton_of(64.0))
            })
            .otherwise(content),
        );
    let footer = when(
        move || !loading() && !authed() && !auth_unknown(),
        move || {
            view()
                .w_full()
                .pt_6()
                .text_color(move || theme().foreground)
                .child(sign_in_note())
        },
    );

    virtual_list(
        move || lines.with(Vec::len),
        move |at| line_cell(lines, at, actions),
    )
    .keys(move || lines.with(|l| l.iter().map(Line::key).collect::<Vec<_>>()))
    .header(list_header)
    .footer(footer)
    // A bookmark row: name, folder pill, saved line.
    .estimated_item_size(px(64.0))
    .content_padding_x(px(PAGE_LIST_PAD))
    .content_padding_top(px(PAGE_LIST_PAD))
    .content_padding_bottom(page_list_end)
    .content_inset(page_insets(0.0))
    // Folder names are typed on this page: a drag or a tap outside a
    // control puts the keyboard away.
    .keyboard_dismiss_mode(KeyboardDismissMode::Interactive)
    .on_press(|| dismiss_keyboard())
    .flex_1()
}
