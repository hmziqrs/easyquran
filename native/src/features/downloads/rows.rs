//! View pieces shared by the downloads screen and the settings storage
//! section: the grouped list card, a row, the progress bar, the usage bar
//! (web `UsageBar.svelte`), a database row and the stored-translation row
//! with its inline remove confirmation (web `StorageArtifactRow.svelte`).

use eq_core::{i18n::keys, quran::catalogue};
use nsh_base::theme;
use nsh_core::{element::AnyElement, prelude::*};

use super::model::{
    RowState, artifact_language, artifact_name, format_bytes, is_arabic, row_state, size_of,
    source_name,
};
use crate::{
    app::quran_store,
    stores::locale::{t, t_args, tr},
    ui::{
        button::{ButtonSize, ButtonVariant, button_with},
        layout::{BadgeTone, badge},
        text::{TextRole, role},
        tokens,
    },
};

/// A grouped list: rows on the surface, hairlines between them. Phones
/// draw it as an inset grouped list (iOS Settings): the raised fill with a
/// soft hairline edge, the separators inset from the leading edge.
pub fn list_card(rows: Vec<AnyElement>) -> View {
    if !is_desktop() {
        return grouped_card(rows);
    }
    let mut card = view()
        .w_full()
        .flex_col()
        .overflow_hidden()
        .rounded(tokens::radius_xl)
        .border_1()
        .border_color(tokens::border_strong)
        .bg(tokens::surface);
    for (i, row) in rows.into_iter().enumerate() {
        if i > 0 {
            card = card.child(view().w_full().h(px(1.0)).bg(move || theme().border));
        }
        card = card.child(row);
    }
    card
}

/// [`list_card`] on phones.
fn grouped_card(rows: Vec<AnyElement>) -> View {
    let mut card = view()
        .w_full()
        .flex_col()
        .overflow_hidden()
        .rounded(tokens::radius_md)
        .border_1()
        .border_color(move || theme().border)
        .bg(tokens::surface_raised);
    for (i, row) in rows.into_iter().enumerate() {
        if i > 0 {
            card = card.child(view().h(px(1.0)).ms(px(16.0)).bg(move || theme().border));
        }
        card = card.child(row);
    }
    card
}

/// One row's frame inside [`list_card`]; at least the 44-point touch row
/// on phones.
pub fn row_frame() -> View {
    view()
        .w_full()
        .flex_col()
        .gap_2()
        .px_4()
        .when(!is_desktop(), |v| {
            v.min_h(px(44.0)).justify_center().py(px(11.0))
        })
        .when(is_desktop(), |v| v.py(px(14.0)))
}

/// A label and a value on one row.
pub fn label_value(
    label: impl IntoReactive<SharedString>,
    value: impl IntoReactive<SharedString>,
) -> AnyElement {
    row_frame()
        .flex_row()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_4()
        .child(row_label(label))
        .child(caption(value).tabular_nums())
        .into_element()
}

/// The row's label (14.5, medium; regular on phones, as a settings list
/// sets its labels).
pub fn row_label(label: impl IntoReactive<SharedString>) -> Text {
    let weight = if is_desktop() {
        FontWeight::MEDIUM
    } else {
        FontWeight::NORMAL
    };
    role(label, TextRole::Body).font_weight(weight)
}

/// A muted caption.
pub fn caption(label: impl IntoReactive<SharedString>) -> Text {
    role(label, TextRole::Caption).text_color(tokens::muted_text)
}

/// A section heading on a page (17, medium).
pub fn heading(label: impl IntoReactive<SharedString>) -> Text {
    role(label, TextRole::H3)
        .text_size(px(17.0))
        .role(nsh_core::element::AccessibilityRole::Header)
}

/// A thin determinate bar, 0-100.
pub fn progress_bar(pct: impl Fn() -> u32 + 'static) -> impl IntoElement {
    view()
        .w_full()
        .h(px(6.0))
        .flex_row()
        .overflow_hidden()
        .rounded(tokens::radius_pill)
        .border_1()
        .border_color(move || theme().border)
        .bg(tokens::background_subtle)
        .child(
            // The fill spans the track and slides in from the leading edge,
            // so each step eases instead of jumping (width does not
            // transition; the transform does).
            view()
                .w_full()
                .h_full()
                .rounded(tokens::radius_pill)
                .bg(move || theme().primary)
                .translate_x(move || {
                    let hidden = 1.0 - pct().min(100) as f32 / 100.0;
                    let sign = if crate::stores::locale::is_rtl() {
                        1.0
                    } else {
                        -1.0
                    };
                    relative(sign * hidden)
                })
                .transition_transform()
                .duration(crate::ui::motion::SLOW)
                .ease_out(),
        )
}

/// One layer of the usage bar.
#[derive(Clone, Copy, PartialEq)]
enum Layer {
    Arabic,
    Translations,
    Other,
}

impl Layer {
    fn key(self) -> eq_core::i18n::Key {
        match self {
            Layer::Arabic => keys::SETTINGS_STORAGE_LAYER_ARABIC,
            Layer::Translations => keys::SETTINGS_STORAGE_LAYER_TRANSLATIONS,
            Layer::Other => keys::SETTINGS_STORAGE_LAYER_OTHER,
        }
    }

