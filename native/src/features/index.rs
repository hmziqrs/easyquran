//! Surah, juz and pages indexes (PARITY C1, B3): the web's
//! `routes/(application)/{surah,juz,pages}/+page.svelte` with
//! `_reader/IndexTabs.svelte` above them. Contract:
//! `pub fn surah_index_page() -> impl IntoElement`,
//! `pub fn juz_index_page() -> impl IntoElement`,
//! `pub fn pages_index_page() -> impl IntoElement`.
//!
//! The data is the baked division table (`eq_core::quran::meta`): static,
//! no store. Every index is a virtualized list of fixed-height rows (114
//! surahs, 30 juz, and the pages as a grid: tile rows under 30 sticky juz
//! headers); a row or tile press pushes the reader at that scope.
//!
//! Divergences, all pending a store this slice does not own: rows open
//! the Arabic reader (the web carries the last-read translation context,
//! `resumeCtxFor(reader.lastRead)`), and the surah order (mushaf /
//! revelation, the web sidebar's control) is kept for the page's life
//! only.

use std::sync::OnceLock;

use eq_core::i18n::{self, Locale, keys};
use eq_core::quran::meta::{Place, RangeEntry, RangeKind, Surah, SurahSort, meta};
use nsh_base::theme;
use nsh_core::{JsonValue, color::Rgba, element::NativeEvent, prelude::*};

use crate::shell::{
    nav,
    routes::{ReaderScope, ReaderTarget, Route},
};
use crate::stores::{
    locale::{locale, t, tr},
    search::load_resume,
};
use crate::ui::{arabic::HAFS_FAMILY, button, chip, field, layout, motion, text, tokens};

/// The route a row opens. The one place the reader route is built from
/// an index, so a change to `Route::Reader` is fixed here.
pub fn reader_route(scope: ReaderScope) -> Route {
    Route::Reader(eq_core::routes::ReaderLink {
        target: ReaderTarget::arabic(scope),
        mode: None,
        more: Vec::new(),
    })
}

fn open_reader(scope: ReaderScope) {
    nav::push(reader_route(scope));
}

// --- Shared frame -------------------------------------------------------------

/// Which index a page is (`IndexTabs` `active`).
#[derive(Clone, Copy, PartialEq, Eq)]
enum IndexTab {
    Surah,
    Juz,
    Pages,
}

const TABS: [(IndexTab, i18n::Key); 3] = [
    (IndexTab::Surah, keys::READER_INDEX_SURAHS_TITLE),
    (IndexTab::Juz, keys::READER_INDEX_JUZ_TITLE),
    (IndexTab::Pages, keys::READER_INDEX_PAGES_TITLE),
];

/// The Read tab's index switch: which index it shows. The switcher swaps
/// the index in place under one title, as a segmented control does; the
/// desktop sidebar lists each index as its own page instead.
#[derive(Clone, Copy)]
struct IndexSwitch(Signal<IndexTab>);

/// Whether the desktop sidebar lists the three indexes (a desktop window
/// wide enough for the sidebar): each index is then its own page and its
/// controls sit in the window's toolbar. Elsewhere one page switches them
/// in place. Read at mount: the shell remakes its pages when the window
/// crosses the sidebar's width.
fn sidebar_lists_indexes() -> bool {
    is_desktop() && untracked(crate::shell::desktop)
}

/// The theme's accent as `[r, g, b]` from 0 to 1, the tint the system
/// segmented control takes (as `ui::native::segmented` tints its own).
fn segment_tint() -> JsonValue {
    let primary = theme().primary;
    let c = Rgba::from(if dark() { primary.dark } else { primary.light });
    JsonValue::from(vec![f64::from(c.r), f64::from(c.g), f64::from(c.b)])
}

/// A segmented switch over `items`. Desktops keep the app's compact
/// toolbar control ([`crate::ui::native::segmented`]). Phones span the
/// content width with equal segments, as iOS lays out a primary scope
/// switch: the system `UISegmentedControl` stretched to the width on an
/// iPhone (its segments share the frame equally), equal-width choice pills
/// elsewhere. `selected` is read tracked; `on_select` gets the index.
fn wide_segmented(
    items: Vec<&'static str>,
    spoken: &'static str,
    selected: impl Fn() -> usize + Copy + 'static,
    on_select: impl Fn(usize) + Copy + 'static,
) -> AnyElement {
    if is_desktop() {
        let items = items
            .into_iter()
            .map(|item| (SharedString::from(item), item))
            .collect();
        return crate::ui::native::segmented(items, spoken, selected, on_select);
    }
    if crate::ui::native::native_controls() {
        // The shared wrapper pins the control to its intrinsic width; a
        // width from the style wins over the component's own size.
        let control = nsh_core::element::native(crate::ui::native::SEGMENTED)
            .prop("items", JsonValue::from(items))
            .prop("selected", move || JsonValue::from(selected()))
            .prop("tint", segment_tint)
            .on_native_event(move |e: &NativeEvent| {
                if &*e.name == "change"
                    && let Some(at) = e.data["index"]
                        .as_u64()
                        .and_then(|at| usize::try_from(at).ok())
                {
                    on_select(at);
                }
            })
            .w_full();
        return view().w_full().label(spoken).child(control).into_element();
    }
    view()
        .w_full()
        .flex_row()
        .items_stretch()
        .gap_2()
        .label(spoken)
        .children(items.into_iter().enumerate().map(move |(at, item)| {
            button::choice_button(
                item,
                item,
                move || selected() == at,
                false,
                move || on_select(at),
            )
            .flex_1()
            .min_w(px(0.0))
        }))
        .into_element()
}

/// The index switcher: Surahs / Juz / Pages. Made again on a locale switch
/// (the segments' names are fixed when made).
fn index_tabs(active: IndexTab, l: Locale) -> impl IntoElement {
    let items = TABS.iter().map(|(_, key)| i18n::tr(l, *key)).collect();
    let at = TABS.iter().position(|(tab, _)| *tab == active).unwrap_or(0);
    wide_segmented(
        items,
        i18n::tr(l, keys::READER_BROWSE),
        move || at,
        move |next| {
            // The segments swap the index in place under one title, as a
            // segmented control does: never a route.
            if next != at
                && let Some(IndexSwitch(tab)) = use_context::<IndexSwitch>()
                && let Some((next_tab, _)) = TABS.get(next)
            {
                tab.set(*next_tab);
            }
        },
    )
}

