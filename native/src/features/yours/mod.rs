//! "Yours" hub and card detail (PARITY G3, G2, F2, F3). Contract:
//! `pub fn page() -> impl IntoElement`,
//! `pub fn card_page(id: String) -> impl IntoElement`.
//!
//! Mirrors `web/src/routes/(application)/yours/+page.svelte`: the title,
//! the index links and Edit / Done, Overview / Notes tabs, the first-run
//! reading choice, the hidden widgets while editing. Overview: the
//! reading place, then the widget column in the stored layout's order
//! (`widgets`). Notes: the full library.

pub(crate) mod cards;
pub(crate) mod continue_threads;
pub(crate) mod goals;
pub(crate) mod history;
pub(crate) mod insights;
pub(crate) mod notes;
pub(crate) mod reading_bookmark;
mod widgets;

use eq_core::i18n::keys;
use nsh_base::theme;
use nsh_core::prelude::*;

use crate::{
    features::bookmarks::{
        BOOKMARK_ICON, RowActions, Shelf, bookmark_row, divided, empty_note, feedback_bar,
        follow_notes_owner, sync_notices, write,
    },
    shell::{nav, routes::Route},
    stores::{
        home::{HomeData, home_data},
        locale::t,
    },
    ui::{
        button::{ButtonSize, ButtonVariant, button_with},
        layout::{PAGE_LIST_PAD, eyebrow, page_insets, page_list_end, skeleton_of},
        popups::{Action, action_menu},
        select::select_field,
        text::page_heading,
        tokens,
    },
};

/// Every Yours section's heading line: the title with its count beside it
/// (when it has one), and the section's actions at the end. One height,
/// so sections line up whether or not they carry actions.
pub(crate) fn section_head(
    title: impl IntoReactive<SharedString>,
    count: Option<Box<dyn Fn() -> usize>>,
    trailing: Option<AnyElement>,
) -> impl IntoElement {
    view()
        .w_full()
        .min_h(move || px(if is_desktop() { 28.0 } else { 32.0 }))
        .flex_row()
        .items_center()
        .gap_3()
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .flex_row()
                .items_center()
                .gap_2()
                .child(eyebrow(title))
                .child(count.map(|count| {
                    text(move || SharedString::from(count().to_string()))
                        .text_xs()
                        .tabular_nums()
                        .text_color(tokens::muted_text)
                })),
        )
        .child(trailing.map(|t| {
            view()
                .flex_none()
                .flex_row()
                .items_center()
                .gap_1()
                .child(t)
        }))
}

/// The quiet "View all" link of a section's heading line.
pub(crate) fn view_all(label: eq_core::i18n::Key, on_press: impl Fn() + 'static) -> AnyElement {
    button_with(
        t(label),
        ButtonVariant::Ghost,
        ButtonSize::Small,
        false,
        None,
        on_press,
    )
    .into_element()
}

/// One of a short list, its choice in `value`: the app's select on the
/// desktops, the system's menu on phones (a drawn popover lands as a strip
/// under the tab bar there).
pub(crate) fn picker(
    name: &'static str,
    items: Vec<nsh_base::SelectItem>,
    value: Signal<Option<SharedString>>,
    placeholder: impl Into<String>,
) -> AnyElement {
    if is_desktop() {
        return select_field(name, items, value, placeholder).into_element();
    }
    let placeholder: SharedString = placeholder.into().into();
    let options: Vec<(SharedString, SharedString)> = items
        .into_iter()
        .map(|item| (item.value.clone(), item.title.clone()))
        .collect();
    let titles = options.clone();
    let label = move || {
        let now = value.get();
        titles
            .iter()
            .find(|(v, _)| Some(v) == now.as_ref())
            .map_or_else(|| placeholder.clone(), |(_, title)| title.clone())
    };
    view()
        .w_full()
        .flex_row()
        .child(action_menu(label, move || {
            let now = value.get_untracked();
            options
                .iter()
                .map(|(v, title)| {
                    let picked = v.clone();
                    Action::new(title.clone(), move || value.set(Some(picked.clone())))
                        .checked(Some(v) == now.as_ref())
                })
                .collect()
        }))
        .into_element()
}

fn remove_now(id: String) {
    // The overview removes without Undo, as the web's preview does.
    write(move |s| eq_core::store::bookmarks::remove(s, &id), |_| ());
}

fn move_none(_: String, _: String) {}

