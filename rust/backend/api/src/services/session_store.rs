use async_trait::async_trait;
use sea_orm::sea_query::OnConflict;
use sea_orm::{
    ColumnTrait, ConnectionTrait, DatabaseBackend, DatabaseConnection, EntityTrait, QueryFilter,
    Set, Statement, Value,
};
use std::collections::HashSet;
use time::OffsetDateTime;
use tower_sessions::session::{Id, Record};
use tower_sessions::{session_store, SessionStore};

use crate::db::sea_models::tower_session;
use crate::middlewares::native_session::{NATIVE_IDLE, NATIVE_MARKER};

const AUTH_SESSION_KEY: &str = "rux_auth";

const CREATE_TABLE: &str = "CREATE TABLE IF NOT EXISTS sessions (
    id TEXT PRIMARY KEY,
    data BLOB NOT NULL,
    expiry_date INTEGER NOT NULL
)";

fn backend_err<E: std::fmt::Display>(e: E) -> session_store::Error {
    session_store::Error::Backend(e.to_string())
}

fn idle_expiry(record: &Record) -> OffsetDateTime {
    if record.data.contains_key(NATIVE_MARKER) {
        return OffsetDateTime::now_utc() + NATIVE_IDLE;
    }
    record.expiry_date
}

fn session_row(id: Id, data: Vec<u8>, expiry: i64) -> tower_session::ActiveModel {
    tower_session::ActiveModel {
        id: Set(id.to_string()),
        data: Set(data),
        expiry_date: Set(expiry),
    }
}

#[derive(Clone)]
pub struct SqliteSessionStore {
    db: DatabaseConnection,
}

impl std::fmt::Debug for SqliteSessionStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SqliteSessionStore")
            .field("db", &"DatabaseConnection{...}")
            .finish()
    }
}

impl SqliteSessionStore {
    pub async fn new(db: DatabaseConnection) -> Self {
        if let Err(e) = db
            .execute(Statement::from_string(
                DatabaseBackend::Sqlite,
                CREATE_TABLE,
            ))
            .await
        {
            tracing::warn!(error = %e, "failed to create sessions table (non-fatal)");
        }
        Self { db }
    }

    pub async fn delete_expired(&self) -> Result<(), sea_orm::DbErr> {
        let now = OffsetDateTime::now_utc().unix_timestamp();
        tower_session::Entity::delete_many()
            .filter(tower_session::Column::ExpiryDate.lte(now))
            .exec(&self.db)
            .await?;
        self.db
            .execute(Statement::from_string(
                DatabaseBackend::Sqlite,
                "DELETE FROM auth_session_binding \
                 WHERE tower_session_id NOT IN (SELECT id FROM sessions)",
            ))
            .await?;
        Ok(())
    }

    pub async fn delete_unbound_auth_sessions(
        &self,
        bound_tower_ids: &HashSet<String>,
    ) -> Result<Vec<String>, sea_orm::DbErr> {
        use std::str::FromStr;
        let rows = self
            .db
            .query_all(Statement::from_sql_and_values(
                DatabaseBackend::Sqlite,
                "SELECT id, data FROM sessions",
                Vec::<Value>::new(),
            ))
            .await?;
        let mut removed = Vec::new();
        for row in rows {
            let id: Option<String> = row.try_get_by_index(0).ok();
            let data: Option<Vec<u8>> = row.try_get_by_index(1).ok();
            let (Some(id), Some(data)) = (id, data) else {
                continue;
            };
            if bound_tower_ids.contains(&id) {
                continue;
            }
            let is_auth = match rmp_serde::from_slice::<Record>(&data) {
                Ok(rec) => rec.data.contains_key(AUTH_SESSION_KEY),
                Err(e) => {
                    tracing::warn!(
                        error = %e,
                        "reconcile: skipping undecodable tower-session row"
                    );
                    continue;
                }
            };
            if !is_auth {
                continue;
            }
            match Id::from_str(&id) {
                Ok(parsed) => match self.delete(&parsed).await {
                    Ok(_) => removed.push(id),
                    Err(e) => tracing::warn!(
                        error = %e,
                        "reconcile: unbound auth tower-session delete failed"
                    ),
                },
                Err(e) => tracing::warn!(
                    error = %e,
                    "reconcile: unbound tower-session id unparseable"
                ),
            }
        }
        Ok(removed)
    }
}

