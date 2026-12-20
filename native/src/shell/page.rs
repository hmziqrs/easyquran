use eq_core::i18n::keys;
use nsh_base::{nav_page, theme};
use nsh_core::{element::NavPage, prelude::*};

use crate::{
    shell::{chrome, nav, palette, routes::Route},
    stores::locale::tr,
    ui::{icons, native_kit::native_icon_button, nav::themed_header},
};

type ElementFn = std::rc::Rc<dyn Fn() -> AnyElement>;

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

pub struct Toolbar;

pub struct AndroidHeader;

#[derive(Clone, Copy, Default, PartialEq)]
struct SlotSerial(u64);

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

fn slot_items<M: 'static>(key: &str) -> Option<AnyElement> {
    global::<ElementSlots<M>>()
        .with(|slots| slots.0.get(key).map(|(_, items)| items.clone()))
        .map(|items| items())
}

pub fn set_toolbar_items(items: impl Fn() -> AnyElement + 'static) {
    set_slot::<Toolbar>(items);
}

fn toolbar_items(key: &str) -> Option<AnyElement> {
    slot_items::<Toolbar>(key)
}

pub fn set_android_header_actions(items: impl Fn() -> AnyElement + 'static) {
    if os() != nsh_core::platform::Os::Android || is_desktop() {
        return;
    }
    set_slot::<AndroidHeader>(items);
}

type TitleFn = std::rc::Rc<dyn Fn() -> SharedString>;
type ItemsFn = std::rc::Rc<dyn Fn() -> Vec<nsh_core::element::header::HeaderItem>>;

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

const CONTENT_MAX: f32 = 1040.0;

pub fn page_screen(route: Route) -> NavPage {
    let key = route.key();
    let fallback = route.title();
    let title_key = key.clone();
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
                .child(dynamic(move || slot_items::<AndroidHeader>(&actions_key)))
                .child(actions),
        );
    }
    if is_desktop() {
        screen = screen.animation(nsh_core::ScreenAnimation::Fade);
    }
    if route.is_detail() {
        screen = screen.hides_bottom_bar_when_pushed(true);
    }
    let tab_root = route.is_tab() || matches!(route, Route::JuzIndex | Route::PagesIndex);
    if tab_root && !is_desktop() {
        screen = screen.header_back_visible(false).pop_on_swipe(false);
    }
    let top_fade = os() == nsh_core::platform::Os::Ios && !is_desktop() && large;
    let detail = route.is_detail();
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

fn page_header(route: Route) -> impl IntoElement {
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

fn is_sidebar_root(route: &Route) -> bool {
    matches!(route, Route::Settings(_)) || Route::SIDEBAR.contains(route)
}

pub fn system_window() -> bool {
    is_desktop() && crate::ui::native_kit::on_macos()
}
