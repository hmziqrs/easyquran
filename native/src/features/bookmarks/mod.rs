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
    Shelf, ayah_count, fmt, medium_date, now_ms, offer, open_verse, open_verse_chosen, shelf,
    source_label, store, surah_name, write,
};
pub use data::{feedback_bar, feedback_toast};
pub use note::{follow_notes_owner, note_editor, note_editor_in, note_sheet};
pub use pins::pins_drawer;
pub(crate) use row::{
    BOOKMARK_ICON, DOWN_ICON, NOTE_ICON, RowActions, UP_ICON, X_ICON, bookmark_row, divided,
    empty_note,
};
pub use sync_status::sync_notices;
pub use toggle::{bookmark_toggle, bookmark_toggle_in};

use crate::{
    app::auth_store,
    shell::{nav, routes::Route},
    stores::locale::{t, tr},
    ui::{
        button::{ButtonSize, ButtonVariant, button_with},
        layout::{PAGE_LIST_PAD, eyebrow, framed_cell, page_insets, page_list_end, skeleton_of},
        popups::{Action, action_icon_menu, action_menu},
        text::{muted, page_heading},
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

/// A bookmark write that outlives the view it was started from. The
/// commands that start one (a row's menu, the selection bar, the Undo on
/// the feedback bar, a folder's rename form) unmount with the press, and a
/// write spawned under their owner would be cancelled before it ran.
/// Callbacks touch only globals or guard with `try_set`.
pub(super) fn lasting_write<T: Send + 'static>(
    job: impl FnOnce(&mut eq_core::store::AppStore) -> Result<T, eq_core::store::StoreError>
    + Send
    + 'static,
    then: impl FnOnce(T) + 'static,
) {
    Owner::detached().run(|| write(job, then));
}

/// Optimistic removal with one Undo (rapid removes share it).
pub(crate) fn remove_rows(ids: Vec<String>) {
    lasting_write(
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
                lasting_write(move |s| bookmarks::restore(s, &rows), |_| ());
            });
        },
    );
}

