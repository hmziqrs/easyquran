use eq_core::i18n::keys;
use nsh_base::theme;
use nsh_core::{element::AnyElement, prelude::*};

use super::{
    model::{
        PackStatus, drive_pack, hide_popup, pack_hidden, pack_percent, pack_status,
        popup_script_key, quran_hidden, quran_run_fraction, running, to_percent, track_runs,
    },
    rows::progress_bar,
};
use crate::{
    app::quran_store,
    shell::{nav, routes::Route},
    stores::locale::{t, tr},
    ui::{
        button::{ButtonSize, ButtonVariant, button_with, icon_button},
        layout::pulse,
        text::{TextRole, role},
        tokens,
    },
};

#[derive(Clone, PartialEq)]
struct PopupRow {
    label: SharedString,
    detail: Option<SharedString>,
    pct: u32,
}

fn visible_rows() -> Vec<PopupRow> {
    let quran = quran_store();
    if nav::current() == Route::Downloads {
        return Vec::new();
    }
    let mut rows = Vec::new();
    let pack_working = pack_status(quran) == PackStatus::Downloading;
    if pack_working {
        if !pack_hidden() {
            rows.push(PopupRow {
                label: tr(keys::READER_PREPARING_OFFLINE_PACK).into(),
                detail: None,
                pct: pack_percent(quran),
            });
        }
        return rows;
    }
    if let Some((id, progress)) = running(quran)
        && !quran_hidden()
    {
        rows.push(PopupRow {
            label: tr(keys::READER_DOWNLOADING_QURAN).into(),
            detail: Some(tr(popup_script_key(&id)).into()),
            pct: to_percent(quran_run_fraction(&id, progress)),
        });
    }
    rows
}

fn popup_row(row: ReadSignal<PopupRow>) -> AnyElement {
    let pct = move || row.with(|r| r.pct);
    let label = move || {
        row.with(|r| match &r.detail {
            Some(d) => SharedString::from(format!("{} · {d}", r.label)),
            None => r.label.clone(),
        })
    };
    view()
        .w_full()
        .flex_col()
        .gap_1p5()
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    pulse()
                        .size(px(6.0))
                        .rounded_full()
                        .bg(move || theme().primary),
                )
                .child(role(label, TextRole::Caption).flex_1().number_of_lines(1))
                .child(
                    role(
                        move || SharedString::from(format!("{}%", pct())),
                        TextRole::Caption,
                    )
                    .tabular_nums()
                    .text_color(tokens::muted_text),
                ),
        )
        .child(progress_bar(pct))
        .into_element()
}

pub fn download_bar() -> impl IntoElement {
    let quran = quran_store();
    effect(move || track_runs(quran));
    effect(move || drive_pack(quran));
    let rows = computed(visible_rows);
    view()
        .absolute()
        .left_0()
        .right_0()
        .bottom(move || px(crate::features::audio::overlay_floor()))
        .items_center()
        .px_3()
        .pb_safe_area_plus(px(12.0))
        .pointer_events(nsh_core::PointerEvents::BoxNone)
        .child(when(
            move || rows.with(|r| !r.is_empty()),
            move || {
                view()
                    .w_full()
                    .max_w(px(384.0))
                    .flex_row()
                    .items_start()
                    .gap_2()
                    .py(px(10.0))
                    .pl(px(14.0))
                    .pr_2()
                    .rounded(tokens::radius_xl)
                    .border_1()
                    .border_color(move || theme().border)
                    .bg(tokens::surface)
                    .shadow_md()
                    .child(
                        view()
                            .flex_1()
                            .min_w_0()
                            .flex_col()
                            .gap_2()
                            .child(each(
                                move || rows.get(),
                                |r| r.label.clone(),
                                |r, _| popup_row(r),
                            ))
                            .child(view().flex_row().child(button_with(
                                t(keys::READER_DOWNLOAD_DETAILS),
                                ButtonVariant::Ghost,
                                ButtonSize::Small,
                                false,
                                None,
                                || nav::push(Route::Downloads),
                            ))),
                    )
                    .child(icon_button("✕", tr(keys::READER_DOWNLOAD_HIDE), hide_popup))
                    .bind_motion(&crate::ui::motion::entering())
                    .into_element()
            },
        ))
}
