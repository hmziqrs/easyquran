//! The sheet: supplementary work on an edge panel, over a backdrop; on
//! phones the same structure is the bottom sheet.

use nsh_base::{SheetEvent, sheet, theme};
use nsh_core::prelude::*;

/// A panel sliding from `side`, shown while `open`; its dismissal (a
/// backdrop press, Escape, back, a swipe) writes `open` back.
pub fn sheet_of(
    open: Signal<bool>,
    side: Placement,
    content: impl Fn() -> nsh_core::element::AnyElement + 'static,
) -> impl IntoElement {
    // iPhone: a bottom sheet is UIKit's own sheet, with its grabber, its
    // half and full heights and its swipe to close, not a panel drawn here.
    if side == Placement::Bottom && !is_desktop() && os() == nsh_core::platform::Os::Ios {
        return native_sheet(open, content).into_element();
    }
    // Desktops: every sheet is the trailing inspector; a bottom sheet is a
    // phone's (on a window it hung half off the bottom edge).
    let side = if is_desktop() { Placement::Right } else { side };
    let edge = side == Placement::Left || side == Placement::Right;
    // A phone's bottom sheet (Android): Material's drag handle, and the
    // swipe down it promises. The base slides every panel in from its edge
    // as the backdrop fades, and back out; nothing to add for that.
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
            // A side panel is a column; a bottom or top sheet spans the
            // screen and keeps to its content, up to most of the height.
            let mut s = if edge {
                s.w(px(320.0)).max_w(px(320.0)).h_full()
            } else {
                s.w_full().max_h(Percentage(0.85))
            };
            s = s
                .bg(move || theme().popover)
                .text_color(move || theme().popover_foreground)
                .shadow_lg();
            // Desktops: an inspector floating inside the window, under the
            // toolbar and clear of its edges, every corner rounded, a
            // hairline edge; not a drawer over the title bar.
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
            // The corners open toward the screen edge the panel slides
            // from; the radius is a constant of the sheet family.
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

/// The short bar atop a bottom sheet that reads as "drag me": the
/// panel's own swipe moves it, the bar only shows where to hold.
fn drag_handle() -> impl IntoElement {
    view()
        .self_center()
        .w(px(32.0))
        .h(px(4.0))
        .mb_1()
        .rounded(crate::ui::tokens::radius_pill)
        .bg(crate::ui::tokens::border_strong)
}

/// The iPhone's sheet: a page sheet resting at half height, dragged to
/// full height by its grabber, closed by a swipe down.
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
