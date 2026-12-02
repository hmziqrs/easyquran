//! Every page's frame: a `nav_page` with the route's key (pages below
//! keep their state), its title for the system header, and the shell's
//! header slot for the desktops and the web, which carry the back button
//! and the palette.

use eq_core::i18n::keys;
use nsh_base::{nav_page, theme};
use nsh_core::{element::NavPage, prelude::*};

use crate::{
    shell::{chrome, nav, palette, routes::Route},
    stores::locale::tr,
    ui::{icons, native_kit::native_icon_button, nav::themed_header},
};

type ElementFn = std::rc::Rc<dyn Fn() -> AnyElement>;

/// Elements a page puts in a slot of its frame, keyed by the route key of
/// the page that set them: a page below keeps its own while another is
/// pushed over it, and one page swapping its content in place (the Read
/// tab's indexes) hands the slot over without the old content's cleanup
/// clearing the new one's. `M` names the slot ([`Toolbar`],
/// [`AndroidHeader`]), so each is its own global.
pub struct ElementSlots<M>(
    std::rc::Rc<std::collections::HashMap<String, (u64, ElementFn)>>,
    std::marker::PhantomData<M>,
);

impl<M> Clone for ElementSlots<M> {
    fn clone(&self) -> Self {
        Self(self.0.clone(), std::marker::PhantomData)
    }
}

impl<M> Default for ElementSlots<M> {
    fn default() -> Self {
        Self(std::rc::Rc::default(), std::marker::PhantomData)
    }
}

impl<M> PartialEq for ElementSlots<M> {
    fn eq(&self, other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &other.0)
    }
}

/// The window's toolbar, after the title (a Mac app's unified toolbar).
pub struct Toolbar;

/// The Android header's end, before the tab's own actions.
pub struct AndroidHeader;

/// Which registration made an entry, so a cleanup only takes away its own.
#[derive(Clone, Copy, Default, PartialEq)]
struct SlotSerial(u64);

/// Puts `items` in slot `M` of the page being mounted while the caller is
/// mounted; they go when it goes.
fn set_slot<M: 'static>(items: impl Fn() -> AnyElement + 'static) {
    let key = untracked(|| nav::current().key());
    let serial = global::<SlotSerial>();
    serial.update(|s| s.0 += 1);
    let mine = serial.get_untracked().0;
    let f: ElementFn = std::rc::Rc::new(items);
    global::<ElementSlots<M>>().update(|slots| {
        let mut map = (*slots.0).clone();
        map.insert(key.clone(), (mine, f));
        slots.0 = std::rc::Rc::new(map);
    });
    cleanup(move || {
        global::<ElementSlots<M>>().update(|slots| {
            if slots.0.get(&key).is_some_and(|(id, _)| *id == mine) {
                let mut map = (*slots.0).clone();
                map.remove(&key);
                slots.0 = std::rc::Rc::new(map);
            }
        });
    });
}

/// The slot `M` elements set for the page with `key`. Tracked.
fn slot_items<M: 'static>(key: &str) -> Option<AnyElement> {
    global::<ElementSlots<M>>()
        .with(|slots| slots.0.get(key).map(|(_, items)| items.clone()))
        .map(|items| items())
}

/// Puts `items` in the toolbar of the page being mounted while the caller
/// is mounted; they go when it goes. Desktops only draw it.
pub fn set_toolbar_items(items: impl Fn() -> AnyElement + 'static) {
    set_slot::<Toolbar>(items);
}

/// The toolbar items set for the page with `key`. Tracked.
fn toolbar_items(key: &str) -> Option<AnyElement> {
    slot_items::<Toolbar>(key)
}

/// Android's counterpart of [`set_header_items`] (its header has no system
/// bar buttons): the page being mounted puts `items` (the app's own text
/// or icon buttons) at its header's end, before the tab's own actions,
/// while mounted. Only the routes whose frame carries an Android header end
/// show it (the tab roots with actions, [`android_tab_actions`]); a no-op
/// elsewhere than on an Android phone.
pub fn set_android_header_actions(items: impl Fn() -> AnyElement + 'static) {
    if os() != nsh_core::platform::Os::Android || is_desktop() {
        return;
    }
    set_slot::<AndroidHeader>(items);
}