/// The bar above an index where one page switches the three (phones, and
/// a desktop window too narrow for the sidebar): the switcher spans the
/// width, and `below` (only the pages index's jump row) sits under it.
/// Counts go in the list's own header, so nothing floats beside the
/// control. With the sidebar, the controls live in the window's toolbar
/// instead ([`toolbar_tools`]).
fn index_bar(active: IndexTab, below: Option<AnyElement>) -> AnyElement {
    let tabs = dynamic(move || index_tabs(active, locale()).into_element());
    let bar = view()
        .w_full()
        .flex_col()
        .gap_2()
        .px(px(LIST_PAD))
        .pt_2()
        .pb_2()
        .child(tabs);
    match below {
        Some(below) => bar.child(below).into_element(),
        None => bar.into_element(),
    }
}

/// A sidebar index's controls, in the window's toolbar after its title
/// (a Mac app's unified toolbar): one row, nothing stacked under it.
fn toolbar_tools(tools: impl Fn() -> AnyElement + 'static) {
    crate::shell::page::set_toolbar_items(move || {
        view()
            .flex_row()
            .items_center()
            .gap_3()
            .child(tools())
            .into_element()
    });
}

/// A list's caption row above its first row: the quiet count at the
/// start and, when given, a control at the end (the surah order). The
/// list's row gap spaces it from the first row.
fn list_caption(
    label: impl Fn() -> SharedString + 'static,
    end: Option<AnyElement>,
) -> impl IntoElement {
    view()
        .w_full()
        .min_h(px(32.0))
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .child(
            text(label)
                .text_xs()
                .tabular_nums()
                .number_of_lines(1)
                .text_color(tokens::muted_text),
        )
        .child(end)
}

/// The quiet row count at the end of an index bar.
fn count_label(count: impl Fn() -> SharedString + 'static) -> impl IntoElement {
    text(count)
        .text_xs()
        .tabular_nums()
        .text_color(tokens::muted_text)
}

/// A list row's padding: compact on the desktops, a full touch row on
/// phones.
fn row_pad() -> (f32, f32) {
    if is_desktop() {
        return (12.0, 8.0);
    }
    (16.0, 12.0)
}

/// The space at the end of a list: clear of the phone's floating tab bar
/// and the home indicator under it.
fn list_end() -> f32 {
    let room = layout::tab_bar_room();
    if room > 0.0 {
        return 16.0 + room + untracked(|| safe_area().bottom.0);
    }
    16.0 + untracked(|| safe_area().bottom.0)
}

/// A row's feedback. Desktops tint under the pointer and darken while
/// pressed, at once and without moving, as AppKit's list rows do: no
/// color transition, so a row the wheel carries under a still pointer
/// (or a recycled cell showing new data) never starts an animation.
/// Phones give the small press, and only the transform eases. A group,
/// so a row's badge follows its hover. Style only: cells are recycled.
fn row_feedback(card: nsh_base::ButtonElement) -> nsh_base::ButtonElement {
    let card = card.group();
    if !is_desktop() {
        return card
            .transition_transform()
            .duration(motion::FAST)
            .ease_out()
            .active(|s| {
                if reduce_motion() {
                    return s;
                }
                motion::pressed(s)
            });
    }
    card.transition_none()
        .hover(|s| s.bg(tokens::surface_hover))
        .active(|s| s.bg(tokens::primary_soft))
}

/// An Arabic name in the Arabic face, right to left whatever the UI locale.
pub(crate) fn arabic_name(
    label: impl Fn() -> SharedString + 'static,
    size: f32,
) -> impl IntoElement {
    text(label)
        .text_size(px(size))
        .font_family(HAFS_FAMILY)
        .writing_direction(WritingDirection::Rtl)
        .number_of_lines(1)
        .text_color(tokens::foreground_secondary)
}

/// A round number medallion in hue `slot` (the surah cards' `HUE_EDGE` /
/// `HUE_DIM`).
fn medallion(
    number: impl Fn() -> SharedString + 'static,
    slot: impl Fn() -> u8 + Copy + 'static,
) -> View {
    // The ring is quiet at rest and comes up to the full hue under the
    // pointer (the row is its group). No transition: the colors are bound
    // to the row's surah, so an eased medallion would animate on every
    // recycle while the list scrolls.
    let side = if is_desktop() { 32.0 } else { 40.0 };
    let digits = if is_desktop() { 13.0 } else { 15.0 };
    view()
        .size(px(side))
        .flex_none()
        .items_center()
        .justify_center()
        .rounded_full()
        .border(px(1.5))
        .border_color(move || tokens::hue(slot()).opacity(0.55))
        .bg(move || tokens::hue_soft(slot()))
        .group_hover(move |s| s.border_color(move || tokens::hue(slot())))
        .child(
            text(number)
                .text_size(px(digits))
                .font_weight(FontWeight::MEDIUM)
                .tabular_nums()
                .text_color(move || tokens::hue_legible(slot())),
        )
}

/// `hueSlotFor`: slots 1-8 cycling by position.
fn hue_slot(index: usize) -> u8 {
    u8::try_from((index.saturating_sub(1)) % 8).unwrap_or(0) + 1
}

/// "2:255".
fn verse_key((surah, ayah): (u16, u16)) -> String {
    format!("{surah}:{ayah}")
}

/// The surah's English name, "" past the table.
fn surah_name(num: u16) -> &'static str {
    meta().surah(num).map_or("", |s| s.name.as_str())
}

/// The sajdas inside a range, as verse keys.
fn sajdas_in(range: &RangeEntry) -> Vec<String> {
    meta()
        .sajdas()
        .iter()
        .filter(|s| s.global_index >= range.start_global && s.global_index <= range.end_global)
        .map(|s| format!("{}:{}", s.surah, s.ayah))
        .collect()
}

fn range_item(kind: i18n::Key, index: u16) -> String {
    i18n::tr_args(locale(), kind, &[("index", index.into())])
}

// --- Surah index --------------------------------------------------------------

pub fn surah_index_page() -> impl IntoElement {
    if sidebar_lists_indexes() {
        return surah_index_view().into_element();
    }
    read_index_view(IndexTab::Surah)
}

/// The Read tab: the three indexes behind one switcher, swapped in place
/// (see [`IndexSwitch`]), opening on `initial`. Each opening is its own
/// component, so the switch's context stays inside its page.
fn read_index_view(initial: IndexTab) -> AnyElement {
    match initial {
        IndexTab::Surah => read_from_surahs().into_element(),
        IndexTab::Juz => read_from_juz().into_element(),
        IndexTab::Pages => read_from_pages().into_element(),
    }
}

#[component]
fn ReadFromSurahs() -> impl IntoElement {
    read_index_body(IndexTab::Surah)
}