    fn fill(self) -> AdaptiveColor {
        match self {
            Layer::Arabic => theme().primary,
            Layer::Translations => tokens::primary_soft(),
            Layer::Other => tokens::muted_text(),
        }
    }
}

fn layers() -> Vec<(Layer, u64)> {
    let usage = quran_store().usage();
    let (mut arabic, mut translations) = (0, 0);
    for (id, bytes) in &usage.artifacts {
        if is_arabic(id) {
            arabic += bytes;
        } else {
            translations += bytes;
        }
    }
    vec![
        (Layer::Arabic, arabic),
        (Layer::Translations, translations),
        (Layer::Other, usage.partial_bytes),
    ]
}

/// "{used} used" over the stacked bar and its legend.
pub fn usage_block() -> impl IntoElement {
    let quran = quran_store();
    let used = t_args(keys::SETTINGS_STORAGE_USED_OF, move || {
        vec![("used", format_bytes(quran.usage().total_bytes).into())]
    });
    view()
        .w_full()
        .flex_col()
        .gap_2p5()
        .child(
            role(used, TextRole::Body)
                .font_weight(FontWeight::MEDIUM)
                .tabular_nums(),
        )
        .child(dynamic(move || {
            let layers = layers();
            let total: u64 = layers.iter().map(|(_, b)| b).sum();
            if total == 0 {
                return view().into_element();
            }
            let bar = view()
                .w_full()
                .h(px(14.0))
                .flex_row()
                .overflow_hidden()
                .rounded(tokens::radius_sm)
                .bg(tokens::background_subtle)
                .children(layers.iter().filter(|(_, b)| *b > 0).map(|(layer, bytes)| {
                    let layer = *layer;
                    view()
                        .h_full()
                        .flex_grow(*bytes as f32)
                        .bg(move || layer.fill())
                }));
            let legend = view().flex_row().flex_wrap().gap_x_4().gap_y_1().children(
                layers
                    .into_iter()
                    .filter(|(_, b)| *b > 0)
                    .map(move |(layer, bytes)| {
                        let pct = ((bytes as f64 / total as f64) * 100.0).round();
                        view()
                            .flex_row()
                            .items_center()
                            .gap_1p5()
                            .child(view().size(px(8.0)).rounded_full().bg(move || layer.fill()))
                            .child(caption(move || {
                                SharedString::from(format!(
                                    "{} · {} · {pct}%",
                                    tr(layer.key()),
                                    format_bytes(bytes)
                                ))
                            }))
                    }),
            );
            view()
                .w_full()
                .flex_col()
                .gap_2()
                .child(bar)
                .child(legend)
                .into_element()
        }))
}

fn state_badge(state: RowState) -> impl IntoElement {
    let tone = match state {
        RowState::Downloading(_) => BadgeTone::Primary,
        RowState::Failed => BadgeTone::Danger,
        RowState::Queued | RowState::Ready | RowState::Included | RowState::Missing => {
            BadgeTone::Neutral
        }
    };
    badge(t(state.key()), tone)
}

fn row_percent(state: RowState, size: u64) -> u32 {
    let RowState::Downloading(p) = state else {
        return 0;
    };
    let total = if p.total > 0 { p.total } else { size };
    if total == 0 {
        return 0;
    }
    (((p.loaded as f64 / total as f64) * 100.0).round() as u32).min(100)
}

/// A row's main line: the title (two lines at most) over one muted meta
/// line, and a trailing slot (a badge or an action) centered against both.
/// Every downloads row uses it, so scripts and translations line up.
fn row_main(
    title: impl IntoReactive<SharedString>,
    meta: impl IntoReactive<SharedString>,
    trailing: Option<AnyElement>,
) -> View {
    view()
        .w_full()
        .flex_row()
        .items_center()
        .gap_3()
        .child(
            view()
                .flex_1()
                .min_w_0()
                .flex_col()
                .gap_0p5()
                .child(role(title, TextRole::Body).number_of_lines(2))
                .child(caption(meta).number_of_lines(1).tabular_nums()),
        )
        .children(trailing.map(|el| view().flex_none().flex_row().items_center().child(el)))
}

