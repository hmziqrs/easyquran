use nsh_base::{ButtonElement, button as base_button, theme};
use nsh_core::element::{ImageSrc, StyleRefinement};
use nsh_core::prelude::*;

use crate::ui::{motion, tokens};

#[derive(Clone, Copy, PartialEq, Default)]
pub enum ButtonVariant {
    #[default]
    Primary,
    Secondary,
    Outline,
    Ghost,
    Danger,
}

#[derive(Clone, Copy, PartialEq, Default)]
pub enum ButtonSize {
    Small,
    #[default]
    Medium,
    Large,
}

#[derive(Clone, Copy)]
struct Metrics {
    height: f32,
    pad_x: f32,
    gap: f32,
    label: f32,
}

fn metrics(size: ButtonSize, touch: bool) -> Metrics {
    let (height, pad_x, gap, label) = match (size, touch) {
        (ButtonSize::Small, false) => (24.0, 8.0, 4.0, 12.0),
        (ButtonSize::Medium, false) => (28.0, 12.0, 6.0, 13.0),
        (ButtonSize::Large, false) => (34.0, 16.0, 6.0, 14.0),
        (ButtonSize::Small, true) => (36.0, 14.0, 6.0, 15.0),
        (ButtonSize::Medium, true) => (44.0, 18.0, 8.0, 16.0),
        (ButtonSize::Large, true) => (50.0, 22.0, 8.0, 17.0),
    };
    Metrics {
        height,
        pad_x,
        gap,
        label,
    }
}

pub fn touch_slop(visual: f32, narrow: bool) -> EdgeInsets {
    if is_desktop() || visual >= TOUCH_TARGET {
        return EdgeInsets::default();
    }
    let reach = px((TOUCH_TARGET - visual) / 2.0);
    let sides = if narrow { reach } else { px(0.0) };
    EdgeInsets {
        top: reach,
        right: sides,
        bottom: reach,
        left: sides,
    }
}

pub const TOUCH_TARGET: f32 = 44.0;

fn corner() -> impl IntoReactive<Length> + use<> {
    move || {
        if is_desktop() {
            px(6.0).into()
        } else {
            crate::ui::tokens::radius_pill()
        }
    }
}

pub fn focus_ring(s: StyleRefinement) -> StyleRefinement {
    s.outline(px(2.0))
        .outline_offset(px(2.0))
        .outline_color(crate::ui::tokens::focus_ring)
}

pub fn feedback<S: Styled>(el: S) -> S {
    el.transition().duration(motion::FAST).ease_out()
}

pub fn press_shrink(s: StyleRefinement) -> StyleRefinement {
    if reduce_motion() {
        s
    } else {
        motion::pressed(s)
    }
}

pub fn press_shrink_icon(s: StyleRefinement) -> StyleRefinement {
    if reduce_motion() {
        s
    } else {
        motion::pressed_icon(s)
    }
}

pub fn button(
    label: impl IntoReactive<SharedString>,
    on_press: impl Fn() + 'static,
) -> ButtonElement {
    button_with(
        label,
        ButtonVariant::Primary,
        ButtonSize::Medium,
        false,
        None,
        on_press,
    )
}

pub fn button_with(
    label: impl IntoReactive<SharedString>,
    variant: ButtonVariant,
    size: ButtonSize,
    disabled: impl IntoReactive<bool>,
    name: Option<&'static str>,
    on_press: impl Fn() + 'static,
) -> ButtonElement {
    styled_button(label, variant, size, disabled, name, None, on_press)
}

fn chosen_ink(chosen: Reactive<bool>) -> impl Fn() -> AdaptiveColor + 'static {
    move || {
        if chosen.get() {
            theme().primary_foreground
        } else {
            theme().foreground
        }
    }
}

