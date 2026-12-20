use nsh_base::{nav_page, theme};
use nsh_core::element::NavPage;
use nsh_core::prelude::*;
use nsh_core::storage::Storage;

use crate::state::event_bus;

use super::config::{self, AppConfig};
use super::error::{self, AppError};

pub const FIRST_RUN_KEY: &str = "app.first_run_done";

pub fn is_done() -> bool {
    Storage::get_item(FIRST_RUN_KEY).is_some()
}

pub fn complete() -> Result<(), AppError> {
    let marker = crate::foundation::id::new_id("first-run");
    Storage::set_item(FIRST_RUN_KEY, marker.as_ref())?;
    event_bus::publish(event_bus::TOPIC_FIRST_RUN, "completed");
    Ok(())
}

pub fn first_run_page(on_complete: impl Fn() + 'static) -> NavPage {
    let name = signal(String::new());
    let get_started = move || {
        let display_name = name.get_untracked().trim().to_owned();
        let outcome = (|| -> Result<(), AppError> {
            let mut app_config = AppConfig::new();
            if !display_name.is_empty() {
                app_config.display_name = display_name;
            }
            config::save(&app_config)?;
            complete()
        })();
        match outcome {
            Ok(()) => on_complete(),
            Err(err) => error::report_error(err),
        }
    };
    nav_page()
        .title("Welcome")
        .header(super::page_header("Welcome"))
        .child(
            scroll().flex_1().child(
                view()
                    .flex_1()
                    .p_safe_area()
                    .p_6()
                    .justify_center()
                    .gap_6()
                    .child(
                        view()
                            .gap_2()
                            .child(
                                text("Welcome to EasyQuran")
                                    .text_xl()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(move || theme().foreground),
                            )
                            .child(
                                text(
                                    "A starting point for a real app: navigation, forms, data, \
                                     and the platform underneath. You can change everything.",
                                )
                                .text_sm()
                                .text_color(move || theme().muted_foreground),
                            ),
                    )
                    .child(
                        view()
                            .gap_2()
                            .child(
                                text("What should we call you?")
                                    .text_sm()
                                    .text_color(move || theme().foreground),
                            )
                            .child(name_field(name)),
                    )
                    .child(crate::ui::button::button("Get started", get_started)),
            ),
        )
}

fn name_field(name: Signal<String>) -> Input {
    crate::ui::field::text_field(name, "Your name")
        .test_id("first-run-name")
        .auto_capitalize(AutoCapitalize::Words)
}
