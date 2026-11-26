//! No push service: the desktops, the web, Mac Catalyst, and iOS and Android
//! builds without the `fcm` feature. [`configured`] is false, so nothing else
//! here runs.

use super::DeleteGuard;

pub(super) fn configured() -> bool {
    false
}

pub(super) async fn request_token(_: super::Permit) -> Option<String> {
    None
}

pub(super) fn delete_token(_: DeleteGuard, _: bool) {}
