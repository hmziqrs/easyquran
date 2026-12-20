pub mod account;
pub mod appeal;
pub mod audio;
pub mod auth;
pub mod azkar;
pub mod bookmarks;
pub mod daily_ayah;
pub mod downloads;
pub mod error;
pub mod home;
pub mod index;
pub mod marketing;
pub mod newsletter;
pub mod reader;
pub mod reminders;
pub mod report;
pub mod search;
pub mod settings;
pub mod yours;

use nsh_core::{element::AnyElement, prelude::*};

use crate::ui::{
    layout::{page_body, page_insets},
    text::{muted, page_intro},
};

pub fn placeholder(
    title: impl IntoReactive<SharedString> + 'static,
    detail: Option<String>,
) -> AnyElement {
    scroll()
        .flex_1()
        .content_inset(page_insets(0.0))
        .child(
            page_body()
                .child(page_intro(
                    title,
                    crate::stores::locale::t(eq_core::i18n::keys::NATIVE_NOT_BUILT),
                ))
                .children(detail.map(|d| muted(d).into_element())),
        )
        .into_element()
}
