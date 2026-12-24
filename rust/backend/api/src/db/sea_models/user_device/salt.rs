use chrono::Utc;
use sea_orm::sea_query::OnConflict;
use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, QuerySelect, Set};

use crate::db::sea_models::user_device_salt::{ActiveModel, Column, Entity};
use crate::error::{DbResult, DbResultExt, ErrorCode, ErrorResponse};

const ACCOUNT_LIFETIME_EXPIRES_AT: i64 = 253_402_300_799;

pub async fn salt_for<C: ConnectionTrait>(conn: &C, user_id: i32, fresh: &str) -> DbResult<String> {
    Entity::insert(ActiveModel {
        user_id: Set(user_id),
        salt: Set(fresh.to_owned()),
        created_at: Set(Utc::now().to_rfc3339()),
        expires_at: Set(ACCOUNT_LIFETIME_EXPIRES_AT),
        retention_class: Set("account_lifetime".to_owned()),
    })
    .on_conflict(OnConflict::column(Column::UserId).do_nothing().to_owned())
    .exec_without_returning(conn)
    .await
    .map_err_to_response()?;
    Entity::find()
        .select_only()
        .column(Column::Salt)
        .filter(Column::UserId.eq(user_id))
        .into_tuple::<String>()
        .one(conn)
        .await
        .map_err_to_response()?
        .ok_or_else(|| ErrorResponse::new(ErrorCode::InternalServerError))
}
