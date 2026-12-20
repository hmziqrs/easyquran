use nsh_base::{input, theme};
use nsh_core::prelude::*;

pub fn field(
    label: impl IntoReactive<SharedString>,
    control: impl IntoElement,
) -> impl IntoElement {
    view()
        .flex_col()
        .gap_2()
        .child(crate::ui::text::label(label))
        .child(control)
}

fn frame(input: Input) -> Input {
    let touch = !is_desktop();
    let input = if touch {
        input.min_h(px(46.0)).px(px(14.0)).py(px(10.0)).text_base()
    } else {
        input.min_h(px(28.0)).px(px(8.0)).py(px(4.0)).text_sm()
    };
    input
        .text_color(move || theme().foreground)
        .rounded(move || {
            if touch {
                crate::ui::tokens::radius_pill()
            } else {
                px(6.0).into()
            }
        })
        .border_1()
        .border_color(move || theme().border)
        .bg(crate::ui::tokens::surface)
        .hover(|s| s.border_color(crate::ui::tokens::border_strong))
        .transition()
        .duration(crate::ui::motion::FAST)
        .ease_out()
        .focus(crate::ui::button::focus_ring)
        .disabled_style(|s| s.opacity(0.5))
        .placeholder_color(move || color(theme().muted_foreground))
        .caret_color(move || color(theme().foreground))
}

fn block(input: Input) -> Input {
    frame(input).rounded(crate::ui::tokens::radius_md)
}

pub fn invalid_when(input: Input, invalid: impl Fn() -> bool + 'static) -> Input {
    input.style_when(invalid, |s| s.border_color(crate::ui::tokens::danger))
}

pub fn field_message(
    message: impl IntoReactive<SharedString>,
    error: impl Fn() -> bool + 'static,
) -> impl IntoElement {
    text(message.into_reactive())
        .text_size(px(crate::ui::text::small_size()))
        .text_color(move || {
            if error() {
                crate::ui::tokens::danger()
            } else {
                theme().muted_foreground
            }
        })
}

pub fn text_field(value: Signal<String>, placeholder: impl Into<String>) -> Input {
    frame(
        input()
            .value(move || value.get())
            .on_change(move |text: &str| value.set(text.to_owned()))
            .placeholder(placeholder.into()),
    )
}

pub fn password_field(value: Signal<String>, placeholder: impl Into<String>) -> Input {
    frame(
        input()
            .value(move || value.get())
            .on_change(move |text: &str| value.set(text.to_owned()))
            .placeholder(placeholder.into())
            .masked(true)
            .auto_capitalize(AutoCapitalize::None)
            .auto_correct(false),
    )
}

pub fn multiline_field(value: Signal<String>, placeholder: impl Into<String>) -> Input {
    block(
        input()
            .value(move || value.get())
            .on_change(move |text: &str| value.set(text.to_owned()))
            .placeholder(placeholder.into())
            .min_h(px(96.0))
            .multiline(true)
            .auto_capitalize(AutoCapitalize::Sentences),
    )
}

pub fn numeric_field(value: Signal<String>, placeholder: impl Into<String>) -> Input {
    frame(
        input()
            .value(move || value.get())
            .on_change(move |text: &str| value.set(text.to_owned()))
            .placeholder(placeholder.into())
            .keyboard_type(KeyboardType::Number),
    )
}

pub fn text_field_frame(placeholder: impl Into<String>) -> Input {
    frame(input().placeholder(placeholder.into()))
}

pub fn password_field_frame(placeholder: impl Into<String>) -> Input {
    frame(
        input()
            .placeholder(placeholder.into())
            .masked(true)
            .auto_capitalize(AutoCapitalize::None)
            .auto_correct(false),
    )
}

pub fn multiline_field_frame(placeholder: impl Into<String>) -> Input {
    block(
        input()
            .placeholder(placeholder.into())
            .min_h(px(96.0))
            .multiline(true)
            .auto_capitalize(AutoCapitalize::Sentences),
    )
}
