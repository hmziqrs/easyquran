use std::collections::{HashMap, HashSet};

use eq_core::{
    i18n::keys,
    store::bookmarks::{self, ToggleResult},
};
use nsh_base::theme;
use nsh_core::element::Motion;
use nsh_core::prelude::*;

use super::{
    data::{Shelf, fmt, offer, shelf, surah_name, write},
    row::BOOKMARK_ICON,
};
use crate::{
    stores::{
        locale::{t, tr},
        sync::Area,
    },
    ui::{
        button::{
            ButtonSize, ButtonVariant, IconButtonSize, IconButtonVariant, button_with,
            icon_button_with,
        },
        controls::checkbox_row,
        field::text_field,
        icons::lucide,
        layout::{BadgeVariant, badge_of},
        motion,
        popups::{checkable_menu_entry, context_menu_of, menu_divider, menu_entry_in_check_column},
        sheet::sheet_of,
        text::{muted, section_title},
        tokens,
    },
};

const BOOKMARK_FILLED: &str = lucide!(
    r#"<path fill="currentColor" d="m19 21-7-4-7 4V5a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2v16z"/>"#
);

const HOLD_MS: f32 = 450.0;

#[derive(Default, Clone)]
struct Marks {
    version: Option<u64>,
    loading: Option<u64>,
    keys: HashMap<(i64, i64), HashSet<String>>,
    folders: Vec<(String, String)>,
}

fn marks() -> Signal<Marks> {
    global::<Marks>()
}

type MarksRead = (Vec<(String, String)>, HashMap<(i64, i64), HashSet<String>>);

fn request_marks(version: u64) {
    let current =
        marks().with_untracked(|m| m.version == Some(version) || m.loading == Some(version));
    if current {
        return;
    }
    marks().update(|m| m.loading = Some(version));
    Owner::detached().run(|| read_marks(version));
}

fn read_marks(version: u64) {
    crate::features::bookmarks::store().run(
        |store| {
            let folders = bookmarks::folders(store)?
                .into_iter()
                .map(|f| (f.id, f.name))
                .collect::<Vec<_>>();
            let mut keys: HashMap<(i64, i64), HashSet<String>> = HashMap::new();
            for b in bookmarks::bookmarks(store)? {
                keys.entry((b.surah, b.ayah))
                    .or_default()
                    .insert(b.folder_id);
            }
            let read: MarksRead = (folders, keys);
            Ok(read)
        },
        move |out| {
            marks().update(|m| {
                if m.loading == Some(version) {
                    m.loading = None;
                }
                let Ok((folders, keys)) = out else {
                    return;
                };
                if m.version.is_none_or(|v| v <= version) {
                    m.version = Some(version);
                    m.keys = keys;
                    m.folders = folders;
                }
            });
        },
    );
}

fn is_marked(surah: i64, ayah: i64) -> bool {
    marks().with(|m| m.keys.contains_key(&(surah, ayah)))
}

fn is_marked_in(surah: i64, ayah: i64, folder_id: &str) -> bool {
    marks().with(|m| {
        m.keys
            .get(&(surah, ayah))
            .is_some_and(|f| f.contains(folder_id))
    })
}

fn mark_now(surah: i64, ayah: i64, folder_id: &str, on: bool) {
    marks().update(|m| {
        if on {
            m.keys
                .entry((surah, ayah))
                .or_default()
                .insert(folder_id.to_owned());
            return;
        }
        let emptied = m.keys.get_mut(&(surah, ayah)).is_some_and(|f| {
            f.remove(folder_id);
            f.is_empty()
        });
        if emptied {
            m.keys.remove(&(surah, ayah));
        }
    });
}

fn unmark_now(surah: i64, ayah: i64) {
    marks().update(|m| {
        m.keys.remove(&(surah, ayah));
    });
}

fn toggle(surah: i64, ayah: i64, source_id: Option<String>, picker: Signal<bool>, beat: Motion) {
    write(
        move |s| bookmarks::toggle(s, surah, ayah, source_id),
        move |result| match result {
            ToggleResult::Added { folder, .. } => {
                mark_now(surah, ayah, &folder.id, true);
                motion::acknowledge(&beat);
                haptic(Haptic::Impact(HapticImpact::Light));
                offer(
                    fmt(
                        keys::READER_BOOKMARKS_SAVED_TO,
                        &[("folder", folder.name.into())],
                    ),
                    tr(keys::READER_BOOKMARKS_CHANGE),
                    move || {
                        let _ = picker.try_set(true);
                    },
                );
            }
            ToggleResult::Removed { bookmarks: removed } if !removed.is_empty() => {
                unmark_now(surah, ayah);
                motion::release(&beat);
                offer(
                    tr(keys::READER_BOOKMARKS_REMOVED),
                    tr(keys::READER_BOOKMARKS_UNDO),
                    move || {
                        let rows = removed.clone();
                        write(move |s| bookmarks::restore(s, &rows), |_| ());
                    },
                );
            }
            ToggleResult::Removed { .. } => {}
        },
    );
}

