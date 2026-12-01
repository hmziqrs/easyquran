//! Modal dialogs: the app's dialog wrapper (a full native layer) and the
//! system alert for consequential confirmations.

use nsh_base::{alert_dialog, dialog, theme};
use nsh_core::prelude::*;

use crate::ui::popups::surface_entering;

/// A native modal over everything, shown while `open` is set: Escape, the
/// Android back, a backdrop press or a swipe call `on_cancel`.
pub fn dialog_of(
    open: Signal<bool>,
    on_cancel: impl Fn() + Clone + 'static,
    content: impl Fn() -> nsh_core::element::AnyElement + 'static,
) -> impl IntoElement {
    when(open, move || {
        dialog()
            .on_cancel(on_cancel.clone())
            .flex_1()
            .bg(move || theme().background)
            .text_color(move || theme().foreground)
            .child(view().flex_1().p_safe_area().child(content()))
    })
}

/// A modal that reads as a focused form: a page sheet that leaves the
/// presenting page visible.
pub fn dialog_sheet(
    open: Signal<bool>,
    on_cancel: impl Fn() + Clone + 'static,
    content: impl Fn() -> nsh_core::element::AnyElement + 'static,
) -> impl IntoElement {
    when(open, move || {
        // Desktops: a panel centered over the dimmed window, clear of the
        // title bar's controls, as a Mac sheet sits on its window. A page
        // sheet there filled the window edge to edge, its title under the
        // traffic lights.
        if is_desktop() {
            return dialog()
                // The scrim fades in place; the card grows into it.
                .animation(ModalAnimation::Fade)
                .on_cancel(on_cancel.clone())
                .flex_1()
                .items_center()
                .justify_center()
                .px_8()
                .pt(px(crate::shell::chrome::TITLE_BAR))
                .pb_8()
                .bg(crate::ui::tokens::backdrop())
                .child(
                    view()
                        .bind_motion(&motion().entering(surface_entering()))
                        .w_full()
                        .max_w(px(880.0))
                        .h_full()
                        .max_h(px(640.0))
                        .overflow_hidden()
                        .rounded(crate::ui::tokens::radius_xl)
                        .bg(move || theme().popover)
                        .border_1()
                        .border_color(move || theme().border)
                        .shadow_lg()
                        .text_color(move || theme().foreground)
                        .child(content()),
                )
                .into_element();
        }
        dialog()
            .presentation(ModalPresentation::PageSheet)
            .on_cancel(on_cancel.clone())
            .flex_1()
            .bg(move || theme().background)
            .text_color(move || theme().foreground)
            .child(view().flex_1().p_safe_area().child(content()))
            .into_element()
    })
}

/// A short, focused decision on a surface of the app's own (a card): the
/// dialog shows it while `open`, and `on_cancel` owns the dismissal.
pub fn dialog_card(
    open: Signal<bool>,
    title: SharedString,
    on_cancel: impl Fn() + Clone + 'static,
    body: impl Fn() -> nsh_core::element::AnyElement + 'static,
    actions: impl Fn() -> nsh_core::element::AnyElement + 'static,
) -> impl IntoElement {
    when(open, move || {
        dialog()
            // A card over a scrim: the scrim fades in place (a slide
            // moved the whole dimmed screen), the card grows into it.
            .animation(ModalAnimation::Fade)
            .on_cancel(on_cancel.clone())
            .flex_1()
            .items_center()
            .justify_center()
            .p_4()
            .bg(crate::ui::tokens::backdrop())
            .child(
                view()
                    .bind_motion(&motion().entering(surface_entering()))
                    .w_full()
                    .max_w(px(448.0))
                    .flex_col()
                    .gap_4()
                    .rounded(crate::ui::tokens::radius_xl)
                    .bg(move || theme().popover)
                    .border_1()
                    .border_color(move || theme().border)
                    .p_6()
                    .shadow_lg()
                    .child(
                        text(title.clone())
                            .text_size(px(crate::ui::text::heading_size()))
                            .font_weight(FontWeight::SEMIBOLD)
                            .role(nsh_core::element::AccessibilityRole::Header)
                            .text_color(move || theme().popover_foreground),
                    )
                    .child(body())
                    .child(actions()),
            )
    })
}

/// The system's confirmation for a consequential action. `on_answer`
/// gets whether the user chose the destructive action (id `confirm`).
pub fn confirm_destructive(
    title: &'static str,
    description: &'static str,
    confirm: &'static str,
    on_answer: impl Fn(bool) + 'static,
) {
    spawn(async move {
        let answer = alert_dialog()
            .title(title)
            .description(description)
            .cancel("cancel", "Cancel")
            .destructive("confirm", confirm)
            .show()
            .await;
        let confirmed = matches!(answer, Ok(result) if result.action.as_deref() == Some("confirm"));
        on_answer(confirmed);
    });
}
