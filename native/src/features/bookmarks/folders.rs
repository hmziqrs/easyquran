//! The folders panel (web `FoldersPanel.svelte`): add a folder, then the
//! list, default first (never deletable), then manual order. Each row's
//! commands sit in one menu: rename, move up/down, delete. Deleting asks
//! once, with the count, and the page offers Undo right after.

use eq_core::{
    i18n::keys,
    store::bookmarks::{self, BookmarkFolder, FOLDER_NAME_MAX},
};
use nsh_base::theme;
use nsh_core::prelude::*;

use super::{
    data::{Shelf, fmt, offer, write},
    lasting_write,
    row::{FOLDER_ICON, divided},
};
use crate::{
    stores::locale::{t, tr},
    ui::{
        button::{ButtonSize, ButtonVariant, button_with},
        dialog::dialog_card,
        field::text_field,
        layout::{BadgeVariant, badge_of},
        popups::{Action, action_icon_menu},
        text::section_title,
        tokens,
    },
};

/// `maxlength` of a folder name field.
const NAME_MAX: u32 = FOLDER_NAME_MAX as u32;

/// Creates a folder.
pub(crate) fn create_folder(name: String) {
    write(move |s| bookmarks::create_folder(s, &name), |_| ());
}

/// `reorderFolder`: the non-default folders in their shown order, one
/// moved by `direction`, then a position write per changed slot.
fn reorder(shelf: Signal<Shelf>, id: String, direction: i64) {
    let mut movable: Vec<BookmarkFolder> = shelf.with_untracked(|s| {
        s.folders
            .iter()
            .filter(|f| !f.is_default)
            .cloned()
            .collect()
    });
    let Some(index) = movable.iter().position(|f| f.id == id) else {
        return;
    };
    let target = index as i64 + direction;
    if target < 0 || target >= movable.len() as i64 {
        return;
    }
    let moved = movable.remove(index);
    movable.insert(target as usize, moved);
    let changes: Vec<(String, i64)> = movable
        .iter()
        .enumerate()
        .filter(|(slot, f)| f.position != Some(*slot as i64))
        .map(|(slot, f)| (f.id.clone(), slot as i64))
        .collect();
    write(
        move |s| {
            for (id, slot) in &changes {
                bookmarks::set_folder_position(s, id, Some(*slot))?;
            }
            Ok(())
        },
        |_| (),
    );
}

/// `deleteFolderConfirm`: the count picks the sentence.
fn delete_title(name: &str, count: usize) -> String {
    match count {
        0 => fmt(
            keys::READER_BOOKMARKS_DELETE_FOLDER_CONFIRM_EMPTY,
            &[("name", name.into())],
        ),
        1 => fmt(
            keys::READER_BOOKMARKS_DELETE_FOLDER_CONFIRM_ONE,
            &[("name", name.into())],
        ),
        n => fmt(
            keys::READER_BOOKMARKS_DELETE_FOLDER_CONFIRM,
            &[("name", name.into()), ("count", n.into())],
        ),
    }
}

/// Renames on phones: the system's alert with the name in its field, as
/// Notes and Files rename a folder.
fn rename_in_alert(id: String, name: String) {
    // Detached: the alert outlives the menu (or a row a sync round
    // rebuilds) it was opened from; its answer only writes the store.
    Owner::detached().run(|| {
        spawn(async move {
            let answer = nsh_base::alert_dialog()
                .title(tr(keys::READER_BOOKMARKS_RENAME_LABEL))
                .input(
                    nsh_base::AlertDialogInput::new()
                        .default_value(name)
                        .select_text_on_focus(true)
                        .required(true),
                )
                .cancel("cancel", tr(keys::NATIVE_CANCEL))
                .action("save", tr(keys::READER_BOOKMARKS_SAVE))
                .show()
                .await;
            let Ok(result) = answer else { return };
            if result.action.as_deref() != Some("save") {
                return;
            }
            let name: String = result
                .value
                .map(|v| v.trim().chars().take(NAME_MAX as usize).collect())
                .unwrap_or_default();
            if !name.is_empty() {
                lasting_write(move |s| bookmarks::rename_folder(s, &id, &name), |_| ());
            }
        })
    });
}

