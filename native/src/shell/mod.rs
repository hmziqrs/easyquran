pub mod back;
pub mod chrome;
pub mod command_bar;
pub mod deep_link;
pub mod lifecycle;
pub mod nav;
pub mod page;
pub mod palette;
pub mod routes;
pub mod soft_edges;
pub mod undo;

use eq_core::i18n::keys;
use nsh_base::{nav_stack, theme};
use nsh_core::{element::ImageSrc, prelude::*};

use crate::{
    shell::routes::Route,
    stores::locale::{t, tr},
    ui::{
        button::icon_svg_button,
        icons,
        tab_bar::{ThemedTab, mobile_tab_bar, tab_item, themed_tab_bar},
        toast,
    },
};

pub fn desktop() -> bool {
    window().width >= if is_desktop() { px(700.0) } else { px(900.0) }
}

pub fn toggle_appearance() {
    crate::stores::appearance::AppearanceStore::get().toggle_mode();
}

pub fn install() {
    crate::stores::appearance::AppearanceStore::install();
    crate::services::monitoring::install();
    effect(move || {
        let route = nav::current();
        untracked(|| {
            let web_path =
                routes::link_for_route(&route).and_then(|link| eq_core::routes::link_path(&link));
            if let Some(ref p) = web_path {
                let url = format!("https://{}{p}", eq_core::routes::HOSTS[0]);
                let _ = nsh_core::prelude::set_app_url(url);
            }
            let path = web_path.unwrap_or_else(|| format!("/{}", route.key_str()));
            crate::services::analytics::screen_view(&path);
        });
    });
    on_key("mod+k", move |_| palette::toggle());
    on_key("/", move |_| palette::show(""));
    on_key("`", move |_| palette::resume_last_read());
    on_key("mod+z", move |_| undo::undo());
    on_key("mod+shift+z", move |_| undo::redo());
    on_key(chrome::sidebar_key(), move |_| chrome::toggle_sidebar());
    on_key("mod+,", move |_| chrome::open_settings());
    crate::features::audio::install_hotkeys();
    back::install();
    chrome::show_on_reopen();
    lifecycle::watch();
    deep_link::open_pending();
}

pub fn shell() -> impl IntoElement {
    let glass = glass_window;
    view()
        .flex_1()
        .bg(move || {
            if glass() {
                nsh_core::element::AdaptiveColor::TRANSPARENT
            } else {
                theme().background
            }
        })
        .child(when(desktop, desktop_shell).otherwise(phone_shell))
        .child(palette::palette_dialog())
        .child(command_bar::bridge())
        .child(toast::toast_host())
        .child(crate::features::audio::dock())
        .child(crate::features::downloads::download_bar())
        .child(crate::features::bookmarks::feedback_toast())
        .child(crate::features::settings::update_toast())
}

fn phone_shell() -> AnyElement {
    let selected = signal(0_u32);
    effect(move || {
        let current = nav::current();
        if let Some(at) = Route::TABS.iter().position(|tab| *tab == current) {
            selected.set(at as u32);
        }
    });
    effect(move || {
        let at = selected.get() as usize;
        if let Some(route) = Route::TABS.get(at)
            && untracked(nav::current) != *route
        {
            nav::open(route.clone());
        }
    });
    view()
        .flex_1()
        .flex_col()
        .child(
            nav_stack()
                .flex_1()
                .child(page::page_screen(Route::Home))
                .child(pushed()),
        )
        .child(
            // why: Android's Material bar ignores theme surface colors, so Android draws its own bar.
            view()
                .absolute()
                .left_0()
                .right_0()
                .bottom_0()
                .style_when(
                    move || nav::current().is_detail(),
                    |s| {
                        s.opacity(0.0)
                            .translate_y(px(160.0))
                            .pointer_events(nsh_core::PointerEvents::None)
                    },
                )
                .child(
                    when(
                        || os() == nsh_core::platform::Os::Android,
                        move || {
                            themed_tab_bar(
                                Route::TABS
                                    .iter()
                                    .map(|route| ThemedTab {
                                        label: route.label_str(),
                                        svg: route.tab_svg(),
                                        test_id: route.tab_id(),
                                    })
                                    .collect(),
                                selected,
                            )
                            .into_element()
                        },
                    )
                    .otherwise(move || {
                        mobile_tab_bar(
                            Route::TABS
                                .iter()
                                .map(|route| tab_item(route.label_str(), route.tab_icon()))
                                .collect::<Vec<_>>(),
                            selected,
                        )
                        .into_element()
                    }),
                ),
        )
        .into_element()
}

fn desktop_shell() -> AnyElement {
    chrome::install();
    view()
        .flex_1()
        .flex_row()
        .child(when(chrome::sidebar_open, sidebar))
        .child(
            view().flex_1().flex_col().child(
                nav_stack()
                    .flex_1()
                    .child(page::page_screen(Route::Home))
                    .child(pushed()),
            ),
        )
        .into_element()
}

fn pushed() -> AnyElement {
    let routes = nav::stack();
    each(
        move || routes.with(|routes| routes.0.clone()),
        |route: &Route| route.key(),
        |route, depth| {
            let route = route.get_untracked();
            page::page_screen(route).on_dismiss(move || nav::truncate(depth.get_untracked()))
        },
    )
    .into_element()
}