#[component]
fn ReadFromJuz() -> impl IntoElement {
    read_index_body(IndexTab::Juz)
}

#[component]
fn ReadFromPages() -> impl IntoElement {
    read_index_body(IndexTab::Pages)
}

fn read_index_body(initial: IndexTab) -> AnyElement {
    let tab = signal(initial);
    provide_context(IndexSwitch(tab));
    let shown = computed(move || tab.get());
    dynamic(move || match shown.get() {
        IndexTab::Surah => surah_index_view().into_element(),
        IndexTab::Juz => juz_index_view().into_element(),
        IndexTab::Pages => pages_index_view().into_element(),
    })
    .into_element()
}

#[component]
fn SurahIndexView() -> impl IntoElement {
    let sort = signal(SurahSort::Mushaf);
    let order = computed(move || {
        meta()
            .surahs_in_order(sort.get())
            .iter()
            .map(|s| s.num)
            .collect::<Vec<u16>>()
    });
    let (pad_x, pad_y) = row_pad();
    let row_h = surah_row_height();
    let list = nsh_core::prelude::list(
        move || order.with(Vec::len),
        move |at| {
            let surah = computed(move || order.with(|o| o.get(at.index()).copied()));
            let row = move || surah.get().and_then(|n| meta().surah(n));
            surah_row(row, pad_x, pad_y).h(px(row_h))
        },
    )
    .keys(move || order.get())
    // Every row is exactly this tall: the estimate is the size, so
    // no measurement moves the scroll offset.
    .estimated_item_size(px(row_h))
    .content_padding_x(px(LIST_PAD))
    .content_padding_bottom(px(list_end()))
    .row_gap(px(row_gap()))
    .flex_1();
    let count = move || -> SharedString {
        i18n::tr_args(
            locale(),
            keys::NATIVE_INDEX_SURAH_COUNT,
            &[("count", meta().surahs().len().into())],
        )
        .into()
    };
    if sidebar_lists_indexes() {
        // The order switch and the count in the window's toolbar, one row.
        toolbar_tools(move || {
            view()
                .flex_row()
                .items_center()
                .gap_3()
                .child(count_label(count))
                .child(dynamic(move || sort_switch(sort, locale())))
                .into_element()
        });
        return view()
            .flex_1()
            .flex_col()
            .child(list.content_padding_top(px(12.0)))
            .into_element();
    }
    // The count and the order menu caption the list and scroll away with
    // it; the bar above holds the index switch only.
    view()
        .flex_1()
        .flex_col()
        .child(index_bar(IndexTab::Surah, None))
        .child(list.header(list_caption(
            count,
            Some(dynamic(move || sort_menu(sort, locale())).into_element()),
        )))
        .into_element()
}

/// The surah orders (`Sidebar.svelte` `SORTS`), in the switch's order.
const SORTS: [(SurahSort, i18n::Key); 2] = [
    (SurahSort::Mushaf, keys::READER_SORT_MUSHAF),
    (SurahSort::Revelation, keys::READER_SORT_REVELATION),
];

/// The surah order as the toolbar's compact switch (desktops).
fn sort_switch(sort: Signal<SurahSort>, l: Locale) -> AnyElement {
    let items = SORTS
        .iter()
        .map(|(_, key)| {
            let label = i18n::tr(l, *key);
            (SharedString::from(label), label)
        })
        .collect();
    crate::ui::native::segmented(
        items,
        i18n::tr(l, keys::READER_SORT_LABEL),
        move || usize::from(sort.get() == SurahSort::Revelation),
        move |at| {
            if let Some((next, _)) = SORTS.get(at) {
                sort.set(*next);
            }
        },
    )
}

/// The surah order as a menu at the list's head (the system menu on
/// phones): a secondary choice, so it never stacks a second segmented
/// control under the index switch.
fn sort_menu(sort: Signal<SurahSort>, l: Locale) -> AnyElement {
    crate::ui::popups::action_menu(
        move || {
            let key = SORTS
                .iter()
                .find(|(s, _)| *s == sort.get())
                .map_or(keys::READER_SORT_MUSHAF, |(_, key)| *key);
            SharedString::from(i18n::tr(l, key))
        },
        move || {
            SORTS
                .iter()
                .map(|(order, key)| {
                    let order = *order;
                    crate::ui::popups::Action::new(i18n::tr(l, *key), move || sort.set(order))
                        .checked(untracked(|| sort.get()) == order)
                })
                .collect()
        },
    )
}

/// The gap between index rows: tight lists on the desktops, room for a
/// thumb between cards on phones.
fn row_gap() -> f32 {
    if is_desktop() {
        return 4.0;
    }
    8.0
}