/// The folder's row commands: a drawn menu on the desktops, the system's
/// action sheet on phones.
fn folder_menu(
    shelf: Signal<Shelf>,
    folder: ReadSignal<BookmarkFolder>,
    renaming: Signal<Option<String>>,
    rename_value: Signal<String>,
    deleting: Signal<Option<BookmarkFolder>>,
) -> impl IntoElement {
    action_icon_menu(crate::ui::icons::MORE, "Folder actions", move || {
        let f = folder.get_untracked();
        let movable: Vec<String> = shelf.with_untracked(|s| {
            s.folders
                .iter()
                .filter(|x| !x.is_default)
                .map(|x| x.id.clone())
                .collect()
        });
        let slot = movable.iter().position(|id| *id == f.id);
        let (id, name) = (f.id.clone(), f.name.clone());
        let mut actions = vec![Action::new(tr(keys::READER_BOOKMARKS_RENAME), move || {
            if is_desktop() {
                rename_value.set(name.clone());
                renaming.set(Some(id.clone()));
            } else {
                rename_in_alert(id.clone(), name.clone());
            }
        })];
        if let Some(slot) = slot {
            if slot > 0 {
                let id = f.id.clone();
                let label = fmt(
                    keys::READER_BOOKMARKS_MOVE_UP,
                    &[("name", (&f.name).into())],
                );
                actions.push(Action::new(label, move || reorder(shelf, id.clone(), -1)));
            }
            if slot + 1 < movable.len() {
                let id = f.id.clone();
                let label = fmt(
                    keys::READER_BOOKMARKS_MOVE_DOWN,
                    &[("name", (&f.name).into())],
                );
                actions.push(Action::new(label, move || reorder(shelf, id.clone(), 1)));
            }
        }
        if !f.is_default {
            let target = f.clone();
            actions.push(
                Action::new(tr(keys::READER_BOOKMARKS_DELETE_FOLDER), move || {
                    deleting.set(Some(target.clone()));
                })
                .destructive(),
            );
        }
        actions
    })
}

/// One folder row: its name, the default badge, its count, its menu; or,
/// while renaming, the rename form.
fn folder_row(
    shelf: Signal<Shelf>,
    folder: ReadSignal<BookmarkFolder>,
    index: ReadSignal<usize>,
    renaming: Signal<Option<String>>,
    rename_value: Signal<String>,
    deleting: Signal<Option<BookmarkFolder>>,
) -> impl IntoElement {
    let is_renaming = move || renaming.get().is_some_and(|id| folder.with(|f| f.id == id));
    let submit = move || {
        let name = rename_value.get_untracked();
        if name.trim().is_empty() {
            return;
        }
        let id = folder.with_untracked(|f| f.id.clone());
        // Closing the form unmounts the Save this was pressed on; the
        // write is detached, so it still lands.
        renaming.set(None);
        lasting_write(move |s| bookmarks::rename_folder(s, &id, &name), |_| ());
    };
    let row = crate::ui::motion::eased(
        view()
            .w_full()
            .min_h(move || px(if is_desktop() { 40.0 } else { 52.0 }))
            .flex_row()
            .items_center()
            .gap_3()
            .pl_4()
            // Phones: the trailing menu's own 44pt target is the inset.
            .pr(move || px(if is_desktop() { 12.0 } else { 4.0 }))
            .py_1()
            .hover(|s| s.bg(tokens::background_subtle)),
    )
    .child(
        when(is_renaming, move || {
            view()
                .flex_1()
                .min_w(px(0.0))
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    text_field(rename_value, "")
                        .label(tr(keys::READER_BOOKMARKS_RENAME_LABEL))
                        .max_length(NAME_MAX)
                        .on_submit(move |_: &str| submit())
                        .flex_1(),
                )
                .child(button_with(
                    t(keys::READER_BOOKMARKS_SAVE),
                    ButtonVariant::Primary,
                    ButtonSize::Small,
                    false,
                    None,
                    submit,
                ))
                .child(button_with(
                    t(keys::READER_BOOKMARKS_CANCEL),
                    ButtonVariant::Ghost,
                    ButtonSize::Small,
                    false,
                    None,
                    move || renaming.set(None),
                ))
        })
        .otherwise(move || {
            let count = move || {
                let id = folder.with(|f| f.id.clone());
                SharedString::from(shelf.with(|s| s.count_in(&id)).to_string())
            };
            vec![
                svg(nsh_core::element::ImageSrc::svg_markup(FOLDER_ICON))
                    .size(px(16.0))
                    .flex_none()
                    .text_color(tokens::muted_text)
                    .into_element(),
                text(move || SharedString::from(folder.with(|f| f.name.clone())))
                    .flex_1()
                    .min_w(px(0.0))
                    .truncate()
                    .text_sm()
                    .text_color(move || theme().foreground)
                    .into_element(),
                when(
                    move || folder.with(|f| f.is_default),
                    || {
                        // Its own box, centred on the row: the badge keeps
                        // to the start of its parent's cross axis.
                        view().child(badge_of(
                            t(keys::READER_BOOKMARKS_DEFAULT_BADGE),
                            BadgeVariant::Secondary,
                        ))
                    },
                )
                .into_element(),
                text(count)
                    .text_xs()
                    .tabular_nums()
                    .flex_none()
                    .text_color(tokens::muted_text)
                    .into_element(),
                folder_menu(shelf, folder, renaming, rename_value, deleting).into_element(),
            ]
        }),
    );
    divided(move || index.get() == 0).child(row)
}