fn sidebar() -> impl IntoElement {
    let native = crate::ui::native_kit::on_macos();
    let pane = view()
        .flex_1()
        .flex_col()
        .when(native, |v| {
            v.glass_effect(nsh_core::GlassEffect::Regular)
                .glass_tint_color(move || {
                    if dark() {
                        return Some(theme().sidebar.opacity(0.72));
                    }
                    None
                })
        })
        .when(!native, |v| {
            v.bg(move || theme().sidebar)
                .border_e(px(1.0))
                .border_e_color(move || theme().sidebar_border)
        })
        .child(
            view()
                .h(px(chrome::TITLE_BAR))
                .flex_row()
                .items_center()
                .justify_end()
                .px_3()
                .window_drag(true)
                .child(icon_svg_button(
                    icons::SIDEBAR,
                    tr(keys::NATIVE_HIDE_SIDEBAR),
                    chrome::toggle_sidebar,
                )),
        )
        .child(
            scroll()
                .flex_1()
                .child(view().px_2().pb_4().gap_0p5().children(
                    Route::SIDEBAR.iter().cloned().map(|route| {
                        let settings = matches!(route, Route::Settings(_));
                        let breaks = SIDEBAR_BREAKS.contains(&route);
                        view()
                            .gap_0p5()
                            .when(breaks, |v| v.pt_3())
                            .child(sidebar_row(route))
                            .child(settings.then(settings_rows))
                            .into_element()
                    }),
                )),
        );
    view().w(px(240.0)).flex_col().child(pane)
}

const SIDEBAR_BREAKS: [Route; 2] = [Route::Search, Route::Azkar];

pub fn glass_window() -> bool {
    desktop() && crate::ui::native_kit::on_macos()
}

fn settings_rows() -> AnyElement {
    use crate::shell::routes::SettingsSection;
    let open = || matches!(nav::current(), Route::Settings(_));
    when(open, || {
        view()
            .gap_0p5()
            .children(SettingsSection::ALL.into_iter().map(|section| {
                let selected = move || nav::current() == Route::Settings(section);
                nsh_base::button()
                    .on_press(move || nav::open(Route::Settings(section)))
                    .accessibility_label(move || {
                        SharedString::from(crate::features::settings::section_label(section))
                    })
                    .selected(selected)
                    .w_full()
                    .min_h(px(28.0))
                    .ps(px(32.0))
                    .pe_2()
                    .flex_row()
                    .items_center()
                    .rounded(crate::ui::tokens::radius_sm)
                    .transition_colors()
                    .duration(crate::ui::motion::FAST)
                    .ease_out()
                    .hover(|s| s.bg(move || theme().foreground.opacity(0.06)))
                    .active(|s| s.bg(move || theme().foreground.opacity(0.1)))
                    .selected_style(|s| s.bg(move || theme().foreground.opacity(0.12)))
                    .focus(|s| {
                        s.outline(px(2.0))
                            .outline_offset(px(-2.0))
                            .outline_color(move || theme().sidebar_ring)
                    })
                    .child(
                        text(move || {
                            SharedString::from(crate::features::settings::section_label(section))
                        })
                        .text_sm()
                        .number_of_lines(1)
                        .text_color(move || {
                            if selected() {
                                theme().sidebar_foreground
                            } else {
                                theme().foreground
                            }
                        }),
                    )
                    .into_element()
            }))
            .into_element()
    })
    .into_element()
}

fn sidebar_row(route: Route) -> AnyElement {
    let family = route.key_str();
    let parent = matches!(route, Route::Settings(_));
    let selected = move || !parent && nav::current().key_str() == family;
    let tint = move || {
        if selected() {
            theme().sidebar_foreground
        } else {
            theme().foreground
        }
    };
    let target = route.clone();
    nsh_base::button()
        .on_press(move || nav::open(target.clone()))
        .accessibility_label(t(route.label_key()))
        .selected(selected)
        .w_full()
        .min_h(px(32.0))
        .px_2()
        .flex_row()
        .items_center()
        .gap_2()
        .rounded(crate::ui::tokens::radius_sm)
        .transition_colors()
        .duration(crate::ui::motion::FAST)
        .ease_out()
        .hover(|s| s.bg(move || theme().foreground.opacity(0.06)))
        .active(|s| s.bg(move || theme().foreground.opacity(0.1)))
        .selected_style(|s| s.bg(move || theme().foreground.opacity(0.12)))
        .focus(|s| {
            s.outline(px(2.0))
                .outline_offset(px(-2.0))
                .outline_color(move || theme().sidebar_ring)
        })
        .child(
            view()
                .test_id(route.nav_row_id())
                .flex_1()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    svg(ImageSrc::svg_markup(route.tab_svg()))
                        .size(px(16.0))
                        .text_color(tint),
                )
                .child(
                    text(t(route.label_key()))
                        .flex_1()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .number_of_lines(1)
                        .text_color(tint),
                ),
        )
        .into_element()
}