fn name_of(s: &'static Surah) -> &'static str {
    s.name.as_str()
}

fn meaning_of(s: &'static Surah) -> &'static str {
    s.meaning.as_str()
}

fn arabic_of(s: &'static Surah) -> &'static str {
    s.arabic.as_str()
}

fn place_key(place: Place) -> i18n::Key {
    match place {
        Place::Meccan => keys::SEARCH_NAV_PLACE_MECCAN,
        Place::Medinan => keys::SEARCH_NAV_PLACE_MEDINAN,
    }
}

/// A surah row's fixed height: the taller of its two columns (name over
/// meaning, 20 + 2 + 16; the Arabic name over the count, 28 + 16) inside
/// the row padding (8 a side on the desktops; 12 and the card's hairlines
/// on phones).
fn surah_row_height() -> f32 {
    if is_desktop() {
        return 60.0;
    }
    70.0
}

/// One surah: medallion, name over meaning, then the Arabic name over the
/// ayah count and place at the trailing edge, so the row reads in two
/// lines and its columns line up from row to row.
fn surah_row(
    row: impl Fn() -> Option<&'static Surah> + Copy + 'static,
    pad_x: f32,
    pad_y: f32,
) -> nsh_base::ButtonElement {
    let num = move || row().map_or(0, |s| s.num);
    let field = move |f: fn(&'static Surah) -> &'static str| {
        move || SharedString::from(row().map_or("", f))
    };
    row_feedback(layout::pressable_card("", move || {
        if num() > 0 {
            open_reader(ReaderScope::Surah(num()));
        }
    }))
    .accessibility_label(move || {
        let Some(s) = row() else {
            return SharedString::default();
        };
        format!("{} {}, {}", s.num, s.name, s.meaning).into()
    })
    .flex_row()
    .items_center()
    .gap_3()
    .px(px(pad_x))
    .py(px(pad_y))
    .child(medallion(
        move || num().to_string().into(),
        move || hue_slot(usize::from(num())),
    ))
    .child(
        view()
            .flex_1()
            .min_w(px(0.0))
            .flex_col()
            .gap_0p5()
            .child(
                text(field(name_of))
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .number_of_lines(1),
            )
            .child(
                text(field(meaning_of))
                    .text_xs()
                    .number_of_lines(1)
                    .text_color(tokens::muted_text),
            ),
    )
    .child(
        view()
            .flex_none()
            .flex_col()
            .items_end()
            .child(
                text(field(arabic_of))
                    .text_size(px(18.0))
                    .line_height(px(28.0))
                    .font_family(HAFS_FAMILY)
                    .writing_direction(WritingDirection::Rtl)
                    .number_of_lines(1)
                    .text_color(tokens::foreground_secondary),
            )
            .child(
                text(move || {
                    let Some(s) = row() else {
                        return SharedString::default();
                    };
                    let count = i18n::tr_args(
                        locale(),
                        keys::READER_INDEX_AYAH_COUNT,
                        &[("count", s.ayah_count.into())],
                    );
                    format!("{count} · {}", tr(place_key(s.place))).into()
                })
                .text_xs()
                .tabular_nums()
                .number_of_lines(1)
                .text_color(tokens::muted_text),
            ),
    )
}

// --- Juz index ----------------------------------------------------------------

/// What a juz row shows that does not depend on the locale, made once
/// from the division table so a recycled row only reads a slice.
struct JuzInfo {
    /// "Al-Fatihah 1:1 – Al-Baqarah 2:141".
    bounds: String,
    /// The sajdas inside, as verse keys ("32:15, 38:24"), for the chip's
    /// spoken name.
    sajda_keys: String,
    sajda_count: usize,
    /// Each hizb's first verse key.
    hizb_first: [String; 2],
}

fn juz_infos() -> &'static [JuzInfo] {
    static INFOS: OnceLock<Vec<JuzInfo>> = OnceLock::new();
    INFOS.get_or_init(|| {
        let m = meta();
        let hizb_first = |hizb: u8| {
            m.hizb_range(hizb)
                .map(|r| verse_key(r.first))
                .unwrap_or_default()
        };
        m.ranges(RangeKind::Juz)
            .iter()
            .map(|r| {
                let sajdas = sajdas_in(r);
                let juz = u8::try_from(r.index).unwrap_or(1);
                JuzInfo {
                    bounds: format!("{} – {}", bound_label(r.first), bound_label(r.last)),
                    sajda_keys: sajdas.join(", "),
                    sajda_count: sajdas.len(),
                    hizb_first: [hizb_first(juz * 2 - 1), hizb_first(juz * 2)],
                }
            })
            .collect()
    })
}

fn juz_info(index: u16) -> Option<&'static JuzInfo> {
    juz_infos().get(usize::from(index).checked_sub(1)?)
}

/// A juz row's fixed height. Desktops: one list row (two lines, 8 of
/// padding a side). Phones: one card, the juz (two lines, 12 a side) over
/// a hairline and its two hizbs' strip (44), inside the card's hairlines.
fn juz_row_height() -> f32 {
    if is_desktop() {
        return 56.0;
    }
    JUZ_TOP_H + 1.0 + HIZB_STRIP_H + 2.0
}

/// The juz part of a phone juz card.
const JUZ_TOP_H: f32 = 64.0;
/// The hizb strip of a phone juz card: the touch target's height.
const HIZB_STRIP_H: f32 = 44.0;

pub fn juz_index_page() -> impl IntoElement {
    if sidebar_lists_indexes() {
        return juz_index_view().into_element();
    }
    read_index_view(IndexTab::Juz)
}

#[component]
fn JuzIndexView() -> impl IntoElement {
    let count = juz_infos().len();
    let (pad_x, pad_y) = row_pad();
    let row_h = juz_row_height();
    let count_text = move || -> SharedString {
        i18n::tr_args(locale(), keys::READER_JUZ_COUNT, &[("count", count.into())]).into()
    };
    let list = nsh_core::prelude::list(count, move |at| {
        let index = computed(move || u16::try_from(at.index() + 1).unwrap_or(1));
        juz_row(move || index.get(), pad_x, pad_y, row_h)
    })
    // Rows are exactly `row_h`: the estimate is the size.
    .estimated_item_size(px(row_h))
    .content_padding_x(px(LIST_PAD))
    .content_padding_bottom(px(list_end()))
    .row_gap(px(row_gap()))
    .flex_1();
    if sidebar_lists_indexes() {
        toolbar_tools(move || count_label(count_text).into_element());
        return view()
            .flex_1()
            .flex_col()
            .child(list.content_padding_top(px(12.0)))
            .into_element();
    }
    // The count captions the list instead of floating beside the switch.
    view()
        .flex_1()
        .flex_col()
        .child(index_bar(IndexTab::Juz, None))
        .child(list.header(list_caption(count_text, None)))
        .into_element()
}

/// "Al-Fatihah 1:1".
fn bound_label(verse: (u16, u16)) -> String {
    format!("{} {}", surah_name(verse.0), verse_key(verse))
}

/// The sajda chip's text: "Sajda" for one, "2 sajdas" for more.
fn sajda_label(count: usize) -> String {
    if count == 1 {
        return tr(keys::READER_INDEX_SAJDA).to_owned();
    }
    i18n::tr_args(
        locale(),
        keys::READER_INDEX_SAJDA_COUNT,
        &[("count", count.into())],
    )
}

/// One juz: the juz itself (its number, where it starts and ends, its
/// sajdas), then its two hizbs, each its own reader. Desktops: one list
/// row, the hizbs as row actions at the trailing edge. Phones: one card,
/// the juz over a quiet strip of its two hizbs (no second row of big
/// pills). The shape is fixed, so a recycled row only rebinds its texts:
/// the sajda chip hides rather than being made and dropped.
fn juz_row(
    index: impl Fn() -> u16 + Copy + 'static,
    pad_x: f32,
    pad_y: f32,
    row_h: f32,
) -> impl IntoElement {
    let info = move || juz_info(index());
    let sajdas = move || info().map_or(0, |i| i.sajda_count);
    let juz = move || u8::try_from(index()).unwrap_or(1);
    let wide = is_desktop();
    let hizb = move |half: u8| -> AnyElement {
        let number = move || juz() * 2 - 1 + half;
        let label = move || {
            let first = info().map_or("", |i| i.hizb_first[usize::from(half)].as_str());
            SharedString::from(format!(
                "{} · {first}",
                range_item(keys::READER_HIZB_ITEM, u16::from(number()))
            ))
        };
        let open = move || open_reader(ReaderScope::Hizb(number()));
        if wide {
            return button::button_with(
                label,
                button::ButtonVariant::Secondary,
                button::ButtonSize::Small,
                false,
                None,
                open,
            )
            .into_element();
        }
        hizb_link(label, open)
    };
    let juz_part = row_feedback(layout::pressable_card("", move || {
        open_reader(ReaderScope::Juz(juz()))
    }))
    .accessibility_label(move || SharedString::from(range_item(keys::READER_JUZ_ITEM, index())))
    .flex_row()
    .items_center()
    .gap_3()
    .px(px(pad_x))
    .py(px(pad_y))
    .child(medallion(
        move || SharedString::from(index().to_string()),
        move || hue_slot(usize::from(index())),
    ))
    .child(
        view()
            .flex_1()
            .min_w(px(0.0))
            .flex_col()
            .gap_0p5()
            .child(
                text(move || SharedString::from(range_item(keys::READER_JUZ_ITEM, index())))
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .number_of_lines(1),
            )
            .child(
                text(move || SharedString::from(info().map_or("", |i| i.bounds.as_str())))
                    .text_xs()
                    .number_of_lines(1)
                    .text_color(tokens::muted_text),
            ),
    )
    .child(
        chip::chip(
            move || SharedString::from(sajda_label(sajdas())),
            chip::ChipTone::Accent,
            false,
        )
        .label(move || SharedString::from(info().map_or("", |i| i.sajda_keys.as_str())))
        .style_when(move || sajdas() == 0, |s| s.hidden()),
    );
    if wide {
        return view()
            .w_full()
            .h(px(row_h))
            .flex_row()
            .items_center()
            .gap_2()
            .child(juz_part.flex_1().min_w(px(0.0)).h_full())
            .child(hizb(0))
            .child(hizb(1))
            .into_element();
    }
    // One card: the juz part draws no frame of its own (the card clips it
    // to its corners), and the hizbs share the strip under a hairline.
    view()
        .w_full()
        .h(px(row_h))
        .flex_col()
        .overflow_hidden()
        .rounded(tokens::radius_md)
        .border_1()
        .border_color(move || theme().border)
        .bg(move || theme().card)
        // Its press tints in place: a shrink of the top half alone would
        // pull it away from the hizb strip under it inside the clipped card.
        .child(
            juz_part
                .h(px(JUZ_TOP_H))
                .border(px(0.0))
                .rounded_none()
                .active(|s| s.scale(1.0)),
        )
        .child(
            view()
                .w_full()
                .h(px(HIZB_STRIP_H))
                .flex_row()
                .items_center()
                .gap_1()
                .px_1()
                .border_t_1()
                .border_color(move || theme().border)
                .child(view().flex_1().min_w(px(0.0)).child(hizb(0)))
                .child(view().flex_1().min_w(px(0.0)).child(hizb(1))),
        )
        .into_element()
}

/// A phone juz card's hizb link: secondary to the card's "Juz 1" title
/// (one step smaller, regular weight, muted ink) over the strip's full
/// 44-point height, with the rows' quiet tint under the finger.
fn hizb_link(
    label: impl Fn() -> SharedString + Copy + 'static,
    on_press: impl Fn() + 'static,
) -> AnyElement {
    motion::eased(nsh_base::button())
        .on_press(on_press)
        .accessibility_label(label)
        .w_full()
        .h(px(HIZB_STRIP_H))
        .flex_row()
        .items_center()
        .justify_center()
        .px_2()
        .border(px(0.0))
        .rounded(tokens::radius_md)
        .bg(tokens::tint_rest)
        .hover(|s| s.bg(tokens::hover_tint))
        .active(|s| s.bg(tokens::press_tint))
        .child(
            text(label)
                .text_xs()
                .font_weight(FontWeight::NORMAL)
                .tabular_nums()
                .number_of_lines(1)
                .text_color(tokens::muted_text),
        )
        .into_element()
}

// --- Pages index --------------------------------------------------------------
//
// A grid of page tiles under sticky juz headers. Sticky rows need a list of
// one column, so the grid is laid out as rows of `cols` tiles: the list's
// items are juz headers and tile rows. Every cell has the same fixed shape
// (a header and a row of `cols` tiles, one of the two hidden), and every
// item a fixed height, so recycling only rebinds texts and colors: no
// subtree is made or dropped, no row is measured twice, and the scroll
// offset never moves under the reader. The page data is built once.

/// The list's side padding.
const LIST_PAD: f32 = 16.0;

/// The pages grid's measures for the target.
#[derive(Clone, Copy)]
struct PagesMetrics {
    /// A juz header's height (its rhythm space is inside it).
    header_h: f32,
    /// A tile row's height.
    tile_h: f32,
    /// Between tiles, and between rows.
    gap: f32,
    /// The narrowest a tile gets before a column goes.
    tile_min: f32,
    min_cols: usize,
    max_cols: usize,
}

fn pages_metrics() -> PagesMetrics {
    if is_desktop() {
        return PagesMetrics {
            header_h: 52.0,
            // 28 + 16 + 2 + 16 of lines, 8 of padding and 1 of border a side.
            tile_h: 80.0,
            gap: 8.0,
            tile_min: 112.0,
            min_cols: 4,
            max_cols: 8,
        };
    }
    PagesMetrics {
        header_h: 56.0,
        tile_h: 84.0,
        gap: 8.0,
        tile_min: 96.0,
        min_cols: 3,
        max_cols: 5,
    }
}

/// How many tiles fit a row of a list `width` wide (0 before layout).
fn tile_columns(width: f32, m: PagesMetrics) -> usize {
    if width < 1.0 {
        return 0;
    }
    let room = width - 2.0 * LIST_PAD + m.gap;
    let fit = (room / (m.tile_min + m.gap)).floor().max(0.0);
    // A handful of columns; the cast cannot truncate meaningfully.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let fit = fit as usize;
    fit.clamp(m.min_cols, m.max_cols)
}

/// One page, as its tile shows it.
struct PageTile {
    /// The lead surah's name (the one opening on the page, else the first
    /// on it), "Al-Baqarah · +1" when the page draws from more.
    label: String,
    /// Every surah the page draws from, for its spoken name.
    names: String,
    /// "2:142".
    first: String,
    /// "2:145".
    last: String,
    /// A surah opens on this page.
    opens: bool,
    /// The sajdas on the page as verse keys, "" when none.
    sajda_keys: String,
}

/// The 604 pages' tiles, page `n` at `n - 1`.
fn page_tiles() -> &'static [PageTile] {
    static TILES: OnceLock<Vec<PageTile>> = OnceLock::new();
    TILES.get_or_init(|| {
        let m = meta();
        m.ranges(RangeKind::Page)
            .iter()
            .map(|page| {
                let surahs: Vec<&'static Surah> = (page.first.0..=page.last.0)
                    .filter_map(|n| m.surah(n))
                    .collect();
                let opening = surahs.iter().find(|s| {
                    s.start_global >= page.start_global && s.start_global <= page.end_global
                });
                let lead = opening.or(surahs.first()).map_or("", |s| s.name.as_str());
                let label = match surahs.len() {
                    0 | 1 => lead.to_owned(),
                    n => format!("{lead} · +{}", n - 1),
                };
                PageTile {
                    label,
                    names: surahs
                        .iter()
                        .map(|s| s.name.as_str())
                        .collect::<Vec<_>>()
                        .join(" · "),
                    first: verse_key(page.first),
                    last: verse_key(page.last),
                    opens: opening.is_some(),
                    sajda_keys: sajdas_in(page).join(", "),
                }
            })
            .collect()
    })
}

fn page_tile_of(page: u16) -> Option<&'static PageTile> {
    page_tiles().get(usize::from(page).checked_sub(1)?)
}