/// Deletes the folder, then offers Undo; `on_deleted` gets the id.
fn delete_now(id: String, on_deleted: impl Fn(&str)) {
    on_deleted(&id);
    // Detached: the dialog's Delete (or the alert's task) is gone by now.
    lasting_write(
        move |s| bookmarks::delete_folder(s, &id),
        |deleted| {
            let Some(deleted) = deleted else {
                return;
            };
            offer(
                tr(keys::READER_BOOKMARKS_FOLDER_DELETED),
                tr(keys::READER_BOOKMARKS_UNDO),
                move || {
                    let deleted = deleted.clone();
                    lasting_write(move |s| bookmarks::restore_folder(s, &deleted), |_| ());
                },
            );
        },
    );
}

/// The delete confirmation: title with the count, body, Cancel / Delete
/// (the system's alert on phones). Confirming deletes, then offers Undo.
fn delete_dialog(
    shelf: Signal<Shelf>,
    deleting: Signal<Option<BookmarkFolder>>,
    on_deleted: impl Fn(&str) + Copy + 'static,
) -> impl IntoElement {
    if !is_desktop() {
        effect(move || {
            let Some(folder) = deleting.get() else {
                return;
            };
            untracked(|| deleting.set(None));
            let count = untracked(|| shelf.with(|s| s.count_in(&folder.id)));
            let title = delete_title(&folder.name, count);
            // Detached: writing `deleting` re-runs this effect, whose
            // cleanup would cancel a task spawned under it before the
            // alert ever shows.
            Owner::detached().run(|| {
                spawn(async move {
                    let answer = nsh_base::alert_dialog()
                        .title(title)
                        .description(tr(keys::READER_BOOKMARKS_DELETE_FOLDER_BODY))
                        .cancel("cancel", tr(keys::READER_BOOKMARKS_CANCEL))
                        .destructive("delete", tr(keys::READER_BOOKMARKS_DELETE_FOLDER))
                        .show()
                        .await;
                    if answer.is_ok_and(|r| r.action.as_deref() == Some("delete")) {
                        delete_now(folder.id, on_deleted);
                    }
                })
            });
        });
        // Nothing drawn: an empty region, not a view the panel's gap
        // would space out under the folder list.
        return dynamic(|| None::<AnyElement>);
    }
    dynamic(move || {
        let folder = deleting.get()?;
        let open = signal(true);
        let count = untracked(|| shelf.with(|s| s.count_in(&folder.id)));
        let title = SharedString::from(delete_title(&folder.name, count));
        let cancel = move || {
            open.set(false);
            deleting.set(None);
        };
        let id = folder.id.clone();
        Some(dialog_card(
            open,
            title,
            cancel,
            || {
                text(t(keys::READER_BOOKMARKS_DELETE_FOLDER_BODY))
                    .text_sm()
                    .text_color(tokens::foreground_secondary)
                    .into_element()
            },
            move || {
                let id = id.clone();
                view()
                    .flex_row()
                    .justify_end()
                    .gap_2()
                    .child(button_with(
                        t(keys::READER_BOOKMARKS_CANCEL),
                        ButtonVariant::Ghost,
                        ButtonSize::Medium,
                        false,
                        None,
                        cancel,
                    ))
                    .child(button_with(
                        t(keys::READER_BOOKMARKS_DELETE_FOLDER),
                        ButtonVariant::Danger,
                        ButtonSize::Medium,
                        false,
                        None,
                        move || {
                            // Closes this dialog (and this button's owner);
                            // `delete_now` writes detached, so it lands.
                            deleting.set(None);
                            delete_now(id.clone(), on_deleted);
                        },
                    ))
                    .into_element()
            },
        ))
    })
    .into_element()
}

