use std::time::Duration;

use nsh_base::{nav_page, theme};
use nsh_core::element::{AccessibilityRole, NavPage, SharedString};
use nsh_core::prelude::*;

use nsh_base::ButtonElement;

use super::capabilities;
use super::config;
use super::error;
use crate::state::event_bus::{self, BusEvent};
use crate::state::tasks::{self, TaskInfo};
use crate::ui::button::{ButtonSize, ButtonVariant, button_with};

const TAIL_LINES: usize = 6;

pub fn diagnostics_page() -> NavPage {
    nav_page()
        .title("Diagnostics")
        .header(super::page_header("Diagnostics"))
        .child(diagnostics_content())
}

pub fn diagnostics_content() -> impl IntoElement {
    scroll()
        .flex_1()
        .content_inset(crate::ui::layout::page_insets(0.0))
        .child(
            crate::ui::layout::page_body()
                .child(crate::ui::text::page_intro(
                    "Diagnostics",
                    "Config, capabilities, tasks, events and the log.",
                ))
                .child(crate::ui::specimen::arabic_specimen())
                .child(app_card())
                .child(config_card())
                .child(capabilities_card())
                .child(tasks_card())
                .child(events_card())
                .child(log_card()),
        )
}

fn section(title: &'static str) -> impl IntoElement {
    text(title)
        .role(AccessibilityRole::Header)
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .letter_spacing(px(0.6))
        .text_color(move || theme().muted_foreground)
}

fn card(children: impl IntoIterator<Item = impl IntoElement>) -> impl IntoElement {
    crate::ui::layout::card().children(children)
}

fn row(
    label: impl Into<SharedString>,
    value: impl Fn() -> SharedString + 'static,
) -> impl IntoElement {
    view()
        .w_full()
        .flex_row()
        .items_start()
        .gap_3()
        .child(
            text(label.into())
                .w(px(120.0))
                .flex_shrink_0()
                .text_sm()
                .text_color(move || theme().muted_foreground),
        )
        .child(
            text(value)
                .flex_1()
                .text_sm()
                .number_of_lines(3)
                .text_color(move || theme().foreground),
        )
}

fn app_card() -> impl IntoElement {
    let (name, id, version) = super::manifest_info();
    card([
        section("App").into_element(),
        row("Name", move || name.clone()).into_element(),
        row("Id", move || id.clone()).into_element(),
        row("Version", move || version.clone()).into_element(),
    ])
}

fn config_card() -> impl IntoElement {
    let app_config = config::load();
    let schema = app_config.schema_version;
    let display_name = SharedString::from(app_config.display_name);
    let theme_setting = SharedString::from(app_config.theme);
    let telemetry = app_config.telemetry_enabled;
    card([
        section("Config").into_element(),
        row("Schema", move || format!("v{schema}").into()).into_element(),
        row("Display name", move || {
            if display_name.is_empty() {
                SharedString::from("(not set)")
            } else {
                display_name.clone()
            }
        })
        .into_element(),
        row("Theme", move || theme_setting.clone()).into_element(),
        row("Telemetry", move || {
            if telemetry {
                SharedString::from("Enabled")
            } else {
                SharedString::from("Disabled")
            }
        })
        .into_element(),
    ])
}

fn capabilities_card() -> impl IntoElement {
    let caps = capabilities::registry();
    card(
        std::iter::once(section("Capabilities").into_element()).chain(caps.into_iter().map(
            |cap| {
                let name = cap.name.clone();
                let declared = cap.declared;
                view()
                    .w_full()
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .child(
                        text(move || name.clone())
                            .flex_1()
                            .text_sm()
                            .text_color(move || theme().foreground),
                    )
                    .child(
                        text(if declared { "Declared" } else { "Not declared" })
                            .text_xs()
                            .text_color(move || {
                                if declared {
                                    crate::ui::tokens::success()
                                } else {
                                    theme().muted_foreground
                                }
                            }),
                    )
                    .into_element()
            },
        )),
    )
}

