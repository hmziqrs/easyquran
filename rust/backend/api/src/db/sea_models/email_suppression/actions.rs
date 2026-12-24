use crate::error::{DbResult, ErrorCode, ErrorResponse};
use ruxlog_types::PaginatedList;
use sea_orm::entity::prelude::*;
use sea_orm::sea_query::{Alias, OnConflict, SimpleExpr};
use sea_orm::{IntoActiveModel, Order, QueryOrder, QuerySelect, Set};
use tracing::{instrument, warn};

use super::{
    ActiveModel, Column, Entity, Model, NewSuppression, SuppressionListItem, SuppressionQuery,
    SuppressionReason, SuppressionUpsert,
};

impl Entity {
    pub const PER_PAGE: u64 = 50;

    #[instrument(skip(conn), fields(recipient))]
    pub async fn find_by_recipient(conn: &DbConn, recipient: &str) -> DbResult<Option<Model>> {
        Self::find()
            .filter(Column::Recipient.eq(recipient))
            .one(conn)
            .await
            .map_err(Into::into)
    }

    #[instrument(skip(conn), fields(recipient))]
    pub async fn upsert(conn: &DbConn, recipient: &str, up: SuppressionUpsert) -> DbResult<Model> {
        let now = chrono::Utc::now().fixed_offset();
        let perm = up.permanent || up.reason != SuppressionReason::Bounce;

        let stored = |column: Column| SimpleExpr::from(Expr::col((Entity, column)));
        let excluded = |column: Column| Expr::col((Alias::new("excluded"), column));
        let either = |column: Column| stored(column).or(excluded(column).into());
        let on_conflict = OnConflict::column(Column::Recipient)
            .value(Column::Permanent, either(Column::Permanent))
            .value(
                Column::BlocksTransactional,
                either(Column::BlocksTransactional),
            )
            .value(
                Column::Reason,
                Expr::case(stored(Column::Permanent), stored(Column::Reason))
                    .finally(excluded(Column::Reason)),
            )
            .update_columns([
                Column::Source,
                Column::Diagnostic,
                Column::LastSeen,
                Column::UpdatedAt,
            ])
            .to_owned();
        Entity::insert(ActiveModel {
            recipient: Set(recipient.to_owned()),
            reason: Set(up.reason),
            source: Set(up.source),
            diagnostic: Set(up.diagnostic),
            permanent: Set(perm),
            blocks_transactional: Set(up.blocks_transactional),
            last_seen: Set(now),
            created_at: Set(now),
            updated_at: Set(now),
            ..Default::default()
        })
        .on_conflict(on_conflict)
        .exec_without_returning(conn)
        .await?;

        Self::find_by_recipient(conn, recipient)
            .await?
            .ok_or_else(|| {
                ErrorResponse::new(ErrorCode::IntegrityError)
                    .with_message("email_suppression upsert returned no row")
            })
    }

    pub async fn create(conn: &DbConn, new: NewSuppression) -> DbResult<Model> {
        let recipient = new.recipient.trim().to_lowercase();
        if recipient.is_empty() {
            return Err(ErrorResponse::new(ErrorCode::InvalidEmailFormat)
                .with_message("Recipient cannot be empty"));
        }
        Self::upsert(
            conn,
            &recipient,
            SuppressionUpsert {
                reason: new.reason,
                source: new.source.or_else(|| Some("admin".to_string())),
                diagnostic: new.diagnostic,
                permanent: new.permanent,
                blocks_transactional: true,
            },
        )
        .await
    }

    pub async fn review(conn: &DbConn, recipient: &str) -> DbResult<Option<Model>> {
        let Some(row) = Self::find_by_recipient(conn, recipient).await? else {
            return Ok(None);
        };
        let mut am = row.into_active_model();
        am.blocks_transactional = sea_orm::Set(true);
        am.updated_at = sea_orm::Set(chrono::Utc::now().fixed_offset());
        Ok(Some(am.update(conn).await?))
    }

    pub async fn delete_by_recipient(conn: &DbConn, recipient: &str) -> DbResult<bool> {
        let res = Self::delete_many()
            .filter(Column::Recipient.eq(recipient))
            .exec(conn)
            .await?;
        Ok(res.rows_affected > 0)
    }

    pub async fn find_with_query(
        conn: &DbConn,
        query: SuppressionQuery,
    ) -> DbResult<PaginatedList<SuppressionListItem>> {
        let mut q = Self::find().select_only().columns([
            Column::Id,
            Column::Recipient,
            Column::Reason,
            Column::Permanent,
            Column::BlocksTransactional,
            Column::Source,
            Column::LastSeen,
            Column::CreatedAt,
        ]);

        if let Some(reason) = query.reason {
            q = q.filter(Column::Reason.eq(reason));
        }
        if let Some(permanent) = query.permanent {
            q = q.filter(Column::Permanent.eq(permanent));
        }
        if let Some(search) = &query.search {
            q = q.filter(Column::Recipient.contains(search.as_str()));
        }

        q = q.order_by(Column::LastSeen, Order::Desc);

        let page = match query.page {
            Some(p) if p > 0 => p,
            _ => 1,
        };

        let paginator = q
            .into_model::<SuppressionListItem>()
            .paginate(conn, Self::PER_PAGE);
        let total = paginator.num_items().await?;
        let items = paginator.fetch_page(page - 1).await?;

        Ok(PaginatedList::new(items, total, page, Self::PER_PAGE))
    }

    pub async fn find_by_id_with_404(conn: &DbConn, id: i32) -> DbResult<Model> {
        match Self::find_by_id(id).one(conn).await {
            Ok(Some(model)) => Ok(model),
            Ok(None) => {
                warn!(suppression_id = id, "Suppression entry not found");
                Err(ErrorResponse::new(ErrorCode::RecordNotFound)
                    .with_message(format!("Suppression entry {id} not found")))
            }
            Err(err) => Err(err.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use migration::{Migrator, MigratorTrait};
    use sea_orm::{ConnectOptions, Database};

    fn event(reason: SuppressionReason, blocks_transactional: bool) -> SuppressionUpsert {
        SuppressionUpsert {
            reason,
            source: None,
            diagnostic: None,
            permanent: false,
            blocks_transactional,
        }
    }

    #[tokio::test]
    async fn a_later_soft_bounce_never_lifts_a_complaint() {
        let mut opt = ConnectOptions::new("sqlite::memory:".to_string());
        opt.max_connections(1);
        let db = Database::connect(opt).await.unwrap();
        Migrator::up(&db, None).await.unwrap();
        let soft = event(SuppressionReason::Bounce, false);
        Entity::upsert(&db, "a@x.test", soft).await.unwrap();

        let complaint = event(SuppressionReason::Complaint, true);
        let row = Entity::upsert(&db, "a@x.test", complaint).await.unwrap();
        assert_eq!(row.reason, SuppressionReason::Complaint);
        assert!(row.permanent && row.blocks_transactional);

        let soft = event(SuppressionReason::Bounce, false);
        let row = Entity::upsert(&db, "a@x.test", soft).await.unwrap();
        assert_eq!(row.reason, SuppressionReason::Complaint);
        assert!(row.permanent && row.blocks_transactional);
    }
}