fn styled_button(
    label: impl IntoReactive<SharedString>,
    variant: ButtonVariant,
    size: ButtonSize,
    disabled: impl IntoReactive<bool>,
    name: Option<&'static str>,
    chosen: Option<Reactive<bool>>,
    on_press: impl Fn() + 'static,
) -> ButtonElement {
    let touch = !is_desktop();
    let m = metrics(size, touch);
    let disabled = disabled.into_reactive();
    let base = move || {
        let named = base_button().on_press(on_press).disabled(disabled);
        let named = match name {
            Some(name) => named.accessibility_label(name),
            None => named,
        };
        named
            .hit_slop(touch_slop(m.height, false))
            .min_h(px(m.height))
            .px(px(m.pad_x))
            .gap(px(m.gap))
            .flex_row()
            .items_center()
            .justify_center()
            .rounded(corner())
            .active(|s| press_shrink(s.opacity(0.88)))
            .focus_visible(focus_ring)
            .disabled_style(|s| s.opacity(0.45))
    };
    let base = move || feedback(base());
    let chosen = chosen.unwrap_or(Reactive::Static(false));
    let outline_ink = chosen_ink(chosen.clone());
    let (hover_chosen, press_chosen) = (chosen.clone(), chosen);
    let outline_hover = move || -> AdaptiveColor {
        if hover_chosen.get() {
            tokens::primary_hover()
        } else {
            tokens::hover_tint()
        }
    };
    let outline_press = move || -> AdaptiveColor {
        if press_chosen.get() {
            tokens::primary_hover()
        } else {
            tokens::press_tint()
        }
    };
    match variant {
        ButtonVariant::Primary => base()
            .bg(move || theme().primary)
            .hover(|s| s.bg(tokens::primary_hover))
            .child(label_text(label, || theme().primary_foreground, size)),
        ButtonVariant::Secondary => base()
            .border_1()
            .border_color(move || theme().border)
            .bg(tokens::surface)
            .hover(|s| {
                s.bg(tokens::surface_hover)
                    .border_color(tokens::border_strong)
            })
            .active(|s| s.bg(tokens::press_tint))
            .child(label_text(label, || theme().foreground, size)),
        ButtonVariant::Outline => base()
            .border_1()
            .border_color(tokens::border_strong)
            .bg(tokens::tint_rest)
            .hover(move |s| s.bg(outline_hover))
            .active(move |s| s.bg(outline_press))
            .child(label_text(label, outline_ink, size)),
        ButtonVariant::Ghost => base()
            .bg(tokens::tint_rest)
            .hover(|s| s.bg(tokens::hover_tint))
            .active(|s| s.bg(tokens::press_tint))
            .child(label_text(label, outline_ink, size)),
        ButtonVariant::Danger => base()
            .bg(move || theme().destructive)
            .hover(|s| s.bg(move || theme().destructive.opacity(0.88)))
            .child(label_text(
                label,
                crate::ui::tokens::destructive_foreground,
                size,
            )),
    }
}

pub fn loading_button(
    label: &'static str,
    busy_label: &'static str,
    variant: ButtonVariant,
    size: ButtonSize,
    busy: impl Fn() -> bool + Copy + 'static,
    on_press: impl Fn() + 'static,
) -> ButtonElement {
    button_with(
        move || if busy() { busy_label } else { label },
        variant,
        size,
        busy,
        Some(label),
        on_press,
    )
}

pub fn choice_button(
    label: impl IntoReactive<SharedString>,
    name: &'static str,
    selected: impl IntoReactive<bool>,
    disabled: impl IntoReactive<bool>,
    on_press: impl Fn() + 'static,
) -> ButtonElement {
    let selected = selected.into_reactive();
    styled_button(
        label,
        ButtonVariant::Outline,
        ButtonSize::Small,
        disabled,
        Some(name),
        Some(selected.clone()),
        on_press,
    )
    .selected(selected)
    .selected_style(|s| {
        s.bg(move || theme().primary)
            .border_color(move || theme().primary)
    })
}

#[derive(Clone, Copy, PartialEq, Default)]
pub enum IconButtonVariant {
    #[default]
    Ghost,
    Secondary,
    Primary,
}

#[derive(Clone, Copy, PartialEq, Default)]
pub enum IconButtonSize {
    Small,
    #[default]
    Medium,
    Large,
}

