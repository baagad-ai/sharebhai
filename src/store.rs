//! Saved history: a small SQLite file in the user's data folder.
//!
//! Items, pins, boards and settings live here, not in memory. The schema has a
//! version (PRAGMA user_version) and forward-only migrations; a file written by
//! a newer sharebhai is refused rather than guessed at.
//!
//! Calls block, behind one mutex. The server runs them on the blocking pool
//! (`spawn_blocking`), never on an async worker.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use rusqlite::{Connection, OptionalExtension, params};

use crate::core::{Direction, FileInfo, Item};

/// Forward migrations. Index n upgrades a file from version n to n + 1.
/// Never edit one that has shipped; add a new one.
const MIGRATIONS: &[&str] = &[
    // 1: items and settings. `kind` leaves room for files later.
    "CREATE TABLE items (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        direction TEXT NOT NULL,
        kind TEXT NOT NULL DEFAULT 'text',
        text TEXT NOT NULL,
        from_device TEXT,
        created_at INTEGER NOT NULL,
        pinned INTEGER NOT NULL DEFAULT 0
    );
    CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);",
    // 2: boards, and the indexes that retention, pins and boards use.
    "ALTER TABLE items ADD COLUMN board TEXT;
    CREATE INDEX items_created ON items (created_at);
    CREATE INDEX items_pinned ON items (pinned) WHERE pinned = 1;
    CREATE INDEX items_board ON items (board) WHERE board IS NOT NULL;",
    // 3: files. A file item keeps its name, size, type, where it is on disk,
    // its state (receiving, sending, offered, done), a cached thumbnail and the
    // device it is for or from. The file itself is never owned by this table.
    "ALTER TABLE items ADD COLUMN path TEXT;
    ALTER TABLE items ADD COLUMN name TEXT;
    ALTER TABLE items ADD COLUMN size INTEGER;
    ALTER TABLE items ADD COLUMN mime TEXT;
    ALTER TABLE items ADD COLUMN state TEXT;
    ALTER TABLE items ADD COLUMN thumb TEXT;
    ALTER TABLE items ADD COLUMN device_id TEXT;
    CREATE INDEX items_kind ON items (kind);",
    "CREATE TABLE devices (
        id TEXT PRIMARY KEY,
        name TEXT NOT NULL,
        token_hash TEXT NOT NULL UNIQUE,
        paired_at INTEGER NOT NULL,
        last_origin TEXT NOT NULL DEFAULT '',
        last_seen INTEGER
    );",
    // 5: whether a device's name came from the phone itself (true) or was
    // typed by a person on the PC. Every name saved before renaming existed
    // was automatic.
    "ALTER TABLE devices ADD COLUMN name_auto INTEGER NOT NULL DEFAULT 0;
    UPDATE devices SET name_auto = 1;",
];

pub const SCHEMA_VERSION: u32 = MIGRATIONS.len() as u32;
pub const MAX_BOARD_CHARS: usize = 40;
/// Most ids one request may name.
pub const MAX_IDS: usize = 10_000;

/// Where the history file lives: next to the CA, in sharebhai's data folder.
/// SHAREBHAI_DATA_DIR overrides it (used to run a second copy for testing).
pub fn default_path() -> Option<PathBuf> {
    let base = match std::env::var_os("SHAREBHAI_DATA_DIR") {
        Some(d) if !d.is_empty() => PathBuf::from(d),
        _ => dirs::data_dir()?.join("sharebhai"),
    };
    Some(base.join("history.db"))
}

pub struct Store {
    conn: Mutex<Connection>,
    /// The folder the history file lives in (None for an in-memory store).
    dir: Option<PathBuf>,
    /// Counts every write to `items`; a cached overview is good while it matches.
    generation: AtomicU64,
    overview: Mutex<Option<Cached>>,
}

struct Cached {
    generation: u64,
    latest: usize,
    since: u64,
    data: Arc<Overview>,
}

/// What the PC page's snapshot needs from history, read together and kept
/// until the next write to `items`.
#[derive(Debug)]
pub struct Overview {
    pub feed: Arc<crate::core::facts::Feed>,
    pub boards: Vec<(String, u64)>,
    pub counts: Counts,
    pub today: u64,
}

/// Everything the server needs to serve or open a saved file, by history id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedDevice {
    pub id: String,
    pub name: String,
    pub token_hash: String,
    pub paired_at: u64,
    pub last_origin: String,
    pub last_seen: Option<u64>,
    pub name_auto: bool,
}

#[derive(Clone, Debug)]
pub struct FileRef {
    pub id: u64,
    pub path: PathBuf,
    pub name: String,
    pub mime: String,
    pub size: u64,
    pub state: String,
    pub direction: Direction,
    pub device_id: Option<String>,
    pub thumb: Option<PathBuf>,
}

