pub mod capabilities;
pub mod config;
pub mod diagnostics;
pub mod error;
pub mod first_run;
pub mod id;
pub mod logging;
pub mod time;
pub mod validation;

use std::sync::LazyLock;

use nsh_base::{nav_page, nav_stack, theme};
use nsh_core::element::{AccessibilityRole, NavPage, SharedString, Signal};
use nsh_core::prelude::*;
use serde_json::Value;

pub use self::diagnostics::{diagnostics_content, diagnostics_page};
pub use self::error::error_surface;

use crate::state::event_bus;

pub fn page_placeholder(title: &'static str) -> impl IntoElement {
    view()
        .flex_1()
        .items_center()
        .justify_center()
        .bg(move || theme().background)
        .child(
            text(title)
                .text_size(px(22.0))
                .text_color(move || theme().muted_foreground),
        )
}

pub fn page_header(title: &'static str) -> impl IntoElement {
    view()
        .h(px(52.0))
        .flex_row()
        .items_center()
        .px_4()
        .border_b_1()
        .border_color(move || theme().border)
        .bg(move || theme().background)
        .child(
            text(title)
                .role(AccessibilityRole::Header)
                .text_base()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || theme().foreground),
        )
        .into_element()
}

pub fn manifest_info() -> (SharedString, SharedString, SharedString) {
    static INFO: LazyLock<(SharedString, SharedString, SharedString)> = LazyLock::new(|| {
        let json: Value = serde_json::from_str(include_str!("../../nsh.json")).unwrap_or_default();
        let field = |key: &str| {
            json.get(key)
                .and_then(Value::as_str)
                .unwrap_or("?")
                .to_owned()
                .into()
        };
        (field("name"), field("id"), field("version"))
    });
    INFO.clone()
}

#[derive(Clone, Debug, PartialEq)]
enum DemoRoute {
    FirstRun,
    Index,
    Diagnostics,
}

#[component]
pub fn DemoRoot() -> impl IntoElement {
    let routes = signal(vec![if first_run::is_done() {
        DemoRoute::Index
    } else {
        DemoRoute::FirstRun
    }]);
    event_bus::subscribe(event_bus::TOPIC_CONFIG_SAVED, |event| {
        let name = config::load().display_name;
        let who = if name.is_empty() {
            "(unnamed)"
        } else {
            name.as_str()
        };
        logging::log_info(&format!("config saved ({}) for {who}", event.payload));
    });
    view()
        .flex_1()
        .bg(move || theme().background)
        .text_color(move || theme().foreground)
        .child(demo_stack(routes))
        .child(error_surface())
}

fn demo_stack(routes: Signal<Vec<DemoRoute>>) -> impl IntoElement {
    nav_stack().flex_1().child(each(
        move || routes.get(),
        |route: &DemoRoute| format!("{route:?}"),
        move |route, depth| match route.get_untracked() {
            DemoRoute::FirstRun => first_run::first_run_page(move || {
                routes.set(vec![DemoRoute::Index]);
            }),
            DemoRoute::Index => demo_index(routes),
            DemoRoute::Diagnostics => diagnostics_page()
                .on_dismiss(move || routes.update(|r| r.truncate(depth.get_untracked()))),
        },
    ))
}

fn demo_index(routes: Signal<Vec<DemoRoute>>) -> NavPage {
    nav_page()
        .title("Foundation")
        .header(page_header("Foundation"))
        .child(
            view()
                .flex_1()
                .p_safe_area()
                .p_4()
                .gap_3()
                .child(
                    text("Foundation and state")
                        .text_xl()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || theme().foreground),
                )
                .child(
                    view()
                        .role(AccessibilityRole::Button)
                        .label("Open Diagnostics")
                        .test_id("open-diagnostics")
                        .w_full()
                        .flex_row()
                        .items_center()
                        .gap_3()
                        .p_4()
                        .rounded_lg()
                        .border_1()
                        .border_color(move || theme().border)
                        .bg(move || theme().card)
                        .active(|s| s.opacity(0.85))
                        .on_press(move || {
                            routes.update(|r| {
                                if !r.contains(&DemoRoute::Diagnostics) {
                                    r.push(DemoRoute::Diagnostics);
                                }
                            })
                        })
                        .child(
                            view().flex_1().gap_1().child(
                                text("Diagnostics")
                                    .text_base()
                                    .text_color(move || theme().foreground),
                            ),
                        ),
                ),
        )
}