fn icon_metrics(size: IconButtonSize) -> (f32, f32) {
    match (size, is_desktop()) {
        (IconButtonSize::Small, true) => (24.0, 14.0),
        (IconButtonSize::Medium, true) => (28.0, 16.0),
        (IconButtonSize::Large, true) => (32.0, 18.0),
        (IconButtonSize::Small, false) => (36.0, 18.0),
        (IconButtonSize::Medium, false) => (44.0, 20.0),
        (IconButtonSize::Large, false) => (48.0, 24.0),
    }
}

pub fn icon_button_with(
    svg_markup: &'static str,
    name: &'static str,
    variant: IconButtonVariant,
    size: IconButtonSize,
    on_press: impl Fn() + 'static,
) -> ButtonElement {
    let (side, glyph) = icon_metrics(size);
    let frame = base_button()
        .on_press(on_press)
        .accessibility_label(name)
        .hit_slop(touch_slop(side, true))
        .size(px(side))
        .flex_row()
        .items_center()
        .justify_center()
        .rounded_full()
        .group()
        .active(press_shrink_icon)
        .focus_visible(focus_ring)
        .disabled_style(|s| s.opacity(0.45));
    let frame = feedback(frame);
    let (frame, ink): (ButtonElement, fn() -> AdaptiveColor) = match variant {
        IconButtonVariant::Ghost => (
            frame
                .bg(tokens::tint_rest)
                .hover(|s| s.bg(tokens::hover_tint))
                .active(|s| s.bg(tokens::press_tint)),
            tokens::foreground_secondary,
        ),
        IconButtonVariant::Secondary => (
            frame
                .border_1()
                .border_color(move || theme().border)
                .bg(tokens::surface)
                .hover(|s| {
                    s.bg(tokens::surface_hover)
                        .border_color(tokens::border_strong)
                })
                .active(|s| s.bg(tokens::press_tint)),
            foreground,
        ),
        IconButtonVariant::Primary => (
            frame
                .bg(move || theme().primary)
                .hover(|s| s.bg(tokens::primary_hover))
                .active(|s| s.opacity(0.88)),
            primary_foreground,
        ),
    };
    let glyph_view = svg(ImageSrc::svg_markup(svg_markup))
        .size(px(glyph))
        .text_color(ink)
        .transition_colors()
        .duration(motion::FAST)
        .ease_out();
    let glyph_view = match variant {
        IconButtonVariant::Ghost => glyph_view.group_hover(|s| s.text_color(foreground)),
        _ => glyph_view,
    };
    frame.child(glyph_view)
}

fn foreground() -> AdaptiveColor {
    theme().foreground
}

fn primary_foreground() -> AdaptiveColor {
    theme().primary_foreground
}

pub fn icon_button(
    glyph: &'static str,
    name: &'static str,
    on_press: impl Fn() + 'static,
) -> ButtonElement {
    icon_frame(name, on_press).child(
        text(glyph)
            .text_base()
            .text_color(move || theme().foreground),
    )
}

pub fn icon_svg_button(
    svg_markup: &'static str,
    name: &'static str,
    on_press: impl Fn() + 'static,
) -> ButtonElement {
    icon_button_with(
        svg_markup,
        name,
        IconButtonVariant::Ghost,
        IconButtonSize::Medium,
        on_press,
    )
}

fn icon_frame(name: &'static str, on_press: impl Fn() + 'static) -> ButtonElement {
    let side = move || {
        if is_desktop() { px(28.0) } else { px(44.0) }
    };
    feedback(
        base_button()
            .on_press(on_press)
            .accessibility_label(name)
            .min_h(side)
            .min_w(side)
            .flex_row()
            .items_center()
            .justify_center()
            .rounded_full()
            .bg(tokens::tint_rest)
            .hover(|s| s.bg(tokens::hover_tint))
            .active(|s| press_shrink_icon(s.bg(tokens::press_tint)))
            .focus_visible(focus_ring)
            .disabled_style(|s| s.opacity(0.45)),
    )
}

fn label_text(
    label: impl IntoReactive<SharedString>,
    color: impl Fn() -> AdaptiveColor + 'static,
    size: ButtonSize,
) -> impl IntoElement {
    text(label.into_reactive())
        .text_color(color)
        .font_weight(FontWeight::MEDIUM)
        .letter_spacing(px(-0.1))
        .number_of_lines(1)
        .text_size(px(metrics(size, !is_desktop()).label))
}
