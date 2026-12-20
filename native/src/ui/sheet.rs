use nsh_base::{SheetEvent, sheet, theme};
use nsh_core::prelude::*;

pub fn sheet_of(
    open: Signal<bool>,
    side: Placement,
    content: impl Fn() -> nsh_core::element::AnyElement + 'static,
) -> impl IntoElement {
    if side == Placement::Bottom && !is_desktop() && os() == nsh_core::platform::Os::Ios {
        return native_sheet(open, content).into_element();
    }
    let side = if is_desktop() { Placement::Right } else { side };
    let edge = side == Placement::Left || side == Placement::Right;
    let bottom = side == Placement::Bottom;
    sheet()
        .open(move || Some(open.get()))
        .close_on_swipe(bottom)
        .on_open_change(move |e: &SheetEvent| {
            if let SheetEvent::OpenChange(next, _) = e {
                open.set(*next);
            }
        })
        .side(side)
        .popup_style(move |s| {
            let mut s = if edge {
                s.w(px(320.0)).max_w(px(320.0)).h_full()
            } else {
                s.w_full().max_h(Percentage(0.85))
            };
            s = s
                .bg(move || theme().popover)
                .text_color(move || theme().popover_foreground)
                .shadow_lg();
            if is_desktop() {
                return s
                    .mt(px(crate::shell::chrome::TITLE_BAR + 8.0))
                    .mb(px(8.0))
                    .mx(px(8.0))
                    .rounded(crate::ui::tokens::radius_xl())
                    .border_1()
                    .border_color(move || theme().border)
                    .overflow_hidden();
            }
            if side == Placement::Right {
                s = s.rounded_l(crate::ui::tokens::radius_xl());
            }
            if side == Placement::Left {
                s = s.rounded_r(crate::ui::tokens::radius_xl());
            }
            if side == Placement::Top {
                s = s.rounded_b(crate::ui::tokens::radius_xl());
            }
            if side == Placement::Bottom {
                s = s.rounded_t(crate::ui::tokens::radius_xl());
            }
            s
        })
        .backdrop_style(|s| s.bg(crate::ui::tokens::backdrop()))
        .child(
            view()
                .when(edge, |v| v.size_full())
                .when(!edge, |v| v.w_full())
                .flex_col()
                .gap_3()
                .px_4()
                .when(bottom, |v| v.pt_2())
                .when(!bottom, |v| v.pt_4())
                .pb_safe_area_plus(px(16.0))
                .when(bottom, |v| v.child(drag_handle()))
                .child(content()),
        )
        .into_element()
}

fn drag_handle() -> impl IntoElement {
    view()
        .self_center()
        .w(px(32.0))
        .h(px(4.0))
        .mb_1()
        .rounded(crate::ui::tokens::radius_pill)
        .bg(crate::ui::tokens::border_strong)
}

fn native_sheet(
    open: Signal<bool>,
    content: impl Fn() -> nsh_core::element::AnyElement + 'static,
) -> impl IntoElement {
    when(open, move || {
        nsh_base::dialog()
            .presentation(ModalPresentation::PageSheet)
            .detents(vec![SheetDetent::Medium, SheetDetent::Large])
            .grabber(true)
            .on_cancel(move || open.set(false))
            .flex_1()
            .bg(move || theme().background)
            .text_color(move || theme().foreground)
            .child(
                view()
                    .flex_1()
                    .flex_col()
                    .gap_3()
                    .px_4()
                    .pt_6()
                    .pb_safe_area_plus(px(16.0))
                    .child(content()),
            )
    })
}