/// The panel. `on_deleted` runs when a folder goes (the page resets its
/// filter when it pointed there).
pub(crate) fn folders_panel(
    shelf: Signal<Shelf>,
    on_deleted: impl Fn(&str) + Copy + 'static,
) -> impl IntoElement {
    let new_name = signal(String::new());
    let renaming = signal(None::<String>);
    let rename_value = signal(String::new());
    let deleting = signal(None::<BookmarkFolder>);
    let create = move || {
        let name = new_name.get_untracked();
        if name.trim().is_empty() {
            return;
        }
        create_folder(name);
        new_name.set(String::new());
    };
    let form = move || {
        view()
            .flex_row()
            .items_center()
            .gap_2()
            .child(
                text_field(new_name, tr(keys::READER_BOOKMARKS_NEW_FOLDER_PLACEHOLDER))
                    .label(tr(keys::READER_BOOKMARKS_NEW_FOLDER_LABEL))
                    .max_length(NAME_MAX)
                    .on_submit(move |_: &str| create())
                    .flex_1(),
            )
            .child(button_with(
                t(keys::READER_BOOKMARKS_CREATE_FOLDER),
                ButtonVariant::Secondary,
                ButtonSize::Small,
                move || new_name.get().trim().is_empty(),
                None,
                create,
            ))
    };
    // iOS: a new folder is the navigation bar's button, named in the
    // system's alert, as Notes and Files ask for a folder name.
    let ios = crate::ui::native_kit::on_ios() && !is_desktop();
    if ios {
        crate::shell::page::set_header_items(move || {
            vec![
                nsh_core::element::header::HeaderItem::symbol("folder.badge.plus")
                    .key("bookmarks-new-folder")
                    .label(tr(keys::READER_BOOKMARKS_CREATE_FOLDER))
                    .on_press(|| {
                        Owner::detached().run(|| {
                            spawn(async {
                                let answer = nsh_base::alert_dialog()
                                    .title(tr(keys::READER_BOOKMARKS_NEW_FOLDER_LABEL))
                                    .input(
                                        nsh_base::AlertDialogInput::new()
                                            .placeholder(tr(
                                                keys::READER_BOOKMARKS_NEW_FOLDER_PLACEHOLDER,
                                            ))
                                            .required(true),
                                    )
                                    .cancel("cancel", tr(keys::NATIVE_CANCEL))
                                    .action("create", tr(keys::READER_BOOKMARKS_CREATE_FOLDER))
                                    .show()
                                    .await;
                                let Ok(result) = answer else { return };
                                if result.action.as_deref() != Some("create") {
                                    return;
                                }
                                let name: String = result
                                    .value
                                    .map(|v| v.trim().chars().take(NAME_MAX as usize).collect())
                                    .unwrap_or_default();
                                if !name.is_empty() {
                                    create_folder(name);
                                }
                            })
                        });
                    }),
            ]
        });
    }
    // Desktops: the new-folder field trails the heading, a compact form
    // on the section's own line; phones: a full-width row under it.
    let desktop = is_desktop();
    view()
        .w_full()
        .flex_col()
        .gap_3()
        .child(
            view()
                .w_full()
                .flex_row()
                .items_center()
                .gap_3()
                .child(
                    view()
                        .flex_1()
                        .child(section_title(t(keys::READER_BOOKMARKS_FOLDERS_HEADING))),
                )
                .child(desktop.then(|| form().w(px(320.0)))),
        )
        .child((!desktop && !ios).then(form))
        // No folders yet: no empty bordered box under the heading.
        .child(when(
            move || shelf.with(|s| !s.folders.is_empty()),
            move || {
                view()
                    .w_full()
                    .flex_col()
                    .overflow_hidden()
                    .rounded(tokens::radius_md)
                    .border_1()
                    .border_color(tokens::border_strong)
                    .bg(tokens::surface)
                    .child(each(
                        move || shelf.with(|s| s.folders.clone()),
                        |f| f.id.clone(),
                        move |folder, index| {
                            folder_row(shelf, folder, index, renaming, rename_value, deleting)
                        },
                    ))
            },
        ))
        .child(delete_dialog(shelf, deleting, on_deleted))
}