#[async_trait]
impl SessionStore for SqliteSessionStore {
    async fn create(&self, record: &mut Record) -> session_store::Result<()> {
        loop {
            record.expiry_date = idle_expiry(record);
            let data = rmp_serde::to_vec(record)
                .map_err(|e| session_store::Error::Encode(e.to_string()))?;
            let expiry = OffsetDateTime::unix_timestamp(record.expiry_date);
            let inserted = tower_session::Entity::insert(session_row(record.id, data, expiry))
                .on_conflict(
                    OnConflict::column(tower_session::Column::Id)
                        .do_nothing()
                        .to_owned(),
                )
                .exec_without_returning(&self.db)
                .await
                .map_err(backend_err)?;
            if inserted > 0 {
                return Ok(());
            }
            record.id = Id::default();
        }
    }

    async fn save(&self, record: &Record) -> session_store::Result<()> {
        let mut record = record.clone();
        record.expiry_date = idle_expiry(&record);
        let data =
            rmp_serde::to_vec(&record).map_err(|e| session_store::Error::Encode(e.to_string()))?;
        let expiry = OffsetDateTime::unix_timestamp(record.expiry_date);
        tower_session::Entity::insert(session_row(record.id, data, expiry))
            .on_conflict(
                OnConflict::column(tower_session::Column::Id)
                    .update_columns([
                        tower_session::Column::Data,
                        tower_session::Column::ExpiryDate,
                    ])
                    .to_owned(),
            )
            .exec_without_returning(&self.db)
            .await
            .map_err(backend_err)?;
        Ok(())
    }

    async fn load(&self, session_id: &Id) -> session_store::Result<Option<Record>> {
        let now = OffsetDateTime::now_utc().unix_timestamp();
        let row = tower_session::Entity::find_by_id(session_id.to_string())
            .filter(tower_session::Column::ExpiryDate.gt(now))
            .one(&self.db)
            .await
            .map_err(backend_err)?;
        match row {
            Some(row) => {
                let record: Record = rmp_serde::from_slice(&row.data)
                    .map_err(|e| session_store::Error::Decode(e.to_string()))?;
                Ok(Some(record))
            }
            None => Ok(None),
        }
    }

    async fn delete(&self, session_id: &Id) -> session_store::Result<()> {
        tower_session::Entity::delete_by_id(session_id.to_string())
            .exec(&self.db)
            .await
            .map_err(backend_err)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use migration::{Migrator, MigratorTrait};
    use sea_orm::{ConnectOptions, Database};

    #[tokio::test]
    async fn colliding_ids_are_never_overwritten_and_dead_sessions_do_not_load() {
        let mut opt = ConnectOptions::new("sqlite::memory:".to_string());
        opt.max_connections(1);
        let db = Database::connect(opt).await.unwrap();
        Migrator::up(&db, None).await.unwrap();
        let store = SqliteSessionStore::new(db).await;
        let mut first = Record {
            id: Id::default(),
            data: Default::default(),
            expiry_date: OffsetDateTime::now_utc() + time::Duration::hours(1),
        };
        store.create(&mut first).await.unwrap();
        let mut second = first.clone();
        second.data.insert("k".into(), 1.into());
        store.create(&mut second).await.unwrap();
        assert_ne!(second.id, first.id);
        assert!(store
            .load(&first.id)
            .await
            .unwrap()
            .unwrap()
            .data
            .is_empty());

        first.data.insert("k".into(), 2.into());
        store.save(&first).await.unwrap();
        assert_eq!(store.load(&first.id).await.unwrap().unwrap().data["k"], 2);

        first.expiry_date = OffsetDateTime::now_utc() - time::Duration::seconds(1);
        store.save(&first).await.unwrap();
        assert!(store.load(&first.id).await.unwrap().is_none());
        store.delete_expired().await.unwrap();
        assert!(store.load(&second.id).await.unwrap().is_some());
        store.delete(&second.id).await.unwrap();
        assert!(store.load(&second.id).await.unwrap().is_none());
    }
}