/// One database: name over its size or progress, the state badge at the
/// end, the bar while it downloads, Retry after a failure. Rebuilt when its
/// state moves.
pub fn database_row(id: String) -> AnyElement {
    let quran = quran_store();
    dynamic(move || {
        let id = id.clone();
        let id = id.as_str();
        let state = row_state(quran, id);
        let size = size_of(id, &quran.usage());
        let pct = row_percent(state, size);
        let detail = match state {
            RowState::Downloading(p) => {
                let total = if p.total > 0 { p.total } else { size };
                eq_core::i18n::tr_args(
                    crate::stores::locale::locale(),
                    keys::DOWNLOADS_PROGRESS,
                    &[
                        ("pct", i64::from(pct).into()),
                        ("loaded", format_bytes(p.loaded).into()),
                        ("total", format_bytes(total).into()),
                    ],
                )
            }
            _ => format_bytes(size),
        };
        let mut frame = row_frame().child(row_main(
            SharedString::from(artifact_name(id)),
            SharedString::from(detail),
            Some(state_badge(state).into_element()),
        ));
        if matches!(state, RowState::Downloading(_)) {
            frame = frame.child(progress_bar(move || pct));
        }
        if state == RowState::Failed {
            frame = frame.child(
                view()
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .child(
                        caption(t(keys::NATIVE_DOWNLOADS_FAILED))
                            .flex_1()
                            .text_color(tokens::danger),
                    )
                    .child(button_with(
                        t(keys::SETTINGS_STORAGE_PACK_RETRY),
                        ButtonVariant::Outline,
                        ButtonSize::Small,
                        false,
                        None,
                        {
                            let id = id.to_owned();
                            move || quran.download(&id)
                        },
                    )),
            );
        }
        frame.into_element()
    })
    .into_element()
}

/// Asks the system to confirm removing `id` (phones: an alert, not a
/// drawn strip); runs `remove` on yes.
fn confirm_remove(id: String, remove: impl Fn() + 'static) {
    spawn(async move {
        let title = eq_core::i18n::tr_args(
            crate::stores::locale::locale(),
            keys::SETTINGS_STORAGE_REMOVE_CONFIRM_TITLE,
            &[("name", super::model::artifact_name(&id).into())],
        );
        let answer = nsh_base::alert_dialog()
            .title(title)
            .cancel("cancel", tr(keys::SETTINGS_STORAGE_REMOVE_CANCEL))
            .destructive("confirm", tr(keys::SETTINGS_STORAGE_REMOVE_CONFIRM_ACTION))
            .show()
            .await;
        if matches!(answer, Ok(result) if result.action.as_deref() == Some("confirm")) {
            remove();
        }
    });
}

/// A stored translation: the name over "language · size · source", and
/// Remove at the end with a confirmation (inline under the row on desktop,
/// the system alert on phones). One that ships with the app shows
/// "Included" in that slot and no Remove. `on_removed` gets the removed
/// name.
pub fn translation_row(id: String, on_removed: impl Fn(String) + Copy + 'static) -> AnyElement {
    let quran = quran_store();
    let bundled = catalogue::is_bundled(&id);
    let confirming = signal(false);
    let name = {
        let id = id.clone();
        move || SharedString::from(artifact_name(&id))
    };
    let language = artifact_language(&id);
    let source = source_name(&id);
    let meta = {
        let id = id.clone();
        move || {
            let size = format_bytes(size_of(&id, &quran.usage()));
            let parts: Vec<&str> = [language.as_deref(), Some(size.as_str()), Some(source)]
                .into_iter()
                .flatten()
                .collect();
            SharedString::from(parts.join(" · "))
        }
    };
    let title_id = id.clone();
    let remove = {
        let id = id.clone();
        move || {
            let name = artifact_name(&id);
            quran.delete(&id);
            confirming.set(false);
            on_removed(name);
        }
    };
    let ask = {
        let id = id.clone();
        let remove = remove.clone();
        move || {
            if is_desktop() {
                confirming.set(true);
                return;
            }
            confirm_remove(id.clone(), remove.clone());
        }
    };
    // Every row here is on the device; only the one that ships with the
    // app says so, and it has nothing to remove.
    let trailing = if bundled {
        badge(t(keys::NATIVE_DOWNLOADS_INCLUDED), BadgeTone::Neutral).into_element()
    } else {
        when(
            move || !confirming.get(),
            move || {
                button_with(
                    t(keys::SETTINGS_STORAGE_REMOVE),
                    ButtonVariant::Outline,
                    ButtonSize::Small,
                    false,
                    None,
                    ask.clone(),
                )
                .into_element()
            },
        )
        .into_element()
    };
    // Desktop only: the confirmation sits under the row, right-aligned.
    let confirm = (!bundled).then(|| {
        when(
            move || confirming.get(),
            move || {
                let remove = remove.clone();
                let title_id = title_id.clone();
                let title = t_args(keys::SETTINGS_STORAGE_REMOVE_CONFIRM_TITLE, move || {
                    vec![("name", artifact_name(&title_id).into())]
                });
                view()
                    .w_full()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .justify_end()
                    .gap_2()
                    .child(caption(title))
                    .child(button_with(
                        t(keys::SETTINGS_STORAGE_REMOVE_CONFIRM_ACTION),
                        ButtonVariant::Danger,
                        ButtonSize::Small,
                        false,
                        None,
                        remove,
                    ))
                    .child(button_with(
                        t(keys::SETTINGS_STORAGE_REMOVE_CANCEL),
                        ButtonVariant::Outline,
                        ButtonSize::Small,
                        false,
                        None,
                        move || confirming.set(false),
                    ))
                    .into_element()
            },
        )
        .into_element()
    });
    row_frame()
        .child(row_main(name, meta, Some(trailing)))
        .children(confirm)
        .into_element()
}
