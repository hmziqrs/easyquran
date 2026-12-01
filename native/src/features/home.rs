//! Home (PARITY A3; web `(marketing)/+page.svelte`, `lib/home/LandingCards.svelte`).
//! Contract: `pub fn page() -> impl IntoElement`.
//!
//! The landing hero (bismillah, iqra, the search pill that opens the
//! palette, often-opened surahs), the personal cards strip (hidden until
//! the device has cards: up to four tiles and the way to Yours), the surah
//! index and the footer. The widget column lives on Yours.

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

// --- hero ---------------------------------------------------------------------

/// The search field that opens the palette: on the desktops a Mac search
/// field (32 points, small corners, magnifier first), on phones a 44-point
/// pill, never a slab.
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

/// The hero: the bismillah and the iqra, each over its meaning (a tight
/// pair), then the search field, centered.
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

/// "Often opened": a small caption over one line of compact chips that
/// scrolls sideways when the row is wider than the page (never wraps).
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
                // Bleeds through the page's side padding to the list's
                // edges, so chips scroll out at the screen edge instead of
                // being cut 16pt in; the padding keeps the first chip on
                // the page's leading edge at rest.
                .mx(px(-PAGE_PAD))
                .px(px(PAGE_PAD))
                // Room inside the scroll for the chips' touch slop and
                // focus ring, which its clip would cut.
                .py_1()
                .gap_2()
                .children(chips),
        )
}

// --- cards strip ---------------------------------------------------------------

/// `LandingCards`: hidden while the device has no cards; else the title,
/// "{n} more →" (or "→") to Yours, and up to four tiles.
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
                                // Forward points the reading way: left in
                                // right-to-left layouts.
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

// --- surah index ------------------------------------------------------------------

/// The narrowest a surah card gets before the grid drops a column (the
/// web's `minmax(260px, 1fr)`), and the gap between cards.
const CARD_MIN_W: f32 = 260.0;
const CARD_GAP: f32 = 12.0;
/// The page's side padding (`page_body`'s `p_4`).
const PAGE_PAD: f32 = 16.0;

/// How many card columns fit a list `width` wide.
fn columns_for(width: f32) -> u32 {
    let room = width - 2.0 * PAGE_PAD + CARD_GAP;
    let cols = (room / (CARD_MIN_W + CARD_GAP)).floor().max(1.0);
    // At most 114 columns; the cast cannot truncate meaningfully.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let cols = cols as u32;
    cols
}

/// A surah card's padding (sides, top and bottom) and its exact height:
/// the medallion beside three lines (14/20 name, 12/16 meaning and count,
/// 2-point gaps) is 56 points of content. Every card is this tall, so the
/// list's estimate is the size and nothing moves while it scrolls. Touch
/// cards add their 1-point hairline at the top and bottom; desktop rows
/// draw none.
fn card_geometry() -> (f32, f32, f32) {
    if is_desktop() {
        return (12.0, 8.0, 72.0);
    }
    (16.0, 12.0, 82.0)
}

/// The bar over the surah grid: the section title, the web's index links
/// where no sidebar or tab bar reaches those pages, and the surah count,
/// on the cards' leading and trailing edges.
fn surah_bar() -> impl IntoElement {
    let tabs = [
        (keys::LANDING_INDEX_JUZ, Route::JuzIndex),
        (keys::LANDING_INDEX_PAGES, Route::PagesIndex),
        (keys::LANDING_INDEX_YOURS, Route::Yours),
    ];
    // The links are the web's: the desktops' sidebar and the phones' tab
    // bar (Read's segments, the Yours tab) already reach those pages. Only
    // other targets (the web-sized windows) keep them.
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

/// One surah card, a recycled list cell: built once per cell, and every
/// field reads the cell's position inside its binding, so a cell that
/// shows another surah only re-runs those bindings. No state lives here.
/// The medallion, the name over its meaning and ayah count, the Arabic
/// name on the trailing edge, centered on the card.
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
    // One line in the Arabic face: a stable height, shaped only when the
    // cell shows another surah.
    .child(
        view()
            .flex_none()
            .child(arabic_name(field(|s| s.arabic.as_str()), 19.0)),
    )
}

/// Above the grid, outside the recycling: the hero, the often-opened
/// row, the cards strip and the grid's bar. Each section brings its own
/// space above it (a hidden strip leaves no gap behind).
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

/// Home is one virtualized list: only the surah cards near the viewport
/// exist, and their cells are recycled as it scrolls. The hero and the
/// footer are its header and footer cells, made once.
pub fn page() -> impl IntoElement {
    crate::features::downloads::dev_capture();
    follow_notes_owner();
    let data = home_data();
    let width = signal(0.0_f32);
    let cols = computed(move || columns_for(width.get()));
    virtual_list(meta().surahs().len(), surah_cell)
        .header(home_header(data))
        // The web's site footer; desktops reach its pages from the Help menu.
        .footer(when(
            || !crate::shell::desktop(),
            || {
                view()
                    .w_full()
                    // With the list's row gap: the page's 32pt region gap.
                    .pt_5()
                    .text_color(move || theme().foreground)
                    .child(footer())
                    .into_element()
            },
        ))
        .columns(move || cols.get())
        // Every card is exactly this tall (`card_geometry`).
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
