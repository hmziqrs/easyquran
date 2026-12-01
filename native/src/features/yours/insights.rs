//! Reading insights (PARITY G5; web `yours/_components/ReadingInsights.svelte`):
//! totals, most-read surahs and verses. Signed out from this device's
//! rollup, signed in from `user/analytics/v1/summary` (after a flush).

use eq_core::{api::types::AnalyticsSummary, i18n::keys};
use nsh_base::theme;
use nsh_core::prelude::*;

use crate::{
    app::auth_store,
    features::bookmarks::surah_name,
    stores::{
        insights,
        locale::{t, t_args},
    },
    ui::{
        button::{ButtonSize, ButtonVariant, button_with},
        layout::eyebrow,
        text::muted,
        tokens,
    },
};

#[derive(Debug, Clone, PartialEq, Default)]
enum Load {
    #[default]
    Loading,
    Done(AnalyticsSummary),
    Failed(insights::SummaryError),
}

fn count_row(label: String, count: i64) -> impl IntoElement {
    view()
        .w_full()
        .flex_row()
        .items_center()
        .gap_3()
        .child(
            text(label)
                .text_sm()
                .flex_1()
                .min_w(px(0.0))
                .truncate()
                .text_color(move || theme().foreground),
        )
        .child(
            text(count.to_string())
                .text_sm()
                .tabular_nums()
                .text_color(tokens::muted_text),
        )
}

fn column(title: eq_core::i18n::Key, rows: Vec<(String, i64)>) -> impl IntoElement {
    view()
        .flex_1()
        .min_w(px(220.0))
        .flex_col()
        .gap_2()
        .px_4()
        .py_3()
        .child(eyebrow(t(title)))
        .children(
            rows.into_iter()
                .map(|(l, n)| count_row(l, n).into_element()),
        )
}

fn summary_card(s: AnalyticsSummary) -> AnyElement {
    let totals = s.totals;
    let surahs = s
        .top_surahs
        .iter()
        .map(|e| (surah_name(e.surah), e.reads))
        .collect();
    let ayahs = s
        .top_ayahs
        .iter()
        .map(|e| {
            (
                format!("{} {}:{}", surah_name(e.surah), e.surah, e.ayah),
                e.reads,
            )
        })
        .collect();
    view()
        .w_full()
        .flex_col()
        .overflow_hidden()
        .rounded(tokens::radius_md)
        .border_1()
        .border_color(move || theme().border)
        .bg(tokens::surface)
        // The numbers settle in when they arrive from the server.
        .bind_motion(&motion().entering(MotionPreset::FadeIn))
        .child(
            view()
                .w_full()
                .px_4()
                .py_3()
                .border_b_1()
                .border_color(move || theme().border)
                .child(
                    text(t_args(keys::READER_INSIGHTS_SUMMARY, move || {
                        vec![
                            ("ayahs", totals.ayahs.into()),
                            ("minutes", ((totals.ms + 30_000) / 60_000).into()),
                            ("days", totals.days.into()),
                        ]
                    }))
                    .text_sm()
                    .text_color(move || theme().foreground),
                ),
        )
        .child(
            view()
                .w_full()
                .flex_row()
                .flex_wrap()
                .child(column(keys::READER_INSIGHTS_TOP_SURAHS, surahs))
                .child(column(keys::READER_INSIGHTS_TOP_AYAHS, ayahs)),
        )
        .into_element()
}

/// The insights block; re-fetches when the account changes, and on Retry
/// after it could not reach the server.
pub(crate) fn reading_insights() -> impl IntoElement {
    let state = signal(Load::Loading);
    let attempt = signal(0_u32);
    let auth = auth_store();
    effect(move || {
        let _ = auth.user().map(|u| u.id);
        let _ = attempt.get();
        untracked(move || {
            state.set(Load::Loading);
            spawn(async move {
                let next = match insights::load_summary().await {
                    Ok(summary) => Load::Done(summary),
                    Err(e) => Load::Failed(e),
                };
                let _ = state.try_set(next);
            });
        });
    });
    dynamic(move || match state.get() {
        Load::Loading => crate::ui::layout::skeleton_of(96.0).into_element(),
        Load::Done(s) if s.totals.ayahs > 0 => summary_card(s),
        Load::Done(_) => muted(t(keys::READER_WIDGET_MOST_READ_EMPTY)).into_element(),
        Load::Failed(e) => {
            let message = if e == insights::SummaryError::Offline {
                t(keys::READER_OFFLINE_TITLE)
            } else {
                t(keys::NATIVE_INSIGHTS_FAILED)
            };
            view()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap_3()
                .child(muted(message))
                .child(button_with(
                    t(keys::READER_RETRY),
                    ButtonVariant::Secondary,
                    ButtonSize::Small,
                    false,
                    None,
                    move || attempt.update(|n| *n += 1),
                ))
                .into_element()
        }
    })
}
