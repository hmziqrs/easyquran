//! The app's link, for external resources only: a URL, a web page, an
//! email address. In-app navigation is a button or a row, never a link.

use nsh_base::{link, theme};
use nsh_core::prelude::*;

/// An underlined, pointing-hand link to `href`, opened by the platform.
pub fn link_out(
    href: impl Into<SharedString>,
    label: impl IntoReactive<SharedString>,
) -> impl IntoElement {
    link()
        .href(href.into())
        .underline()
        .cursor_pointer()
        .text_color(move || theme().primary)
        .hover(|s| s.opacity(0.75))
        .active(|s| s.opacity(0.55))
        .transition_opacity()
        .duration(crate::ui::motion::FAST)
        .ease_out()
        .focus_visible(crate::ui::button::focus_ring)
        .child(text(label).text_sm().text_color(move || theme().primary))
}