type TitleFn = std::rc::Rc<dyn Fn() -> SharedString>;
type ItemsFn = std::rc::Rc<dyn Fn() -> Vec<nsh_core::element::header::HeaderItem>>;

/// What a page puts in its system header (the phones' navigation bar):
/// a title of its own (the reader's surah) and, on iOS, its trailing bar
/// buttons, keyed by route so the pages below keep theirs.
#[derive(Clone, Default)]
pub struct HeaderSlots {
    titles: std::rc::Rc<std::collections::HashMap<String, TitleFn>>,
    items: std::rc::Rc<std::collections::HashMap<String, ItemsFn>>,
}

impl PartialEq for HeaderSlots {
    fn eq(&self, other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.titles, &other.titles)
            && std::rc::Rc::ptr_eq(&self.items, &other.items)
    }
}

/// The page being mounted shows `title` in its header while mounted.
pub fn set_page_title(title: impl Fn() -> SharedString + 'static) {
    let key = untracked(|| nav::current().key());
    let f: TitleFn = std::rc::Rc::new(title);
    global::<HeaderSlots>().update(|slots| {
        let mut titles = (*slots.titles).clone();
        titles.insert(key.clone(), f);
        slots.titles = std::rc::Rc::new(titles);
    });
    cleanup(move || {
        global::<HeaderSlots>().update(|slots| {
            let mut titles = (*slots.titles).clone();
            titles.remove(&key);
            slots.titles = std::rc::Rc::new(titles);
        });
    });
}

/// The page being mounted puts `items` at the end of its iOS navigation
/// bar (UIKit's own buttons and pull-down menus) while mounted.
pub fn set_header_items(items: impl Fn() -> Vec<nsh_core::element::header::HeaderItem> + 'static) {
    if os() != nsh_core::platform::Os::Ios || is_desktop() {
        return;
    }
    let key = untracked(|| nav::current().key());
    let f: ItemsFn = std::rc::Rc::new(items);
    global::<HeaderSlots>().update(|slots| {
        let mut map = (*slots.items).clone();
        map.insert(key.clone(), f);
        slots.items = std::rc::Rc::new(map);
    });
    cleanup(move || {
        global::<HeaderSlots>().update(|slots| {
            let mut map = (*slots.items).clone();
            map.remove(&key);
            slots.items = std::rc::Rc::new(map);
        });
    });
}

/// The tab roots' own bar buttons on iOS: Home's menu reaches the pages
/// the tab bar has no room for, Yours its settings.
fn tab_items(route: &Route) -> Vec<nsh_core::element::header::HeaderItem> {
    use nsh_core::element::{desktop::MenuItem, header::HeaderItem};
    let go = |route: Route, symbol: &'static str| {
        let label = route.label();
        MenuItem::new(label)
            .symbol(symbol)
            .on_select(move || nav::open(route.clone()))
    };
    match route {
        Route::Home => vec![
            HeaderItem::symbol("ellipsis.circle")
                .key("home-more")
                .label(tr(keys::NATIVE_MENU_MORE))
                .menu([
                    MenuItem::submenu(
                        "",
                        [
                            go(Route::Azkar, "sun.max"),
                            go(Route::DailyAyah, "sparkles"),
                            go(Route::Downloads, "arrow.down.circle"),
                        ],
                    )
                    .inline(true),
                    MenuItem::submenu(
                        "",
                        [
                            go(Route::SettingsHome, "gearshape"),
                            go(Route::Account, "person.crop.circle"),
                        ],
                    )
                    .inline(true),
                    MenuItem::submenu(
                        "",
                        [
                            go(Route::About, "info.circle"),
                            go(Route::Faq, "questionmark.circle"),
                            go(Route::Contact, "envelope"),
                            go(Route::Privacy, "hand.raised"),
                            go(Route::Terms, "doc.text"),
                        ],
                    )
                    .inline(true),
                ]),
        ],
        Route::Yours => vec![
            HeaderItem::symbol("gearshape")
                .key("yours-settings")
                .label(Route::SettingsHome.label())
                .on_press(|| nav::open(Route::SettingsHome)),
        ],
        _ => Vec::new(),
    }
}