#[derive(Clone, Debug, Default)]
pub struct Query {
    /// Substring to find in the text or the device name. Empty means no filter.
    pub q: Option<String>,
    pub board: Option<String>,
    pub pinned_only: bool,
    /// Keyset paging: only items older than this id.
    pub before: Option<u64>,
    pub limit: usize,
    pub filter: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Counts {
    pub pinned: u64,
    /// Files kept on the island shelf.
    pub shelf: u64,
    pub total: u64,
    /// Items history clearing and retention can remove (not pinned, not on the shelf).
    pub unpinned: u64,
}

/// "link" for one whole http(s) address, otherwise "text".
pub fn kind_of(text: &str) -> &'static str {
    let t = text.trim();
    let lower = t.get(..8).unwrap_or(t).to_ascii_lowercase();
    let scheme = lower.starts_with("http://") || lower.starts_with("https://");
    if scheme && !t.chars().any(char::is_whitespace) {
        "link"
    } else {
        "text"
    }
}

/// A board name as stored: trimmed, no control characters, at most 40 chars.
/// None means "no board".
pub fn clean_board(raw: &str) -> Option<String> {
    let s: String = raw.chars().filter(|c| !c.is_control()).collect();
    let s: String = s.trim().chars().take(MAX_BOARD_CHARS).collect();
    let s = s.trim().to_string();
    (!s.is_empty()).then_some(s)
}

fn like_pattern(q: &str) -> String {
    let mut p = String::with_capacity(q.len() + 2);
    p.push('%');
    for c in q.chars() {
        if matches!(c, '\\' | '%' | '_') {
            p.push('\\');
        }
        p.push(c);
    }
    p.push('%');
    p
}

const COLS: &str = "id, direction, kind, text, from_device, created_at, pinned, board, device_id, name, size, mime, state, thumb";

fn row_item(r: &rusqlite::Row<'_>) -> rusqlite::Result<Item> {
    let direction: String = r.get(1)?;
    let kind: String = r.get(2)?;
    Ok(Item {
        id: r.get::<_, i64>(0)? as u64,
        direction: if direction == "phone->pc" {
            Direction::PhoneToPc
        } else {
            Direction::PcToPhone
        },
        kind: match kind.as_str() {
            "link" => "link",
            "file" => "file",
            _ => "text",
        },
        text: r.get(3)?,
        from_device: r.get(4)?,
        created_at: r.get::<_, i64>(5)? as u64,
        pinned: r.get::<_, i64>(6)? != 0,
        board: r.get(7)?,
        device_id: r.get(8)?,
        file: if kind == "file" {
            Some(FileInfo {
                name: r.get::<_, Option<String>>(9)?.unwrap_or_default(),
                size: r.get::<_, Option<i64>>(10)?.unwrap_or(0) as u64,
                mime: r.get::<_, Option<String>>(11)?.unwrap_or_default(),
                state: r.get::<_, Option<String>>(12)?.unwrap_or_default(),
                thumb: r.get::<_, Option<String>>(13)?.is_some(),
            })
        } else {
            None
        },
    })
}

fn ids_json(ids: &[u64]) -> String {
    serde_json::to_string(ids).unwrap_or_else(|_| "[]".into())
}

