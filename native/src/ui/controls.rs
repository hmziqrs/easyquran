//! Selection controls and value controls: switch, checkbox, radio group,
//! slider, progress. Every part is styled here, or it draws nothing.

use nsh_base::{
    SliderValue, checkbox, progress as base_progress, radio, radio_group, slider as base_slider,
    switch, theme,
};
use nsh_core::element::StyleRefinement;
use nsh_core::prelude::*;

use crate::ui::motion;

/// A labelled selection row's height: the 44-point touch target on touch
/// screens (the row is the target), 24 on the desktops.
fn row_height() -> f32 {
    if is_desktop() { 24.0 } else { 44.0 }
}

/// A checkbox's box: an 18-point square whose edge strengthens under the
/// pointer and which fills with the primary, eased, when checked.
fn box_indicator(s: StyleRefinement) -> StyleRefinement {
    s.size(px(18.0))
        .items_center()
        .justify_center()
        .rounded_sm()
        .border_2()
        .border_color(move || theme().input)
        .transition()
        .duration(motion::FAST)
        .ease_out()
        .group_hover(|s| s.border_color(crate::ui::tokens::border_strong))
        .group_active(|s| s.scale(0.92))
        .checked(|s| {
            s.bg(move || theme().primary)
                .border_color(move || theme().primary)
        })
}

/// A check mark that fades and grows in while `on` holds, and back out:
/// the box's fill and its mark land together.
fn tick(mark: Text, on: impl Fn() -> bool + 'static) -> Text {
    mark.opacity(0.0)
        .scale(0.5)
        .transition()
        .duration(motion::BASE)
        .ease_out()
        .style_when(on, |s| s.opacity(1.0).scale(1.0))
}

/// A switch alone, drawn as Material 3's (Android phones, where the row
/// carries the label): a 52×32 outlined track whose thumb grows from 16
/// to 24 points as it turns on. `name` is what screen readers hear; the
/// flip goes to `on_change`.
pub fn material_switch(
    name: &'static str,
    on: impl Fn() -> bool + 'static,
    on_change: impl Fn(bool) + 'static,
) -> nsh_base::SwitchElement {
    switch()
        .checked(on)
        .accessibility_label(SharedString::from(name))
        .on_change(move |next: &bool| on_change(*next))
        .flex_shrink_0()
        .hit_slop(EdgeInsets::all(px(6.0)))
        .focus_visible(crate::ui::button::focus_ring)
        .disabled_style(|s| s.opacity(0.38))
        .group()
        .track_style(|s| {
            s.w(px(52.0))
                .h(px(32.0))
                .flex_row()
                .items_center()
                .pl(px(6.0))
                .rounded_full()
                .border_2()
                .border_color(crate::ui::tokens::border_strong)
                .bg(move || theme().muted)
                .transition_colors()
                .duration(motion::BASE)
                .ease_out()
                .checked(|s| {
                    s.bg(move || theme().primary)
                        .border_color(move || theme().primary)
                })
        })
        // One 24-point thumb, scaled to 16 while off: the grow and the
        // slide are one transform, so both ease (a size change would jump).
        // The content box starts 8 points in (2 border + 6 padding): off the
        // thumb centres at 16 (8 + 12 - 4), on at 36 (8 + 12 + 16), as the
        // old 16-to-24 size swap with its 16-point slide did.
        .thumb_style(|s| {
            s.size(px(24.0))
                .rounded_full()
                .bg(move || theme().muted_foreground)
                .translate_x(px(-4.0))
                .scale(16.0 / 24.0)
                .transition()
                .duration(motion::BASE)
                .ease_out()
                // Material's pressed thumb grows toward the touch.
                .group_active(|s| s.scale(28.0 / 24.0))
                .checked(|s| {
                    s.translate_x(px(16.0))
                        .scale(1.0)
                        .bg(move || theme().primary_foreground)
                })
        })
}

