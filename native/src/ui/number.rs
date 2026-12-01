//! Numbered and coded entry: the number input with its steppers, and the
//! one-time code with its cells and caret.

use nsh_base::{number_input, otp_input, theme};
use nsh_core::prelude::*;

/// A number field with increment and decrement buttons beside it; the
/// value is `None` while empty.
pub fn number_field(
    name: &'static str,
    value: Signal<Option<f64>>,
    placeholder: impl Into<String>,
) -> impl IntoElement {
    let placeholder = SharedString::from(placeholder.into());
    let touch = !is_desktop();
    // The text field's frame (`field::frame`): 46 points on touch with
    // 16-point text, 28 on the desktops; the steppers sit inside its end.
    let (height, text_size) = if touch { (46.0, 16.0) } else { (28.0, 14.0) };
    let stepper = if touch {
        STEPPER_TOUCH
    } else {
        STEPPER_DESKTOP
    };
    number_input()
        .accessibility_label(name)
        .value(move || value.get())
        .on_change(move |next: &Option<f64>| value.set(*next))
        .placeholder(move || placeholder.clone())
        .min(0.0)
        .max(1_000_000.0)
        .step(1.0)
        .flex_row()
        .items_center()
        .min_h(px(height))
        .pe_1()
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
        // The text field's focus ring, around the field and its steppers.
        .focus_within(crate::ui::button::focus_ring)
        .transition()
        .duration(crate::ui::motion::FAST)
        .ease_out()
        .input_style(move |s| {
            s.flex_1()
                .px(px(if touch { 14.0 } else { 8.0 }))
                .text_size(px(text_size))
                .text_color(move || theme().foreground)
        })
        .controls_style(|s| s.flex_row().items_center().gap_1())
        .decrement_button_class(stepper)
        .decrement_button(text("−").text_base().text_color(move || theme().foreground))
        .increment_button_class(stepper)
        .increment_button(text("+").text_base().text_color(move || theme().foreground))
}

/// A stepper inside the number field: a 36-point disc on touch (the
/// field's 46-point frame is its row), a 22-point square on the desktops.
const STEPPER_TOUCH: &str = "size-9 items-center justify-center rounded-full text-foreground \
     transition duration-150 ease-out hover:bg-accent active:bg-accent \
     active:scale-[0.92] disabled:opacity-45";
const STEPPER_DESKTOP: &str = "size-[22px] items-center justify-center rounded-md text-foreground \
     transition duration-150 ease-out hover:bg-accent active:bg-accent \
     active:scale-[0.92] disabled:opacity-45";

/// The one-time code: `length` cells grouped by `groups`, its caret
/// styled; the code is reported as text.
pub fn otp_field(
    name: &'static str,
    value: Signal<SharedString>,
    length: u32,
    groups: u32,
) -> impl IntoElement {
    otp_input()
        .accessibility_label(name)
        .length(length)
        .groups(groups)
        .value(move || Some(value.get()))
        .on_change(move |next: &SharedString| value.set(next.clone()))
        .group_class("flex-row gap-2")
        .cell_class(
            "size-10 items-center justify-center rounded-md border border-input bg-background \
             text-base text-foreground text-center focus:border-ring focus:outline-2 \
             focus:outline-ring disabled:opacity-50",
        )
        .caret_class("w-0.5 h-5 rounded-full bg-foreground")
}
