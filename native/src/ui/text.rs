use nsh_base::theme;
use nsh_core::prelude::*;

pub fn title(label: impl IntoReactive<SharedString>) -> Text {
    text(label.into_reactive())
        .text_xl()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(move || theme().foreground)
}

pub fn body_size() -> f32 {
    if is_desktop() { 14.0 } else { 15.0 }
}

pub fn small_size() -> f32 {
    if is_desktop() { 12.0 } else { 13.0 }
}

pub fn heading_size() -> f32 {
    if is_desktop() { 16.0 } else { 17.0 }
}

pub fn section_title(label: impl IntoReactive<SharedString>) -> Text {
    text(label.into_reactive())
        .text_size(px(heading_size()))
        .font_weight(FontWeight::SEMIBOLD)
        .role(nsh_core::element::AccessibilityRole::Header)
        .text_color(move || theme().foreground)
}

pub fn body(label: impl IntoReactive<SharedString>) -> Text {
    text(label.into_reactive())
        .text_size(px(body_size()))
        .text_color(move || theme().foreground)
}

pub fn muted(label: impl IntoReactive<SharedString>) -> Text {
    text(label.into_reactive())
        .text_sm()
        .text_color(move || theme().muted_foreground)
}

pub fn label(label: impl IntoReactive<SharedString>) -> Text {
    text(label.into_reactive())
        .text_size(px(small_size()))
        .font_weight(FontWeight::MEDIUM)
        .text_color(move || theme().foreground)
}

pub fn code(label: impl IntoReactive<SharedString>) -> Text {
    text(label.into_reactive())
        .text_xs()
        .font_family(mono_family)
        .px_1()
        .rounded(move || theme().radius)
        .bg(move || theme().muted)
        .text_color(move || theme().foreground)
}

pub fn mono_family() -> SharedString {
    theme()
        .font_mono
        .clone()
        .unwrap_or_else(|| "monospace".into())
}

pub fn page_heading_shown() -> bool {
    use nsh_core::platform::Os;
    is_desktop() || !matches!(os(), Os::Ios | Os::Android)
}

pub fn page_heading(heading: impl IntoReactive<SharedString> + 'static) -> impl IntoElement {
    let heading = heading.into_reactive();
    let shown = {
        let heading = heading.clone();
        move || {
            page_heading_shown()
                && !(is_desktop() && heading.get() == crate::shell::nav::current().title())
        }
    };
    when(shown, move || title(heading.clone()).into_element())
}

pub fn page_intro(
    heading: impl IntoReactive<SharedString> + 'static,
    summary: impl IntoReactive<SharedString>,
) -> impl IntoElement {
    view()
        .gap_1()
        .child(page_heading(heading))
        .child(muted(summary))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextRole {
    DisplayXl,
    H1,
    H2,
    H3,
    BodyXl,
    BodyL,
    Body,
    Caption,
    Micro,
}

impl TextRole {
    pub fn metrics(self) -> (f32, f32, FontWeight, f32) {
        match self {
            TextRole::DisplayXl => (76.0, 1.06, FontWeight::MEDIUM, -0.04),
            TextRole::H1 => (40.0, 1.1, FontWeight::MEDIUM, -0.035),
            TextRole::H2 => (26.0, 1.2, FontWeight::MEDIUM, -0.03),
            TextRole::H3 => (20.0, 1.25, FontWeight::MEDIUM, -0.025),
            TextRole::BodyXl => (20.0, 1.55, FontWeight::NORMAL, 0.0),
            TextRole::BodyL => (17.5, 1.6, FontWeight::NORMAL, 0.0),
            TextRole::Body => (15.0, 1.5, FontWeight::NORMAL, 0.0),
            TextRole::Caption => (13.5, 1.45, FontWeight::NORMAL, 0.0),
            TextRole::Micro => (13.0, 1.4, FontWeight::MEDIUM, 0.0),
        }
    }
}

pub fn role(label: impl IntoReactive<SharedString>, role: TextRole) -> Text {
    let (size, line, weight, tracking) = role.metrics();
    text(label.into_reactive())
        .text_size(px(size))
        .line_height(nsh_core::LineHeight::Multiple(line))
        .font_weight(weight)
        .letter_spacing(px(size * tracking))
        .text_color(move || theme().foreground)
}
