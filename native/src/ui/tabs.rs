//! Tabs, toggles and the toolbar: the app's segmented selection row, its
//! on/off buttons, and the bar that groups quiet actions.

use nsh_base::{
    tab, tabs, theme, toggle as base_toggle, toggle_group, toolbar, toolbar_group,
    toolbar_separator,
};
use nsh_core::prelude::*;

use crate::ui::motion;

/// A pill tab's or toggle's `(height, side padding, label size)`: touch
/// 36 / 16 / 15, desktops 28 / 12 / 13 (AppKit's regular control). A touch
/// pill tab draws at 40, not 36: the base tab takes no hit slop.
fn pill_metrics() -> (f32, f32, f32) {
    if is_desktop() {
        (28.0, 12.0, 13.0)
    } else {
        (36.0, 16.0, 15.0)
    }
}

/// The app's tab row: a segmented control whose indicator the base moves.
/// The selection is the caller's; panels are shown beside it.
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
                // The base tab takes no hit slop: touch keeps a 40-point
                // pill (a compact visual, the row's gap absorbing near
                // misses); desktops AppKit's 28.
                .min_h(px(if is_desktop() { height } else { 40.0 }))
                .px(px(pad_x))
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(crate::ui::tokens::tint_rest)
                .hover(|s| s.bg(crate::ui::tokens::hover_tint))
                // The sliding indicator is the selected fill.
                .selected_style(|s| s.bg(AdaptiveColor::TRANSPARENT))
                .active(crate::ui::button::press_shrink)
                .focus_visible(crate::ui::button::focus_ring)
                .disabled_style(|s| s.opacity(0.45))
                .transition()
                .duration(motion::FAST)
                .ease_out()
                .child(
                    // The label's ink crosses over as the indicator lands.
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

/// An on/off button, alone or in [`toggle_bar`]: bold, a favorite star.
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

/// A toolbar of toggles: one keyboard stop, arrows move between them.
pub fn toggle_bar(items: impl IntoIterator<Item = impl IntoElement>) -> impl IntoElement {
    toggle_group()
        .flex_row()
        .gap_1()
        .p_1()
        .rounded(move || theme().radius)
        .bg(move || theme().muted)
        .children(items)
}

/// The app's toolbar: a quiet row of buttons, toggles and separators.
pub fn toolbar_bar(items: impl IntoIterator<Item = impl IntoElement>) -> impl IntoElement {
    toolbar().flex_row().items_center().gap_1().children(items)
}

/// A group inside a toolbar, its items kept together.
pub fn toolbar_group_of(items: impl IntoIterator<Item = impl IntoElement>) -> impl IntoElement {
    toolbar_group()
        .flex_row()
        .items_center()
        .gap_1()
        .children(items)
}

/// A hairline between toolbar groups.
pub fn toolbar_divider() -> impl IntoElement {
    toolbar_separator()
        .self_stretch()
        .w(px(1.0))
        .bg(move || theme().border)
}
