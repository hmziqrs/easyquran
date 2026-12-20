use std::{rc::Rc, time::Duration};

use eq_core::{
    i18n::{self, Arg, Key, keys},
    quran::meta::meta,
    routes::{ReaderLink, ReaderScope, ReaderTarget, TranslationRef},
    store::bookmarks::{self, Bookmark, BookmarkFolder},
    sync::clock::ms_from_iso,
};
use nsh_base::theme;
use nsh_core::prelude::*;
use nsh_core::{LayoutAnimation, LayoutCurve, LayoutTransition};

use crate::{
    app::sync_store,
    shell::{nav, routes::Route},
    stores::{locale::locale, sync::Area},
    ui::{
        button::{ButtonSize, ButtonVariant, button_with},
        tokens,
    },
};

pub(crate) fn store() -> crate::stores::sync::SyncStore {
    let cache = global::<Option<crate::stores::sync::SyncStore>>();
    if let Some(found) = crate::stores::sync::sync_store() {
        if cache.with_untracked(Option::is_none) {
            cache.set(Some(found));
        }
        return found;
    }
    cache.get_untracked().unwrap_or_else(sync_store)
}

pub(crate) fn fmt(key: Key, args: &[(&str, Arg<'_>)]) -> String {
    i18n::tr_args(locale(), key, args)
}

pub(crate) fn now_ms() -> i64 {
    nsh_core::time::unix_ms() as i64
}

pub(crate) fn surah_name(num: i64) -> String {
    u16::try_from(num)
        .ok()
        .and_then(|n| meta().surah(n))
        .map_or_else(|| format!("Surah {num}"), |s| s.name.clone())
}

pub(crate) fn ayah_count(num: i64) -> i64 {
    u16::try_from(num)
        .ok()
        .and_then(|n| meta().surah(n))
        .map_or(0, |s| i64::from(s.ayah_count))
}

pub(crate) fn saved_ctx(source_id: Option<&str>) -> Option<TranslationRef> {
    let id = source_id?;
    eq_core::quran::catalogue::translation(id)?;
    eq_core::routes::route_context(id)
}

pub(crate) fn verse_route(surah: i64, ayah: i64, ctx: Option<TranslationRef>) -> Option<Route> {
    let surah = u16::try_from(surah).ok()?;
    let ayah = u16::try_from(ayah).ok()?;
    Some(Route::Reader(ReaderLink::new(ReaderTarget {
        scope: ReaderScope::Surah(surah),
        translation: ctx,
        ayah: Some(ayah),
    })))
}

pub(crate) fn open_verse(surah: i64, ayah: i64, source_id: Option<&str>) {
    if let Some(route) = verse_route(surah, ayah, saved_ctx(source_id)) {
        nav::push(route);
    }
}

pub(crate) fn open_verse_chosen(surah: i64, ayah: i64, source_id: Option<&str>) {
    let ctx = saved_ctx(source_id).or_else(|| {
        crate::stores::home::choice_context(crate::stores::home::reading_choice().as_ref())
    });
    if let Some(route) = verse_route(surah, ayah, ctx) {
        nav::push(route);
    }
}

pub(crate) fn saved_label(iso: &str) -> Option<String> {
    let at = ms_from_iso(iso)?;
    let days = ((now_ms() - at).max(0)) / 86_400_000;
    let when = i18n::format_past(locale(), days, i18n::TimeUnit::Day);
    Some(fmt(keys::READER_BOOKMARKS_SAVED, &[("when", when.into())]))
}

pub(crate) fn medium_date(ms: i64) -> String {
    const EN: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    const AR: [&str; 12] = [
        "يناير",
        "فبراير",
        "مارس",
        "أبريل",
        "مايو",
        "يونيو",
        "يوليو",
        "أغسطس",
        "سبتمبر",
        "أكتوبر",
        "نوفمبر",
        "ديسمبر",
    ];
    let (y, m, d) = civil_from_days(ms.div_euclid(86_400_000));
    let at = usize::try_from(m - 1).unwrap_or(0).min(11);
    match locale() {
        i18n::Locale::Ar => format!("{d} {} {y}", AR[at]),
        i18n::Locale::En => format!("{} {d}, {y}", EN[at]),
    }
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

pub(crate) fn source_label(source_id: Option<&str>) -> String {
    source_id
        .and_then(eq_core::quran::catalogue::translation)
        .map_or_else(
            || i18n::tr(locale(), keys::READER_NOTES_SOURCE_ARABIC).to_owned(),
            |t| t.name.clone(),
        )
}

#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Shelf {
    pub folders: Vec<BookmarkFolder>,
    pub bookmarks: Vec<Bookmark>,
    pub pending: usize,
    pub rejected: usize,
    pub capped: usize,
    pub loaded: bool,
}

impl Shelf {
    pub fn count_in(&self, folder_id: &str) -> usize {
        self.bookmarks
            .iter()
            .filter(|b| b.folder_id == folder_id)
            .count()
    }

    pub fn folder(&self, id: &str) -> Option<&BookmarkFolder> {
        self.folders.iter().find(|f| f.id == id)
    }
}

pub(crate) fn shelf() -> Signal<Shelf> {
    let shelf = signal(Shelf::default());
    let sync = store();
    let seq = stored(0_u64);
    effect(move || {
        let _ = sync.version(Area::Bookmarks);
        if !sync.ready() {
            return;
        }
        let ticket = seq.with(|n| {
            *n += 1;
            *n
        });
        untracked(|| {
            sync.run(
                |store| {
                    Ok(Shelf {
                        folders: bookmarks::folders(store)?,
                        bookmarks: bookmarks::bookmarks(store)?,
                        pending: bookmarks::pending(store)?,
                        rejected: bookmarks::rejected_count(store)?,
                        capped: bookmarks::capped_count(store),
                        loaded: true,
                    })
                },
                move |out| {
                    if seq.try_with(|n| *n != ticket).unwrap_or(true) {
                        return;
                    }
                    match out {
                        Ok(next) => {
                            let _ = shelf.try_set(next);
                        }
                        Err(e) => log::warn!("bookmarks read failed: {e}"),
                    }
                },
            );
        });
    });
    shelf
}

pub(crate) fn write<T: Send + 'static>(
    job: impl FnOnce(&mut eq_core::store::AppStore) -> Result<T, eq_core::store::StoreError>
    + Send
    + 'static,
    then: impl FnOnce(T) + 'static,
) {
    store().write(Area::Bookmarks, job, move |out| match out {
        Ok(value) => then(value),
        Err(e) => {
            log::warn!("bookmark write failed: {e}");
            crate::ui::toast::notify(i18n::tr(locale(), keys::READER_BOOKMARKS_SAVE_ERROR));
        }
    });
}

#[derive(Clone)]
pub(crate) struct Offer {
    id: u64,
    message: SharedString,
    action_label: SharedString,
    action: Rc<dyn Fn()>,
}

#[derive(Default, Clone)]
struct OfferSlot {
    next: u64,
    current: Option<Offer>,
}

fn slot() -> Signal<OfferSlot> {
    global::<OfferSlot>()
}

const OFFER_FOR: Duration = Duration::from_secs(6);

pub(crate) fn offer(
    message: impl Into<SharedString>,
    action_label: impl Into<SharedString>,
    action: impl Fn() + 'static,
) {
    let mut id = 0;
    slot().update(|s| {
        s.next += 1;
        id = s.next;
        s.current = Some(Offer {
            id,
            message: message.into(),
            action_label: action_label.into(),
            action: Rc::new(action),
        });
    });
    Owner::detached().run(|| {
        set_timeout(OFFER_FOR, move || {
            if slot().with_untracked(|s| s.current.as_ref().is_some_and(|o| o.id == id)) {
                fade_out_next();
                slot().update(|s| s.current = None);
            }
        });
    });
}

fn take_offer() -> Option<Offer> {
    let current = slot().with_untracked(|s| s.current.clone());
    if current.is_some() {
        fade_out_next();
        slot().update(|s| s.current = None);
    }
    current
}

fn fade_out_next() {
    if reduce_motion() {
        return;
    }
    animate_layout(LayoutAnimation {
        delete: Some(LayoutTransition::new(
            LayoutCurve::EaseIn,
            crate::ui::motion::BASE,
        )),
        ..LayoutAnimation::default()
    });
}

fn offer_id() -> Option<u64> {
    slot().with(|s| s.current.as_ref().map(|o| o.id))
}

fn offer_card(floating: bool) -> AnyElement {
    let message = move || {
        slot().with(|s| {
            s.current
                .as_ref()
                .map(|o| o.message.clone())
                .unwrap_or_default()
        })
    };
    let label = move || {
        slot().with(|s| {
            s.current
                .as_ref()
                .map(|o| o.action_label.clone())
                .unwrap_or_default()
        })
    };
    let entering = crate::ui::motion::entering();
    let action = crate::ui::motion::eased(button_with(
        label,
        ButtonVariant::Secondary,
        ButtonSize::Small,
        false,
        None,
        move || {
            if let Some(offer) = take_offer() {
                Owner::detached().run(|| (offer.action)());
            }
        },
    ))
    .active(crate::ui::motion::pressed);
    let card = view()
        .bind_motion(&entering)
        .w_full()
        .flex_row()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_3()
        .px_4()
        .py_2()
        .rounded(tokens::radius_md)
        .border_1()
        .border_color(tokens::border_strong)
        .child(
            text(message)
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .flex_1()
                .min_w(px(0.0))
                .text_color(tokens::foreground_secondary),
        )
        .child(action)
        .text_color(move || theme().foreground);
    if floating {
        return card
            .max_w(px(420.0))
            .shadow_md()
            .bg(tokens::surface_raised)
            .into_element();
    }
    card.bg(tokens::background_subtle).into_element()
}

pub fn feedback_bar() -> impl IntoElement {
    let id = computed(offer_id);
    dynamic(move || id.get().map(|_| offer_card(false)))
}

pub fn feedback_toast() -> impl IntoElement {
    use crate::shell::{nav, routes::Route};
    let inline = computed(move || matches!(nav::current(), Route::Bookmarks | Route::Yours));
    let id = computed(offer_id);
    view()
        .absolute()
        .left_0()
        .right_0()
        .bottom(move || px(crate::features::audio::overlay_floor()))
        .items_center()
        .px_3()
        .pb_safe_area_plus(px(12.0))
        .pointer_events(nsh_core::PointerEvents::BoxNone)
        .child(dynamic(move || {
            if inline.get() {
                return None;
            }
            id.get().map(|_| offer_card(true))
        }))
}