/// The Bookmarks preview: the count, "View all" (and the widget's edit
/// controls), the empty state, the first five rows (folder pill, no move).
pub(crate) fn bookmarks_preview(
    shelf: Signal<Shelf>,
    controls: Option<AnyElement>,
) -> impl IntoElement {
    let count = move || shelf.with(|s| s.bookmarks.len());
    let actions = RowActions {
        shelf,
        show_folder: signal(true),
        movable: false,
        selected: None,
        on_move: move_none,
        on_remove: remove_now,
    };
    let rows = move || shelf.with(|s| s.bookmarks.iter().take(5).cloned().collect::<Vec<_>>());
    let trailing = view()
        .flex_row()
        .items_center()
        .gap_1()
        .child(when(
            move || count() > 0,
            || {
                view_all(keys::READER_INDEX_YOURS_VIEW_ALL, || {
                    nav::push(Route::Bookmarks)
                })
            },
        ))
        .child(controls)
        .into_element();
    view()
        .w_full()
        .flex_col()
        .gap_2()
        .child(section_head(
            t(keys::NAV_BOOKMARKS),
            Some(Box::new(count)),
            Some(trailing),
        ))
        .child(dynamic(move || {
            if !shelf.with(|s| s.loaded) {
                return view()
                    .flex_col()
                    .gap_2()
                    .child(skeleton_of(64.0))
                    .child(skeleton_of(64.0))
                    .into_element();
            }
            if count() == 0 {
                return empty_note(BOOKMARK_ICON, t(keys::READER_BOOKMARKS_EMPTY_PAGE))
                    .into_element();
            }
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
                    |b| b.id.clone(),
                    move |b, index| {
                        divided(move || index.get() == 0)
                            .child(bookmark_row(computed(move || b.get()), actions))
                    },
                ))
                .into_element()
        }))
}

/// Overview / Notes: on phones a full-width segmented control with equal
/// segments (the system's on an iPhone); the system's compact one in a Mac
/// window; the app's tabs on other desktops.
fn view_tabs(notes_view: Signal<bool>) -> AnyElement {
    if !is_desktop() {
        return dynamic(move || {
            let _ = crate::stores::locale::locale();
            let overview = crate::stores::locale::tr(keys::READER_YOURS_TAB_OVERVIEW);
            let notes = crate::stores::locale::tr(keys::READER_YOURS_TAB_NOTES);
            widgets::segmented_row(
                vec![
                    (SharedString::from(overview), Some(overview)),
                    (SharedString::from(notes), Some(notes)),
                ],
                notes,
                move || Some(usize::from(notes_view.get())),
                move |at| notes_view.set(at == 1),
                true,
            )
        })
        .into_element();
    }
    if crate::shell::page::system_window() {
        return dynamic(move || {
            let _ = crate::stores::locale::locale();
            let overview = crate::stores::locale::tr(keys::READER_YOURS_TAB_OVERVIEW);
            let notes = crate::stores::locale::tr(keys::READER_YOURS_TAB_NOTES);
            crate::ui::native::segmented(
                vec![
                    (SharedString::from(overview), overview),
                    (SharedString::from(notes), notes),
                ],
                notes,
                move || usize::from(notes_view.get()),
                move |at| notes_view.set(at == 1),
            )
        })
        .into_element();
    }
    let tab = move |label, notes: bool| {
        dynamic(move || {
            let variant = if notes_view.get() == notes {
                ButtonVariant::Secondary
            } else {
                ButtonVariant::Ghost
            };
            button_with(
                t(label),
                variant,
                ButtonSize::Small,
                false,
                None,
                move || notes_view.set(notes),
            )
        })
    };
    view()
        .flex_row()
        .gap_1()
        .child(tab(keys::READER_YOURS_TAB_OVERVIEW, false))
        .child(tab(keys::READER_YOURS_TAB_NOTES, true))
        .into_element()
}

fn edit_toggle(editing: Signal<bool>) -> impl IntoElement {
    widgets::pill(
        move || {
            if editing.get() {
                return t(keys::READER_HOME_DONE)();
            }
            t(keys::READER_HOME_EDIT)()
        },
        move || editing.set(!editing.get_untracked()),
    )
}

fn overview(
    data: Signal<HomeData>,
    editing: Signal<bool>,
    notes_view: Signal<bool>,
) -> impl IntoElement {
    view()
        .w_full()
        .flex_col()
        .gap_6()
        .child(reading_bookmark::reading_bookmark_card())
        .child(widgets::widget_column(data, editing, notes_view))
}