/// Material 3 segmented buttons (Android phones): one outlined pill split
/// into equal segments, the chosen one filled with the soft accent and
/// marked with a check. `spoken` names the group; `selected` is read
/// tracked; `on_select` gets the pressed index.
pub fn material_segmented(
    items: Vec<(SharedString, &'static str)>,
    spoken: &'static str,
    selected: impl Fn() -> usize + Copy + 'static,
    on_select: impl Fn(usize) + Copy + 'static,
) -> AnyElement {
    let mut row = view()
        .flex_row()
        .items_stretch()
        .self_start()
        .min_h(px(44.0))
        .overflow_hidden()
        .rounded_full()
        .border_1()
        .border_color(crate::ui::tokens::border_strong)
        .label(spoken);
    for (at, (item, name)) in items.into_iter().enumerate() {
        if at > 0 {
            row = row.child(view().w(px(1.0)).bg(crate::ui::tokens::border_strong));
        }
        let chosen = move || selected() == at;
        row = row.child(
            nsh_base::button()
                .on_press(move || on_select(at))
                .accessibility_label(name)
                .selected(chosen)
                .flex_1()
                .flex_row()
                .items_center()
                .justify_center()
                .gap_1p5()
                .px_4()
                .bg(crate::ui::tokens::tint_rest)
                // Hover and press outrank `selected:`: the chosen segment
                // keeps its soft accent under them.
                .hover(move |s| {
                    s.bg(move || {
                        if chosen() {
                            crate::ui::tokens::primary_soft()
                        } else {
                            crate::ui::tokens::hover_tint()
                        }
                    })
                })
                .active(move |s| {
                    s.bg(move || {
                        if chosen() {
                            crate::ui::tokens::primary_soft()
                        } else {
                            crate::ui::tokens::press_tint()
                        }
                    })
                })
                .focus_visible(crate::ui::button::focus_ring)
                .selected_style(|s| s.bg(crate::ui::tokens::primary_soft))
                .transition_colors()
                .duration(motion::FAST)
                .ease_out()
                .child(when(chosen, || {
                    text("✓")
                        .text_sm()
                        .text_color(move || theme().foreground)
                        .into_element()
                }))
                .child(
                    text(item)
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .number_of_lines(1)
                        .text_color(move || theme().foreground),
                ),
        );
    }
    row.into_element()
}

/// A labelled switch row: the track and thumb are the app's to draw; the
/// flip writes `checked`.
pub fn switch_row(label: impl Into<SharedString>, checked: Signal<bool>) -> impl IntoElement {
    let label: SharedString = label.into();
    switch_row_with(label.clone(), checked, move |next| checked.set(next), label)
}

/// The switch row with the change taken by `on_change` (an effect, a
/// form field, an optimistic write) and `name` for screen readers.
pub fn switch_row_with(
    label: impl IntoReactive<SharedString>,
    checked: impl IntoReactive<bool>,
    on_change: impl Fn(bool) + 'static,
    name: impl Into<SharedString>,
) -> impl IntoElement {
    switch()
        .checked(checked.into_reactive())
        .accessibility_label(name.into())
        .on_change(move |next: &bool| on_change(*next))
        .flex_row()
        .items_center()
        .min_h(px(row_height()))
        .gap_3()
        .rounded_sm()
        .focus_visible(crate::ui::button::focus_ring)
        .disabled_style(|s| s.opacity(0.5))
        .group()
        .track_style(|s| {
            s.w(px(44.0))
                .h(px(26.0))
                .p(px(3.0))
                .rounded_full()
                // `muted` and `input` vanish on a white card; the off track
                // needs a real edge against both surfaces.
                .bg(move || theme().muted_foreground.opacity(0.3))
                .transition_colors()
                .duration(motion::BASE)
                .ease_out()
                // The pointer over the row deepens the off track a step.
                .group_hover(|s| s.bg(move || theme().muted_foreground.opacity(0.42)))
                .checked(|s| s.bg(move || theme().primary))
        })
        // The thumb slides over the track's own color change, and gives a
        // little under the finger while pressed.
        .thumb_style(|s| {
            s.size(px(20.0))
                .rounded_full()
                .bg(move || theme().background)
                .shadow_sm()
                .transition()
                .duration(motion::BASE)
                .ease_out()
                .group_active(|s| s.scale(0.92))
                .checked(|s| s.translate_x(px(18.0)))
        })
        .child(
            text(label.into_reactive())
                .text_size(px(crate::ui::text::body_size()))
                .text_color(move || theme().foreground),
        )
}

/// A labelled checkbox row with its indicator; the label is what screen
/// readers hear, not the mark next to it.
pub fn checkbox_row(label: impl Into<SharedString>, checked: Signal<bool>) -> impl IntoElement {
    let label: SharedString = label.into();
    checkbox()
        .checked(checked)
        .accessibility_label(label.clone())
        .on_change(move |next: &bool| checked.set(*next))
        .flex_row()
        .items_center()
        .min_h(px(row_height()))
        .gap_2()
        .rounded_sm()
        .focus_visible(crate::ui::button::focus_ring)
        .disabled_style(|s| s.opacity(0.5))
        .group()
        .indicator_style(box_indicator)
        // The mark shows only when checked: the indicator is drawn in both
        // states, so an unchecked box showed a white tick on the dark page.
        // It fades and grows in as the box fills, and out as it empties.
        .indicator(tick(
            text("✓")
                .text_xs()
                .text_color(move || theme().primary_foreground),
            move || checked.get(),
        ))
        .child(
            text(label.into_reactive())
                .text_size(px(crate::ui::text::body_size()))
                .text_color(move || theme().foreground),
        )
}

/// A checkbox with no visible label (a list row's selection box): `label`
/// is what assistive technology says.
pub fn checkbox_mark(label: impl Into<SharedString>, checked: Signal<bool>) -> impl IntoElement {
    let label: SharedString = label.into();
    checkbox()
        .checked(checked)
        .accessibility_label(label)
        .on_change(move |next: &bool| checked.set(*next))
        .p_1()
        .hit_slop(crate::ui::button::touch_slop(26.0, true))
        .rounded_sm()
        .focus_visible(crate::ui::button::focus_ring)
        .disabled_style(|s| s.opacity(0.5))
        .group()
        .indicator_style(box_indicator)
        .indicator(tick(
            text("✓")
                .text_xs()
                .text_color(move || theme().primary_foreground),
            move || checked.get(),
        ))
}

/// A controlled checkbox for a recycled list row: the value is read from
/// the page's data (`checked`), a press reports the next one to
/// `on_change`, and the label follows the row. No signal of its own, so a
/// cell reused for another row shows that row's value. `labelled` draws
/// the label beside the box (desktop rows); otherwise the box stands alone
/// and the label is only what screen readers hear.
pub fn checkbox_bound(
    label: impl Fn() -> SharedString + Copy + 'static,
    checked: impl Fn() -> bool + Copy + 'static,
    on_change: impl Fn(bool) + 'static,
    labelled: bool,
) -> AnyElement {
    let base = checkbox()
        .checked(checked)
        .accessibility_label(move || Some(label()))
        .on_change(move |next: &bool| on_change(*next))
        .rounded_sm()
        .focus_visible(crate::ui::button::focus_ring)
        .disabled_style(|s| s.opacity(0.5))
        .group()
        .indicator_style(box_indicator)
        .indicator(tick(
            text("✓")
                .text_xs()
                .text_color(move || theme().primary_foreground),
            checked,
        ));
    if !labelled {
        return base
            .p_1()
            .hit_slop(crate::ui::button::touch_slop(26.0, true))
            .into_element();
    }
    base.flex_row()
        .items_center()
        .min_h(px(row_height()))
        .gap_2()
        .child(
            text(label)
                .text_size(px(crate::ui::text::body_size()))
                .text_color(move || theme().foreground),
        )
        .into_element()
}

/// A checkbox's three states for a "select all" over a partial selection.
pub fn checkbox_tri_state(
    label: impl Into<SharedString>,
    selected: Signal<usize>,
    total: usize,
) -> impl IntoElement {
    let label: SharedString = label.into();
    checkbox()
        .checked(move || selected.get() == total)
        .indeterminate(move || selected.get() > 0 && selected.get() < total)
        .accessibility_label(label.clone())
        .on_change(move |all: &bool| selected.set(if *all { total } else { 0 }))
        .flex_row()
        .items_center()
        .min_h(px(row_height()))
        .gap_2()
        .rounded_sm()
        .focus_visible(crate::ui::button::focus_ring)
        .disabled_style(|s| s.opacity(0.5))
        .group()
        .indicator_style(|s| {
            box_indicator(s).indeterminate(|s| {
                s.bg(move || theme().primary)
                    .border_color(move || theme().primary)
            })
        })
        .indicator(tick(
            text(move || {
                if selected.get() == total {
                    "✓".to_owned()
                } else if selected.get() > 0 {
                    "–".to_owned()
                } else {
                    String::new()
                }
            })
            .text_xs()
            .text_color(move || theme().primary_foreground),
            move || selected.get() > 0,
        ))
        .child(
            text(label.into_reactive())
                .text_size(px(crate::ui::text::body_size()))
                .text_color(move || theme().foreground),
        )
}

/// A radio's mark: a ring whose edge strengthens under the pointer and
/// turns primary when chosen, its dot growing in from the centre.
fn radio_mark(on: impl Fn() -> bool + Copy + 'static) -> View {
    view()
        .size(px(18.0))
        .rounded_full()
        .border_2()
        .border_color(move || theme().input)
        .transition()
        .duration(motion::FAST)
        .ease_out()
        // `group-hover` outranks the unvarianted `style_when` below, so the
        // hover keeps a chosen ring primary.
        .group_hover(move |s| {
            s.border_color(move || {
                if on() {
                    theme().primary
                } else {
                    crate::ui::tokens::border_strong()
                }
            })
        })
        .group_active(|s| s.scale(0.92))
        .items_center()
        .justify_center()
        .style_when(on, |s| s.border_color(move || theme().primary))
        .child(
            view()
                .size(px(8.0))
                .rounded_full()
                .bg(move || theme().primary)
                .opacity(0.0)
                .scale(0.3)
                .transition()
                .duration(motion::BASE)
                .ease_out()
                .style_when(on, |s| s.opacity(1.0).scale(1.0)),
        )
}

/// A radio choice: pick one of a small, visible set of options.
pub fn radio_row(
    label: impl IntoReactive<SharedString>,
    checked: Signal<bool>,
) -> impl IntoElement {
    radio()
        .checked(checked)
        .on_change(move |next: &bool| checked.set(*next))
        .flex_row()
        .items_center()
        .min_h(px(row_height()))
        .gap_2()
        .rounded_sm()
        .focus_visible(crate::ui::button::focus_ring)
        .disabled_style(|s| s.opacity(0.5))
        .group()
        .child(radio_mark(move || checked.get()))
        .child(
            text(label.into_reactive())
                .text_size(px(crate::ui::text::body_size()))
                .text_color(move || theme().foreground),
        )
}

/// A labelled radio group over `options`; the value is the chosen label.
pub fn radio_group_control(
    options: &'static [&'static str],
    value: Signal<SharedString>,
) -> impl IntoElement {
    radio_group()
        .flex_col()
        .gap_2()
        .children(options.iter().map(|option| {
            let option = *option;
            radio()
                .checked(computed(move || value.get().as_ref() == option))
                .on_change(move |_: &bool| value.set(SharedString::from(option)))
                .flex_row()
                .items_center()
                .min_h(px(row_height()))
                .gap_2()
                .rounded_sm()
                .focus_visible(crate::ui::button::focus_ring)
                .disabled_style(|s| s.opacity(0.5))
                .group()
                .child(radio_mark(move || value.get().as_ref() == option))
                .child(
                    text(option)
                        .text_size(px(crate::ui::text::body_size()))
                        .text_color(move || theme().foreground),
                )
        }))
}