/// A juz section of the grid: the pages whose first verse is in the juz.
struct JuzSection {
    juz: u8,
    first_page: u16,
    last_page: u16,
    /// Where the juz starts: "Al-Baqarah 2:142".
    start: String,
}

fn juz_sections() -> &'static [JuzSection] {
    static SECTIONS: OnceLock<Vec<JuzSection>> = OnceLock::new();
    SECTIONS.get_or_init(|| {
        let m = meta();
        let mut out: Vec<JuzSection> = Vec::new();
        for page in m.ranges(RangeKind::Page) {
            let juz = m.juz_of_global(page.start_global);
            match out.last_mut() {
                Some(section) if section.juz == juz => section.last_page = page.index,
                _ => out.push(JuzSection {
                    juz,
                    first_page: page.index,
                    last_page: page.index,
                    start: m
                        .range(RangeKind::Juz, u16::from(juz))
                        .map(|r| bound_label(r.first))
                        .unwrap_or_default(),
                }),
            }
        }
        out
    })
}

/// An item of the pages list.
#[derive(Clone, Copy, PartialEq, Eq)]
enum PagesRow {
    /// The juz header of section `at` (into [`juz_sections`]).
    Header(u8),
    /// `len` tiles from page `first`.
    Tiles { first: u16, len: u8 },
}