fn move_one(id: String, folder_id: String) {
    lasting_write(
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
    // Clearing unmounts the selection bar this was pressed on; the write
    // is detached, so it still runs.
    selected.set(BTreeSet::new());
    lasting_write(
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
                lasting_write(move |s| bookmarks::restore(s, &rows), |_| ());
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
            let order = SORTS
                .iter()
                .find(|(id, _)| *id == now.as_ref())
                .map_or_else(
                    || tr(keys::READER_BOOKMARKS_SORT_FOLDER),
                    |(_, key)| tr(*key),
                );
            fmt(
                keys::NATIVE_BOOKMARKS_SORT_TRIGGER,
                &[("order", order.into())],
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

/// The bulk-selection bar: the count, then Clear and the commands
/// ("Move selected to…", Remove): one system menu on phones, a menu and
/// buttons on the desktops.
fn selection_bar(shelf: Signal<Shelf>, selected: Signal<BTreeSet<String>>) -> impl IntoElement {
    let move_actions = move || {
        shelf.with(|s| {
            s.folders
                .iter()
                .map(|f| {
                    let (id, name) = (f.id.clone(), f.name.clone());
                    Action::new(f.name.clone(), move || {
                        move_selected(selected, id.clone(), name.clone());
                    })
                })
                .collect::<Vec<_>>()
        })
    };
    let remove = move || {
        let ids: Vec<String> = selected.get_untracked().into_iter().collect();
        // Unmounts this bar; `remove_rows` writes detached.
        selected.set(BTreeSet::new());
        remove_rows(ids);
    };
    let clear = button_with(
        t(keys::READER_BOOKMARKS_CLEAR_SELECTION),
        ButtonVariant::Ghost,
        ButtonSize::Small,
        false,
        None,
        move || selected.set(BTreeSet::new()),
    );
    let commands: AnyElement = if is_desktop() {
        view()
            .flex_row()
            .items_center()
            .gap_2()
            // No folders yet: no "Move selected to…" with an empty menu.
            .child(when(
                move || shelf.with(|s| !s.folders.is_empty()),
                move || {
                    action_menu(
                        || SharedString::from(tr(keys::READER_BOOKMARKS_MOVE_SELECTED_TO)),
                        move_actions,
                    )
                },
            ))
            .child(button_with(
                t(keys::READER_BOOKMARKS_REMOVE_SELECTED),
                ButtonVariant::Danger,
                ButtonSize::Small,
                false,
                None,
                remove,
            ))
            .child(clear)
            .into_element()
    } else {
        view()
            .flex_row()
            .items_center()
            .gap_1()
            .child(clear)
            .child(action_icon_menu(
                crate::ui::icons::MORE,
                tr(keys::NATIVE_MENU_MORE),
                move || {
                    // No folders yet: an empty "Move selected to…" list
                    // would open a blank sheet, so it is left out.
                    let folders = move_actions();
                    let mut list = Vec::new();
                    if !folders.is_empty() {
                        list.push(Action::submenu(
                            tr(keys::READER_BOOKMARKS_MOVE_SELECTED_TO),
                            folders,
                        ));
                    }
                    list.push(
                        Action::new(tr(keys::READER_BOOKMARKS_REMOVE_SELECTED), remove)
                            .destructive(),
                    );
                    list
                },
            ))
            .into_element()
    };
    view()
        .w_full()
        .flex_row()
        .items_center()
        .gap_3()
        .pl_4()
        .pr(move || px(if is_desktop() { 8.0 } else { 4.0 }))
        .py_1()
        .min_h(px(52.0))
        .rounded(tokens::radius_md)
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
            .font_weight(FontWeight::MEDIUM)
            .flex_1()
            .min_w(px(0.0))
            .truncate()
            .text_color(move || theme().foreground),
        )
        .child(commands)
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
        .pb_2()
        .style_when(move || !first(), |s| s.pt_6())
        .gap_2()
        .child(eyebrow(move || {
            field(|label, _| SharedString::from(label.to_owned()))
        }))
        .child(
            text(move || field(|_, count| SharedString::from(count.to_string())))
                .text_xs()
                .tabular_nums()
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
    .child(divided(move || place(|first, _| first)).child(bookmark_row(bookmark, actions)))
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
                Some(LineKind::FolderEmpty) => framed_cell(|| true, || true, tokens::border_strong)
                    .px_4()
                    .py_3()
                    .child(muted(t(keys::READER_BOOKMARKS_FOLDER_EMPTY)))
                    .into_element(),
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
        .child(dynamic(status));

    let empty = move || {
        when(
            move || !has_any(),
            || empty_note(BOOKMARK_ICON, t(keys::READER_BOOKMARKS_EMPTY_PAGE)),
        )
    };

    // Sort and folder filter: two menus whose labels say what they hold
    // ("Sort: Folder", "All folders"), one compact row at the leading
    // edge, each menu at its own width (a toolbar-like row on desktops).
    let controls = move || {
        view()
            .w_full()
            .flex_row()
            .flex_wrap()
            .items_center()
            .justify_start()
            .gap_2()
            .child(sort_menu(sort))
            .child(filter_menu(shelf, filter, selected))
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
            .py_3()
            .rounded(tokens::radius_md)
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
        .on_press(dismiss_keyboard)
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
    // A bookmark row: the name line over the meta line.
    .estimated_item_size(px(row::ROW_HEIGHT))
    .content_padding_x(px(PAGE_LIST_PAD))
    .content_padding_top(px(PAGE_LIST_PAD))
    .content_padding_bottom(page_list_end)
    .content_inset(page_insets(0.0))
    // Folder names are typed on this page: a drag or a tap outside a
    // control puts the keyboard away.
    .keyboard_dismiss_mode(KeyboardDismissMode::Interactive)
    .on_press(dismiss_keyboard)
    .flex_1()
}
