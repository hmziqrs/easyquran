use rusqlite::Connection;

use super::StoreError;

pub const SCHEMA_VERSION: i64 = 1;

const V1: &str = "
CREATE TABLE IF NOT EXISTS rows (
    domain   TEXT    NOT NULL,
    id       TEXT    NOT NULL,
    row      TEXT    NOT NULL,
    stamps   TEXT    NOT NULL DEFAULT '[]',
    dirty    INTEGER NOT NULL DEFAULT 0,
    rejected INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (domain, id)
);
CREATE INDEX IF NOT EXISTS rows_dirty ON rows (domain) WHERE dirty = 1;
CREATE TABLE IF NOT EXISTS kv (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SchemaState {
    Current,
    Future(i64),
}

pub fn migrate(conn: &Connection, on_disk: bool) -> Result<SchemaState, StoreError> {
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if version > SCHEMA_VERSION {
        return Ok(SchemaState::Future(version));
    }
    if on_disk {
        let _: String = conn.query_row("PRAGMA journal_mode = WAL", [], |r| r.get(0))?;
        conn.execute_batch("PRAGMA synchronous = NORMAL;")?;
    }
    if version < 1 {
        let tx = conn.unchecked_transaction()?;
        tx.execute_batch(V1)?;
        tx.execute_batch(&format!("PRAGMA user_version = {SCHEMA_VERSION};"))?;
        tx.commit()?;
    }
    Ok(SchemaState::Current)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrates_once_and_refuses_a_newer_file() {
        let conn = Connection::open_in_memory().unwrap();
        assert_eq!(migrate(&conn, false).unwrap(), SchemaState::Current);
        assert_eq!(migrate(&conn, false).unwrap(), SchemaState::Current);
        conn.execute_batch("PRAGMA user_version = 99;").unwrap();
        assert_eq!(migrate(&conn, false).unwrap(), SchemaState::Future(99));
    }
}