/// The list's items for rows of `cols` tiles.
fn pages_rows(cols: usize) -> Vec<PagesRow> {
    let cols = u16::try_from(cols).unwrap_or(1).max(1);
    let mut out = Vec::new();
    for (at, section) in juz_sections().iter().enumerate() {
        out.push(PagesRow::Header(u8::try_from(at).unwrap_or(0)));
        let mut first = section.first_page;
        while first <= section.last_page {
            let len = (section.last_page - first + 1).min(cols);
            out.push(PagesRow::Tiles {
                first,
                len: u8::try_from(len).unwrap_or(1),
            });
            first += len;
        }
    }
    out
}

/// The item holding page `page`'s tile.
fn row_of_page(rows: &[PagesRow], page: u16) -> usize {
    rows.iter()
        .position(|row| match row {
            PagesRow::Tiles { first, len } => page >= *first && page < first + u16::from(*len),
            PagesRow::Header(_) => false,
        })
        .unwrap_or(0)
}

/// The first page an item shows (a header: its section's first page).
fn page_at_row(rows: &[PagesRow], row: usize) -> u16 {
    match rows.get(row) {
        Some(PagesRow::Tiles { first, .. }) => *first,
        Some(PagesRow::Header(at)) => juz_sections()
            .get(usize::from(*at))
            .map_or(1, |s| s.first_page),
        None => 1,
    }
}

/// Where the reader left off ("Continue reading").
#[derive(Clone, Copy, PartialEq, Eq)]
struct LastRead {
    surah: u16,
    ayah: u16,
    page: u16,
}

impl LastRead {
    fn of(surah: u16, ayah: u16) -> Option<Self> {
        let m = meta();
        let page = m.page_of_global(m.global_index_of(surah, ayah)?);
        Some(Self { surah, ayah, page })
    }
}

/// The marks a tile can carry beyond its data: the last-read page and the
/// page a jump landed on.
#[derive(Clone, Copy)]
struct PageMarks {
    last_read: Signal<Option<LastRead>>,
    jumped: Signal<Option<u16>>,
}

pub fn pages_index_page() -> impl IntoElement {
    if sidebar_lists_indexes() {
        return pages_index_view().into_element();
    }
    read_index_view(IndexTab::Pages)
}

#[component]
fn PagesIndexView() -> impl IntoElement {
    let m = pages_metrics();
    let width = signal(0.0_f32);
    let cols = computed(move || tile_columns(width.get(), m));
    let marks = PageMarks {
        last_read: signal(None),
        jumped: signal(None),
    };
    // The first page in view, kept across a rebuild of the list (a new
    // column count) so the reader stays where they were.
    let top = stored(0_u16);
    let list = element_ref();
    // A tile row lands just under its sticky juz header.
    let land = px(m.header_h + m.gap);
    let jump = move |page: u16| {
        marks.jumped.set(Some(page));
        let c = untracked(|| cols.get());
        if c == 0 {
            return;
        }
        let row = row_of_page(&pages_rows(c), page);
        let index = u32::try_from(row).unwrap_or(0);
        list.scroll_to_index(index, Percentage(0.0), land, !reduce_motion());
    };
    load_resume(move |resume| {
        let Some(at) = resume.and_then(|r| LastRead::of(r.surah, r.ayah)) else {
            return;
        };
        marks.last_read.set(Some(at));
        // The list was already built and the reader has not scrolled it:
        // open at the last-read page, as a first mount knowing it would.
        let c = untracked(|| cols.get());
        if c > 0 && top.get() <= 1 {
            let row = row_of_page(&pages_rows(c), at.page);
            let index = u32::try_from(row).unwrap_or(0);
            list.scroll_to_index(index, Percentage(0.0), land, false);
        }
    });
    let wide = sidebar_lists_indexes();
    if wide {
        // The jump tools in the window's toolbar, one row.
        toolbar_tools(move || pages_tools(locale(), marks.last_read, jump, true));
    }
    view()
        .flex_1()
        .flex_col()
        .child((!wide).then(|| {
            index_bar(
                IndexTab::Pages,
                Some(
                    dynamic(move || pages_tools(locale(), marks.last_read, jump, false))
                        .into_element(),
                ),
            )
        }))
        .child(
            view()
                .flex_1()
                .min_h(px(0.0))
                .flex_col()
                .on_layout(move |b: &Bounds<Points>| {
                    let w = b.size.width.0;
                    if (width.get_untracked() - w).abs() > 0.5 {
                        width.set(w);
                    }
                })
                // Made again only when the column count changes (the
                // sticky header indices are fixed per list).
                .child(dynamic(move || {
                    let c = cols.get();
                    (c > 0).then(|| pages_list(c, m, marks, top, list).into_element())
                })),
        )
}

