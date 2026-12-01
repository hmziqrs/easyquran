//! Every page's frame: a `nav_page` with the route's key (pages below
//! keep their state), its title for the system header, and the shell's
//! header slot for the desktops and the web, which carry the back button
//! and the palette.

use eq_core::i18n::keys;
use nsh_base::{nav_page, theme};
use nsh_core::{element::Screen, prelude::*};

use crate::{
    shell::{chrome, nav, palette, routes::Route},
    stores::locale::{t, tr},
    ui::{icons, native_kit::native_icon_button, nav::themed_header},
};

/// A page's own toolbar items, drawn in the window's toolbar after the
/// title (a Mac app's unified toolbar), for the page whose route key it
/// names. One page at a time: the top one sets it while mounted.
#[derive(Clone, Default)]
pub struct ToolbarItems(Option<(String, std::rc::Rc<dyn Fn() -> AnyElement>)>);

impl PartialEq for ToolbarItems {
    fn eq(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (None, None) => true,
            (Some(a), Some(b)) => a.0 == b.0 && std::rc::Rc::ptr_eq(&a.1, &b.1),
            _ => false,
        }
    }
}

/// Puts `items` in the toolbar of the page on top while the caller is
/// mounted; the slot empties when it goes. Desktops only draw it.
pub fn set_toolbar_items(items: impl Fn() -> AnyElement + 'static) {
    let key = untracked(|| nav::current().key());
    global::<ToolbarItems>().set(ToolbarItems(Some((key.clone(), std::rc::Rc::new(items)))));
    cleanup(move || {
        global::<ToolbarItems>().update(|slot| {
            if slot.0.as_ref().is_some_and(|(k, _)| *k == key) {
                slot.0 = None;
            }
        });
    });
}

/// The toolbar items set for the page with `key`. Tracked.
fn toolbar_items(key: &str) -> Option<AnyElement> {
    global::<ToolbarItems>()
        .with(|slot| {
            slot.0
                .as_ref()
                .filter(|(k, _)| k == key)
                .map(|(_, items)| items.clone())
        })
        .map(|items| items())
}

/// The widest the page content grows, in points: past it, label and value
/// columns drift too far apart to read as one row.
const CONTENT_MAX: f32 = 1040.0;

/// The route's page as the stack shows it.
pub fn page_screen(route: Route) -> Screen {
    let mut screen = themed_header(nav_page().key(route.key()).title(route.title()));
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
    if route.is_tab() && !is_desktop() {
        screen = screen.header_back_visible(false).pop_on_swipe(false);
    }
    // Under the transparent iOS header, UIKit's soft edge: content fades
    // and blurs lightly as it slides under.
    let top_fade = os() == nsh_core::platform::Os::Ios && !is_desktop();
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
            text(t(route.label_key()))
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