pub fn bookmark_toggle(surah: u16, ayah: u16) -> impl IntoElement {
    bookmark_toggle_in(surah, ayah, None)
}

pub fn bookmark_toggle_in(surah: u16, ayah: u16, source_id: Option<String>) -> impl IntoElement {
    let (surah, ayah) = (i64::from(surah), i64::from(ayah));
    let sync = crate::features::bookmarks::store();
    effect(move || {
        let version = sync.version(Area::Bookmarks);
        if sync.ready() {
            untracked(|| request_marks(version));
        }
    });
    let picker = signal(false);
    let beat = motion::handle();
    let on = computed(move || is_marked(surah, ayah));
    let source = stored(source_id.clone());
    let button = move || {
        view()
            .bind_motion(&beat)
            .child(dynamic(move || {
                icon_button_for(on.get(), picker, move || {
                    toggle(surah, ayah, source.get(), picker, beat);
                })
            }))
            .into_element()
    };
    let control = if is_desktop() {
        let folders = computed(move || marks().with(|m| m.folders.clone()));
        dynamic(move || {
            let items = folder_items(folders.get(), surah, ayah, source, picker, beat);
            context_menu_of(button(), items)
        })
    } else {
        button()
    };
    view().child(control).child(when(picker, move || {
        save_to_sheet(picker, surah, ayah, source_id.clone())
    }))
}

fn folder_items(
    folders: Vec<(String, String)>,
    surah: i64,
    ayah: i64,
    source: Stored<Option<String>>,
    picker: Signal<bool>,
    beat: Motion,
) -> Vec<AnyElement> {
    let mut items: Vec<AnyElement> = folders
        .into_iter()
        .map(|(id, name)| folder_item(id, name, surah, ayah, source, beat))
        .collect();
    if !items.is_empty() {
        items.push(menu_divider().into_element());
    }
    items.push(
        menu_entry_in_check_column(t(keys::READER_BOOKMARKS_SAVE_TO), move || picker.set(true))
            .into_element(),
    );
    items
}

fn folder_item(
    id: String,
    name: String,
    surah: i64,
    ayah: i64,
    source: Stored<Option<String>>,
    beat: Motion,
) -> AnyElement {
    let checked = signal(untracked(|| is_marked_in(surah, ayah, &id)));
    let watched = id.clone();
    effect(move || {
        let now = is_marked_in(surah, ayah, &watched);
        if checked.get_untracked() != now {
            checked.set(now);
        }
    });
    checkable_menu_entry(SharedString::from(name), checked, move |on| {
        checked.set(on);
        let (folder_id, source_id) = (id.clone(), source.get());
        write(
            move |s| {
                bookmarks::set_in_folder(s, surah, ayah, &folder_id, on, source_id)?;
                Ok(folder_id)
            },
            move |folder_id| {
                let was = untracked(|| is_marked(surah, ayah));
                mark_now(surah, ayah, &folder_id, on);
                let now = untracked(|| is_marked(surah, ayah));
                if now && !was {
                    motion::acknowledge(&beat);
                }
                if was && !now {
                    motion::release(&beat);
                }
            },
        );
    })
    .into_element()
}

fn icon_button_for(on: bool, picker: Signal<bool>, press: impl Fn() + 'static) -> AnyElement {
    let (icon, variant) = if on {
        (BOOKMARK_FILLED, IconButtonVariant::Primary)
    } else {
        (BOOKMARK_ICON, IconButtonVariant::Ghost)
    };
    let button = motion::eased(icon_button_with(
        icon,
        tr(keys::READER_BOOKMARK_VERSE),
        variant,
        IconButtonSize::Small,
        press,
    ))
    .active(motion::pressed_icon);
    if is_desktop() {
        return button.into_element();
    }
    button
        .accessibility_hint(Some(SharedString::from(tr(
            keys::NATIVE_BOOKMARK_HOLD_HINT,
        ))))
        .child(
            view()
                .absolute()
                .top_0()
                .bottom_0()
                .left_0()
                .right_0()
                .long_press_delay(HOLD_MS)
                .on_long_press(move || {
                    haptic(Haptic::Impact(HapticImpact::Medium));
                    picker.set(true);
                }),
        )
        .into_element()
}

