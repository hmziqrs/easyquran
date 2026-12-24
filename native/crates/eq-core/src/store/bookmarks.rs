use std::{
    cmp::Ordering,
    collections::{BTreeMap, HashMap, HashSet},
};

use serde_json::{Map, Value, json};

use super::{
    AppStore, ServerAck, StoreError,
    position::{PageMeta, PageVerdict, Position, forget_pulled, mark_pulled, pulled_ids},
    rows::{
        RowModel, RowRecord, SERVER_ACK_FIELD, bool_true, count_dirty, count_rejected, delete,
        delete_domain, extras_of, in_tx, int_in, kv_get, kv_set, load_all, opt_json, opt_str, save,
        save_diff, str_of,
    },
};
use crate::{
    merge::{compare_stamps, merge_bookmark, merge_folder},
    sync::{
        RoundApplied, SyncDomain, clock::ms_from_iso, ids::uuid_v5, round_status::merged_dirty,
    },
};

pub const SURAH_MAX: i64 = 114;
pub const AYAH_MAX: i64 = 286;
pub const FOLDER_NAME_MAX: usize = 100;
pub const DEFAULT_FOLDER_NAME: &str = "Bookmarks";
const DEFAULT_FOLDER_NAMESPACE: &str = "6f0e4c1a-2b7d-4e59-9a83-5c1d2e3f4a5b";
const REIMPORTED_FOLDER_NAMESPACE: &str = "b1c5a7e2-93d4-4f0b-8a21-6de0f4c9b357";
const IMPORTED_FROM: &str = "importedFrom";
const SYNC_PAGE: usize = 200;
const TOMBSTONE_CAP: usize = 500;
const EPOCH_ISO: &str = "1970-01-01T00:00:00.000Z";
const LAST_FOLDER_KEY: &str = "bookmarks.lastFolder";
pub const SYNC_PATH: &str = "/bookmark/v1/sync";
pub const MISMATCH_MESSAGE: &str = "Bookmark sync account changed";

pub fn default_folder_id_for(owner: Option<i64>) -> String {
    match owner {
        Some(id) => uuid_v5(DEFAULT_FOLDER_NAMESPACE, &format!("user:{id}")),
        None => uuid_v5(DEFAULT_FOLDER_NAMESPACE, "local"),
    }
}

fn reimported_folder_id(owner: Option<i64>, backup_id: &str) -> String {
    let owner = owner.map_or_else(|| "local".to_owned(), |id| id.to_string());
    uuid_v5(REIMPORTED_FOLDER_NAMESPACE, &format!("{owner}:{backup_id}"))
}

