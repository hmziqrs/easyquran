use eq_core::{
    i18n::keys,
    quran::meta::{Surah, meta},
    routes::ReaderScope,
};
use nsh_base::theme;
use nsh_core::{element::AnyElement, prelude::*};

use crate::{
    features::{
        bookmarks::follow_notes_owner,
        index::{arabic_name, reader_route},
        marketing::footer,
        yours::cards::{card_grid, strip_more},
    },
    shell::{nav, palette, routes::Route},
    stores::{
        home::{HomeData, home_data},
        locale::{is_rtl, t, t_args, tr},
    },
    ui::{
        arabic::{ArabicStyle, QuranScript, plain_ayah},
        brand::bismillah,
        button::{ButtonSize, ButtonVariant, button_with},
        layout::{eyebrow, page_insets, pressable_card},
        text::section_title,
        tokens,
    },
};

const OFTEN_OPENED: [u16; 5] = [1, 18, 36, 55, 67];
const STRIP_LIMIT: usize = 4;

fn pill(
    label: impl IntoReactive<SharedString>,
    on_press: impl Fn() + 'static,
) -> nsh_base::ButtonElement {
    button_with(
        label,
        ButtonVariant::Outline,
        ButtonSize::Small,
        false,
        None,
        on_press,
    )
}

fn search_field() -> impl IntoElement {
    let desktop = is_desktop();
    view()
        .w_full()
        .max_w(px(if desktop { 480.0 } else { 560.0 }))
        .child(
            pressable_card(tr(keys::LANDING_SEARCH_LABEL), palette::toggle)
                .hover(|s| s.border_color(tokens::border_strong))
                .h(px(if desktop { 32.0 } else { 44.0 }))
                .flex_row()
                .items_center()
                .gap_2()
                .rounded(if desktop {
                    tokens::radius_md()
                } else {
                    tokens::radius_pill()
                })
                .border_1()
                .border_color(move || theme().border)
                .bg(tokens::surface)
                .px(px(if desktop { 10.0 } else { 16.0 }))
                .py_0()
                .child(
                    svg(nsh_core::element::ImageSrc::svg_markup(
                        crate::ui::icons::SEARCH,
                    ))
                    .size(px(if desktop { 14.0 } else { 16.0 }))
                    .flex_none()
                    .accessible(false)
                    .text_color(tokens::muted_text),
                )
                .child(
                    text(t(keys::LANDING_SEARCH_PLACEHOLDER))
                        .when(desktop, |t| t.text_sm())
                        .when(!desktop, |t| t.text_base())
                        .number_of_lines(1)
                        .text_color(tokens::muted_text),
                ),
        )
}

fn hero() -> impl IntoElement {
    let pair = |verse: AnyElement, meaning: eq_core::i18n::Key| {
        view().flex_col().items_center().gap_1().child(verse).child(
            text(t(meaning))
                .text_xs()
                .text_center()
                .text_color(tokens::muted_text),
        )
    };
    view()
        .w_full()
        .flex_col()
        .items_center()
        .gap_6()
        .pt(px(if is_desktop() { 32.0 } else { 8.0 }))
        .child(pair(
            bismillah(240.0, Some(tr(keys::LANDING_BISMILLAH)))
                .text_color(move || theme().foreground)
                .into_element(),
            keys::LANDING_BISMILLAH_MEANING,
        ))
        .child(pair(
            plain_ayah(tr(keys::LANDING_IQRA), None, || ArabicStyle {
                size: 26.0,
                ..ArabicStyle::of(QuranScript::Uthmani)
            })
            .text_color(move || theme().foreground)
            .into_element(),
            keys::LANDING_IQRA_MEANING,
        ))
        .child(search_field())
}

fn often_opened() -> impl IntoElement {
    let chips = OFTEN_OPENED.map(|num| {
        let name = meta()
            .surah(num)
            .map(|s| s.name.clone())
            .unwrap_or_default();
        pill(SharedString::from(name), move || {
            nav::push(reader_route(ReaderScope::Surah(num)))
        })
        .flex_none()
        .into_element()
    });
    view()
        .w_full()
        .flex_col()
        .gap_1()
        .pt_8()
        .child(eyebrow(t(keys::LANDING_OFTEN_OPENED)))
        .child(
            scroll()
                .horizontal()
                .scrollbar(false)
                .mx(px(-PAGE_PAD))
                .px(px(PAGE_PAD))
                .py_1()
                .gap_2()
                .children(chips),
        )
}

fn cards_strip(data: Signal<HomeData>) -> impl IntoElement {
    let count = computed(move || data.with(|d| d.cards.len()));
    when(
        move || count.get() > 0,
        move || {
            let extra = move || count.get().saturating_sub(STRIP_LIMIT);
            view()
                .w_full()
                .flex_col()
                .gap_3()
                .pt_8()
                .child(
                    view()
                        .w_full()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .child(eyebrow(t(keys::READER_CARDS_STRIP_TITLE)))
                        .child(button_with(
                            move || {
                                let arrow = if is_rtl() { "←" } else { "→" };
                                let n = extra();
                                if n > 0 {
                                    return SharedString::from(format!(
                                        "{} {arrow}",
                                        strip_more(n)()
                                    ));
                                }
                                SharedString::from(arrow)
                            },
                            ButtonVariant::Ghost,
                            ButtonSize::Small,
                            false,
                            Some(tr(keys::LANDING_INDEX_YOURS)),
                            || nav::push(Route::Yours),
                        )),
                )
                .child(card_grid(data, STRIP_LIMIT, false))
                .into_element()
        },
    )
}