pub fn page() -> impl IntoElement {
    follow_notes_owner();
    let data = home_data();
    let editing = signal(false);
    let notes_view = signal(false);
    // A Mac window: the view switch and Customize live in the toolbar.
    let in_toolbar = crate::shell::page::system_window();
    // iOS: Customize is the navigation bar's button (Edit / Done, as
    // UIKit's lists name it); the tab bar already reaches the indexes.
    let ios = crate::ui::native_kit::on_ios() && !is_desktop();
    if ios {
        crate::shell::page::set_header_items(move || {
            let label = if editing.get() {
                crate::stores::locale::tr(keys::READER_HOME_DONE)
            } else {
                crate::stores::locale::tr(keys::READER_HOME_EDIT)
            };
            vec![
                nsh_core::element::header::HeaderItem::new(label)
                    .key("yours-customize")
                    .on_press(move || editing.set(!editing.get_untracked())),
            ]
        });
    }
    // Android: Edit / Done in the header too, beside the settings gear
    // (the frame's own action), so the switch below spans the page.
    let android = os() == nsh_core::platform::Os::Android && !is_desktop();
    if android {
        crate::shell::page::set_android_header_actions(move || {
            button_with(
                move || {
                    if editing.get() {
                        return t(keys::READER_HOME_DONE)();
                    }
                    t(keys::READER_HOME_EDIT)()
                },
                ButtonVariant::Ghost,
                ButtonSize::Small,
                false,
                None,
                move || editing.set(!editing.get_untracked()),
            )
            .into_element()
        });
    }
    if in_toolbar {
        crate::shell::page::set_toolbar_items(move || {
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(view_tabs(notes_view))
                .child(edit_toggle(editing))
                .into_element()
        });
    }
    // One virtualized list owns the page's scroll: the Notes tab's notes
    // are its rows; the title, tabs and the Overview (a few widgets) or
    // the Notes tab's search sit in its header.
    let library = notes::NotesLibrary::new();
    let rows = move || {
        if notes_view.get() {
            return library.count();
        }
        0
    };
    let header = view()
        .w_full()
        .flex_col()
        .gap_6()
        .text_color(move || theme().foreground)
        .on_press(|| dismiss_keyboard())
        // The Notes tab's 12pt gap before its first note.
        .style_when(move || rows() > 0, |s| s.pb_3())
        .child(sync_notices())
        // A Mac window: the toolbar holds the switch and Customize. iOS
        // and Android: the system bar holds Customize, the switch spans
        // the page. Elsewhere one row: the switch, then Customize at the
        // end (the tab bar and the sidebar already reach the indexes).
        .child((!in_toolbar && !ios).then(|| page_heading(t(keys::READER_INDEX_YOURS_TITLE))))
        .child((!in_toolbar).then(|| {
            view()
                .w_full()
                .flex_row()
                .items_center()
                .gap_3()
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .flex_row()
                        .child(view_tabs(notes_view)),
                )
                .child((!ios && !android).then(|| edit_toggle(editing)))
        }))
        .child(widgets::reading_choice_line())
        .child(widgets::hidden_widgets(data, editing))
        .child(feedback_bar())
        .child(
            when(notes_view, move || notes::notes_controls(library))
                .otherwise(move || overview(data, editing, notes_view)),
        );
    let footer = when(notes_view, || {
        view().w_full().pt_3().child(notes::notes_footer())
    });
    virtual_list(rows, move |at| notes::note_cell(library, at))
        .keys(move || {
            if notes_view.get() {
                return library.keys();
            }
            Vec::new()
        })
        .header(header)
        .footer(footer)
        // A note: its verse, source line and up to three lines of text.
        .estimated_item_size(px(96.0))
        .content_padding_x(px(PAGE_LIST_PAD))
        .content_padding_top(px(PAGE_LIST_PAD))
        .content_padding_bottom(page_list_end)
        .content_inset(page_insets(0.0))
        // The Notes tab's search and note editor: a drag or a tap outside
        // a control puts the keyboard away.
        .keyboard_dismiss_mode(KeyboardDismissMode::Interactive)
        .on_press(|| dismiss_keyboard())
        .flex_1()
}

pub fn card_page(id: String) -> impl IntoElement {
    cards::card_page(id)
}
