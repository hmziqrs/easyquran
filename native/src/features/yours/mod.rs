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
        BOOKMARK_ICON, RowActions, Shelf, bookmark_row, feedback_bar, follow_notes_owner,
        sync_notices, write,
    },
    shell::{nav, routes::Route},
    stores::{
        home::{HomeData, home_data},
        locale::t,
    },
    ui::{
        button::{ButtonSize, ButtonVariant, button_with},
        layout::{PAGE_LIST_PAD, card, eyebrow, page_insets, page_list_end, skeleton_of},
        text::{body, page_heading},
        tokens,
    },
};

fn section_head(
    title: impl IntoReactive<SharedString>,
    trailing: Option<AnyElement>,
) -> impl IntoElement {
    view()
        .w_full()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .child(eyebrow(title))
        .child(trailing)
}

fn remove_now(id: String) {
    // The overview removes without Undo, as the web's preview does.
    write(move |s| eq_core::store::bookmarks::remove(s, &id), |_| ());
}

fn move_none(_: String, _: String) {}

/// The Bookmarks preview: the count (and the widget's edit controls), the
/// empty state, the first five rows (folder pill, no move), "View all".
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
    view()
        .w_full()
        .flex_col()
        .gap_2()
        .child(section_head(
            t(keys::NAV_BOOKMARKS),
            Some(
                view()
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .child(
                        text(move || SharedString::from(count().to_string()))
                            .text_xs()
                            .text_color(tokens::muted_text),
                    )
                    .child(controls)
                    .into_element(),
            ),
        ))
        .child(dynamic(move || {
            if !shelf.with(|s| s.loaded) {
                return view()
                    .flex_col()
                    .gap_2()
                    .child(skeleton_of(44.0))
                    .child(skeleton_of(44.0))
                    .into_element();
            }
            if count() == 0 {
                return card()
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
                    .into_element();
            }
            view()
                .w_full()
                .flex_col()
                .gap_2()
                .child(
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
                            move |b, _| bookmark_row(computed(move || b.get()), actions),
                        )),
                )
                .child(view().flex_row().child(button_with(
                    t(keys::READER_INDEX_YOURS_VIEW_ALL),
                    ButtonVariant::Outline,
                    ButtonSize::Small,
                    false,
                    None,
                    || nav::push(Route::Bookmarks),
                )))
                .into_element()
        }))
}

/// The index links (surahs, juz, pages, bookmarks).
fn index_links() -> impl IntoElement {
    let link = |label, route: fn() -> Route| {
        button_with(
            t(label),
            ButtonVariant::Outline,
            ButtonSize::Small,
            false,
            None,
            move || nav::push(route()),
        )
    };
    view()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap_1p5()
        .child(link(keys::READER_INDEX_SURAHS_TITLE, || Route::SurahIndex))
        .child(link(keys::READER_INDEX_JUZ_TITLE, || Route::JuzIndex))
        .child(link(keys::READER_INDEX_PAGES_TITLE, || Route::PagesIndex))
        .child(link(keys::NAV_BOOKMARKS, || Route::Bookmarks))
}

/// Overview / Notes: the system's segmented control on a Mac desktop and
/// an iPhone, Material's on Android; the app's tabs on other desktops.
fn view_tabs(notes_view: Signal<bool>) -> AnyElement {
    if crate::shell::page::system_window() || !is_desktop() {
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
        // iOS: the system bar carries the title and Customize.
        .child((!in_toolbar && !ios).then(|| {
            view()
                .w_full()
                .flex_row()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_3()
                .child(page_heading(t(keys::READER_INDEX_YOURS_TITLE)))
                .child(
                    view()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap_1p5()
                        .child(when(
                            move || !is_desktop() && !ios,
                            || index_links().into_element(),
                        ))
                        .child((!ios).then(|| edit_toggle(editing))),
                )
        }))
        .child((!in_toolbar).then(|| view_tabs(notes_view)))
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