/// A slider with its track, range, filled indicator and thumb styled.
pub fn slider(value: Signal<f64>, min: f64, max: f64) -> impl IntoElement {
    base_slider()
        .value(move || Some(SliderValue::Single(value.get())))
        .on_change(move |next: &SliderValue| value.set(next.start()))
        .min(min)
        .max(max)
        .step(1.0)
        .accessibility_label("Value")
        .rounded_full()
        .focus_visible(crate::ui::button::focus_ring)
        .track_style(|s| {
            s.h(px(6.0))
                .rounded_full()
                .bg(move || theme().muted)
                .overflow_hidden()
        })
        .indicator_style(|s| s.h_full().rounded_full().bg(move || theme().primary))
        .range_style(|s| s.h_full().bg(move || theme().primary.opacity(0.35)))
        .group()
        // The thumb lifts under the pointer and grows a step while dragged.
        .thumb_style(|s| {
            s.size(px(18.0))
                .rounded_full()
                .bg(move || theme().background)
                .border_2()
                .border_color(move || theme().primary)
                .shadow_sm()
                .transition()
                .duration(motion::FAST)
                .ease_out()
                .group_hover(|s| s.shadow_md())
                .group_active(|s| s.scale(1.15).shadow_md())
        })
}

/// A determinate progress bar with its track and fill styled.
pub fn progress(value: impl IntoReactive<f32>) -> impl IntoElement {
    base_progress()
        .value(value)
        .accessibility_label("Progress")
        .track_style(|s| {
            s.w_full()
                .h(px(6.0))
                .rounded_full()
                .bg(move || theme().muted)
                .overflow_hidden()
        })
        // The fill eases to a new value instead of jumping.
        .indicator_style(|s| {
            s.h_full()
                .rounded_full()
                .bg(move || theme().primary)
                .transition_all()
                .duration(motion::SLOW)
                .ease_out()
        })
}

/// An indeterminate progress bar, for work whose extent is unknown.
pub fn progress_indeterminate() -> impl IntoElement {
    base_progress()
        .indeterminate(true)
        .accessibility_label("Working")
        .track_style(|s| {
            s.w_full()
                .h(px(6.0))
                .rounded_full()
                .bg(move || theme().muted)
                .overflow_hidden()
        })
        .indicator_style(|s| {
            s.h_full()
                .w(px(64.0))
                .rounded_full()
                .bg(move || theme().primary)
        })
}
