use rusqlite::Connection;

use super::{
    LAST_SEEN_KEY, ServerAck, StoreError,
    bookmarks::{Bookmark, BookmarkFolder},
    position::Position,
    rows::{in_tx, kv_get, kv_set, load_all, save},
    sessions::ReadingThread,
};
use crate::sync::{SyncDomain, clock::ms_from_iso};

const MARKED_KEY: &str = "account.unsentRowsMarked";

struct History {
    never_synced: bool,
    last_seen: Option<i64>,
}

impl History {
    fn load(conn: &Connection, domain: SyncDomain) -> Result<Self, StoreError> {
        Ok(Self {
            never_synced: Position::load(conn, domain)? == Position::default(),
            last_seen: kv_get(conn, LAST_SEEN_KEY)?.and_then(|v| v.parse().ok()),
        })
    }

    fn unsent(&self, ack: ServerAck, dirty: bool, created: &str, updated: &str) -> bool {
        if ack != ServerAck::Known || !dirty {
            return false;
        }
        let born_after_contact = self
            .last_seen
            .zip(ms_from_iso(created))
            .is_some_and(|(seen, born)| born > seen);
        self.never_synced || created == updated || born_after_contact
    }
}

// why: rows saved before ServerAck read as acknowledged, so a refusal drops them; only provably unsent ones are remarked, or deletions could come back.
pub(crate) fn mark_unsent_rows(conn: &Connection) -> Result<(), StoreError> {
    if kv_get(conn, MARKED_KEY)?.is_some() {
        return Ok(());
    }
    let marks = History::load(conn, SyncDomain::Bookmarks)?;
    let threads = History::load(conn, SyncDomain::Sessions)?;
    in_tx(conn, |tx| {
        for mut folder in load_all::<BookmarkFolder>(tx)? {
            let unsent = marks.unsent(
                folder.server_ack,
                folder.dirty,
                &folder.created_at,
                &folder.updated_at,
            );
            if unsent && !folder.deleted {
                folder.server_ack = ServerAck::Unseen;
                save(tx, &folder)?;
            }
        }
        for mut mark in load_all::<Bookmark>(tx)? {
            let unsent = marks.unsent(
                mark.server_ack,
                mark.dirty,
                &mark.created_at,
                &mark.updated_at,
            );
            if unsent && !mark.deleted {
                mark.server_ack = ServerAck::Unseen;
                save(tx, &mark)?;
            }
        }
        for mut thread in load_all::<ReadingThread>(tx)? {
            let unsent = threads.unsent(
                thread.server_ack,
                thread.dirty,
                &thread.started_at,
                &thread.updated_at,
            );
            if unsent && thread.state != "deleted" {
                thread.server_ack = ServerAck::Unseen;
                save(tx, &thread)?;
            }
        }
        kv_set(tx, MARKED_KEY, "1")
    })
}

#[cfg(test)]
mod tests {
    use rusqlite::Connection;
    use serde_json::Map;

    use super::*;
    use crate::{
        store::{rows::kv_get, schema},
        sync::clock::iso_from_ms,
    };

    const SEEN: i64 = 1_800_000_000_000;

    fn id(name: &str) -> String {
        format!("{name:-<36}")
    }

    fn mark(id: &str, created: i64, updated: i64, dirty: bool, deleted: bool) -> Bookmark {
        Bookmark {
            id: self::id(id),
            folder_id: self::id("folder"),
            surah: 1,
            ayah: 1,
            end_surah: None,
            end_ayah: None,
            source_id: None,
            created_at: iso_from_ms(created),
            updated_at: iso_from_ms(updated),
            stamp: None,
            deleted,
            dirty,
            rejected: false,
            server_ack: ServerAck::Known,
            extra: Map::new(),
        }
    }

    fn unseen(conn: &Connection) -> Vec<String> {
        load_all::<Bookmark>(conn)
            .unwrap()
            .into_iter()
            .filter(|b| b.server_ack == ServerAck::Unseen)
            .map(|b| b.id.trim_end_matches('-').to_owned())
            .collect()
    }

    fn legacy_file(synced: bool) -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        schema::migrate(&conn, false).unwrap();
        kv_set(&conn, LAST_SEEN_KEY, &SEEN.to_string()).unwrap();
        if synced {
            let position = Position {
                since: 9,
                epoch: Some("e1".into()),
                ..Position::default()
            };
            position.save(&conn, SyncDomain::Bookmarks).unwrap();
        }
        for row in [
            mark("untouched", SEEN - 9, SEEN - 9, true, false),
            mark("edited", SEEN - 9, SEEN - 5, true, false),
            mark("made-offline", SEEN + 1, SEEN + 2, true, false),
            mark("removed", SEEN - 9, SEEN - 9, true, true),
            mark("clean", SEEN - 9, SEEN - 9, false, false),
        ] {
            save(&conn, &row).unwrap();
        }
        conn
    }

    #[test]
    fn only_rows_the_server_cannot_have_seen_are_remarked() {
        let synced = legacy_file(true);
        mark_unsent_rows(&synced).unwrap();
        assert_eq!(unseen(&synced), ["untouched", "made-offline"]);
        assert!(kv_get(&synced, MARKED_KEY).unwrap().is_some());

        let never = legacy_file(false);
        mark_unsent_rows(&never).unwrap();
        assert_eq!(unseen(&never), ["untouched", "edited", "made-offline"]);

        save(&never, &mark("later", SEEN, SEEN, true, false)).unwrap();
        mark_unsent_rows(&never).unwrap();
        assert_eq!(unseen(&never).len(), 3);
    }
}