fn in_folder(shelf: &Shelf, surah: i64, ayah: i64, folder_id: &str) -> bool {
    shelf
        .bookmarks
        .iter()
        .any(|b| b.surah == surah && b.ayah == ayah && b.folder_id == folder_id)
}

fn folder_check(
    shelf: Signal<Shelf>,
    folder_id: String,
    label: String,
    surah: i64,
    ayah: i64,
    source_id: Option<String>,
) -> impl IntoElement {
    let initial = shelf.with_untracked(|s| in_folder(s, surah, ayah, &folder_id));
    let checked = signal(initial);
    let id = folder_id.clone();
    effect(move || {
        let on = shelf.with(|s| in_folder(s, surah, ayah, &id));
        if checked.get_untracked() != on {
            checked.set(on);
        }
    });
    effect(move || {
        let on = checked.get();
        let stored = shelf.with_untracked(|s| in_folder(s, surah, ayah, &folder_id));
        if !shelf.with_untracked(|s| s.loaded) || stored == on {
            return;
        }
        let (folder_id, source_id) = (folder_id.clone(), source_id.clone());
        write(
            move |s| bookmarks::set_in_folder(s, surah, ayah, &folder_id, on, source_id),
            |_| (),
        );
    });
    checkbox_row(label, checked)
}

fn save_to_sheet(
    open: Signal<bool>,
    surah: i64,
    ayah: i64,
    source_id: Option<String>,
) -> impl IntoElement {
    sheet_of(open, Placement::Bottom, move || {
        let shelf = shelf();
        let new_name = signal(String::new());
        let source_cell = stored(source_id.clone());
        let add = move || {
            let name = new_name.get_untracked();
            if name.trim().is_empty() {
                return;
            }
            let source = source_cell.get();
            write(
                move |s| {
                    if let Some(folder) = bookmarks::create_folder(s, &name)? {
                        bookmarks::set_in_folder(s, surah, ayah, &folder.id, true, source)?;
                    }
                    Ok(())
                },
                |_| (),
            );
            new_name.set(String::new());
        };
        let reference = format!(
            "{} · {}",
            surah_name(surah),
            fmt(keys::READER_BOOKMARKS_AYAH, &[("ayah", ayah.into())])
        );
        view()
            .flex_col()
            .gap_3()
            .child(
                view()
                    .flex_col()
                    .gap_1()
                    .child(section_title(t(keys::READER_BOOKMARKS_SAVE_TO)))
                    .child(muted(reference)),
            )
            .child(
                scroll().max_h(px(320.0)).child(
                    view()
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
                                let f = folder.get_untracked();
                                let count = move || {
                                    let id = folder.with(|f| f.id.clone());
                                    SharedString::from(shelf.with(|s| s.count_in(&id)).to_string())
                                };
                                motion::eased(
                                    view()
                                        .min_h(px(44.0))
                                        .flex_row()
                                        .items_center()
                                        .gap_3()
                                        .px_3()
                                        .border_t(move || {
                                            px(if index.get() == 0 { 0.0 } else { 1.0 })
                                        })
                                        .border_color(move || theme().border)
                                        .hover(|s| s.bg(tokens::background_subtle)),
                                )
                                .child(view().flex_1().min_w(px(0.0)).child(folder_check(
                                    shelf,
                                    f.id.clone(),
                                    f.name.clone(),
                                    surah,
                                    ayah,
                                    source_cell.get(),
                                )))
                                .child(f.is_default.then(|| {
                                    view().child(badge_of(
                                        t(keys::READER_BOOKMARKS_DEFAULT_BADGE),
                                        BadgeVariant::Secondary,
                                    ))
                                }))
                                .child(
                                    text(count)
                                        .text_xs()
                                        .flex_none()
                                        .text_color(tokens::muted_text),
                                )
                            },
                        )),
                ),
            )
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(
                        text_field(new_name, tr(keys::READER_BOOKMARKS_NEW_FOLDER))
                            .label(tr(keys::READER_BOOKMARKS_NEW_FOLDER_LABEL))
                            .max_length(eq_core::store::bookmarks::FOLDER_NAME_MAX as u32)
                            .on_submit(move |_: &str| add())
                            .flex_1(),
                    )
                    .child(button_with(
                        t(keys::READER_BOOKMARKS_CREATE_FOLDER),
                        ButtonVariant::Secondary,
                        ButtonSize::Medium,
                        move || new_name.get().trim().is_empty(),
                        None,
                        add,
                    )),
            )
            .text_color(move || theme().popover_foreground)
            .into_element()
    })
}
