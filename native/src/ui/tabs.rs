use nsh_base::{
    tab, tabs, theme, toggle as base_toggle, toggle_group, toolbar, toolbar_group,
    toolbar_separator,
};
use nsh_core::prelude::*;

use crate::ui::motion;

fn pill_metrics() -> (f32, f32, f32) {
    if is_desktop() {
        (28.0, 12.0, 13.0)
    } else {
        (36.0, 16.0, 15.0)
    }
}

pub fn tab_bar(
    selected: impl Fn() -> usize + Copy + 'static,
    labels: &'static [&'static str],
    on_select: impl Fn(usize) + Copy + 'static,
) -> impl IntoElement {
    let (height, pad_x, label_size) = pill_metrics();
    tabs()
        .flex_row()
        .self_start()
        .gap_2()
        .indicator_style(|s| {
            s.top_0()
                .bottom_0()
                .rounded_full()
                .bg(move || theme().primary)
        })
        .children(labels.iter().enumerate().map(move |(at, label)| {
            let is_selected = move || selected() == at;
            tab()
                .selected(is_selected)
                .on_press(move |_: &()| on_select(at))
                .min_h(px(if is_desktop() { height } else { 40.0 }))
                .px(px(pad_x))
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(crate::ui::tokens::tint_rest)
                .hover(|s| s.bg(crate::ui::tokens::hover_tint))
                .selected_style(|s| s.bg(AdaptiveColor::TRANSPARENT))
                .active(crate::ui::button::press_shrink)
                .focus_visible(crate::ui::button::focus_ring)
                .disabled_style(|s| s.opacity(0.45))
                .transition()
                .duration(motion::FAST)
                .ease_out()
                .child(
                    text(*label)
                        .text_size(px(label_size))
                        .font_weight(FontWeight::MEDIUM)
                        .number_of_lines(1)
                        .transition_colors()
                        .duration(motion::BASE)
                        .ease_out()
                        .text_color(move || {
                            if is_selected() {
                                theme().primary_foreground
                            } else {
                                crate::ui::tokens::foreground_secondary()
                            }
                        }),
                )
        }))
}

pub fn toggle(
    label: impl IntoReactive<SharedString>,
    pressed: Signal<bool>,
    on_change: impl Fn(bool) + 'static,
) -> impl IntoElement {
    let (height, pad_x, label_size) = pill_metrics();
    base_toggle()
        .pressed(pressed)
        .on_change(move |next: &bool| on_change(*next))
        .hit_slop(crate::ui::button::touch_slop(height, false))
        .min_h(px(height))
        .px(px(pad_x))
        .flex_row()
        .items_center()
        .justify_center()
        .rounded_md()
        .bg(crate::ui::tokens::tint_rest)
        .hover(|s| s.bg(crate::ui::tokens::hover_tint))
        .active(|s| crate::ui::button::press_shrink(s.bg(crate::ui::tokens::press_tint)))
        .transition()
        .duration(motion::FAST)
        .ease_out()
        .focus_visible(crate::ui::button::focus_ring)
        .disabled_style(|s| s.opacity(0.5))
        .pressed_style(|s| {
            s.bg(move || theme().accent)
                .text_color(move || theme().accent_foreground)
        })
        .child(
            text(label)
                .text_size(px(label_size))
                .font_weight(FontWeight::MEDIUM)
                .number_of_lines(1)
                .text_color(move || theme().foreground),
        )
}

pub fn toggle_bar(items: impl IntoIterator<Item = impl IntoElement>) -> impl IntoElement {
    toggle_group()
        .flex_row()
        .gap_1()
        .p_1()
        .rounded(move || theme().radius)
        .bg(move || theme().muted)
        .children(items)
}

pub fn toolbar_bar(items: impl IntoIterator<Item = impl IntoElement>) -> impl IntoElement {
    toolbar().flex_row().items_center().gap_1().children(items)
}

pub fn toolbar_group_of(items: impl IntoIterator<Item = impl IntoElement>) -> impl IntoElement {
    toolbar_group()
        .flex_row()
        .items_center()
        .gap_1()
        .children(items)
}

pub fn toolbar_divider() -> impl IntoElement {
    toolbar_separator()
        .self_stretch()
        .w(px(1.0))
        .bg(move || theme().border)
}
