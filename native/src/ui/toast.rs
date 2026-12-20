use std::time::Duration;

use nsh_base::{
    Anchor, ToastManager, ToastMotion, ToastOptions, ToastStackState, theme, toast, toast_stack,
};
use nsh_core::{prelude::*, time::now};

fn queue() -> Signal<Vec<SharedString>> {
    global::<Vec<SharedString>>()
}

pub fn notify(message: impl Into<SharedString>) {
    queue().update(|q| q.push(message.into()));
}

#[derive(Clone, PartialEq, Props)]
pub struct ToastHostProps {}

#[component]
pub fn ToastHost(_props: ToastHostProps) -> impl IntoElement {
    let manager = stored(ToastManager::<u64, SharedString>::new(ToastMotion::sonner()));
    let shown = signal(Vec::new());
    let state = ToastStackState::new();
    let next_id = global::<u64>();
    let sync = move || {
        shown.set(manager.with(|m| {
            m.visible(3)
                .map(|(id, message, status)| (*id, message.clone(), status))
                .collect::<Vec<_>>()
        }))
    };
    set_interval(Duration::from_millis(50), move || {
        let drained = queue().with(Vec::clone);
        if !drained.is_empty() {
            queue().set(Vec::new());
            for message in drained {
                next_id.update(|n| *n += 1);
                let id = next_id.get_untracked();
                manager.with(|m| {
                    m.push(
                        id,
                        message,
                        ToastOptions::timeout(Some(Duration::from_secs(5))),
                        now(),
                    )
                });
            }
            sync();
        }
        if manager.with(|m| m.advance(now(), state.is_expanded()).changed) {
            sync();
        }
    });
    let stack = toast_stack()
        .placement(Anchor::BottomCenter)
        .state(state)
        .child(each(
            shown,
            |(id, _, _)| *id,
            move |item, _| {
                let reduce = reduce_motion();
                toast()
                    .transition_status(move || item.get().2)
                    .accessibility_label(move || Some(item.get().1.clone()))
                    .on_dismiss_request(move || {
                        manager.with(|m| m.dismiss(&item.get().0, now()));
                    })
                    .flex_row()
                    .items_center()
                    .min_h(px(crate::ui::button::TOUCH_TARGET))
                    .rounded(crate::ui::tokens::radius_xl)
                    .px_4()
                    .py_3()
                    .bg(move || theme().card)
                    .border_1()
                    .border_color(move || theme().border)
                    .shadow_lg()
                    .transition_all()
                    .duration(crate::ui::motion::SLOW)
                    .swiping_class("transition-none")
                    .starting_class(if reduce {
                        "opacity-0"
                    } else {
                        "opacity-0 translate-y-4"
                    })
                    .ending_class(if reduce {
                        "opacity-0"
                    } else {
                        "opacity-0 scale-95"
                    })
                    .child(
                        text(move || item.get().1.clone())
                            .flex_1()
                            .text_size(px(crate::ui::text::body_size()))
                            .font_weight(FontWeight::MEDIUM)
                            .number_of_lines(3)
                            .text_color(move || theme().card_foreground),
                    )
            },
        ));
    if is_desktop() {
        return stack.w(px(340.0)).into_element();
    }
    view()
        .absolute()
        .left_0()
        .right_0()
        .bottom(move || px(crate::features::audio::overlay_floor()))
        .items_center()
        .px_4()
        .pb_safe_area_plus(px(12.0))
        .pointer_events(nsh_core::PointerEvents::BoxNone)
        .child(view().w_full().max_w(px(340.0)).child(stack.w_full()))
        .into_element()
}
