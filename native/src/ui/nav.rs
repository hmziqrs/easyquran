use nsh_base::{ButtonElement, button, theme};
use nsh_core::prelude::*;

pub fn nav_row(
    label: impl Into<SharedString>,
    trailing: Option<View>,
    selected: impl IntoReactive<bool>,
    test_id: &'static str,
    on_press: impl Fn() + 'static,
) -> ButtonElement {
    let label = label.into();
    let selected_binding = selected.into_reactive();
    button()
        .on_press(on_press)
        .accessibility_label(label.clone())
        .selected(selected_binding)
        .w_full()
        .min_h(move || px(if is_desktop() { 36.0 } else { 44.0 }))
        .px_1()
        .py_0p5()
        .flex_row()
        .items_center()
        .rounded(move || theme().radius)
        .transition_colors()
        .hover(|s| s.bg(move || theme().accent))
        .active(|s| s.opacity(0.8))
        .focus(|s| {
            s.outline(px(2.0))
                .outline_offset(px(2.0))
                .outline_color(move || theme().ring)
        })
        .disabled_style(|s| s.opacity(0.5))
        .selected_style(|s| {
            s.bg(move || theme().accent)
                .border_color(move || theme().primary)
        })
        .child(
            view()
                .test_id(test_id)
                .flex_1()
                .flex_row()
                .items_center()
                .gap_2()
                .px_2()
                .py_1p5()
                .child(
                    text(label)
                        .flex_1()
                        .text_size(px(crate::ui::text::body_size()))
                        .font_weight(FontWeight::MEDIUM)
                        .number_of_lines(1)
                        .text_color(move || theme().foreground),
                )
                .when_some(trailing, |row, trailing| row.child(trailing)),
        )
}

pub fn chevron() -> View {
    view().child(
        text("›")
            .text_sm()
            .text_color(move || theme().muted_foreground),
    )
}

pub fn themed_header(
    screen: nsh_core::element::NavPage,
    large: bool,
) -> nsh_core::element::NavPage {
    let screen = screen.bg(move || theme().background);
    if os() == nsh_core::platform::Os::Ios {
        let phone = !is_desktop();
        return screen
            .header_large_title(phone && large)
            .header_transparent(phone && large)
            .header_shadow_visible(false);
    }
    if os() != nsh_core::platform::Os::Android {
        return screen;
    }
    screen.header_style_with(|s| {
        s.bg(move || theme().background)
            .text_color(move || theme().foreground)
            .tint_color(move || theme().foreground)
    })
}