const CARD_MIN_W: f32 = 260.0;
const CARD_GAP: f32 = 12.0;
const PAGE_PAD: f32 = 16.0;

fn columns_for(width: f32) -> u32 {
    let room = width - 2.0 * PAGE_PAD + CARD_GAP;
    let cols = (room / (CARD_MIN_W + CARD_GAP)).floor().max(1.0);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let cols = cols as u32;
    cols
}

fn card_geometry() -> (f32, f32, f32) {
    if is_desktop() {
        return (12.0, 8.0, 72.0);
    }
    (16.0, 12.0, 82.0)
}

fn surah_bar() -> impl IntoElement {
    let tabs = [
        (keys::LANDING_INDEX_JUZ, Route::JuzIndex),
        (keys::LANDING_INDEX_PAGES, Route::PagesIndex),
        (keys::LANDING_INDEX_YOURS, Route::Yours),
    ];
    let links = !is_desktop()
        && !matches!(
            os(),
            nsh_core::platform::Os::Ios | nsh_core::platform::Os::Android
        );
    view()
        .w_full()
        .flex_row()
        .items_center()
        .gap_2()
        .pt_8()
        .pb_2()
        .border_b_1()
        .border_color(move || theme().border)
        .child(section_title(t(keys::LANDING_INDEX_SURAHS)))
        .children(
            links
                .then(|| {
                    tabs.map(|(key, route)| {
                        button_with(
                            t(key),
                            ButtonVariant::Ghost,
                            ButtonSize::Small,
                            false,
                            None,
                            move || nav::push(route.clone()),
                        )
                        .into_element()
                    })
                })
                .into_iter()
                .flatten(),
        )
        .child(view().flex_1())
        .child(
            text(meta().surahs().len().to_string())
                .text_xs()
                .tabular_nums()
                .text_color(tokens::muted_text),
        )
}

fn surah_cell(at: Position) -> impl IntoElement {
    let surah = move || meta().surahs().get(at.index());
    let num = move || surah().map_or(0, |s| s.num);
    let field = move |f: fn(&'static Surah) -> &'static str| {
        move || SharedString::from(surah().map_or("", f))
    };
    let hue = move || u8::try_from(at.index() % 8).unwrap_or(0) + 1;
    let (pad_x, pad_y, height) = card_geometry();
    let side = if is_desktop() { 36.0 } else { 40.0 };
    pressable_card("", move || {
        let n = untracked(num);
        if n > 0 {
            nav::push(reader_route(ReaderScope::Surah(n)));
        }
    })
    .accessibility_label(move || {
        let Some(s) = surah() else {
            return SharedString::default();
        };
        SharedString::from(format!("{} {}, {}", s.num, s.name, s.meaning))
    })
    .h(px(height))
    .px(px(pad_x))
    .py(px(pad_y))
    .flex_row()
    .items_center()
    .gap_3()
    .child(
        view()
            .size(px(side))
            .flex_none()
            .items_center()
            .justify_center()
            .rounded_full()
            .border(px(1.5))
            .border_color(move || tokens::hue(hue()).opacity(0.55))
            .bg(move || tokens::hue_soft(hue()))
            .child(
                text(move || SharedString::from(num().to_string()))
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .tabular_nums()
                    .text_color(move || tokens::hue_legible(hue())),
            ),
    )
    .child(
        view()
            .flex_1()
            .min_w(px(0.0))
            .flex_col()
            .gap_0p5()
            .child(
                text(field(|s| s.name.as_str()))
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .number_of_lines(1),
            )
            .child(
                text(field(|s| s.meaning.as_str()))
                    .text_xs()
                    .number_of_lines(1)
                    .text_color(tokens::muted_text),
            )
            .child(
                text(t_args(keys::LANDING_SURAH_AYAHS, move || {
                    vec![(
                        "count",
                        i64::from(surah().map_or(0, |s| s.ayah_count)).into(),
                    )]
                }))
                .text_xs()
                .number_of_lines(1)
                .text_color(tokens::muted_text),
            ),
    )
    .child(
        view()
            .flex_none()
            .child(arabic_name(field(|s| s.arabic.as_str()), 19.0)),
    )
}

fn home_header(data: Signal<HomeData>) -> impl IntoElement {
    view()
        .w_full()
        .flex_col()
        .text_color(move || theme().foreground)
        .child(hero())
        .child(often_opened())
        .child(cards_strip(data))
        .child(surah_bar())
}

pub fn page() -> impl IntoElement {
    crate::features::downloads::dev_capture();
    follow_notes_owner();
    let data = home_data();
    let width = signal(0.0_f32);
    let cols = computed(move || columns_for(width.get()));
    list(meta().surahs().len(), surah_cell)
        .header(home_header(data))
        .footer(when(
            || !crate::shell::desktop(),
            || {
                view()
                    .w_full()
                    .pt_5()
                    .text_color(move || theme().foreground)
                    .child(footer())
                    .into_element()
            },
        ))
        .columns(move || cols.get())
        .estimated_item_size(px(card_geometry().2))
        .row_gap(px(CARD_GAP))
        .column_gap(px(CARD_GAP))
        .content_padding_x(px(PAGE_PAD))
        .content_padding_top(px(PAGE_PAD))
        .content_padding_bottom(move || px(24.0 + safe_area().bottom.0))
        .content_inset(page_insets(0.0))
        .on_layout(move |b: &Bounds<Points>| {
            let w = b.size.width.0;
            if (width.get_untracked() - w).abs() > 0.5 {
                width.set(w);
            }
        })
        .flex_1()
}