/// Android's header has no system items (`header_right_items` is iOS
/// only): the tabs' trailing actions as the app's own buttons at the
/// header's end. Home's "More" opens the system list dialog.
fn android_tab_actions(route: &Route) -> Option<AnyElement> {
    use crate::ui::popups::{Action, action_icon_menu};
    let open = |route: Route| {
        let label = route.label();
        Action::new(label, move || nav::open(route.clone()))
    };
    match route {
        Route::Home => Some(action_icon_menu(
            icons::MORE,
            tr(keys::NATIVE_MENU_MORE),
            move || {
                vec![
                    open(Route::Azkar),
                    open(Route::DailyAyah),
                    open(Route::Downloads),
                    open(Route::SettingsHome),
                    open(Route::Account),
                    open(Route::About),
                    open(Route::Faq),
                    open(Route::Contact),
                    open(Route::Privacy),
                    open(Route::Terms),
                ]
            },
        )),
        Route::Yours => Some(
            crate::ui::button::icon_svg_button(
                icons::SETTINGS,
                Route::SettingsHome.label_str(),
                || nav::open(Route::SettingsHome),
            )
            .into_element(),
        ),
        _ => None,
    }
}

fn page_title(key: &str) -> Option<SharedString> {
    global::<HeaderSlots>()
        .with(|slots| slots.titles.get(key).cloned())
        .map(|f| f())
}

fn header_items(key: &str) -> Vec<nsh_core::element::header::HeaderItem> {
    global::<HeaderSlots>()
        .with(|slots| slots.items.get(key).cloned())
        .map(|f| f())
        .unwrap_or_default()
}

/// The widest the page content grows, in points: past it, label and value
/// columns drift too far apart to read as one row.
const CONTENT_MAX: f32 = 1040.0;

/// The route's page as the stack shows it.
pub fn page_screen(route: Route) -> NavPage {
    let key = route.key();
    let fallback = route.title();
    let title_key = key.clone();
    // A page whose top is a fixed bar (the reader's controls, an index's
    // segments) keeps the standard bar: content starts below it.
    let large = !route.has_top_bar();
    let mut screen = themed_header(
        nav_page()
            .key(key.clone())
            .title(move || page_title(&title_key).unwrap_or_else(|| fallback.clone())),
        large,
    );
    if os() == nsh_core::platform::Os::Ios && !is_desktop() {
        let items_key = key.clone();
        let base = route.clone();
        screen = screen.header_right_items(move || {
            let mut items = header_items(&items_key);
            items.extend(tab_items(&base));
            items
        });
    }
    // Android: the page's own actions (registered after this frame is
    // built, so read reactively) then the tab's.
    if os() == nsh_core::platform::Os::Android
        && !is_desktop()
        && let Some(actions) = android_tab_actions(&route)
    {
        let actions_key = key.clone();
        screen = screen.header_right(
            view()
                .flex_row()
                .items_center()
                .gap_1()
                // No items, no child: the gap stays out of an empty slot.
                .child(dynamic(move || slot_items::<AndroidHeader>(&actions_key)))
                .child(actions),
        );
    }
    // Desktops swap the content in place with a short cross-fade, as a Mac
    // window does; the slide in from the edge is the phones' push.
    if is_desktop() {
        screen = screen.animation(nsh_core::ScreenAnimation::Fade);
    }
    // A detail over the tab bar's pages keeps the bar out while it is up.
    if route.is_detail() {
        screen = screen.hides_bottom_bar_when_pushed(true);
    }
    // A tab is a root on phones: the tab bar, not a back button, leaves it
    // (Android's system back still returns Home, the shell's back order).
    // Juz and Pages are the Read tab's other segments: roots there too.
    let tab_root = route.is_tab() || matches!(route, Route::JuzIndex | Route::PagesIndex);
    if tab_root && !is_desktop() {
        screen = screen.header_back_visible(false).pop_on_swipe(false);
    }
    // Under the transparent iOS header, UIKit's soft edge: content fades
    // and blurs lightly as it slides under.
    let top_fade = os() == nsh_core::platform::Os::Ios && !is_desktop() && large;
    let detail = route.is_detail();
    // nav_page paints the platform's window color, which follows the
    // system's appearance, not the app's own light/dark choice; the content
    // area takes the theme's background (on macOS the AppKit window colors,
    // `themes/macos.json`). Wide windows center the content at a readable
    // measure.
    let content = route.page();
    screen.header(page_header(route)).child(
        view()
            .flex_1()
            .items_center()
            .bg(move || theme().background)
            .child(
                view()
                    .flex_1()
                    .w_full()
                    .max_w(px(CONTENT_MAX))
                    .child(content),
            )
            .child(when(move || top_fade, crate::shell::soft_edges::soft_edges))
            // ...and behind the floating tab bar, the bottom one.
            .child(when(
                move || top_fade && !detail,
                || {
                    crate::shell::soft_edges::soft_bottom_edge(|| {
                        crate::ui::layout::tab_bar_room() + safe_area().bottom.0
                    })
                },
            )),
    )
}

