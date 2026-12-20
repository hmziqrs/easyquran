use nsh_base::{ButtonElement, button as base_button, theme};
use nsh_core::prelude::*;

use crate::ui::tokens;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ChipTone {
    #[default]
    Default,
    Accent,
    Ghost,
}

fn frame(view: View) -> View {
    view.flex_row()
        .items_center()
        .gap_1p5()
        .min_h_6()
        .px_2p5()
        .rounded_full()
        .border_1()
}

fn label_text(label: impl IntoReactive<SharedString>) -> Text {
    text(label.into_reactive())
        .text_xs()
        .line_height(px(16.0))
        .font_weight(FontWeight::MEDIUM)
        .number_of_lines(1)
}

fn filter_metrics() -> (f32, f32, f32) {
    if is_desktop() {
        (24.0, 10.0, 12.0)
    } else {
        (32.0, 12.0, 14.0)
    }
}

fn dot() -> View {
    view()
        .size_1p5()
        .rounded_full()
        .bg(tokens::gold)
        .accessible(false)
}

pub fn chip(label: impl IntoReactive<SharedString>, tone: ChipTone, with_dot: bool) -> View {
    let base = frame(view().self_start()).child(with_dot.then(dot));
    let styled = match tone {
        ChipTone::Default => base
            .border_color(move || theme().border)
            .bg(tokens::surface),
        ChipTone::Accent => base
            .border_color(AdaptiveColor::TRANSPARENT)
            .bg(tokens::gold_soft),
        ChipTone::Ghost => base.border_color(AdaptiveColor::TRANSPARENT),
    };
    let ink: fn() -> AdaptiveColor = match tone {
        ChipTone::Accent => tokens::gold_strong,
        _ => tokens::foreground_secondary,
    };
    styled.child(label_text(label).text_color(ink))
}

pub fn filter_chip(
    label: impl IntoReactive<SharedString> + Clone,
    name: &'static str,
    active: impl Fn() -> bool + Copy + 'static,
    on_press: impl Fn() + 'static,
) -> ButtonElement {
    let (height, pad_x, label_size) = filter_metrics();
    base_button()
        .on_press(on_press)
        .accessibility_label(name)
        .selected(active)
        .flex_row()
        .items_center()
        .gap_1p5()
        .hit_slop(crate::ui::button::touch_slop(height, false))
        .min_h(px(height))
        .px(px(pad_x))
        .rounded_full()
        .border_1()
        .border_color(move || theme().border)
        .bg(tokens::surface)
        .hover(move |s| {
            s.bg(move || {
                if active() {
                    tokens::primary_hover()
                } else {
                    tokens::surface_hover()
                }
            })
            .border_color(move || {
                if active() {
                    AdaptiveColor::TRANSPARENT
                } else {
                    tokens::border_strong()
                }
            })
        })
        .active(move |s| {
            crate::ui::button::press_shrink(s.bg(move || {
                if active() {
                    tokens::primary_hover()
                } else {
                    tokens::press_tint()
                }
            }))
        })
        .focus_visible(crate::ui::button::focus_ring)
        .disabled_style(|s| s.opacity(0.45))
        .selected_style(|s| {
            s.bg(move || theme().primary)
                .border_color(AdaptiveColor::TRANSPARENT)
        })
        .transition()
        .duration(crate::ui::motion::FAST)
        .ease_out()
        .child(
            label_text(label)
                .text_size(px(label_size))
                .line_height(px(label_size + 6.0))
                .transition_colors()
                .duration(crate::ui::motion::FAST)
                .ease_out()
                .text_color(move || {
                    if active() {
                        theme().primary_foreground
                    } else {
                        tokens::foreground_secondary()
                    }
                }),
        )
}