fn migrate(conn: &mut Connection) -> Result<(), String> {
    let found: u32 = conn
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .map_err(|e| e.to_string())?;
    if found > SCHEMA_VERSION {
        return Err(format!(
            "The history file is version {found}, newer than this sharebhai understands ({SCHEMA_VERSION}). Update sharebhai."
        ));
    }
    for v in found..SCHEMA_VERSION {
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        tx.execute_batch(MIGRATIONS[v as usize])
            .map_err(|e| format!("history migration {} failed: {e}", v + 1))?;
        tx.pragma_update(None, "user_version", v + 1)
            .map_err(|e| e.to_string())?;
        tx.commit().map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn window_on(
    db: &Connection,
    latest: usize,
    device_id: Option<&str>,
) -> rusqlite::Result<Vec<Item>> {
    let mut st = db.prepare_cached(&format!(
        "SELECT {COLS} FROM items
         WHERE (?2 IS NULL OR kind != 'file' OR device_id = ?2)
           AND (pinned = 1 OR id IN (
                SELECT id FROM items
                WHERE ?2 IS NULL OR kind != 'file' OR device_id = ?2
                ORDER BY id DESC LIMIT ?1))
         ORDER BY id"
    ))?;
    st.query_map(params![latest as i64, device_id], row_item)?
        .collect()
}

fn count_since_on(db: &Connection, since: u64) -> rusqlite::Result<u64> {
    db.prepare_cached("SELECT COUNT(*) FROM items WHERE created_at >= ?1")?
        .query_row([since as i64], |r| r.get::<_, i64>(0))
        .map(|n| n as u64)
}

fn counts_on(db: &Connection) -> rusqlite::Result<Counts> {
    db.prepare_cached(
        "SELECT COUNT(*),
                COALESCE(SUM(pinned = 0 AND state IS NOT 'shelf'), 0),
                COALESCE(SUM(pinned = 1), 0),
                COALESCE(SUM(state = 'shelf'), 0)
         FROM items",
    )?
    .query_row([], |r| {
        Ok(Counts {
            total: r.get::<_, i64>(0)? as u64,
            unpinned: r.get::<_, i64>(1)? as u64,
            pinned: r.get::<_, i64>(2)? as u64,
            shelf: r.get::<_, i64>(3)? as u64,
        })
    })
}

fn boards_on(db: &Connection) -> rusqlite::Result<Vec<(String, u64)>> {
    let mut st = db.prepare_cached(
        "SELECT board, COUNT(*) FROM items WHERE board IS NOT NULL GROUP BY board ORDER BY board COLLATE NOCASE",
    )?;
    st.query_map([], |r| Ok((r.get(0)?, r.get::<_, i64>(1)? as u64)))?
        .collect()
}

impl Store {
    /// Open or create the file, in WAL mode, and bring it to the current schema.
    pub fn open(path: &Path) -> Result<Store, String> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        let conn = Connection::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Self::init(conn, true)
    }

    /// A throwaway store for tests and for when the file cannot be opened.
    pub fn memory() -> Store {
        let conn = Connection::open_in_memory().expect("in-memory sqlite");
        Self::init(conn, false).expect("fresh schema")
    }

    fn init(mut conn: Connection, wal: bool) -> Result<Store, String> {
        conn.busy_timeout(std::time::Duration::from_secs(3))
            .map_err(|e| e.to_string())?;
        if wal {
            conn.pragma_update(None, "journal_mode", "WAL")
                .map_err(|e| e.to_string())?;
            conn.pragma_update(None, "synchronous", "NORMAL")
                .map_err(|e| e.to_string())?;
        }
        migrate(&mut conn)?;
        let dir = conn
            .path()
            .filter(|p| !p.is_empty())
            .and_then(|p| Path::new(p).parent().map(Path::to_path_buf));
        Ok(Store {
            conn: Mutex::new(conn),
            dir,
            generation: AtomicU64::new(0),
            overview: Mutex::new(None),
        })
    }

    pub fn dir(&self) -> Option<&Path> {
        self.dir.as_deref()
    }

    fn db(&self) -> MutexGuard<'_, Connection> {
        self.conn.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn write<T>(&self, f: impl FnOnce(&Connection) -> rusqlite::Result<T>) -> rusqlite::Result<T> {
        let db = self.db();
        let out = f(&db);
        self.generation.fetch_add(1, Ordering::Release);
        out
    }

    pub fn version(&self) -> u32 {
        self.db()
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap_or(0)
    }

    pub fn insert(
        &self,
        direction: Direction,
        text: &str,
        from: Option<&str>,
        at: u64,
    ) -> rusqlite::Result<Item> {
        let dir = match direction {
            Direction::PhoneToPc => "phone->pc",
            Direction::PcToPhone => "pc->phone",
        };
        let kind = kind_of(text);
        let id = self.write(|db| {
            db.prepare_cached(
                "INSERT INTO items (direction, kind, text, from_device, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            )?
            .execute(params![dir, kind, text, from, at as i64])?;
            Ok(db.last_insert_rowid() as u64)
        })?;
        Ok(Item {
            id,
            direction,
            kind,
            text: text.to_string(),
            created_at: at,
            from_device: from.map(str::to_string),
            pinned: false,
            board: None,
            device_id: None,
            file: None,
        })
    }

    /// Add a file item. `path` is where the bytes are (or will be, while a
    /// transfer is under way); `device_name` is the phone it came from or goes to.
    #[allow(clippy::too_many_arguments)]
    pub fn insert_file(
        &self,
        direction: Direction,
        name: &str,
        size: u64,
        mime: &str,
        path: &Path,
        state: &str,
        device: Option<(&str, &str)>,
        at: u64,
    ) -> rusqlite::Result<Item> {
        let dir = match direction {
            Direction::PhoneToPc => "phone->pc",
            Direction::PcToPhone => "pc->phone",
        };
        let (device_id, device_name) = device.unzip();
        let id = self.write(|db| {
            db.prepare_cached(
                "INSERT INTO items (direction, kind, text, from_device, created_at, path, name, size, mime, state, device_id)
                 VALUES (?1, 'file', ?2, ?3, ?4, ?5, ?2, ?6, ?7, ?8, ?9)",
            )?
            .execute(params![
                dir,
                name,
                device_name,
                at as i64,
                path.to_string_lossy(),
                size as i64,
                mime,
                state,
                device_id
            ])?;
            Ok(db.last_insert_rowid() as u64)
        })?;
        Ok(Item {
            id,
            direction,
            kind: "file",
            text: name.to_string(),
            created_at: at,
            from_device: device_name.map(str::to_string),
            pinned: false,
            board: None,
            device_id: device_id.map(str::to_string),
            file: Some(FileInfo {
                name: name.to_string(),
                size,
                mime: mime.to_string(),
                state: state.to_string(),
                thumb: false,
            }),
        })
    }

    pub fn file_ref(&self, id: u64) -> rusqlite::Result<Option<FileRef>> {
        self.db()
            .prepare_cached(
                "SELECT id, path, name, mime, size, state, direction, device_id, thumb
                 FROM items WHERE id = ?1 AND kind = 'file'",
            )?
            .query_row([id as i64], |r| {
                let direction: String = r.get(6)?;
                Ok(FileRef {
                    id: r.get::<_, i64>(0)? as u64,
                    path: PathBuf::from(r.get::<_, Option<String>>(1)?.unwrap_or_default()),
                    name: r.get::<_, Option<String>>(2)?.unwrap_or_default(),
                    mime: r.get::<_, Option<String>>(3)?.unwrap_or_default(),
                    size: r.get::<_, Option<i64>>(4)?.unwrap_or(0) as u64,
                    state: r.get::<_, Option<String>>(5)?.unwrap_or_default(),
                    direction: if direction == "phone->pc" {
                        Direction::PhoneToPc
                    } else {
                        Direction::PcToPhone
                    },
                    device_id: r.get(7)?,
                    thumb: r.get::<_, Option<String>>(8)?.map(PathBuf::from),
                })
            })
            .optional()
    }

    /// A received file is complete: its final place, name and size.
    pub fn finish_file(&self, id: u64, path: &Path, name: &str, size: u64) -> rusqlite::Result<()> {
        self.write(|db| {
            db.prepare_cached(
                "UPDATE items SET path = ?2, name = ?3, text = ?3, size = ?4, state = 'done' WHERE id = ?1",
            )?
            .execute(params![id as i64, path.to_string_lossy(), name, size as i64])
            .map(|_| ())
        })
    }

    pub fn set_file_state(&self, id: u64, state: &str) -> rusqlite::Result<()> {
        self.write(|db| {
            db.prepare_cached("UPDATE items SET state = ?2 WHERE id = ?1 AND kind = 'file'")?
                .execute(params![id as i64, state])
                .map(|_| ())
        })
    }

    pub fn set_thumb(&self, id: u64, thumb: &Path) -> rusqlite::Result<()> {
        self.write(|db| {
            db.prepare_cached("UPDATE items SET thumb = ?2 WHERE id = ?1")?
                .execute(params![id as i64, thumb.to_string_lossy()])
                .map(|_| ())
        })
    }

    /// Every item id, to sweep thumbnails of deleted items.
    pub fn all_ids(&self) -> rusqlite::Result<std::collections::HashSet<u64>> {
        let db = self.db();
        let mut st = db.prepare("SELECT id FROM items")?;
        st.query_map([], |r| r.get::<_, i64>(0).map(|i| i as u64))?
            .collect()
    }

    /// After a crash: transfers that were mid-way cannot continue. A receive is
    /// dropped (its half file is returned so it can be deleted); a send goes
    /// back to waiting so the phone can ask again.
    pub fn recover_transfers(&self) -> rusqlite::Result<Vec<PathBuf>> {
        self.write(|db| {
            let mut st =
                db.prepare("SELECT path FROM items WHERE kind = 'file' AND state = 'receiving'")?;
            let parts: Vec<PathBuf> = st
                .query_map([], |r| r.get::<_, Option<String>>(0))?
                .filter_map(|p| p.ok().flatten().map(PathBuf::from))
                .collect();
            drop(st);
            db.execute(
                "DELETE FROM items WHERE kind = 'file' AND state = 'receiving'",
                [],
            )?;
            db.execute(
                "UPDATE items SET state = 'offered' WHERE kind = 'file' AND state = 'sending'",
                [],
            )?;
            Ok(parts)
        })
    }

    /// The newest `latest` items plus every pinned one, oldest first.
    pub fn window(&self, latest: usize) -> rusqlite::Result<Vec<Item>> {
        window_on(&self.db(), latest, None)
    }

    /// Like `window`, for one phone: files that belong to other devices are
    /// left out before the newest `latest` are chosen, so the phone still gets
    /// a full page.
    pub fn window_for(&self, latest: usize, device_id: &str) -> rusqlite::Result<Vec<Item>> {
        window_on(&self.db(), latest, Some(device_id))
    }

    pub fn overview_if_cached(&self, latest: usize, since: u64) -> Option<Arc<Overview>> {
        let generation = self.generation.load(Ordering::Acquire);
        let cached = self.overview.lock().unwrap_or_else(|e| e.into_inner());
        cached
            .as_ref()
            .filter(|c| c.generation == generation && c.latest == latest && c.since == since)
            .map(|c| c.data.clone())
    }

    /// The feed, boards, counts and today's count for the PC snapshot. Reused
    /// until something writes to `items` or the day changes.
    pub fn overview(&self, latest: usize, since: u64) -> Arc<Overview> {
        if let Some(data) = self.overview_if_cached(latest, since) {
            return data;
        }
        let db = self.db();
        let generation = self.generation.load(Ordering::Acquire);
        let feed = window_on(&db, latest, None);
        let boards = boards_on(&db);
        let counts = counts_on(&db);
        let today = count_since_on(&db, since);
        drop(db);
        let complete = feed.is_ok() && boards.is_ok() && counts.is_ok() && today.is_ok();
        let data = Arc::new(Overview {
            feed: Arc::new(crate::core::facts::Feed::new(
                serde_json::to_value(feed.unwrap_or_default()).unwrap_or_default(),
            )),
            boards: boards.unwrap_or_default(),
            counts: counts.unwrap_or(Counts {
                total: 0,
                unpinned: 0,
                pinned: 0,
                shelf: 0,
            }),
            today: today.unwrap_or(0),
        });
        if complete {
            *self.overview.lock().unwrap_or_else(|e| e.into_inner()) = Some(Cached {
                generation,
                latest,
                since,
                data: data.clone(),
            });
        }
        data
    }

    /// Search and filter, newest first, one page.
    pub fn search(&self, q: &Query) -> rusqlite::Result<Vec<Item>> {
        let pattern =
            q.q.as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(like_pattern);
        let limit = q.limit.clamp(1, 200) as i64;
        let db = self.db();
        let mut st = db.prepare_cached(&format!(
            "SELECT {COLS} FROM items
             WHERE (?1 IS NULL OR text LIKE ?1 ESCAPE '\\' OR from_device LIKE ?1 ESCAPE '\\')
               AND (?2 IS NULL OR board = ?2)
               AND (?3 = 0 OR pinned = 1)
               AND (?4 IS NULL OR id < ?4)
               AND (?6 IS NULL
                    OR (?6 = 'media' AND kind = 'file' AND (mime LIKE 'image/%' OR mime LIKE 'video/%'))
                    OR (?6 = 'files' AND kind = 'file' AND NOT (mime LIKE 'image/%' OR mime LIKE 'video/%'))
                    OR (?6 = 'received' AND kind = 'file' AND direction = 'phone->pc')
                    OR (?6 = 'sent' AND kind = 'file' AND direction = 'pc->phone')
                    OR (?6 = 'text' AND kind = 'text')
                    OR (?6 = 'links' AND kind = 'link'))
             ORDER BY id DESC LIMIT ?5"
        ))?;
        st.query_map(
            params![
                pattern,
                q.board,
                q.pinned_only as i64,
                q.before.map(|b| b as i64),
                limit,
                q.filter
            ],
            row_item,
        )?
        .collect()
    }

    pub fn get(&self, id: u64) -> rusqlite::Result<Option<Item>> {
        self.db()
            .prepare_cached(&format!("SELECT {COLS} FROM items WHERE id = ?1"))?
            .query_row([id as i64], row_item)
            .optional()
    }

    pub fn set_pinned(&self, ids: &[u64], pinned: bool) -> rusqlite::Result<usize> {
        self.write(|db| {
            db.execute(
                "UPDATE items SET pinned = ?1 WHERE id IN (SELECT value FROM json_each(?2)) AND pinned != ?1",
                params![pinned as i64, ids_json(ids)],
            )
        })
    }

    pub fn set_board(&self, ids: &[u64], board: Option<&str>) -> rusqlite::Result<usize> {
        self.write(|db| {
            db.execute(
                "UPDATE items SET board = ?1 WHERE id IN (SELECT value FROM json_each(?2))",
                params![board, ids_json(ids)],
            )
        })
    }

    pub fn delete(&self, ids: &[u64]) -> rusqlite::Result<usize> {
        self.write(|db| {
            db.execute(
                "DELETE FROM items WHERE id IN (SELECT value FROM json_each(?1))",
                [ids_json(ids)],
            )
        })
    }

    /// Delete everything that is not pinned. Pins stay.
    pub fn clear_unpinned(&self) -> rusqlite::Result<usize> {
        // The shelf is a keep area like pins: clearing history leaves it alone.
        self.write(|db| {
            db.execute(
                "DELETE FROM items WHERE pinned = 0 AND state IS NOT 'shelf'",
                [],
            )
        })
    }

    pub fn count_since(&self, since: u64) -> rusqlite::Result<u64> {
        count_since_on(&self.db(), since)
    }

    pub fn counts(&self) -> rusqlite::Result<Counts> {
        counts_on(&self.db())
    }

    /// Boards in use and how many items each holds, by name.
    pub fn boards(&self) -> rusqlite::Result<Vec<(String, u64)>> {
        boards_on(&self.db())
    }

    /// Retention. Unpinned items older than `days`, then unpinned items beyond
    /// the newest `keep`, are deleted. Pins never expire. Returns the number deleted.
    pub fn prune(&self, now: u64, days: u32, keep: u32) -> rusqlite::Result<usize> {
        let cutoff = now.saturating_sub(u64::from(days) * 86_400_000) as i64;
        self.write(|db| {
            let old = db.execute(
                "DELETE FROM items WHERE pinned = 0 AND state IS NOT 'shelf' AND created_at < ?1",
                [cutoff],
            )?;
            let over = db.execute(
                "DELETE FROM items WHERE pinned = 0 AND state IS NOT 'shelf' AND id NOT IN
                   (SELECT id FROM items WHERE pinned = 0 AND state IS NOT 'shelf' ORDER BY id DESC LIMIT ?1)",
                [i64::from(keep)],
            )?;
            Ok(old + over)
        })
    }

    pub fn devices(&self) -> rusqlite::Result<Vec<SavedDevice>> {
        let db = self.db();
        let mut st = db.prepare(
            "SELECT id, name, token_hash, paired_at, last_origin, last_seen, name_auto
             FROM devices ORDER BY paired_at, id",
        )?;
        st.query_map([], |r| {
            Ok(SavedDevice {
                id: r.get(0)?,
                name: r.get(1)?,
                token_hash: r.get(2)?,
                paired_at: r.get::<_, i64>(3)? as u64,
                last_origin: r.get(4)?,
                last_seen: r.get::<_, Option<i64>>(5)?.map(|v| v as u64),
                name_auto: r.get::<_, i64>(6)? != 0,
            })
        })?
        .collect()
    }

    pub fn add_device(&self, d: &SavedDevice) -> rusqlite::Result<()> {
        self.db()
            .execute(
                "INSERT INTO devices (id, name, token_hash, paired_at, last_origin, last_seen, name_auto)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    d.id,
                    d.name,
                    d.token_hash,
                    d.paired_at as i64,
                    d.last_origin,
                    d.last_seen.map(|v| v as i64),
                    i64::from(d.name_auto)
                ],
            )
            .map(|_| ())
    }

    pub fn rename_device(&self, id: &str, name: &str, auto: bool) -> rusqlite::Result<()> {
        self.db()
            .execute(
                "UPDATE devices SET name = ?2, name_auto = ?3 WHERE id = ?1",
                params![id, name, i64::from(auto)],
            )
            .map(|_| ())
    }

    pub fn remove_device(&self, id: &str) -> rusqlite::Result<usize> {
        self.db().execute("DELETE FROM devices WHERE id = ?1", [id])
    }

    pub fn set_device_origin(&self, id: &str, origin: &str, at: u64) -> rusqlite::Result<()> {
        self.db()
            .prepare_cached("UPDATE devices SET last_origin = ?2, last_seen = ?3 WHERE id = ?1")?
            .execute(params![id, origin, at as i64])
            .map(|_| ())
    }

    pub fn clear_device_origins(&self) -> rusqlite::Result<()> {
        self.db()
            .execute("UPDATE devices SET last_origin = ''", [])
            .map(|_| ())
    }

    pub fn setting(&self, key: &str) -> Option<String> {
        self.try_setting(key).ok().flatten()
    }

    pub fn try_setting(&self, key: &str) -> rusqlite::Result<Option<String>> {
        self.db()
            .prepare_cached("SELECT value FROM settings WHERE key = ?1")?
            .query_row([key], |r| r.get(0))
            .optional()
    }

    pub fn set_setting(&self, key: &str, value: &str) -> rusqlite::Result<()> {
        self.set_settings(&[(key, value.to_string())])
    }

    /// Save several settings in one transaction.
    pub fn set_settings(&self, rows: &[(&str, String)]) -> rusqlite::Result<()> {
        let db = self.db();
        let tx = db.unchecked_transaction()?;
        {
            let mut st = tx.prepare_cached(
                "INSERT INTO settings (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            )?;
            for (key, value) in rows {
                st.execute([*key, value.as_str()])?;
            }
        }
        tx.commit()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: u64 = 86_400_000;

    fn add(s: &Store, text: &str, at: u64) -> Item {
        s.insert(Direction::PhoneToPc, text, Some("iPhone"), at)
            .unwrap()
    }

    #[test]
    fn the_overview_is_reused_until_something_is_written() {
        let s = Store::memory();
        let one = add(&s, "one", 5);
        let first = s.overview(10, 0);
        assert!(Arc::ptr_eq(&first, &s.overview(10, 0)));
        assert_eq!(first.counts.total, 1);
        assert_eq!(first.today, 1);
        assert_eq!(first.feed.value.as_array().map(Vec::len), Some(1));

        s.set_pinned(&[one.id], true).unwrap();
        let pinned = s.overview(10, 0);
        assert!(!Arc::ptr_eq(&first, &pinned));
        assert_eq!(pinned.counts.pinned, 1);

        add(&s, "two", 6);
        let two = s.overview(10, 0);
        assert_eq!(two.counts.total, 2);
        assert_eq!(s.overview(10, 6).today, 1);
        assert_eq!(s.overview(10, 6).counts.total, 2);
    }

    #[test]
    fn a_cached_overview_does_not_wait_for_the_database() {
        let s = Arc::new(Store::memory());
        add(&s, "one", 5);
        let first = s.overview(10, 0);
        let busy = s.db();
        let (tx, rx) = std::sync::mpsc::channel();
        let reader = s.clone();
        let handle = std::thread::spawn(move || tx.send(reader.overview(10, 0)).unwrap());
        let got = rx.recv_timeout(std::time::Duration::from_secs(2));
        drop(busy);
        handle.join().unwrap();
        assert!(Arc::ptr_eq(
            &first,
            &got.expect("the cached overview came back while the database was busy")
        ));
    }

    #[test]
    fn several_settings_save_together() {
        let s = Store::memory();
        s.set_settings(&[("a", "1".into()), ("b", "2".into())])
            .unwrap();
        s.set_settings(&[("a", "3".into())]).unwrap();
        assert_eq!(s.setting("a").as_deref(), Some("3"));
        assert_eq!(s.setting("b").as_deref(), Some("2"));
    }

    #[test]
    fn classifies_links() {
        assert_eq!(kind_of("https://example.com/a?b=1"), "link");
        assert_eq!(kind_of("  HTTP://x.io "), "link");
        assert_eq!(kind_of("see https://example.com"), "text");
        assert_eq!(kind_of("httpsfoo"), "text");
    }

    #[test]
    fn board_names_are_cleaned() {
        assert_eq!(clean_board("  Work\n "), Some("Work".into()));
        assert_eq!(clean_board("   "), None);
        assert_eq!(clean_board(&"x".repeat(100)).unwrap().chars().count(), 40);
    }

    #[test]
    fn upgrades_an_old_version_file() {
        let dir = tempdir("old");
        let path = dir.join("history.db");
        {
            // A file as version 1 left it: no board column, no indexes.
            let c = Connection::open(&path).unwrap();
            c.execute_batch(MIGRATIONS[0]).unwrap();
            c.pragma_update(None, "user_version", 1).unwrap();
            c.execute(
                "INSERT INTO items (direction, kind, text, from_device, created_at, pinned)
                 VALUES ('phone->pc', 'text', 'kept', 'iPhone', 5, 1)",
                [],
            )
            .unwrap();
        }
        let s = Store::open(&path).unwrap();
        assert_eq!(s.version(), SCHEMA_VERSION);
        let all = s.window(10).unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].text, "kept");
        assert!(all[0].pinned);
        assert_eq!(all[0].board, None);
        s.set_board(&[all[0].id], Some("Work")).unwrap();
        assert_eq!(s.boards().unwrap(), vec![("Work".to_string(), 1)]);
    }

    #[test]
    fn refuses_a_file_from_the_future() {
        let dir = tempdir("future");
        let path = dir.join("history.db");
        {
            let c = Connection::open(&path).unwrap();
            c.pragma_update(None, "user_version", SCHEMA_VERSION + 1)
                .unwrap();
        }
        assert!(Store::open(&path).err().unwrap().contains("newer"));
    }

    #[test]
    fn items_survive_reopening_and_ids_are_not_reused() {
        let dir = tempdir("reopen");
        let path = dir.join("history.db");
        let last = {
            let s = Store::open(&path).unwrap();
            add(&s, "one", 1);
            let two = add(&s, "two", 2);
            s.delete(&[two.id]).unwrap();
            two.id
        };
        let s = Store::open(&path).unwrap();
        assert_eq!(s.window(10).unwrap().len(), 1);
        assert!(add(&s, "three", 3).id > last);
    }

    #[test]
    fn window_is_latest_plus_all_pins() {
        let s = Store::memory();
        let first = add(&s, "oldest", 1);
        for i in 0..10 {
            add(&s, &format!("m{i}"), 2 + i);
        }
        s.set_pinned(&[first.id], true).unwrap();
        let w = s.window(3).unwrap();
        let texts: Vec<_> = w.iter().map(|i| i.text.as_str()).collect();
        assert_eq!(texts, ["oldest", "m7", "m8", "m9"]);
    }

    #[test]
    fn search_is_newest_first_paged_and_escapes_wildcards() {
        let s = Store::memory();
        add(&s, "100% sure", 1);
        add(&s, "about 1000 things", 2);
        add(&s, "snake_case name", 3);
        add(&s, "snakeXcase name", 4);
        let hits = |q: &str| {
            s.search(&Query {
                q: Some(q.into()),
                limit: 50,
                ..Query::default()
            })
            .unwrap()
            .into_iter()
            .map(|i| i.text)
            .collect::<Vec<_>>()
        };
        assert_eq!(hits("100%"), ["100% sure"]);
        assert_eq!(hits("snake_case"), ["snake_case name"]);
        assert_eq!(hits("NAME"), ["snakeXcase name", "snake_case name"]);
        assert_eq!(hits("iphone").len(), 4); // device name matches too

        let page1 = s
            .search(&Query {
                limit: 2,
                ..Query::default()
            })
            .unwrap();
        assert_eq!(page1.len(), 2);
        let page2 = s
            .search(&Query {
                limit: 2,
                before: Some(page1[1].id),
                ..Query::default()
            })
            .unwrap();
        assert_eq!(page2.len(), 2);
        assert!(page2[0].id < page1[1].id);
    }

    #[test]
    fn retention_by_age_and_count_never_touches_pins() {
        let s = Store::memory();
        let now = 100 * DAY;
        let old_pin = add(&s, "old pinned", now - 90 * DAY);
        add(&s, "old", now - 40 * DAY);
        add(&s, "recent a", now - DAY);
        add(&s, "recent b", now - 2);
        add(&s, "recent c", now - 1);
        s.set_pinned(&[old_pin.id], true).unwrap();

        // Age: only "old" goes.
        assert_eq!(s.prune(now, 30, 2000).unwrap(), 1);
        // Count: keep the newest 2 unpinned.
        assert_eq!(s.prune(now, 30, 2).unwrap(), 1);
        let left: Vec<_> = s.window(10).unwrap().into_iter().map(|i| i.text).collect();
        assert_eq!(left, ["old pinned", "recent b", "recent c"]);
    }

    #[test]
    fn clear_unpinned_keeps_pins_and_delete_many_works() {
        let s = Store::memory();
        let a = add(&s, "a", 1);
        let b = add(&s, "b", 2);
        let c = add(&s, "c", 3);
        add(&s, "d", 4);
        s.set_pinned(&[a.id], true).unwrap();
        assert_eq!(
            s.counts().unwrap(),
            Counts {
                total: 4,
                unpinned: 3,
                pinned: 1,
                shelf: 0
            }
        );
        assert_eq!(s.delete(&[b.id, c.id, 999]).unwrap(), 2);
        assert_eq!(s.clear_unpinned().unwrap(), 1);
        let left = s.window(10).unwrap();
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].text, "a");
    }

    #[test]
    fn settings_round_trip() {
        let s = Store::memory();
        assert_eq!(s.setting("k"), None);
        s.set_setting("k", "1").unwrap();
        s.set_setting("k", "2").unwrap();
        assert_eq!(s.setting("k"), Some("2".into()));
    }

    fn saved(id: &str, at: u64) -> SavedDevice {
        SavedDevice {
            id: id.into(),
            name: format!("Phone {id}"),
            token_hash: format!("hash-{id}"),
            paired_at: at,
            last_origin: String::new(),
            last_seen: None,
            name_auto: false,
        }
    }

    #[test]
    fn devices_survive_reopening_oldest_first() {
        let dir = tempdir("devices");
        let path = dir.join("history.db");
        {
            let s = Store::open(&path).unwrap();
            s.add_device(&saved("b", 2)).unwrap();
            s.add_device(&saved("a", 1)).unwrap();
            s.set_device_origin("a", "https://192.168.1.5:8443", 9)
                .unwrap();
        }
        let s = Store::open(&path).unwrap();
        let all = s.devices().unwrap();
        assert_eq!(
            all.iter().map(|d| d.id.as_str()).collect::<Vec<_>>(),
            ["a", "b"]
        );
        assert_eq!(all[0].last_origin, "https://192.168.1.5:8443");
        assert_eq!(all[0].last_seen, Some(9));
        assert_eq!(all[1], saved("b", 2));
    }

    #[test]
    fn devices_saved_before_renaming_existed_count_as_automatically_named() {
        let dir = tempdir("name-auto");
        let path = dir.join("history.db");
        {
            let c = Connection::open(&path).unwrap();
            for m in &MIGRATIONS[..4] {
                c.execute_batch(m).unwrap();
            }
            c.pragma_update(None, "user_version", 4).unwrap();
            c.execute(
                "INSERT INTO devices (id, name, token_hash, paired_at) VALUES ('a', 'K', 'h', 1)",
                [],
            )
            .unwrap();
        }
        let s = Store::open(&path).unwrap();
        assert!(s.devices().unwrap()[0].name_auto);
        s.rename_device("a", "Asha", false).unwrap();
        let d = &s.devices().unwrap()[0];
        assert_eq!((d.name.as_str(), d.name_auto), ("Asha", false));
    }

    #[test]
    fn removing_and_clearing_devices() {
        let s = Store::memory();
        s.add_device(&saved("a", 1)).unwrap();
        s.add_device(&saved("b", 2)).unwrap();
        s.set_device_origin("b", "https://x", 3).unwrap();
        assert_eq!(s.remove_device("a").unwrap(), 1);
        assert_eq!(s.remove_device("a").unwrap(), 0);
        s.clear_device_origins().unwrap();
        let all = s.devices().unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].last_origin, "");
        assert_eq!(all[0].last_seen, Some(3));
    }

    fn tempdir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "sharebhai-store-{name}-{}-{}",
            std::process::id(),
            crate::core::now_ms()
        ));
        std::fs::create_dir_all(&d).unwrap();
        d
    }
}