/// The header slot (desktops and the web only; iOS and Android draw their
/// system header from `title`), drawn as a unified toolbar: draggable, as
/// tall as the title bar, clear of the window controls while the sidebar
/// is hidden. A page is born pushed or root, so the back button's
/// presence is decided here.
fn page_header(route: Route) -> impl IntoElement {
    // The window controls sit on the physical left on macOS; past them
    // the toolbar's leading spine is 12 points.
    // Right to left the sidebar sits on the right and the bar's physical
    // left end meets the window controls, so it always clears them.
    let lead = move || {
        if chrome::sidebar_open() && !crate::stores::locale::is_rtl() {
            px(12.0)
        } else {
            chrome::controls_inset() + px(12.0)
        }
    };
    view()
        .h(px(chrome::TITLE_BAR))
        .flex_row()
        .items_center()
        .gap_1()
        .pl(lead)
        .pr_3()
        .border_b_1()
        .border_color(move || theme().border)
        .bg(move || theme().background)
        .window_drag(true)
        .child(when(
            move || !chrome::sidebar_open(),
            || {
                native_icon_button(
                    "sidebar.left",
                    icons::SIDEBAR,
                    tr(keys::NATIVE_SHOW_SIDEBAR),
                    chrome::toggle_sidebar,
                )
            },
        ))
        .when(!is_sidebar_root(&route), |header| {
            header.child(native_icon_button(
                "chevron.left",
                icons::BACK,
                tr(keys::NATIVE_BACK),
                nav::pop,
            ))
        })
        .child(
            // The page's own title where it set one (the reader's surah),
            // as the phones' header shows it.
            text({
                let key = route.key();
                let fallback = route.title();
                move || page_title(&key).unwrap_or_else(|| fallback.clone())
            })
            .flex_1()
            .px_1()
            .text_sm()
            .font_weight(FontWeight::MEDIUM)
            .number_of_lines(1)
            .text_color(move || theme().foreground),
        )
        .child({
            let key = route.key();
            dynamic(move || toolbar_items(&key).unwrap_or_else(|| view().into_element()))
        })
        .when(is_desktop(), |header| {
            header.child(native_icon_button(
                "magnifyingglass",
                icons::SEARCH,
                tr(keys::NATIVE_COMMANDS),
                palette::toggle,
            ))
        })
}

/// A sidebar destination is a root, as in a macOS source list: picking one
/// replaces the page, so it has nothing to go back to.
fn is_sidebar_root(route: &Route) -> bool {
    matches!(route, Route::Settings(_)) || Route::SIDEBAR.contains(route)
}

/// A Mac desktop window: page controls go in the window's toolbar and
/// switches are the system's.
pub fn system_window() -> bool {
    is_desktop() && crate::ui::native_kit::on_macos()
}
