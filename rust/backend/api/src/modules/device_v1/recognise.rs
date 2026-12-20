use sea_orm::{DbConn, EntityTrait};

use crate::{
    db::sea_models::{
        user_device::{self, Model, NewUserDevice},
        user_session,
    },
    error::{DbResultExt, ErrorCode, ErrorResponse},
};

fn refused() -> ErrorResponse {
    ErrorResponse::new(ErrorCode::DuplicateEntry)
        .with_message("Device key or hint does not match. Register a new device id.")
}

fn removed() -> ErrorResponse {
    ErrorResponse::new(ErrorCode::DuplicateEntry)
        .with_message("Device was removed. Register a new device id.")
}

fn is_live(row: &Model) -> bool {
    row.retired_at.is_none() && row.revoked_at.is_none() && row.merged_into.is_none()
}

pub async fn recognise(
    db: &DbConn,
    new: NewUserDevice,
    session_row: Option<Model>,
    live_devices: &[String],
) -> Result<String, ErrorResponse> {
    let session_row = session_row.filter(is_live);
    let known = user_device::Entity::find_row(db, new.user_id, &new.id).await?;
    if let Some(row) = known {
        if row.revoked_at.is_some() {
            return Err(removed());
        }
        return match known_row(db, &new, row, session_row.as_ref()).await? {
            Some(id) => Ok(id),
            None => Err(refused()),
        };
    }
    if let Some(row) = session_row {
        let id = row.id.clone();
        let mut same = new;
        same.id = id.clone();
        user_device::Entity::register(db, same, Some(row)).await?;
        return Ok(id);
    }
    if let Some(id) = merge_by_hint(db, &new).await? {
        return Ok(id);
    }
    retire_stale_peers(db, &new, live_devices).await?;
    user_device::Entity::register(db, new.clone(), None).await?;
    Ok(new.id)
}

async fn known_row(
    db: &DbConn,
    new: &NewUserDevice,
    row: Model,
    session_row: Option<&Model>,
) -> Result<Option<String>, ErrorResponse> {
    let key_matches = match (&new.key, row.key_thumbprint.as_deref()) {
        (Some(key), Some(stored)) => key.thumbprint == stored,
        _ => false,
    };
    let hints_differ = match (
        new.continuity_hint.as_deref(),
        row.continuity_hint.as_deref(),
    ) {
        (Some(sent), Some(stored)) => sent != stored,
        _ => false,
    };
    let session_holds = session_row.is_some_and(|s| s.id == row.id);

    if row.merged_into.is_some() {
        return restore_shared(db, new, row, key_matches && !hints_differ).await;
    }
    if key_matches {
        if hints_differ {
            return Ok(None);
        }
        return keep(db, new, row).await;
    }
    if row.key_thumbprint.is_none() || session_holds {
        return keep(db, new, row).await;
    }
    Ok(None)
}

async fn keep(
    db: &DbConn,
    new: &NewUserDevice,
    row: Model,
) -> Result<Option<String>, ErrorResponse> {
    let id = row.id.clone();
    let mut same = new.clone();
    same.id = id.clone();
    user_device::Entity::register(db, same, Some(row)).await?;
    Ok(Some(id))
}

async fn restore_shared(
    db: &DbConn,
    new: &NewUserDevice,
    row: Model,
    key_matches: bool,
) -> Result<Option<String>, ErrorResponse> {
    if !key_matches || new.continuity_hint.is_none() {
        return Ok(None);
    }
    let successor = match row.merged_into.clone() {
        Some(into) => user_device::Entity::find_row(db, new.user_id, &into).await?,
        None => None,
    };
    let shared = successor
        .as_ref()
        .is_some_and(|s| s.revoked_at.is_none() && s.continuity_hint == row.continuity_hint);
    let restored = user_device::Entity::restore_merged(db, row, shared).await?;
    if let (true, Some(other)) = (shared, successor) {
        user_device::Entity::set_hint_conflict(db, other).await?;
    }
    keep(db, new, restored).await
}

async fn merge_by_hint(db: &DbConn, new: &NewUserDevice) -> Result<Option<String>, ErrorResponse> {
    let (true, Some(hint)) = (new.key.is_some(), new.continuity_hint.as_deref()) else {
        return Ok(None);
    };
    let live = user_device::Entity::live_for_user(db, new.user_id).await?;
    let Some(old) = live.into_iter().find(|row| {
        row.continuity_hint.as_deref() == Some(hint) && !row.hint_conflict && row.id != new.id
    }) else {
        return Ok(None);
    };
    let old_thumbprint = old.key_thumbprint.clone();
    let inherited_name = old.display_name.clone().zip(old.name_stamp.clone());
    let mut fresh = user_device::Entity::register(db, new.clone(), None).await?;
    if let Some(thumbprint) = old_thumbprint {
        fresh = user_device::Entity::set_merged_key_thumbprint(db, fresh, thumbprint).await?;
    }
    if let Some((name, stamp)) = inherited_name {
        user_device::Entity::set_name(db, fresh, name, stamp).await?;
    }
    user_device::Entity::mark_merged(db, old, &new.id).await?;
    Ok(Some(new.id.clone()))
}

async fn retire_stale_peers(
    db: &DbConn,
    new: &NewUserDevice,
    live_devices: &[String],
) -> Result<(), ErrorResponse> {
    let live = user_device::Entity::live_for_user(db, new.user_id).await?;
    for row in live {
        let same_shape = row.platform == new.platform
            && row.client == new.client
            && row.browser == new.browser
            && row.form_factor == new.form_factor;
        if same_shape && !live_devices.contains(&row.id) {
            user_device::Entity::retire(db, row).await?;
        }
    }
    Ok(())
}

pub async fn session_device_row(
    db: &DbConn,
    user_id: i32,
    session_id: Option<i32>,
) -> Result<Option<Model>, ErrorResponse> {
    let Some(session_id) = session_id else {
        return Ok(None);
    };
    let session = <user_session::Entity as EntityTrait>::find_by_id(session_id)
        .one(db)
        .await
        .map_err_to_response()?;
    let Some(session) = session.filter(|s| s.user_id == user_id) else {
        return Ok(None);
    };
    let Some(device_id) = session.device_id else {
        return Ok(None);
    };
    user_device::Entity::find_row(db, user_id, &device_id).await
}
