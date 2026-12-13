use super::DeleteGuard;

pub(super) fn configured() -> bool {
    false
}

pub(super) async fn request_token(_: super::Permit) -> Option<String> {
    None
}

pub(super) fn delete_token(_: DeleteGuard, _: bool) {}