/// The pages list for rows of `cols` tiles.
fn pages_list(
    cols: usize,
    m: PagesMetrics,
    marks: PageMarks,
    top: Stored<u16>,
    list: ElementRef,
) -> List {
    let rows = pages_rows(cols);
    let headers: Vec<usize> = rows
        .iter()
        .enumerate()
        .filter(|(_, row)| matches!(row, PagesRow::Header(_)))
        .map(|(at, _)| at)
        .collect();
    // Open where the reader was (a rebuild), else at the last-read page.
    // One item early, so the page's row shows under its sticky header.
    let kept = top.get();
    let start_page = if kept > 0 {
        Some(kept)
    } else {
        untracked(|| marks.last_read.get()).map(|l| l.page)
    };
    let start = start_page.map_or(0, |p| row_of_page(&rows, p).saturating_sub(1));
    let count = rows.len();
    let rows = stored(rows);
    let built = nsh_core::prelude::list(count, move |at| {
        let row = computed(move || rows.with(|r| r.get(at.index()).copied()));
        pages_cell(row, cols, m, marks)
    })
    .sticky_header_indices(headers)
    // Tile rows are exactly `tile_h`, headers `header_h`.
    .estimated_item_size(px(m.tile_h))
    .content_padding_x(px(LIST_PAD))
    .content_padding_bottom(px(list_end()))
    .row_gap(px(m.gap))
    .footer(sajda_legend())
    .on_viewable_items_change(move |v: &ViewableItems| {
        if let Some((first, _)) = v.viewable {
            top.replace(rows.with(|r| page_at_row(r, first)));
        }
    })
    .element_ref(&list)
    .flex_1();
    if start == 0 {
        return built;
    }
    built.initial_scroll_index(start)
}

/// The pages index's tools: the jump field with its button and, in the
/// window's toolbar (`toolbar`), "Continue reading" before them while a
/// last read is known. Under the index switch (phones) the field and its
/// button share one row and "Continue reading" stays out: the grid already
/// opens at the last-read page and rings its tile. Made again on a locale
/// switch.
fn pages_tools(
    l: Locale,
    last_read: Signal<Option<LastRead>>,
    jump: impl Fn(u16) + Copy + 'static,
    toolbar: bool,
) -> AnyElement {
    let draft = signal(String::new());
    let parsed = move || {
        draft.with(|d| {
            d.trim()
                .parse::<u16>()
                .ok()
                .filter(|p| (1..=604).contains(p))
        })
    };
    let go = move || {
        if let Some(page) = parsed() {
            jump(page);
            dismiss_keyboard();
        }
    };
    // "Page 1–604" on phones, where the field takes the row; the toolbar's
    // narrow field keeps the short "Pg".
    let placeholder_key = if toolbar {
        keys::READER_PAGE_ABBREVIATION
    } else {
        keys::NATIVE_PAGE_JUMP_PLACEHOLDER
    };
    let input = field::numeric_field(draft, i18n::tr(l, placeholder_key))
        .label(i18n::tr(l, keys::NATIVE_PAGE_JUMP_PLACEHOLDER))
        .on_submit(move |_: &str| go());
    let input = field::invalid_when(input, move || {
        !draft.with(String::is_empty) && parsed().is_none()
    });
    let jump_button = button::button_with(
        i18n::tr(l, keys::READER_JUMP),
        button::ButtonVariant::Secondary,
        button::ButtonSize::Small,
        move || parsed().is_none(),
        None,
        go,
    );
    if !toolbar {
        return view()
            .w_full()
            .flex_row()
            .items_center()
            .gap_2()
            .child(input.flex_1().min_w(px(0.0)))
            .child(jump_button.flex_none())
            .into_element();
    }
    view()
        .flex_row()
        .items_center()
        .gap_2()
        .child(when(
            move || last_read.get().is_some(),
            move || continue_button(l, last_read),
        ))
        .child(input.w(px(64.0)))
        .child(jump_button)
        .into_element()
}

/// "Continue reading — Al-Baqarah 2:255": the reader where the last
/// thread left off, with its translation context (the palette's resume).
fn continue_button(l: Locale, last_read: Signal<Option<LastRead>>) -> nsh_base::ButtonElement {
    button::button_with(
        move || {
            let reference = last_read
                .get()
                .map(|r| bound_label((r.surah, r.ayah)))
                .unwrap_or_default();
            SharedString::from(i18n::tr_args(
                l,
                keys::READER_CONTINUE_READING,
                &[("reference", reference.into())],
            ))
        },
        button::ButtonVariant::Ghost,
        button::ButtonSize::Small,
        false,
        None,
        crate::shell::palette::resume_last_read,
    )
}

/// The legend under the grid: what the gold dot means.
fn sajda_legend() -> impl IntoElement {
    view()
        .w_full()
        .flex_row()
        .items_center()
        .gap_2()
        .pt_4()
        .child(sajda_dot())
        .child(
            text(t(keys::READER_INDEX_PAGE_SAJDA_LEGEND))
                .text_xs()
                .text_color(tokens::muted_text),
        )
}

/// The gold dot that marks a page holding a sajda.
fn sajda_dot() -> View {
    view()
        .size(px(6.0))
        .flex_none()
        .rounded_full()
        .bg(tokens::gold_strong)
}

/// A cell of the pages list: a juz header and a row of `cols` tiles, the
/// one its item is not hidden (`display: none`), so the cell's content is
/// made once and a recycle only rebinds.
fn pages_cell(
    row: Memo<Option<PagesRow>>,
    cols: usize,
    m: PagesMetrics,
    marks: PageMarks,
) -> impl IntoElement {
    let is_header = move || matches!(row.get(), Some(PagesRow::Header(_)));
    let section = move || match row.get() {
        Some(PagesRow::Header(at)) => juz_sections().get(usize::from(at)),
        _ => None,
    };
    let tiles = (0..cols).map(move |slot| {
        let slot = u16::try_from(slot).unwrap_or(0);
        let page = computed(move || match row.get() {
            Some(PagesRow::Tiles { first, len }) if slot < u16::from(len) => Some(first + slot),
            _ => None,
        });
        page_tile(page, marks)
    });
    view()
        .w_full()
        .child(juz_header(section, m).style_when(move || !is_header(), |s| s.hidden()))
        .child(
            view()
                .w_full()
                .h(px(m.tile_h))
                .flex_row()
                .gap(px(m.gap))
                .children(tiles)
                .style_when(is_header, |s| s.hidden()),
        )
}