fn tasks_card() -> impl IntoElement {
    let tasks = tasks::tasks();
    card([
        section("Tasks").into_element(),
        each(
            move || tasks.get(),
            |info: &TaskInfo| info.id,
            |info, _| {
                view()
                    .w_full()
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .child(
                        text(move || info.with(|t| t.name.clone()))
                            .flex_1()
                            .text_sm()
                            .number_of_lines(1)
                            .text_color(move || theme().foreground),
                    )
                    .child(
                        text(move || {
                            format!(
                                "#{} {}",
                                info.with(|t| t.id),
                                info.with(|t| t.state.as_str())
                            )
                        })
                        .text_xs()
                        .text_color(move || theme().muted_foreground),
                    )
                    .child(when(
                        move || info.with(|t| t.state == tasks::TaskState::Running),
                        move || {
                            let id = info.with(|t| t.id);
                            action("Cancel", move || tasks::cancel(id))
                        },
                    ))
                    .into_element()
            },
        )
        .into_element(),
        empty_tasks_note().into_element(),
        view()
            .flex_row()
            .gap_2()
            .child(action("Start sample task", start_sample_task))
            .child(action("Cancel all", || {
                tasks::cancel_all();
            }))
            .into_element(),
    ])
}

fn empty_tasks_note() -> impl IntoElement {
    let tasks = tasks::tasks();
    when(
        move || tasks.with(Vec::is_empty),
        || {
            text("No tasks yet")
                .text_sm()
                .text_color(move || theme().muted_foreground)
        },
    )
}

fn start_sample_task() {
    tasks::spawn_task("sample", async {
        for _ in 0..5 {
            timer(Duration::from_secs(1)).await;
            event_bus::publish(event_bus::TOPIC_TASK, "sample tick");
        }
    });
}

fn events_card() -> impl IntoElement {
    let events = event_bus::events();
    card([
        section("Events").into_element(),
        each(
            move || events.get(),
            |event: &BusEvent| event.id,
            |event, _| {
                view()
                    .w_full()
                    .flex_row()
                    .items_start()
                    .gap_2()
                    .child(
                        text(move || event.with(|e| e.topic.clone()))
                            .text_sm()
                            .text_color(move || theme().foreground),
                    )
                    .child(
                        text(move || event.with(|e| e.payload.clone()))
                            .flex_1()
                            .text_sm()
                            .number_of_lines(1)
                            .text_color(move || theme().muted_foreground),
                    )
                    .child(
                        text(move || super::time::format_time(event.with(|e| e.at_ms)))
                            .text_xs()
                            .text_color(move || theme().muted_foreground),
                    )
                    .into_element()
            },
        )
        .into_element(),
        empty_events_note().into_element(),
        view()
            .flex_row()
            .gap_2()
            .child(action("Publish test events", publish_test_events))
            .child(action("Send test error", send_test_error))
            .into_element(),
    ])
}

fn publish_test_events() {
    for word in ["first", "second", "third"] {
        event_bus::publish("diagnostic.batch", word);
    }
}

fn send_test_error() {
    error::report_error(
        error::AppError::new(
            "diagnostic",
            "Test error from Diagnostics. Dismiss it when read.",
        )
        .detail("raised to verify the central surface"),
    );
}

fn empty_events_note() -> impl IntoElement {
    let events = event_bus::events();
    when(
        move || events.with(Vec::is_empty),
        || {
            text("Nothing published yet")
                .text_sm()
                .text_color(move || theme().muted_foreground)
        },
    )
}

fn log_card() -> impl IntoElement {
    let tail = signal(Vec::<SharedString>::new());
    let refresh = move || {
        tail.set(
            super::logging::log_tail(TAIL_LINES)
                .iter()
                .map(|line| {
                    SharedString::from(format!("[{}] {}", line.level.as_str(), line.message))
                })
                .collect(),
        );
    };
    refresh();
    card([
        section("Log").into_element(),
        each(
            move || {
                tail.get()
                    .into_iter()
                    .enumerate()
                    .collect::<Vec<(usize, SharedString)>>()
            },
            |at: &(usize, SharedString)| at.0,
            |line, _| {
                view().child(
                    text(move || line.with(|(_, text)| text.clone()))
                        .w_full()
                        .text_xs()
                        .number_of_lines(1)
                        .text_color(move || theme().muted_foreground),
                )
            },
        )
        .into_element(),
        when(
            move || tail.with(Vec::is_empty),
            || {
                text("The log is empty")
                    .text_sm()
                    .text_color(move || theme().muted_foreground)
            },
        )
        .into_element(),
        action("Clear log", move || {
            super::logging::clear_log();
            refresh();
        })
        .into_element(),
    ])
}

fn action(label: &'static str, on_press: impl Fn() + 'static) -> ButtonElement {
    button_with(
        label,
        ButtonVariant::Outline,
        ButtonSize::Small,
        false,
        Some(label),
        on_press,
    )
}