#[derive(Debug, Clone, PartialEq)]
pub struct BookmarkFolder {
    pub id: String,
    pub name: String,
    pub is_default: bool,
    pub position: Option<i64>,
    pub created_at: String,
    pub updated_at: String,
    pub name_stamp: Option<String>,
    pub position_stamp: Option<String>,
    pub deleted_stamp: Option<String>,
    pub deleted: bool,
    pub dirty: bool,
    pub rejected: bool,
    pub server_ack: ServerAck,
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Bookmark {
    pub id: String,
    pub folder_id: String,
    pub surah: i64,
    pub ayah: i64,
    pub end_surah: Option<i64>,
    pub end_ayah: Option<i64>,
    pub source_id: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub stamp: Option<String>,
    pub deleted: bool,
    pub dirty: bool,
    pub rejected: bool,
    pub server_ack: ServerAck,
    pub extra: Map<String, Value>,
}

const FOLDER_FIELDS: &[&str] = &[
    "id",
    "name",
    "isDefault",
    "position",
    "createdAt",
    "updatedAt",
    "nameStamp",
    "positionStamp",
    "deletedStamp",
    "deleted",
    "dirty",
    "rejected",
    "rev",
    "kind",
    SERVER_ACK_FIELD,
];
const BOOKMARK_FIELDS: &[&str] = &[
    "id",
    "folderId",
    "surah",
    "ayah",
    "endSurah",
    "endAyah",
    "sourceId",
    "createdAt",
    "updatedAt",
    "stamp",
    "deleted",
    "dirty",
    "rejected",
    "rev",
    "kind",
    SERVER_ACK_FIELD,
];

pub fn decode_folder(v: &Value) -> Option<BookmarkFolder> {
    let id = str_of(v, "id").filter(|id| id.len() == 36)?;
    let name =
        str_of(v, "name").filter(|n| !n.is_empty() && n.chars().count() <= FOLDER_NAME_MAX)?;
    let updated_at = opt_str(v, "updatedAt")?;
    Some(BookmarkFolder {
        id: id.to_owned(),
        name: name.to_owned(),
        is_default: bool_true(v, "isDefault"),
        position: int_in(v, "position", -1_000_000, 1_000_000),
        created_at: opt_str(v, "createdAt").unwrap_or_else(|| updated_at.clone()),
        updated_at,
        name_stamp: opt_str(v, "nameStamp"),
        position_stamp: opt_str(v, "positionStamp"),
        deleted_stamp: opt_str(v, "deletedStamp"),
        deleted: bool_true(v, "deleted"),
        dirty: bool_true(v, "dirty"),
        rejected: bool_true(v, "rejected"),
        server_ack: ServerAck::decode(v),
        extra: extras_of(v, FOLDER_FIELDS),
    })
}

pub fn decode_bookmark(v: &Value) -> Option<Bookmark> {
    let id = str_of(v, "id").filter(|id| id.len() == 36)?;
    let folder_id = str_of(v, "folderId").filter(|id| id.len() == 36)?;
    let surah = int_in(v, "surah", 1, SURAH_MAX)?;
    let ayah = int_in(v, "ayah", 1, AYAH_MAX)?;
    let deleted = bool_true(v, "deleted");
    let updated_at = match opt_str(v, "updatedAt") {
        Some(at) => at,
        None if deleted => EPOCH_ISO.to_owned(),
        None => return None,
    };
    let end_surah = int_in(v, "endSurah", 1, SURAH_MAX);
    let end_ayah = int_in(v, "endAyah", 1, AYAH_MAX);
    if end_surah.is_some() != end_ayah.is_some() {
        return None;
    }
    let single = end_surah == Some(surah) && end_ayah == Some(ayah);
    let (end_surah, end_ayah) = if single {
        (None, None)
    } else {
        (end_surah, end_ayah)
    };
    Some(Bookmark {
        id: id.to_owned(),
        folder_id: folder_id.to_owned(),
        surah,
        ayah,
        end_surah,
        end_ayah,
        source_id: opt_str(v, "sourceId"),
        created_at: opt_str(v, "createdAt").unwrap_or_else(|| updated_at.clone()),
        updated_at,
        stamp: opt_str(v, "stamp"),
        deleted,
        dirty: bool_true(v, "dirty"),
        rejected: bool_true(v, "rejected"),
        server_ack: ServerAck::decode(v),
        extra: extras_of(v, BOOKMARK_FIELDS),
    })
}

impl RowModel for BookmarkFolder {
    const DOMAIN: &'static str = "folder";
    fn id(&self) -> &str {
        &self.id
    }
    fn decode(record: &RowRecord) -> Option<Self> {
        decode_folder(&record.row).map(|f| BookmarkFolder {
            dirty: record.dirty,
            rejected: record.rejected,
            ..f
        })
    }
    fn encode(&self) -> RowRecord {
        let mut row = Value::Object(self.extra.clone());
        if let Some(o) = row.as_object_mut() {
            o.extend(
                json!({
                    "id": self.id, "name": self.name, "isDefault": self.is_default,
                    "position": self.position, "createdAt": self.created_at,
                    "updatedAt": self.updated_at, "nameStamp": self.name_stamp,
                    "positionStamp": self.position_stamp, "deletedStamp": self.deleted_stamp,
                    "deleted": self.deleted,
                })
                .as_object()
                .cloned()
                .unwrap_or_default(),
            );
        }
        self.server_ack.encode_into(&mut row);
        RowRecord {
            id: self.id.clone(),
            row,
            stamps: folder_stamps(self),
            dirty: self.dirty,
            rejected: self.rejected,
        }
    }
}

impl RowModel for Bookmark {
    const DOMAIN: &'static str = "bookmark";
    fn id(&self) -> &str {
        &self.id
    }
    fn decode(record: &RowRecord) -> Option<Self> {
        decode_bookmark(&record.row).map(|b| Bookmark {
            dirty: record.dirty,
            rejected: record.rejected,
            ..b
        })
    }
    fn encode(&self) -> RowRecord {
        let mut row = Value::Object(self.extra.clone());
        if let Some(o) = row.as_object_mut() {
            o.extend(
                json!({
                    "id": self.id, "folderId": self.folder_id, "surah": self.surah,
                    "ayah": self.ayah, "endSurah": self.end_surah, "endAyah": self.end_ayah,
                    "sourceId": self.source_id, "createdAt": self.created_at,
                    "updatedAt": self.updated_at, "stamp": self.stamp, "deleted": self.deleted,
                })
                .as_object()
                .cloned()
                .unwrap_or_default(),
            );
        }
        self.server_ack.encode_into(&mut row);
        RowRecord {
            id: self.id.clone(),
            row,
            stamps: vec![self.stamp.clone()],
            dirty: self.dirty,
            rejected: self.rejected,
        }
    }
}

fn folder_stamps(f: &BookmarkFolder) -> Vec<Option<String>> {
    vec![
        f.name_stamp.clone(),
        f.position_stamp.clone(),
        f.deleted_stamp.clone(),
    ]
}

pub fn range_key(b: &Bookmark) -> String {
    format!(
        "{}:{}-{}:{}",
        b.surah,
        b.ayah,
        b.end_surah.unwrap_or(b.surah),
        b.end_ayah.unwrap_or(b.ayah)
    )
}

pub fn live_key(b: &Bookmark) -> String {
    format!("{}/{}", b.folder_id, range_key(b))
}

pub fn is_single_verse(b: &Bookmark) -> bool {
    b.end_surah.unwrap_or(b.surah) == b.surah && b.end_ayah.unwrap_or(b.ayah) == b.ayah
}

pub fn compare_folders(a: &BookmarkFolder, b: &BookmarkFolder) -> Ordering {
    b.is_default
        .cmp(&a.is_default)
        .then_with(|| {
            a.position
                .unwrap_or(i64::MAX)
                .cmp(&b.position.unwrap_or(i64::MAX))
        })
        .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        .then_with(|| a.name.cmp(&b.name))
}

fn seed_default(id: String) -> BookmarkFolder {
    BookmarkFolder {
        id,
        name: DEFAULT_FOLDER_NAME.into(),
        is_default: true,
        position: None,
        created_at: EPOCH_ISO.into(),
        updated_at: EPOCH_ISO.into(),
        name_stamp: None,
        position_stamp: None,
        deleted_stamp: None,
        deleted: false,
        dirty: false,
        rejected: false,
        server_ack: ServerAck::Known,
        extra: Map::new(),
    }
}

fn valid_folder_name(name: &str) -> Option<String> {
    let trimmed = name.trim();
    (!trimmed.is_empty() && trimmed.chars().count() <= FOLDER_NAME_MAX).then(|| trimmed.to_owned())
}

fn lower_of(result: Option<&str>, local: &Option<String>) -> Option<String> {
    match (result, local) {
        (Some(r), Some(l)) if r < l.as_str() => Some(r.to_owned()),
        _ => local.clone(),
    }
}

fn bookmark_registers(b: &Bookmark) -> Value {
    json!({
        "id": b.id,
        "register": {
            "stamp": b.stamp,
            "value": {
                "context": { "sourceId": b.source_id },
                "deleted": b.deleted,
                "folderId": b.folder_id,
                "key": range_key(b),
            },
        },
    })
}

pub(crate) fn merge_bookmark_row(a: &Bookmark, b: &Bookmark) -> Bookmark {
    let (ra, rb) = (bookmark_registers(a), bookmark_registers(b));
    let merged = merge_bookmark(&ra, &rb);
    let winner = if merged == ra { a } else { b };
    let dirty = merged_dirty(
        (a.dirty, std::slice::from_ref(&a.stamp)),
        (b.dirty, std::slice::from_ref(&b.stamp)),
        std::slice::from_ref(&winner.stamp),
    );
    Bookmark {
        dirty,
        rejected: a.rejected && b.rejected,
        server_ack: a.server_ack.min(b.server_ack),
        ..winner.clone()
    }
}

fn folder_registers(f: &BookmarkFolder) -> Value {
    json!({
        "id": f.id,
        "isDefault": f.is_default,
        "name": { "stamp": f.name_stamp, "value": f.name },
        "position": { "stamp": f.position_stamp, "value": f.position },
        "deleted": { "stamp": f.deleted_stamp, "value": f.deleted },
    })
}

pub(crate) fn merge_folder_row(a: &BookmarkFolder, b: &BookmarkFolder) -> BookmarkFolder {
    let merged = merge_folder(&folder_registers(a), &folder_registers(b));
    let stamp = |k: &str| opt_str(&merged[k], "stamp");
    let value = |k: &str| merged[k].get("value").cloned().unwrap_or(Value::Null);
    let (name_stamp, position_stamp, deleted_stamp) =
        (stamp("name"), stamp("position"), stamp("deleted"));
    let mut extra = a.extra.clone();
    extra.extend(b.extra.clone());
    let server_ack = a.server_ack.min(b.server_ack);
    if server_ack == ServerAck::Known {
        extra.remove(IMPORTED_FROM);
    }
    let merged_stamps = [
        name_stamp.clone(),
        position_stamp.clone(),
        deleted_stamp.clone(),
    ];
    BookmarkFolder {
        name: value("name")
            .as_str()
            .map_or_else(|| a.name.clone(), str::to_owned),
        position: value("position")
            .as_i64()
            .filter(|p| (-1_000_000..=1_000_000).contains(p)),
        deleted: value("deleted").as_bool() == Some(true),
        is_default: a.is_default || b.is_default,
        updated_at: a.updated_at.clone().max(b.updated_at.clone()),
        dirty: merged_dirty(
            (a.dirty, &folder_stamps(a)),
            (b.dirty, &folder_stamps(b)),
            &merged_stamps,
        ),
        rejected: a.rejected && b.rejected,
        server_ack,
        name_stamp,
        position_stamp,
        deleted_stamp,
        extra,
        ..a.clone()
    }
}

fn all_folders(store: &AppStore) -> Result<Vec<BookmarkFolder>, StoreError> {
    load_all(store.owner_conn())
}

fn all_bookmarks(store: &AppStore) -> Result<Vec<Bookmark>, StoreError> {
    load_all(store.owner_conn())
}

pub fn default_folder_id(store: &AppStore) -> String {
    default_folder_id_for(store.account_id())
}

pub fn folders(store: &AppStore) -> Result<Vec<BookmarkFolder>, StoreError> {
    let default_id = default_folder_id(store);
    let mut live: Vec<BookmarkFolder> = all_folders(store)?
        .into_iter()
        .filter(|f| !f.deleted)
        .collect();
    if !live.iter().any(|f| f.id == default_id) {
        live.push(seed_default(default_id));
    }
    live.sort_by(compare_folders);
    Ok(live)
}

fn outranks(a: &Bookmark, b: &Bookmark) -> bool {
    match compare_stamps(a.stamp.as_deref(), b.stamp.as_deref()) {
        Ordering::Equal => a.updated_at > b.updated_at,
        order => order.is_gt(),
    }
}

fn died_with(folder: &BookmarkFolder, row: &Bookmark) -> bool {
    folder.deleted && compare_stamps(row.stamp.as_deref(), folder.deleted_stamp.as_deref()).is_le()
}

fn placed_rows(store: &AppStore) -> Result<Vec<Bookmark>, StoreError> {
    let default_id = default_folder_id(store);
    let known_folders: HashMap<String, BookmarkFolder> = all_folders(store)?
        .into_iter()
        .map(|f| (f.id.clone(), f))
        .collect();
    let mut placed = Vec::new();
    for stored in all_bookmarks(store)? {
        if stored.deleted {
            continue;
        }
        let row = match known_folders.get(&stored.folder_id) {
            Some(folder) if !folder.deleted => stored,
            Some(folder) if died_with(folder, &stored) => continue,
            _ => Bookmark {
                folder_id: default_id.clone(),
                ..stored
            },
        };
        placed.push(row);
    }
    Ok(placed)
}

pub fn bookmarks(store: &AppStore) -> Result<Vec<Bookmark>, StoreError> {
    let mut by_key: BTreeMap<String, Bookmark> = BTreeMap::new();
    for row in placed_rows(store)? {
        let key = live_key(&row);
        let keep = by_key.get(&key).is_none_or(|prev| outranks(&row, prev));
        if keep {
            by_key.insert(key, row);
        }
    }
    let mut out: Vec<Bookmark> = by_key.into_values().collect();
    out.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    Ok(out)
}

pub fn folder_by_id(store: &AppStore, id: &str) -> Result<Option<BookmarkFolder>, StoreError> {
    Ok(folders(store)?.into_iter().find(|f| f.id == id))
}

pub fn target_folder(store: &AppStore) -> Result<BookmarkFolder, StoreError> {
    let list = folders(store)?;
    let last = kv_get(store.owner_conn(), LAST_FOLDER_KEY)?;
    let found = last
        .and_then(|id| list.iter().find(|f| f.id == id).cloned())
        .or_else(|| list.iter().find(|f| f.is_default).cloned())
        .or_else(|| list.first().cloned());
    Ok(found.unwrap_or_else(|| seed_default(default_folder_id(store))))
}

pub fn bookmarks_in(store: &AppStore, folder_id: &str) -> Result<Vec<Bookmark>, StoreError> {
    Ok(bookmarks(store)?
        .into_iter()
        .filter(|b| b.folder_id == folder_id)
        .collect())
}

pub fn count_in(store: &AppStore, folder_id: &str) -> Result<usize, StoreError> {
    Ok(bookmarks_in(store, folder_id)?.len())
}

fn marks_verse(b: &Bookmark, surah: i64, ayah: i64) -> bool {
    is_single_verse(b) && b.surah == surah && b.ayah == ayah
}

pub fn rows_for(store: &AppStore, surah: i64, ayah: i64) -> Result<Vec<Bookmark>, StoreError> {
    Ok(bookmarks(store)?
        .into_iter()
        .filter(|b| marks_verse(b, surah, ayah))
        .collect())
}

pub fn is_bookmarked(store: &AppStore, surah: i64, ayah: i64) -> Result<bool, StoreError> {
    Ok(!rows_for(store, surah, ayah)?.is_empty())
}

pub fn folders_of(store: &AppStore, surah: i64, ayah: i64) -> Result<HashSet<String>, StoreError> {
    Ok(rows_for(store, surah, ayah)?
        .into_iter()
        .map(|b| b.folder_id)
        .collect())
}

fn same_range(b: &Bookmark, surah: i64, ayah: i64, end_surah: i64, end_ayah: i64) -> bool {
    b.surah == surah
        && b.ayah == ayah
        && b.end_surah.unwrap_or(b.surah) == end_surah
        && b.end_ayah.unwrap_or(b.ayah) == end_ayah
}

pub fn is_range_marked(
    store: &AppStore,
    surah: i64,
    ayah: i64,
    end_surah: i64,
    end_ayah: i64,
) -> Result<bool, StoreError> {
    Ok(bookmarks(store)?
        .iter()
        .any(|b| same_range(b, surah, ayah, end_surah, end_ayah)))
}

pub fn pending(store: &AppStore) -> Result<usize, StoreError> {
    if store.account_id().is_none() {
        return Ok(0);
    }
    let conn = store.owner_conn();
    Ok(count_dirty(conn, BookmarkFolder::DOMAIN)? + count_dirty(conn, Bookmark::DOMAIN)?)
}

pub fn rejected_count(store: &AppStore) -> Result<usize, StoreError> {
    let conn = store.owner_conn();
    Ok(count_rejected(conn, BookmarkFolder::DOMAIN)? + count_rejected(conn, Bookmark::DOMAIN)?)
}

pub fn capped_count(store: &AppStore) -> usize {
    store
        .sync_memory
        .capped
        .get(&SyncDomain::Bookmarks)
        .map_or(0, HashSet::len)
}

#[derive(Debug, Clone, PartialEq)]
#[allow(clippy::large_enum_variant)]
pub enum ToggleResult {
    Added {
        folder: BookmarkFolder,
        bookmark: Bookmark,
    },
    Removed {
        bookmarks: Vec<Bookmark>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeletedFolder {
    pub folder: BookmarkFolder,
    pub bookmarks: Vec<Bookmark>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ImportCounts {
    pub folders: usize,
    pub bookmarks: usize,
}

fn put_bookmark(store: &mut AppStore, row: Bookmark) -> Result<Bookmark, StoreError> {
    store.writable()?;
    if store.account_id().is_none() {
        let conn = store.owner_conn();
        let others = load_all::<Bookmark>(conn)?;
        let key = live_key(&row);
        let result = in_tx(conn, |tx| {
            for other in others
                .iter()
                .filter(|b| b.id == row.id || live_key(b) == key)
            {
                delete(tx, Bookmark::DOMAIN, &other.id)?;
            }
            save(tx, &row)
        });
        store.track(result)?;
        return Ok(row);
    }
    let held = super::rows::get(store.owner_conn(), Bookmark::DOMAIN, &row.id)?;
    let seen = held
        .as_ref()
        .and_then(Bookmark::decode)
        .and_then(|b| b.stamp);
    store.observe(seen.as_deref());
    store.observe(row.stamp.as_deref());
    let stamp = store.stamp()?;
    let stamped = Bookmark {
        stamp: stamp.or(row.stamp),
        dirty: true,
        rejected: false,
        server_ack: held.map_or(row.server_ack, |r| ServerAck::decode(&r.row)),
        ..row
    };
    let result = save(store.owner_conn(), &stamped);
    store.track(result)?;
    Ok(stamped)
}

fn delete_bookmark(store: &mut AppStore, id: &str) -> Result<(), StoreError> {
    store.writable()?;
    if store.account_id().is_none() {
        let result = delete(store.owner_conn(), Bookmark::DOMAIN, id);
        return store.track(result);
    }
    let Some(record) = super::rows::get(store.owner_conn(), Bookmark::DOMAIN, id)? else {
        return Ok(());
    };
    let Some(row) = Bookmark::decode(&record) else {
        return Ok(());
    };
    let updated_at = store.now_iso();
    put_bookmark(
        store,
        Bookmark {
            deleted: true,
            updated_at,
            ..row
        },
    )?;
    Ok(())
}

fn delete_where(store: &mut AppStore, hit: impl Fn(&Bookmark) -> bool) -> Result<(), StoreError> {
    for row in placed_rows(store)?.into_iter().filter(|b| hit(b)) {
        delete_bookmark(store, &row.id)?;
    }
    Ok(())
}

fn put_folder(store: &mut AppStore, folder: BookmarkFolder) -> Result<BookmarkFolder, StoreError> {
    store.writable()?;
    if store.account_id().is_none() {
        let result = save(store.owner_conn(), &folder);
        store.track(result)?;
        return Ok(folder);
    }
    let prev = super::rows::get(store.owner_conn(), BookmarkFolder::DOMAIN, &folder.id)?
        .and_then(|r| BookmarkFolder::decode(&r));
    let name_changed = prev.as_ref().is_none_or(|p| p.name != folder.name);
    let position_changed = prev.as_ref().is_some_and(|p| p.position != folder.position);
    let deleted_changed = prev.as_ref().is_some_and(|p| p.deleted != folder.deleted);
    for row in prev.iter().chain(std::iter::once(&folder)) {
        for stamp in folder_stamps(row) {
            store.observe(stamp.as_deref());
        }
    }
    let mut stamped = folder;
    stamped.server_ack = prev.as_ref().map_or(stamped.server_ack, |p| p.server_ack);
    if name_changed {
        stamped.name_stamp = store.stamp()?.or(stamped.name_stamp);
    }
    if position_changed {
        stamped.position_stamp = store.stamp()?.or(stamped.position_stamp);
    }
    if deleted_changed {
        stamped.deleted_stamp = store.stamp()?.or(stamped.deleted_stamp);
    }
    stamped.dirty = true;
    stamped.rejected = false;
    let result = save(store.owner_conn(), &stamped);
    store.track(result)?;
    Ok(stamped)
}

fn remember_folder(store: &mut AppStore, id: Option<&str>) -> Result<(), StoreError> {
    let result = kv_set(store.writable()?, LAST_FOLDER_KEY, id.unwrap_or(""));
    store.track(result)
}

fn add_bookmark(
    store: &mut AppStore,
    folder_id: &str,
    range: (i64, i64, Option<i64>, Option<i64>),
    source_id: Option<String>,
) -> Result<Bookmark, StoreError> {
    let now = store.now_iso();
    let id = store.new_id();
    let (surah, ayah, end_surah, end_ayah) = range;
    put_bookmark(
        store,
        Bookmark {
            id,
            folder_id: folder_id.to_owned(),
            surah,
            ayah,
            end_surah,
            end_ayah,
            source_id,
            created_at: now.clone(),
            updated_at: now,
            stamp: None,
            deleted: false,
            dirty: false,
            rejected: false,
            server_ack: ServerAck::Unseen,
            extra: Map::new(),
        },
    )
}

fn valid_verse(surah: i64, ayah: i64) -> bool {
    (1..=SURAH_MAX).contains(&surah) && (1..=AYAH_MAX).contains(&ayah)
}

pub fn toggle(
    store: &mut AppStore,
    surah: i64,
    ayah: i64,
    source_id: Option<String>,
) -> Result<ToggleResult, StoreError> {
    store.writable()?;
    if !valid_verse(surah, ayah) {
        return Ok(ToggleResult::Removed {
            bookmarks: Vec::new(),
        });
    }
    let existing = rows_for(store, surah, ayah)?;
    if !existing.is_empty() {
        delete_where(store, |b| marks_verse(b, surah, ayah))?;
        return Ok(ToggleResult::Removed {
            bookmarks: existing,
        });
    }
    let folder = target_folder(store)?;
    let bookmark = add_bookmark(store, &folder.id, (surah, ayah, None, None), source_id)?;
    Ok(ToggleResult::Added { folder, bookmark })
}

pub fn set_in_folder(
    store: &mut AppStore,
    surah: i64,
    ayah: i64,
    folder_id: &str,
    on: bool,
    source_id: Option<String>,
) -> Result<(), StoreError> {
    if folder_by_id(store, folder_id)?.is_none() || !valid_verse(surah, ayah) {
        return Ok(());
    }
    let row = rows_for(store, surah, ayah)?
        .into_iter()
        .find(|b| b.folder_id == folder_id);
    match (on, row) {
        (true, None) => {
            add_bookmark(store, folder_id, (surah, ayah, None, None), source_id)?;
            remember_folder(store, Some(folder_id))
        }
        (false, Some(_)) => delete_where(store, |b| {
            b.folder_id == folder_id && marks_verse(b, surah, ayah)
        }),
        _ => Ok(()),
    }
}

pub fn toggle_range(
    store: &mut AppStore,
    surah: i64,
    ayah: i64,
    end_surah: i64,
    end_ayah: i64,
) -> Result<(), StoreError> {
    if is_range_marked(store, surah, ayah, end_surah, end_ayah)? {
        return delete_where(store, |b| same_range(b, surah, ayah, end_surah, end_ayah));
    }
    let default_id = default_folder_id(store);
    add_bookmark(
        store,
        &default_id,
        (surah, ayah, Some(end_surah), Some(end_ayah)),
        None,
    )?;
    Ok(())
}

pub fn remove(store: &mut AppStore, bookmark_id: &str) -> Result<Option<Bookmark>, StoreError> {
    let row = bookmarks(store)?.into_iter().find(|b| b.id == bookmark_id);
    if let Some(row) = &row {
        let key = live_key(row);
        delete_where(store, |b| live_key(b) == key)?;
    }
    Ok(row)
}

pub fn remove_many(store: &mut AppStore, ids: &[String]) -> Result<Vec<Bookmark>, StoreError> {
    let mut removed = Vec::new();
    let mut seen = HashSet::new();
    for id in ids {
        if seen.insert(id.clone())
            && let Some(row) = remove(store, id)?
        {
            removed.push(row);
        }
    }
    Ok(removed)
}

pub fn move_many(
    store: &mut AppStore,
    ids: &[String],
    folder_id: &str,
) -> Result<Vec<Bookmark>, StoreError> {
    if folder_by_id(store, folder_id)?.is_none() {
        return Ok(Vec::new());
    }
    let mut before = Vec::new();
    let mut seen = HashSet::new();
    for id in ids {
        if !seen.insert(id.clone()) {
            continue;
        }
        let Some(row) = bookmarks(store)?.into_iter().find(|b| &b.id == id) else {
            continue;
        };
        if row.folder_id == folder_id {
            continue;
        }
        move_to_folder(store, &row.id, folder_id)?;
        before.push(row);
    }
    Ok(before)
}

pub fn restore(store: &mut AppStore, rows: &[Bookmark]) -> Result<(), StoreError> {
    for row in rows {
        let updated_at = store.now_iso();
        put_bookmark(
            store,
            Bookmark {
                deleted: false,
                updated_at,
                ..row.clone()
            },
        )?;
    }
    Ok(())
}

pub fn move_to_folder(
    store: &mut AppStore,
    bookmark_id: &str,
    folder_id: &str,
) -> Result<(), StoreError> {
    let live = bookmarks(store)?;
    let Some(row) = live.iter().find(|b| b.id == bookmark_id).cloned() else {
        return Ok(());
    };
    if row.folder_id == folder_id || folder_by_id(store, folder_id)?.is_none() {
        return Ok(());
    }
    let moved = Bookmark {
        folder_id: folder_id.to_owned(),
        ..row.clone()
    };
    let twin = live
        .iter()
        .any(|b| b.folder_id == folder_id && live_key(b) == live_key(&moved));
    let source = live_key(&row);
    delete_where(store, |b| b.id != row.id && live_key(b) == source)?;
    if twin {
        delete_bookmark(store, &row.id)?;
    } else {
        let updated_at = store.now_iso();
        put_bookmark(
            store,
            Bookmark {
                updated_at,
                ..moved
            },
        )?;
    }
    remember_folder(store, Some(folder_id))
}

pub fn create_folder(
    store: &mut AppStore,
    name: &str,
) -> Result<Option<BookmarkFolder>, StoreError> {
    let Some(name) = valid_folder_name(name) else {
        return Ok(None);
    };
    let now = store.now_iso();
    let id = store.new_id();
    let folder = BookmarkFolder {
        name,
        created_at: now.clone(),
        updated_at: now,
        is_default: false,
        server_ack: ServerAck::Unseen,
        ..seed_default(id)
    };
    Ok(Some(put_folder(store, folder)?))
}

pub fn rename_folder(store: &mut AppStore, id: &str, name: &str) -> Result<(), StoreError> {
    let (Some(name), Some(folder)) = (valid_folder_name(name), folder_by_id(store, id)?) else {
        return Ok(());
    };
    if folder.name == name {
        return Ok(());
    }
    let updated_at = store.now_iso();
    put_folder(
        store,
        BookmarkFolder {
            name,
            updated_at,
            ..folder
        },
    )?;
    Ok(())
}

pub fn set_folder_position(
    store: &mut AppStore,
    id: &str,
    position: Option<i64>,
) -> Result<(), StoreError> {
    let Some(folder) = folder_by_id(store, id)? else {
        return Ok(());
    };
    if folder.position == position {
        return Ok(());
    }
    let updated_at = store.now_iso();
    put_folder(
        store,
        BookmarkFolder {
            position,
            updated_at,
            ..folder
        },
    )?;
    Ok(())
}

pub fn delete_folder(store: &mut AppStore, id: &str) -> Result<Option<DeletedFolder>, StoreError> {
    store.writable()?;
    let Some(folder) = folder_by_id(store, id)? else {
        return Ok(None);
    };
    if folder.is_default {
        return Ok(None);
    }
    let in_folder = bookmarks_in(store, id)?;
    if store.account_id().is_none() {
        let conn = store.owner_conn();
        let all = load_all::<Bookmark>(conn)?;
        let result = in_tx(conn, |tx| {
            delete(tx, BookmarkFolder::DOMAIN, id)?;
            for b in all.iter().filter(|b| b.folder_id == id) {
                delete(tx, Bookmark::DOMAIN, &b.id)?;
            }
            Ok(())
        });
        store.track(result)?;
    } else {
        let updated_at = store.now_iso();
        put_folder(
            store,
            BookmarkFolder {
                deleted: true,
                updated_at,
                ..folder.clone()
            },
        )?;
    }
    if kv_get(store.owner_conn(), LAST_FOLDER_KEY)?.as_deref() == Some(id) {
        remember_folder(store, None)?;
    }
    Ok(Some(DeletedFolder {
        folder,
        bookmarks: in_folder,
    }))
}

pub fn restore_folder(store: &mut AppStore, deleted: &DeletedFolder) -> Result<(), StoreError> {
    let updated_at = store.now_iso();
    put_folder(
        store,
        BookmarkFolder {
            deleted: false,
            updated_at,
            ..deleted.folder.clone()
        },
    )?;
    restore(store, &deleted.bookmarks)
}

pub fn import_rows(
    store: &mut AppStore,
    incoming_folders: &[BookmarkFolder],
    incoming: &[Bookmark],
) -> Result<ImportCounts, StoreError> {
    store.writable()?;
    let mut counts = ImportCounts::default();
    let mut renumbered: HashMap<&str, String> = HashMap::new();
    for folder in incoming_folders {
        let Some(name) = valid_folder_name(&folder.name) else {
            continue;
        };
        if folder.is_default {
            continue;
        }
        let stored = all_folders(store)?;
        let held = |id: &str| stored.iter().find(|f| f.id == id);
        let derived = reimported_folder_id(store.account_id(), &folder.id);
        if held(&folder.id).is_some_and(|f| !f.deleted) {
            continue;
        }
        if held(&derived).is_some_and(|f| !f.deleted) {
            renumbered.insert(folder.id.as_str(), derived);
            continue;
        }
        let id = [folder.id.as_str(), derived.as_str()]
            .into_iter()
            .find(|candidate| held(candidate).is_none())
            .map_or_else(|| store.new_id(), str::to_owned);
        let updated_at = store.now_iso();
        let deleted_stamp = store.stamp()?;
        let mut extra = folder.extra.clone();
        extra.insert(IMPORTED_FROM.into(), json!(folder.id));
        put_folder(
            store,
            BookmarkFolder {
                id: id.clone(),
                name,
                deleted: false,
                name_stamp: None,
                position_stamp: None,
                deleted_stamp,
                updated_at,
                dirty: false,
                rejected: false,
                server_ack: ServerAck::Unseen,
                position: None,
                extra,
                ..folder.clone()
            },
        )?;
        if folder.position.is_some() {
            set_folder_position(store, &id, folder.position)?;
        }
        renumbered.insert(folder.id.as_str(), id);
        counts.folders += 1;
    }
    let fallback = default_folder_id(store);
    for row in incoming {
        let stored = all_bookmarks(store)?;
        if stored.iter().any(|b| b.id == row.id && !b.deleted) {
            continue;
        }
        let wanted = renumbered
            .get(row.folder_id.as_str())
            .unwrap_or(&row.folder_id);
        let target = all_folders(store)?
            .into_iter()
            .find(|f| &f.id == wanted && !f.deleted)
            .map_or_else(|| fallback.clone(), |f| f.id);
        let updated_at = store.now_iso();
        let candidate = Bookmark {
            // why: the server ignores writes to the id of a row deleted over 24 hours ago, so a kept id loses the import.
            id: store.new_id(),
            folder_id: target,
            stamp: None,
            deleted: false,
            dirty: false,
            rejected: false,
            server_ack: ServerAck::Unseen,
            updated_at,
            ..row.clone()
        };
        let twin = stored
            .iter()
            .any(|b| !b.deleted && live_key(b) == live_key(&candidate));
        if twin {
            continue;
        }
        put_bookmark(store, candidate)?;
        counts.bookmarks += 1;
    }
    Ok(counts)
}

fn capped_ids(store: &AppStore) -> HashSet<String> {
    store
        .sync_memory
        .capped
        .get(&SyncDomain::Bookmarks)
        .cloned()
        .unwrap_or_default()
}

pub fn dirty_rows(store: &AppStore) -> Result<Vec<Value>, StoreError> {
    let capped = capped_ids(store);
    let order = |ids: Vec<(String, Value)>| -> Vec<Value> {
        let (later, now): (Vec<_>, Vec<_>) =
            ids.into_iter().partition(|(id, _)| capped.contains(id));
        now.into_iter().chain(later).map(|(_, v)| v).collect()
    };
    let folders = all_folders(store)?
        .into_iter()
        .filter(|f| f.dirty && !f.rejected)
        .map(|f| {
            let wire = json!({
                "kind": "folder.upsert", "id": f.id, "nameStamp": f.name_stamp, "name": f.name,
                "positionStamp": f.position_stamp, "position": f.position,
                "deletedStamp": f.deleted_stamp, "deleted": f.deleted, "updatedAt": f.updated_at,
            });
            (f.id, wire)
        })
        .collect();
    let marks = all_bookmarks(store)?
        .into_iter()
        .filter(|b| b.dirty && !b.rejected)
        .map(|b| {
            let wire = json!({
                "kind": "bookmark.upsert", "id": b.id, "stamp": b.stamp, "folderId": b.folder_id,
                "surah": b.surah, "ayah": b.ayah, "endSurah": b.end_surah, "endAyah": b.end_ayah,
                "sourceId": b.source_id, "deleted": b.deleted, "updatedAt": b.updated_at,
            });
            (b.id, wire)
        })
        .collect();
    let mut out = order(folders);
    out.extend(order(marks));
    out.truncate(SYNC_PAGE);
    Ok(out)
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct FolderTombstone {
    id: String,
    name_stamp: Option<String>,
    position_stamp: Option<String>,
    deleted_stamp: Option<String>,
}

fn decode_tombstone(v: &Value) -> Option<FolderTombstone> {
    if !bool_true(v, "deleted") {
        return None;
    }
    Some(FolderTombstone {
        id: str_of(v, "id")?.to_owned(),
        name_stamp: opt_str(v, "nameStamp"),
        position_stamp: opt_str(v, "positionStamp"),
        deleted_stamp: opt_str(v, "deletedStamp"),
    })
}

fn apply_result(
    result: &Value,
    sent: Option<&Value>,
    capped: &mut HashSet<String>,
    folders: &mut BTreeMap<String, BookmarkFolder>,
    marks: &mut BTreeMap<String, Bookmark>,
    refused: &mut Vec<String>,
) {
    let Some(sent) = sent else {
        return;
    };
    let Some(id) = str_of(result, "id") else {
        return;
    };
    let status = str_of(result, "status").unwrap_or_default();
    capped.remove(id);
    if status == "capped" {
        capped.insert(id.to_owned());
        return;
    }
    let stamps = result.get("stamps").filter(|s| s.is_object());
    let stamp = |k: &str| stamps.and_then(|s| str_of(s, k));
    let held = stamps.is_some() && status != "rejected";
    if str_of(sent, "kind") == Some("bookmark.upsert") {
        let Some(mine) = marks.get_mut(id) else {
            return;
        };
        if held {
            mine.server_ack = ServerAck::Known;
        }
        if mine.stamp.as_deref() != str_of(sent, "stamp") {
            return;
        }
        match (status, stamps) {
            ("rejected", _) => mine.rejected = true,
            (_, None) => refused.push(id.to_owned()),
            (_, Some(_)) => {
                mine.stamp = lower_of(stamp("row"), &mine.stamp);
                mine.dirty = false;
                mine.rejected = false;
            }
        }
        return;
    }
    let Some(mine) = folders.get_mut(id) else {
        return;
    };
    if held {
        mine.server_ack = ServerAck::Known;
        mine.extra.remove(IMPORTED_FROM);
    }
    let unchanged = mine.name_stamp.as_deref() == str_of(sent, "nameStamp")
        && mine.position_stamp.as_deref() == str_of(sent, "positionStamp")
        && mine.deleted_stamp.as_deref() == str_of(sent, "deletedStamp");
    match (status, stamps) {
        ("rejected", _) => mine.rejected |= unchanged,
        (_, None) => {
            if unchanged {
                refused.push(id.to_owned());
            }
        }
        (_, Some(_)) => {
            let adopt = |k: &str, field: &str, local: &Option<String>| {
                if local.as_deref() == str_of(sent, field) {
                    lower_of(stamp(k), local)
                } else {
                    local.clone()
                }
            };
            mine.name_stamp = adopt("name", "nameStamp", &mine.name_stamp);
            mine.position_stamp = adopt("position", "positionStamp", &mine.position_stamp);
            mine.deleted_stamp = adopt("deleted", "deletedStamp", &mine.deleted_stamp);
            if unchanged {
                mine.dirty = false;
                mine.rejected = false;
            }
        }
    }
}

#[derive(Default)]
struct Resend {
    folders: Vec<(String, Vec<String>)>,
    marks: Vec<String>,
    orphans: Vec<(String, Option<String>)>,
}

impl Resend {
    fn is_empty(&self) -> bool {
        self.folders.is_empty() && self.marks.is_empty() && self.orphans.is_empty()
    }
}

fn died_in(folders: &BTreeMap<String, BookmarkFolder>, row: &Bookmark) -> bool {
    folders
        .get(&row.folder_id)
        .is_some_and(|f| died_with(f, row))
}

fn sort_refused(
    refused: Vec<String>,
    folders: &mut BTreeMap<String, BookmarkFolder>,
    marks: &mut BTreeMap<String, Bookmark>,
) -> Resend {
    let (folder_ids, mark_ids): (Vec<_>, Vec<_>) =
        refused.into_iter().partition(|id| folders.contains_key(id));
    let mut resend = Resend::default();
    for id in mark_ids {
        let keep = marks.get(&id).is_some_and(|b| {
            b.server_ack == ServerAck::Unseen && !b.deleted && !died_in(folders, b)
        });
        if keep {
            resend.marks.push(id);
        } else {
            marks.remove(&id);
        }
    }
    for id in folder_ids {
        let Some(folder) = folders.remove(&id) else {
            continue;
        };
        let members = marks.values().filter(|b| b.folder_id == id && !b.deleted);
        if folder.server_ack == ServerAck::Unseen && !folder.deleted {
            let members = members.map(|b| b.id.clone()).collect();
            resend.folders.push((id.clone(), members));
            folders.insert(id, folder);
            continue;
        }
        resend.orphans.extend(
            members
                .filter(|b| died_with(&folder, b))
                .map(|b| (b.id.clone(), b.stamp.clone())),
        );
    }
    resend
}

fn bury_orphans(
    store: &mut AppStore,
    orphans: &[(String, Option<String>)],
    marks: &mut BTreeMap<String, Bookmark>,
) -> Result<(), StoreError> {
    for (id, seen) in orphans {
        let Some(mark) = marks.get(id).filter(|b| b.stamp == *seen) else {
            continue;
        };
        if mark.server_ack == ServerAck::Unseen {
            marks.remove(id);
            continue;
        }
        let stamp = store.stamp()?;
        if let Some(mark) = marks.get_mut(id) {
            mark.stamp = stamp;
            mark.deleted = true;
            mark.dirty = true;
        }
    }
    Ok(())
}

fn rekey_imported(
    store: &mut AppStore,
    old_id: &str,
    members: &[String],
    folders: &mut BTreeMap<String, BookmarkFolder>,
    marks: &mut BTreeMap<String, Bookmark>,
) -> Result<(), StoreError> {
    let Some(mut folder) = folders.remove(old_id) else {
        return Ok(());
    };
    let backup = str_of(&Value::Object(folder.extra.clone()), IMPORTED_FROM)
        .unwrap_or_default()
        .to_owned();
    let derived = reimported_folder_id(store.account_id(), &backup);
    folder.id = if old_id == backup && !folders.contains_key(&derived) {
        derived
    } else {
        folder.extra.remove(IMPORTED_FROM);
        store.new_id()
    };
    let stamp = store.stamp()?;
    folder.name_stamp.clone_from(&stamp);
    if folder.position_stamp.is_some() {
        folder.position_stamp = stamp;
    }
    folder.deleted_stamp = None;
    folder.dirty = true;
    folder.rejected = false;
    for id in members {
        let Some(mark) = marks.get_mut(id).filter(|b| !b.deleted) else {
            continue;
        };
        mark.folder_id.clone_from(&folder.id);
        mark.stamp = store.stamp()?;
        mark.dirty = true;
        mark.rejected = false;
    }
    folders.insert(folder.id.clone(), folder);
    Ok(())
}

fn restamp_refused(
    store: &mut AppStore,
    resend: &Resend,
    folders: &mut BTreeMap<String, BookmarkFolder>,
    marks: &mut BTreeMap<String, Bookmark>,
) -> Result<(), StoreError> {
    bury_orphans(store, &resend.orphans, marks)?;
    for (folder_id, members) in &resend.folders {
        let Some(folder) = folders
            .get_mut(folder_id)
            .filter(|f| f.server_ack == ServerAck::Unseen && !f.deleted)
        else {
            continue;
        };
        if folder.extra.contains_key(IMPORTED_FROM) {
            rekey_imported(store, folder_id, members, folders, marks)?;
            continue;
        }
        let stamp = store.stamp()?;
        folder.name_stamp.clone_from(&stamp);
        if folder.position_stamp.is_some() {
            folder.position_stamp.clone_from(&stamp);
        }
        if folder.deleted_stamp.is_some() {
            folder.deleted_stamp = stamp;
        }
        folder.server_ack = ServerAck::Resent;
        folder.dirty = true;
        folder.rejected = false;
        for id in members {
            let Some(mark) = marks.get_mut(id).filter(|b| !b.deleted) else {
                continue;
            };
            mark.folder_id.clone_from(folder_id);
            mark.stamp = store.stamp()?;
            mark.dirty = true;
            mark.rejected = false;
            if resend.marks.contains(id) {
                mark.server_ack = ServerAck::Resent;
            }
        }
    }
    for id in &resend.marks {
        let Some(mark) = marks.get(id).filter(|b| b.server_ack == ServerAck::Unseen) else {
            continue;
        };
        if died_in(folders, mark) {
            marks.remove(id);
            continue;
        }
        let stamp = store.stamp()?;
        if let Some(mark) = marks.get_mut(id) {
            mark.stamp = stamp;
            mark.server_ack = ServerAck::Resent;
            mark.dirty = true;
        }
    }
    Ok(())
}

struct Pushed {
    resend: Resend,
    progressed: bool,
}

fn take_results(
    store: &mut AppStore,
    round: &Value,
    sent: &[Value],
    folders: &mut BTreeMap<String, BookmarkFolder>,
    marks: &mut BTreeMap<String, Bookmark>,
) -> Pushed {
    let sent_by_id: HashMap<&str, &Value> = sent
        .iter()
        .filter_map(|s| Some((str_of(s, "id")?, s)))
        .collect();
    let mut capped = capped_ids(store);
    let mut refused = Vec::new();
    let mut progressed = false;
    for result in round
        .get("results")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        progressed |= matches!(str_of(result, "status"), Some("applied" | "superseded"));
        let sent_row = str_of(result, "id").and_then(|id| sent_by_id.get(id).copied());
        apply_result(result, sent_row, &mut capped, folders, marks, &mut refused);
    }
    store
        .sync_memory
        .capped
        .insert(SyncDomain::Bookmarks, capped);
    Pushed {
        resend: sort_refused(refused, folders, marks),
        progressed,
    }
}

fn trim_tombstones<T: Clone>(
    rows: Vec<T>,
    spare: impl Fn(&T) -> bool,
    updated: impl Fn(&T) -> String,
) -> Vec<T> {
    let mut tombstones: Vec<(String, usize)> = rows
        .iter()
        .enumerate()
        .filter(|(_, r)| spare(r))
        .map(|(i, r)| (updated(r), i))
        .collect();
    if tombstones.len() <= TOMBSTONE_CAP {
        return rows;
    }
    tombstones.sort();
    let dropped: HashSet<usize> = tombstones[..tombstones.len() - TOMBSTONE_CAP]
        .iter()
        .map(|(_, i)| *i)
        .collect();
    rows.into_iter()
        .enumerate()
        .filter(|(i, _)| !dropped.contains(i))
        .map(|(_, r)| r)
        .collect()
}

pub(crate) fn apply_round(
    store: &mut AppStore,
    round: &Value,
    sent: &[Value],
) -> Result<RoundApplied, StoreError> {
    let folders_raw = round.get("folders").and_then(Value::as_array);
    let marks_raw = round.get("bookmarks").and_then(Value::as_array);
    let (Some(folders_raw), Some(marks_raw)) = (folders_raw, marks_raw) else {
        return Err(StoreError::Unreadable(
            "bookmarks sync returned an unreadable round".into(),
        ));
    };
    store.writable()?;
    let meta = PageMeta::decode(round);
    if let Some(server) = meta.server_time {
        store.on_server_time(server);
    }
    let conn = store.owner_conn();
    let position = Position::load(conn, SyncDomain::Bookmarks)?;
    let verdict = PageVerdict::of(&position, &meta);
    let before_folders: Vec<BookmarkFolder> = load_all(conn)?;
    let before_marks: Vec<Bookmark> = load_all(conn)?;
    let mut folders: BTreeMap<String, BookmarkFolder> = before_folders
        .iter()
        .map(|f| (f.id.clone(), f.clone()))
        .collect();
    let mut marks: BTreeMap<String, Bookmark> = before_marks
        .iter()
        .map(|b| (b.id.clone(), b.clone()))
        .collect();

    let pushed = take_results(store, round, sent, &mut folders, &mut marks);
    let sweeping = verdict.sweeping(&position);
    let mut arrived: Vec<String> = Vec::new();
    for row in folders_raw.iter().filter_map(decode_folder) {
        for stamp in [&row.name_stamp, &row.position_stamp, &row.deleted_stamp] {
            store.observe(stamp.as_deref());
        }
        arrived.push(row.id.clone());
        let merged = match folders.get(&row.id) {
            Some(mine) => merge_folder_row(mine, &row),
            None => row,
        };
        folders.insert(merged.id.clone(), merged);
    }
    for tombstone in folders_raw.iter().filter_map(decode_tombstone) {
        store.observe(tombstone.deleted_stamp.as_deref());
        let Some(mine) = folders.get_mut(&tombstone.id) else {
            continue;
        };
        if compare_stamps(
            mine.deleted_stamp.as_deref(),
            tombstone.deleted_stamp.as_deref(),
        )
        .is_gt()
        {
            continue;
        }
        mine.server_ack = ServerAck::Known;
        mine.deleted = true;
        mine.deleted_stamp = tombstone.deleted_stamp;
        mine.name_stamp = tombstone.name_stamp.or(mine.name_stamp.take());
        mine.position_stamp = tombstone.position_stamp.or(mine.position_stamp.take());
    }
    for row in marks_raw.iter().filter_map(decode_bookmark) {
        store.observe(row.stamp.as_deref());
        arrived.push(row.id.clone());
        let merged = match marks.get(&row.id) {
            Some(mine) => merge_bookmark_row(mine, &row),
            None => row,
        };
        marks.insert(merged.id.clone(), merged);
    }

    restamp_refused(store, &pushed.resend, &mut folders, &mut marks)?;
    if verdict.restored {
        folders.values_mut().for_each(|f| f.dirty = true);
        marks.values_mut().for_each(|b| b.dirty = true);
    }
    let completes = verdict.completes_full_pull(&position, &meta);
    if sweeping && completes {
        let mut pulled = pulled_ids(store.owner_conn(), SyncDomain::Bookmarks)?;
        pulled.extend(arrived.iter().cloned());
        folders.retain(|id, f| f.dirty || f.deleted || pulled.contains(id));
        marks.retain(|id, b| b.dirty || b.deleted || pulled.contains(id));
    }

    let after_folders = trim_tombstones(
        folders.into_values().collect(),
        |f: &BookmarkFolder| f.deleted && !f.dirty,
        |f| f.updated_at.clone(),
    );
    let after_marks = trim_tombstones(
        marks.into_values().collect(),
        |b: &Bookmark| b.deleted && !b.dirty,
        |b| b.updated_at.clone(),
    );
    let next = verdict.next(&position, &meta);
    let result = in_tx(store.owner_conn(), |tx| {
        save_diff(tx, &before_folders, &after_folders)?;
        save_diff(tx, &before_marks, &after_marks)?;
        if verdict.reset() || completes {
            forget_pulled(tx, SyncDomain::Bookmarks)?;
        } else if sweeping {
            for id in &arrived {
                mark_pulled(tx, SyncDomain::Bookmarks, id)?;
            }
        }
        next.save(tx, SyncDomain::Bookmarks)
    });
    store.track(result)?;
    store.persist_clock()?;
    store.mark_seen()?;

    let more_dirty = sent.len() >= SYNC_PAGE && pushed.progressed && !dirty_rows(store)?.is_empty();
    let behind = completes && next.since < meta.latest_rev;
    Ok(RoundApplied {
        more: verdict.reset() || meta.more || behind || more_dirty || !pushed.resend.is_empty(),
        settings: Vec::new(),
    })
}

pub(crate) fn apply_pushed(
    store: &mut AppStore,
    round: &Value,
    sent: &[Value],
) -> Result<RoundApplied, StoreError> {
    store.writable()?;
    if let Some(server) = PageMeta::decode(round).server_time {
        store.on_server_time(server);
    }
    let conn = store.owner_conn();
    let before_folders: Vec<BookmarkFolder> = load_all(conn)?;
    let before_marks: Vec<Bookmark> = load_all(conn)?;
    let mut folders: BTreeMap<String, BookmarkFolder> = before_folders
        .iter()
        .map(|f| (f.id.clone(), f.clone()))
        .collect();
    let mut marks: BTreeMap<String, Bookmark> = before_marks
        .iter()
        .map(|b| (b.id.clone(), b.clone()))
        .collect();
    let pushed = take_results(store, round, sent, &mut folders, &mut marks);
    restamp_refused(store, &pushed.resend, &mut folders, &mut marks)?;
    let after_folders: Vec<BookmarkFolder> = folders.into_values().collect();
    let after_marks: Vec<Bookmark> = marks.into_values().collect();
    let result = in_tx(store.owner_conn(), |tx| {
        save_diff(tx, &before_folders, &after_folders)?;
        save_diff(tx, &before_marks, &after_marks)
    });
    store.track(result)?;
    store.persist_clock()?;
    store.mark_seen()?;
    let more_dirty = sent.len() >= SYNC_PAGE && pushed.progressed && !dirty_rows(store)?.is_empty();
    Ok(RoundApplied {
        more: more_dirty || !pushed.resend.is_empty(),
        settings: Vec::new(),
    })
}

pub(crate) fn absorb_local(store: &mut AppStore) -> Result<usize, StoreError> {
    let local_folders: Vec<BookmarkFolder> = load_all(store.local_conn())?;
    let local_marks: Vec<Bookmark> = load_all(store.local_conn())?;
    if local_folders.is_empty() && local_marks.is_empty() {
        return Ok(0);
    }
    let local_default = default_folder_id_for(None);
    let account_default = default_folder_id(store);
    let at = |iso: &str| ms_from_iso(iso).unwrap_or(0);
    let mut incoming_folders = Vec::new();
    for folder in &local_folders {
        if folder.is_default {
            if folder.name != DEFAULT_FOLDER_NAME {
                let stamp = store.stamp_at(at(&folder.updated_at))?;
                incoming_folders.push(BookmarkFolder {
                    name: folder.name.clone(),
                    updated_at: folder.updated_at.clone(),
                    name_stamp: stamp,
                    dirty: true,
                    ..seed_default(account_default.clone())
                });
            }
            continue;
        }
        let stamp = store.stamp_at(at(&folder.updated_at))?;
        let deleted_stamp = match folder.extra.contains_key(IMPORTED_FROM) {
            true => stamp.clone(),
            false => folder.deleted_stamp.clone(),
        };
        incoming_folders.push(BookmarkFolder {
            name_stamp: stamp.clone(),
            deleted_stamp,
            position_stamp: stamp,
            dirty: true,
            server_ack: ServerAck::Unseen,
            ..folder.clone()
        });
    }
    let mut incoming_marks = Vec::new();
    for row in &local_marks {
        let stamp = store.stamp_at(at(&row.updated_at))?;
        let folder_id = if row.folder_id == local_default {
            account_default.clone()
        } else {
            row.folder_id.clone()
        };
        incoming_marks.push(Bookmark {
            folder_id,
            stamp,
            dirty: true,
            server_ack: ServerAck::Unseen,
            ..row.clone()
        });
    }
    let conn = store.owner_conn();
    let before_folders: Vec<BookmarkFolder> = load_all(conn)?;
    let before_marks: Vec<Bookmark> = load_all(conn)?;
    let merge_into = |before: &[BookmarkFolder], incoming: Vec<BookmarkFolder>| {
        let mut by_id: BTreeMap<String, BookmarkFolder> =
            before.iter().map(|f| (f.id.clone(), f.clone())).collect();
        for row in incoming {
            let merged = match by_id.get(&row.id) {
                Some(mine) => merge_folder_row(mine, &row),
                None => row,
            };
            by_id.insert(merged.id.clone(), merged);
        }
        by_id.into_values().collect::<Vec<_>>()
    };
    let after_folders = merge_into(&before_folders, incoming_folders);
    let mut by_id: BTreeMap<String, Bookmark> = before_marks
        .iter()
        .map(|b| (b.id.clone(), b.clone()))
        .collect();
    for row in incoming_marks {
        let merged = match by_id.get(&row.id) {
            Some(mine) => merge_bookmark_row(mine, &row),
            None => row,
        };
        by_id.insert(merged.id.clone(), merged);
    }
    let after_marks: Vec<Bookmark> = by_id.into_values().collect();
    let result = in_tx(conn, |tx| {
        save_diff(tx, &before_folders, &after_folders)?;
        save_diff(tx, &before_marks, &after_marks)
    });
    store.track(result)?;
    let local = store.local_conn();
    let result = in_tx(local, |tx| {
        delete_domain(tx, BookmarkFolder::DOMAIN)?;
        delete_domain(tx, Bookmark::DOMAIN)?;
        super::rows::kv_remove(tx, LAST_FOLDER_KEY)
    });
    store.track(result)?;
    Ok(local_marks.len())
}

pub(crate) fn folder_export(f: &BookmarkFolder) -> Value {
    json!({
        "id": f.id, "name": f.name, "isDefault": f.is_default, "position": opt_json(f.position),
        "createdAt": f.created_at, "updatedAt": f.updated_at,
    })
}

pub(crate) fn bookmark_export(b: &Bookmark) -> Value {
    json!({
        "id": b.id, "folderId": b.folder_id, "surah": b.surah, "ayah": b.ayah,
        "endSurah": b.end_surah, "endAyah": b.end_ayah, "sourceId": b.source_id,
        "createdAt": b.created_at, "updatedAt": b.updated_at,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::test_support::memory_store;

    #[test]
    fn default_folder_ids_match_the_server() {
        assert_eq!(
            default_folder_id_for(Some(1)),
            "9c314774-c392-5a9a-b569-79b8e7e31226"
        );
        assert_eq!(
            default_folder_id_for(None),
            "e520c7f8-36a1-5ef3-8a07-7a2c672d0d76"
        );
    }

    #[test]
    fn signed_out_folders_and_toggles() {
        let (mut store, _) = memory_store(1);
        assert_eq!(folders(&store).unwrap().len(), 1);
        let ToggleResult::Added { folder, .. } = toggle(&mut store, 2, 255, None).unwrap() else {
            panic!("expected add");
        };
        assert!(folder.is_default);
        let work = create_folder(&mut store, "  Work ").unwrap().unwrap();
        assert_eq!(work.name, "Work");
        set_in_folder(&mut store, 2, 255, &work.id, true, None).unwrap();
        assert_eq!(folders_of(&store, 2, 255).unwrap().len(), 2);
        assert_eq!(target_folder(&store).unwrap().id, work.id);
        let ToggleResult::Removed { bookmarks: gone } = toggle(&mut store, 2, 255, None).unwrap()
        else {
            panic!("expected remove");
        };
        assert_eq!(gone.len(), 2);
        assert!(!is_bookmarked(&store, 2, 255).unwrap());
        restore(&mut store, &gone).unwrap();
        assert_eq!(folders_of(&store, 2, 255).unwrap().len(), 2);
        let deleted = delete_folder(&mut store, &work.id).unwrap().unwrap();
        assert_eq!(deleted.bookmarks.len(), 1);
        let default_id = default_folder_id(&store);
        assert!(delete_folder(&mut store, &default_id).unwrap().is_none());
        restore_folder(&mut store, &deleted).unwrap();
        assert_eq!(count_in(&store, &work.id).unwrap(), 1);
        let default_row = rows_for(&store, 2, 255)
            .unwrap()
            .into_iter()
            .find(|b| b.folder_id != work.id)
            .unwrap();
        move_to_folder(&mut store, &default_row.id, &work.id).unwrap();
        assert_eq!(rows_for(&store, 2, 255).unwrap().len(), 1);
    }

    #[test]
    fn removing_a_verse_removes_every_row_that_holds_it() {
        let (mut store, _) = memory_store(3);
        store.sign_in(1, "dev").unwrap();
        let work = create_folder(&mut store, "Work").unwrap().unwrap();
        let twin = |store: &mut AppStore| {
            let ToggleResult::Added { bookmark, .. } = toggle(store, 1, 1, None).unwrap() else {
                panic!("expected add");
            };
            let copy = Bookmark {
                id: store.new_id(),
                ..bookmark.clone()
            };
            save(store.owner_conn(), &copy).unwrap();
            bookmark
        };
        twin(&mut store);
        toggle(&mut store, 1, 1, None).unwrap();
        assert!(!is_bookmarked(&store, 1, 1).unwrap());

        twin(&mut store);
        let shown = rows_for(&store, 1, 1).unwrap().remove(0);
        remove(&mut store, &shown.id).unwrap();
        assert!(!is_bookmarked(&store, 1, 1).unwrap());

        let added = twin(&mut store);
        let shown = rows_for(&store, 1, 1).unwrap().remove(0);
        move_to_folder(&mut store, &shown.id, &work.id).unwrap();
        assert_eq!(
            folders_of(&store, 1, 1).unwrap(),
            HashSet::from([work.id.clone()])
        );
        set_in_folder(&mut store, 1, 1, &added.folder_id, true, None).unwrap();
        set_in_folder(&mut store, 1, 1, &work.id, false, None).unwrap();
        assert_eq!(
            folders_of(&store, 1, 1).unwrap(),
            HashSet::from([added.folder_id])
        );
    }

    #[test]
    fn a_tombstone_beats_the_live_copy_at_equal_stamps_and_unknown_fields_survive() {
        let (mut store, _) = memory_store(2);
        store.sign_in(1, "dev").unwrap();
        let ToggleResult::Added { bookmark, .. } = toggle(&mut store, 1, 1, None).unwrap() else {
            panic!()
        };
        let mut record = bookmark.encode();
        record.row["futureField"] = json!({"x": 1});
        super::super::rows::put(store.owner_conn(), Bookmark::DOMAIN, &record).unwrap();
        let live = all_bookmarks(&store).unwrap().remove(0);
        assert_eq!(live.extra.get("futureField"), Some(&json!({"x": 1})));
        let dead = Bookmark {
            deleted: true,
            ..live.clone()
        };
        assert!(merge_bookmark_row(&live, &dead).deleted);
        assert!(merge_bookmark_row(&dead, &live).deleted);
        assert!(
            merge_bookmark_row(&live, &dead)
                .extra
                .contains_key("futureField")
        );
    }
}