/// A juz header: "Juz 2" and its page span, where the juz starts at the
/// trailing edge, on the page's ground with a hairline under it so tiles
/// pass under it while it sticks. Its top space is inside its fixed
/// height: the section rhythm.
fn juz_header(
    section: impl Fn() -> Option<&'static JuzSection> + Copy + 'static,
    m: PagesMetrics,
) -> View {
    view()
        .w_full()
        .h(px(m.header_h))
        .flex_col()
        .justify_end()
        .bg(move || theme().background)
        .border_b_1()
        .border_color(move || theme().border)
        .child(
            view()
                .w_full()
                .h(px(34.0))
                .flex_row()
                .items_center()
                .gap_3()
                .child(text::section_title(move || {
                    section().map_or_else(SharedString::default, |s| {
                        range_item(keys::READER_JUZ_ITEM, u16::from(s.juz)).into()
                    })
                }))
                .child(
                    text(move || {
                        section().map_or_else(SharedString::default, |s| {
                            format!(
                                "{}–{}",
                                range_item(keys::READER_PAGE_ITEM, s.first_page),
                                s.last_page
                            )
                            .into()
                        })
                    })
                    .text_xs()
                    .tabular_nums()
                    .text_color(tokens::muted_text),
                )
                .child(view().flex_1())
                .child(
                    text(move || SharedString::from(section().map_or("", |s| s.start.as_str())))
                        .text_xs()
                        .tabular_nums()
                        .number_of_lines(1)
                        .text_color(tokens::foreground_secondary),
                ),
        )
}

/// A page's spoken name: "Page 22 · Al-Baqarah · 2:142 – 2:145", plus its
/// sajdas.
fn page_label(page: Option<u16>) -> SharedString {
    let Some((page, tile)) = page.and_then(|p| Some((p, page_tile_of(p)?))) else {
        return SharedString::default();
    };
    let mut out = format!(
        "{} · {} · {} – {}",
        range_item(keys::READER_PAGE_ITEM, page),
        tile.names,
        tile.first,
        tile.last
    );
    if !tile.sajda_keys.is_empty() {
        out.push_str(&format!(
            " · {} {}",
            tr(keys::READER_INDEX_SAJDA),
            tile.sajda_keys
        ));
    }
    out.into()
}

/// One page tile: the number large, a gold dot when the page holds a
/// sajda, then the lead surah and the first verse. A page where a surah
/// opens is tinted; the last-read page is ringed in the primary color and
/// the page a jump landed on in the focus color. No color transition: the
/// colors follow the recycled data, and a desktop tile tints at once
/// under the pointer as AppKit's collection items do; phones ease only
/// the press shrink.
fn page_tile(page: Memo<Option<u16>>, marks: PageMarks) -> nsh_base::ButtonElement {
    let tile = move || page.get().and_then(page_tile_of);
    let opens = move || tile().is_some_and(|t| t.opens);
    let sajda = move || tile().is_some_and(|t| !t.sajda_keys.is_empty());
    let is_last = move || {
        let at = page.get();
        at.is_some() && marks.last_read.get().map(|l| l.page) == at
    };
    let is_jumped = move || {
        let at = page.get();
        at.is_some() && marks.jumped.get() == at
    };
    let touch = !is_desktop();
    let rest = move || {
        if opens() {
            return tokens::primary_soft();
        }
        theme().card
    };
    // Desktop hover keeps a surah-opening tile's tint (the card's own
    // hover would wash it to the ink tint).
    let hovered = move || {
        if opens() {
            return tokens::primary_soft();
        }
        tokens::surface_hover()
    };
    let card = layout::pressable_card("", move || {
        if let Some(at) = page.get_untracked() {
            open_reader(ReaderScope::Page(at));
        }
    });
    let card = if touch {
        card.transition_transform()
            .duration(motion::FAST)
            .ease_out()
            .active(button::press_shrink)
    } else {
        // A tile on every target: a card with a hairline, so the grid
        // reads as a grid; the pointer firms the edge at once (no color
        // transition on recycled cells) and a press tints with the accent.
        card.transition_none()
            .border_1()
            .border_color(move || theme().border)
            .hover(move |s| s.bg(hovered).border_color(tokens::border_strong))
            .active(|s| {
                s.bg(tokens::primary_tint)
                    .border_color(tokens::border_strong)
            })
    };
    card.accessibility_label(move || page_label(page.get()))
        .flex_1()
        .min_w(px(0.0))
        .h_full()
        .flex_col()
        .justify_between()
        .gap_0()
        .px(px(12.0))
        .py(px(8.0))
        .bg(rest)
        .style_when(is_last, |s| {
            s.outline(px(2.0))
                .outline_offset(px(0.0))
                .outline_color(move || theme().primary)
        })
        .style_when(is_jumped, |s| {
            s.outline(px(2.0))
                .outline_offset(px(2.0))
                .outline_color(tokens::focus_ring)
        })
        .style_when(move || page.get().is_none(), |s| s.invisible())
        .child(
            view()
                .w_full()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    text(move || {
                        page.get()
                            .map_or_else(SharedString::default, |p| p.to_string().into())
                    })
                    .text_lg()
                    .font_weight(FontWeight::SEMIBOLD)
                    .tabular_nums()
                    .number_of_lines(1)
                    .text_color(move || {
                        if opens() {
                            return tokens::primary_hover();
                        }
                        theme().foreground
                    }),
                )
                .child(view().flex_1())
                .child(sajda_dot().style_when(move || !sajda(), |s| s.invisible())),
        )
        .child(
            view()
                .w_full()
                .flex_col()
                .gap_0p5()
                .child(
                    text(move || SharedString::from(tile().map_or("", |t| t.label.as_str())))
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .number_of_lines(1)
                        .text_color(tokens::foreground_secondary),
                )
                .child(
                    text(move || SharedString::from(tile().map_or("", |t| t.first.as_str())))
                        .text_xs()
                        .tabular_nums()
                        .number_of_lines(1)
                        .text_color(tokens::muted_text),
                ),
        )
}
