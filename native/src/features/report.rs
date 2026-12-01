//! Report content flow (PARITY I11). Contract:
//! `pub fn page() -> impl IntoElement`.

use nsh_core::prelude::*;

pub fn page() -> impl IntoElement {
    super::placeholder(
        crate::stores::locale::t(eq_core::i18n::keys::REPORT_HEADING),
        None,
    )
}
