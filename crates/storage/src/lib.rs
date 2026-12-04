//! PacketFlow storage: SQLite session metadata, PCAPNG stays on disk.
//!
//! SQLite stores session metadata and indexes only. Packet bytes are
//! never embedded in SQLite: `capture_path` is an ordinary portable
//! file path (a `.pcapng` / `.pcap` file) and the file itself is read
//! by the pcapng crate, not by this crate. This crate never scans a
//! capture file and never opens one.
//!
//! Schema is versioned with `PRAGMA user_version`. Each migration runs
//! inside one transaction and bumps `user_version` only on commit, so
//! a failed migration leaves the previous version intact. Reopening a
//! database applies any pending migrations.
//!
//! Queries are fixed SQL with bound parameters only. There is no
//! caller-supplied query string, no string interpolation of user input
//! into SQL, and list results are bounded (`ListOptions::limit` is
//! 1..=100, default 20).

use std::collections::HashSet;
use std::path::Path;
use std::sync::{Mutex, MutexGuard};

use packet_core::{Attribution, AttributionEvidence, ProvenanceKind};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

/// Current schema version. Bump when adding a migration in `apply_migrations`.
pub const CURRENT_SCHEMA_VERSION: u32 = 3;
/// Maximum rows a single `list` call may return.
pub const MAX_LIST_LIMIT: u32 = 100;
/// Default rows a single `list` call returns.
pub const DEFAULT_LIST_LIMIT: u32 = 20;
/// Maximum session id length, in bytes.
pub const MAX_ID_LEN: usize = 128;
/// Maximum capture path length, in bytes.
pub const MAX_CAPTURE_PATH_LEN: usize = 1024;
/// Maximum label length, in bytes.
pub const MAX_LABEL_LEN: usize = 256;
/// Maximum evidence length, in bytes.
pub const MAX_EVIDENCE_LEN: usize = 2048;
/// Maximum single tag length, in bytes.
pub const MAX_TAG_LEN: usize = 64;
/// Maximum tags per session.
pub const MAX_TAGS_PER_SESSION: usize = 32;

/// Migration 1: sessions plus a normalised tag table.
const MIGRATION_1: &str = "CREATE TABLE IF NOT EXISTS sessions (id TEXT PRIMARY KEY, capture_path TEXT NOT NULL, provenance TEXT NOT NULL, started_at_ns INTEGER NOT NULL CHECK (started_at_ns >= 0), ended_at_ns INTEGER, label TEXT NOT NULL, status TEXT NOT NULL, capture_loss_count INTEGER NOT NULL DEFAULT 0 CHECK (capture_loss_count >= 0)); CREATE TABLE IF NOT EXISTS session_tags (session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE, tag TEXT NOT NULL, PRIMARY KEY (session_id, tag));";
/// Migration 2: evidence column (v1 rows get NULL) plus list indexes.
const MIGRATION_2: &str = "ALTER TABLE sessions ADD COLUMN evidence TEXT; CREATE INDEX IF NOT EXISTS idx_sessions_status_started ON sessions(status, started_at_ns DESC); CREATE INDEX IF NOT EXISTS idx_sessions_started ON sessions(started_at_ns DESC); CREATE INDEX IF NOT EXISTS idx_session_tags_tag ON session_tags(tag);";

const MIGRATION_3: &str = "ALTER TABLE sessions ADD COLUMN attribution_json TEXT; ALTER TABLE sessions ADD COLUMN capture_vantage TEXT NOT NULL DEFAULT 'Unknown';";

/// Errors from storage. `Malformed` is for rows already in the database
/// that fail validation on read; `Validation` is for caller input.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("sqlite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("validation failed: {0}")]
    Validation(String),
    #[error("malformed stored metadata: {0}")]
    Malformed(String),
    #[error("session already exists: {0}")]
    AlreadyExists(String),
    #[error("unsupported schema version: {0}")]
    UnsupportedSchemaVersion(u32),
    #[error("migration failed: {0}")]
    Migration(String),
    #[error("store lock poisoned")]
    LockPoisoned,
}

/// Shorthand result type for this crate.
pub type Result<T> = std::result::Result<T, Error>;

fn validation(msg: impl Into<String>) -> Error {
    Error::Validation(msg.into())
}
fn malformed(msg: impl Into<String>) -> Error {
    Error::Malformed(msg.into())
}
fn check_text(value: &str, field: &str, max_len: usize) -> Result<()> {
    if value.contains('\0') {
        return Err(validation(format!("{field} must not contain NUL")));
    }
    if value.len() > max_len {
        return Err(validation(format!("{field} exceeds {max_len} bytes")));
    }
    Ok(())
}

/// Where a capture came from. Stored as a lowercase string.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Provenance {
    Local,
    Paired,
    Imported,
    Unknown,
}
impl Provenance {
    pub fn as_str(&self) -> &'static str {
        match self {
            Provenance::Local => "local",
            Provenance::Paired => "paired",
            Provenance::Imported => "imported",
            Provenance::Unknown => "unknown",
        }
    }
}
impl std::str::FromStr for Provenance {
    type Err = Error;
    fn from_str(s: &str) -> Result<Self> {
        match s {
            "local" => Ok(Provenance::Local),
            "paired" => Ok(Provenance::Paired),
            "imported" => Ok(Provenance::Imported),
            "unknown" => Ok(Provenance::Unknown),
            other => Err(malformed(format!("unknown provenance: {other}"))),
        }
    }
}

/// Lifecycle status of a capture session. Stored as a lowercase string.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SessionStatus {
    Recording,
    Completed,
    Failed,
    Cancelled,
}
impl SessionStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            SessionStatus::Recording => "recording",
            SessionStatus::Completed => "completed",
            SessionStatus::Failed => "failed",
            SessionStatus::Cancelled => "cancelled",
        }
    }
}
impl std::str::FromStr for SessionStatus {
    type Err = Error;
    fn from_str(s: &str) -> Result<Self> {
        match s {
            "recording" => Ok(SessionStatus::Recording),
            "completed" => Ok(SessionStatus::Completed),
            "failed" => Ok(SessionStatus::Failed),
            "cancelled" => Ok(SessionStatus::Cancelled),
            other => Err(malformed(format!("unknown session status: {other}"))),
        }
    }
}

/// One capture session's metadata. No packet bytes live here: only a
/// path to the ordinary capture file, plus provenance, timing, labels,
/// status, evidence notes, tags and the capture loss count.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    pub id: String,
    pub capture_path: String,
    pub provenance: Provenance,
    pub started_at_ns: i64,
    pub ended_at_ns: Option<i64>,
    pub label: String,
    pub status: SessionStatus,
    pub evidence: Option<String>,
    pub tags: Vec<String>,
    pub capture_loss_count: u64,
    pub attribution: Option<Attribution>,
    pub capture_vantage: ProvenanceKind,
}
impl Session {
    pub fn new(
        id: impl Into<String>,
        capture_path: impl Into<String>,
        provenance: Provenance,
        started_at_ns: i64,
        label: impl Into<String>,
    ) -> Self {
        let label = label.into();
        let attribution = Some(Attribution::user_labeled(
            label.clone(),
            AttributionEvidence::user_label("Investigation label supplied by the user"),
        ));
        Session {
            id: id.into(),
            capture_path: capture_path.into(),
            provenance,
            started_at_ns,
            ended_at_ns: None,
            label,
            attribution,
            capture_vantage: ProvenanceKind::Unknown,
            status: SessionStatus::Recording,
            evidence: None,
            tags: Vec::new(),
            capture_loss_count: 0,
        }
    }
    pub fn capture_path_ref(&self) -> &Path {
        Path::new(&self.capture_path)
    }
    pub fn validate(&self) -> Result<()> {
        if self.id.is_empty() {
            return Err(validation("session id must not be empty"));
        }
        check_text(&self.id, "session id", MAX_ID_LEN)?;
        if !self
            .id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
        {
            return Err(validation(
                "session id must use only letters, digits, '-', '_' or '.'",
            ));
        }
        if self.capture_path.is_empty() {
            return Err(validation("capture_path must not be empty"));
        }
        check_text(&self.capture_path, "capture_path", MAX_CAPTURE_PATH_LEN)?;
        if self.started_at_ns < 0 {
            return Err(validation("started_at_ns must not be negative"));
        }
        if let Some(ended) = self.ended_at_ns {
            if ended < self.started_at_ns {
                return Err(validation("ended_at_ns must not precede started_at_ns"));
            }
        }
        check_text(&self.label, "label", MAX_LABEL_LEN)?;
        if let Some(attribution) = &self.attribution {
            attribution.validate().map_err(validation)?;
            let encoded =
                serde_json::to_string(attribution).map_err(|e| validation(e.to_string()))?;
            check_text(&encoded, "attribution", MAX_EVIDENCE_LEN)?;
        }
        if let Some(evidence) = &self.evidence {
            check_text(evidence, "evidence", MAX_EVIDENCE_LEN)?;
        }
        if self.tags.len() > MAX_TAGS_PER_SESSION {
            return Err(validation(format!(
                "at most {MAX_TAGS_PER_SESSION} tags per session"
            )));
        }
        let mut seen = HashSet::new();
        for tag in &self.tags {
            validate_tag(tag)?;
            if !seen.insert(tag.as_str()) {
                return Err(validation(format!("duplicate tag: {tag}")));
            }
        }
        if self.capture_loss_count > i64::MAX as u64 {
            return Err(validation("capture_loss_count exceeds i64::MAX"));
        }
        Ok(())
    }
}
fn validate_tag(tag: &str) -> Result<()> {
    if tag.is_empty() {
        return Err(validation("tag must not be empty"));
    }
    check_text(tag, "tag", MAX_TAG_LEN)
}

/// Bounded list options. There is no free-form query string: callers
/// may only filter by the fixed `status`, `provenance` and `tag` fields.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListOptions {
    pub limit: u32,
    pub offset: u32,
    pub status: Option<SessionStatus>,
    pub provenance: Option<Provenance>,
    pub tag: Option<String>,
}
impl Default for ListOptions {
    fn default() -> Self {
        ListOptions {
            limit: DEFAULT_LIST_LIMIT,
            offset: 0,
            status: None,
            provenance: None,
            tag: None,
        }
    }
}
impl ListOptions {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn validate(&self) -> Result<()> {
        if self.limit == 0 || self.limit > MAX_LIST_LIMIT {
            return Err(validation(format!("limit must be 1..={MAX_LIST_LIMIT}")));
        }
        if let Some(tag) = &self.tag {
            validate_tag(tag)?;
        }
        Ok(())
    }
}

fn apply_migrations(conn: &mut Connection) -> Result<()> {
    let version_i64: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if version_i64 < 0 {
        return Err(malformed(format!("negative schema version: {version_i64}")));
    }
    let version = version_i64 as u32;
    if version > CURRENT_SCHEMA_VERSION {
        return Err(Error::UnsupportedSchemaVersion(version));
    }
    let mut next = version;
    while next < CURRENT_SCHEMA_VERSION {
        next += 1;
        let tx = conn.transaction()?;
        match next {
            1 => tx.execute_batch(MIGRATION_1)?,
            2 => tx.execute_batch(MIGRATION_2)?,
            3 => tx.execute_batch(MIGRATION_3)?,
            other => {
                return Err(Error::Migration(format!(
                    "no migration for version {other}"
                )))
            }
        }
        tx.execute_batch(&format!("PRAGMA user_version = {next};"))?;
        tx.commit()?;
    }
    Ok(())
}

fn session_from_row(row: &rusqlite::Row) -> Result<Session> {
    let id: String = row.get("id")?;
    let capture_path: String = row.get("capture_path")?;
    let provenance_text: String = row.get("provenance")?;
    let provenance: Provenance = provenance_text.parse()?;
    let started_at_ns: i64 = row.get("started_at_ns")?;
    let ended_at_ns: Option<i64> = row.get("ended_at_ns")?;
    let label: String = row.get("label")?;
    let status_text: String = row.get("status")?;
    let status: SessionStatus = status_text.parse()?;
    let evidence: Option<String> = row.get("evidence")?;
    let loss_i64: i64 = row.get("capture_loss_count")?;
    if loss_i64 < 0 {
        return Err(malformed("capture_loss_count must not be negative"));
    }
    let session = Session {
        id,
        capture_path,
        provenance,
        started_at_ns,
        ended_at_ns,
        label,
        status,
        evidence,
        tags: Vec::new(),
        capture_loss_count: loss_i64 as u64,
        attribution: {
            let text: Option<String> = row.get("attribution_json")?;
            text.map(|value| serde_json::from_str(&value).map_err(|e| malformed(e.to_string())))
                .transpose()?
        },
        capture_vantage: match row.get::<_, String>("capture_vantage")?.as_str() {
            "Captured" => ProvenanceKind::Captured,
            "VirtualInterface" => ProvenanceKind::VirtualInterface,
            "Reconstructed" => ProvenanceKind::Reconstructed,
            "Imported" => ProvenanceKind::Imported,
            "Unknown" => ProvenanceKind::Unknown,
            _ => return Err(malformed("invalid capture vantage")),
        },
    };
    session.validate().map_err(|e| match e {
        Error::Validation(msg) => malformed(msg),
        other => other,
    })?;
    Ok(session)
}

fn load_tags(conn: &Connection, session_id: &str) -> Result<Vec<String>> {
    let mut stmt =
        conn.prepare("SELECT tag FROM session_tags WHERE session_id = ?1 ORDER BY tag ASC")?;
    let rows = stmt.query_map(params![session_id], |row| row.get::<_, String>(0))?;
    let mut tags = Vec::new();
    for item in rows {
        let tag = item?;
        validate_tag(&tag).map_err(|e| match e {
            Error::Validation(msg) => malformed(msg),
            other => other,
        })?;
        tags.push(tag);
    }
    Ok(tags)
}

fn encode_attribution(session: &Session) -> Result<Option<String>> {
    session
        .attribution
        .as_ref()
        .map(|a| serde_json::to_string(a).map_err(|e| validation(e.to_string())))
        .transpose()
}

fn insert_session_tx(tx: &rusqlite::Transaction, session: &Session) -> Result<()> {
    let loss_i64 = session.capture_loss_count as i64;
    tx.execute(
        "INSERT INTO sessions (id, capture_path, provenance, started_at_ns, ended_at_ns, label, status, evidence, capture_loss_count, attribution_json, capture_vantage) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![session.id, session.capture_path, session.provenance.as_str(), session.started_at_ns, session.ended_at_ns, session.label, session.status.as_str(), session.evidence.as_deref(), loss_i64, encode_attribution(session)?, format!("{:?}",session.capture_vantage)],
    )?;
    for tag in &session.tags {
        tx.execute(
            "INSERT INTO session_tags (session_id, tag) VALUES (?1, ?2)",
            params![session.id, tag],
        )?;
    }
    Ok(())
}

/// SQLite-backed session metadata store. One connection, guarded by a
/// mutex; every write is a single transaction (session row plus tags).
/// Packet bytes are never stored here.
pub struct Store {
    conn: Mutex<Connection>,
}
impl Store {
    fn init(conn: &mut Connection) -> Result<()> {
        conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA busy_timeout = 5000;")?;
        apply_migrations(conn)
    }
    pub fn open(path: &Path) -> Result<Self> {
        let mut conn = Connection::open(path)?;
        Self::init(&mut conn)?;
        Ok(Store {
            conn: Mutex::new(conn),
        })
    }
    pub fn open_in_memory() -> Result<Self> {
        let mut conn = Connection::open_in_memory()?;
        Self::init(&mut conn)?;
        Ok(Store {
            conn: Mutex::new(conn),
        })
    }
    fn lock(&self) -> Result<MutexGuard<'_, Connection>> {
        self.conn.lock().map_err(|_| Error::LockPoisoned)
    }
    pub fn schema_version(&self) -> Result<u32> {
        let conn = self.lock()?;
        let version: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        if version < 0 {
            return Err(malformed(format!("negative schema version: {version}")));
        }
        Ok(version as u32)
    }
    pub fn insert(&self, session: &Session) -> Result<()> {
        session.validate()?;
        let mut conn = self.lock()?;
        let tx = conn.transaction()?;
        let exists: i64 = tx.query_row(
            "SELECT COUNT(*) FROM sessions WHERE id = ?1",
            params![session.id],
            |row| row.get(0),
        )?;
        if exists > 0 {
            return Err(Error::AlreadyExists(session.id.clone()));
        }
        insert_session_tx(&tx, session)?;
        tx.commit()?;
        Ok(())
    }
    pub fn get(&self, id: &str) -> Result<Option<Session>> {
        if id.is_empty() {
            return Err(validation("session id must not be empty"));
        }
        let conn = self.lock()?;
        let found = {
            let mut stmt = conn.prepare("SELECT id, capture_path, provenance, started_at_ns, ended_at_ns, label, status, evidence, capture_loss_count, attribution_json, capture_vantage FROM sessions WHERE id = ?1")?;
            let mut rows = stmt.query(params![id])?;
            match rows.next()? {
                Some(row) => Some(session_from_row(row)?),
                None => None,
            }
        };
        match found {
            None => Ok(None),
            Some(mut session) => {
                session.tags = load_tags(&conn, &session.id)?;
                Ok(Some(session))
            }
        }
    }
    pub fn update(&self, session: &Session) -> Result<bool> {
        session.validate()?;
        let mut conn = self.lock()?;
        let tx = conn.transaction()?;
        let changed = tx.execute(
            "UPDATE sessions SET capture_path = ?1, provenance = ?2, started_at_ns = ?3, ended_at_ns = ?4, label = ?5, status = ?6, evidence = ?7, capture_loss_count = ?8, attribution_json = ?9, capture_vantage = ?10 WHERE id = ?11",
            params![session.capture_path, session.provenance.as_str(), session.started_at_ns, session.ended_at_ns, session.label, session.status.as_str(), session.evidence.as_deref(), session.capture_loss_count as i64, encode_attribution(session)?, format!("{:?}",session.capture_vantage), session.id],
        )?;
        if changed == 0 {
            return Ok(false);
        }
        tx.execute(
            "DELETE FROM session_tags WHERE session_id = ?1",
            params![session.id],
        )?;
        for tag in &session.tags {
            tx.execute(
                "INSERT INTO session_tags (session_id, tag) VALUES (?1, ?2)",
                params![session.id, tag],
            )?;
        }
        tx.commit()?;
        Ok(true)
    }
    pub fn delete(&self, id: &str) -> Result<bool> {
        if id.is_empty() {
            return Err(validation("session id must not be empty"));
        }
        let mut conn = self.lock()?;
        let tx = conn.transaction()?;
        tx.execute(
            "DELETE FROM session_tags WHERE session_id = ?1",
            params![id],
        )?;
        let changed = tx.execute("DELETE FROM sessions WHERE id = ?1", params![id])?;
        tx.commit()?;
        Ok(changed > 0)
    }
    pub fn count(&self, status: Option<SessionStatus>) -> Result<u64> {
        let conn = self.lock()?;
        let n: i64 = match status {
            Some(s) => conn.query_row(
                "SELECT COUNT(*) FROM sessions WHERE status = ?1",
                params![s.as_str()],
                |row| row.get(0),
            )?,
            None => conn.query_row("SELECT COUNT(*) FROM sessions", [], |row| row.get(0))?,
        };
        Ok(n as u64)
    }
    pub fn list(&self, opts: &ListOptions) -> Result<Vec<Session>> {
        opts.validate()?;
        let conn = self.lock()?;
        let mut sql = String::from("SELECT id, capture_path, provenance, started_at_ns, ended_at_ns, label, status, evidence, capture_loss_count, attribution_json, capture_vantage FROM sessions");
        let mut values: Vec<rusqlite::types::Value> = Vec::new();
        let mut has_where = false;
        if let Some(status) = opts.status {
            sql.push_str(if has_where {
                " AND status = ?"
            } else {
                " WHERE status = ?"
            });
            has_where = true;
            values.push(rusqlite::types::Value::Text(status.as_str().to_string()));
        }
        if let Some(provenance) = opts.provenance {
            sql.push_str(if has_where {
                " AND provenance = ?"
            } else {
                " WHERE provenance = ?"
            });
            has_where = true;
            values.push(rusqlite::types::Value::Text(
                provenance.as_str().to_string(),
            ));
        }
        if let Some(tag) = &opts.tag {
            sql.push_str(if has_where { " AND EXISTS (SELECT 1 FROM session_tags WHERE session_id = sessions.id AND tag = ?)" } else { " WHERE EXISTS (SELECT 1 FROM session_tags WHERE session_id = sessions.id AND tag = ?)" });
            has_where = true;
            let _ = has_where;
            values.push(rusqlite::types::Value::Text(tag.clone()));
        }
        sql.push_str(" ORDER BY started_at_ns DESC, id ASC LIMIT ? OFFSET ?");
        values.push(rusqlite::types::Value::Integer(opts.limit as i64));
        values.push(rusqlite::types::Value::Integer(opts.offset as i64));
        let mut sessions = {
            let mut stmt = conn.prepare(&sql)?;
            let mut rows = stmt.query(rusqlite::params_from_iter(values.iter()))?;
            let mut out = Vec::new();
            while let Some(row) = rows.next()? {
                out.push(session_from_row(row)?);
            }
            out
        };
        for session in &mut sessions {
            session.tags = load_tags(&conn, &session.id)?;
        }
        Ok(sessions)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);
    fn temp_db_path() -> std::path::PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        {
            let directory =
                std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.h1/tests/storage");
            std::fs::create_dir_all(&directory).unwrap();
            directory
        }
        .join(format!(
            "packetflow-storage-t06-{}-{n}.db",
            std::process::id()
        ))
    }
    fn sample(id: &str) -> Session {
        let mut s = Session::new(
            id,
            "captures/session-1.pcapng",
            Provenance::Local,
            1_700_000_000_000_000_000,
            "test session",
        );
        s.tags = vec!["wifi".to_string()];
        s
    }
    fn assert_malformed_opt(r: Result<Option<Session>>) {
        match r {
            Err(Error::Malformed(_)) => {}
            other => panic!("expected Malformed, got {other:?}"),
        }
    }

    #[test]
    fn fresh_schema_is_current_and_roundtrip_works() {
        let store = Store::open_in_memory().unwrap();
        assert_eq!(store.schema_version().unwrap(), CURRENT_SCHEMA_VERSION);
        let mut s = sample("s1");
        s.evidence = Some("manual note".to_string());
        s.capture_loss_count = 3;
        s.ended_at_ns = Some(1_700_000_001_000_000_000);
        s.status = SessionStatus::Completed;
        store.insert(&s).unwrap();
        assert_eq!(store.get("s1").unwrap(), Some(s));
        assert_eq!(store.get("missing").unwrap(), None);
        assert_eq!(store.count(None).unwrap(), 1);
    }

    #[test]
    fn insert_duplicate_is_already_exists_and_update_delete_work() {
        let store = Store::open_in_memory().unwrap();
        store.insert(&sample("dup")).unwrap();
        match store.insert(&sample("dup")) {
            Err(Error::AlreadyExists(_)) => {}
            other => panic!("expected AlreadyExists, got {other:?}"),
        }
        let mut s = sample("dup");
        s.label = "renamed".to_string();
        s.status = SessionStatus::Failed;
        s.tags = vec!["dns".to_string()];
        assert!(store.update(&s).unwrap());
        assert_eq!(store.get("dup").unwrap(), Some(s));
        assert!(!store.update(&sample("nope")).unwrap());
        assert!(store.delete("dup").unwrap());
        assert!(!store.delete("dup").unwrap());
        assert_eq!(store.count(None).unwrap(), 0);
    }

    #[test]
    fn validation_rejects_bad_metadata() {
        let store = Store::open_in_memory().unwrap();
        let mut bad = sample("");
        assert!(matches!(store.insert(&bad), Err(Error::Validation(_))));
        bad = sample("bad id!");
        assert!(matches!(store.insert(&bad), Err(Error::Validation(_))));
        bad = sample("bad-path");
        bad.capture_path = String::new();
        assert!(matches!(store.insert(&bad), Err(Error::Validation(_))));
        bad = sample("bad-time");
        bad.ended_at_ns = Some(bad.started_at_ns - 1);
        assert!(matches!(store.insert(&bad), Err(Error::Validation(_))));
        bad = sample("bad-tag");
        bad.tags = vec![String::new()];
        assert!(matches!(store.insert(&bad), Err(Error::Validation(_))));
        bad = sample("dup-tag");
        bad.tags = vec!["a".to_string(), "a".to_string()];
        assert!(matches!(store.insert(&bad), Err(Error::Validation(_))));
        bad = sample("many-tags");
        bad.tags = (0..33).map(|i| format!("t{i}")).collect();
        assert!(matches!(store.insert(&bad), Err(Error::Validation(_))));
        bad = sample("long-label");
        bad.label = "x".repeat(MAX_LABEL_LEN + 1);
        assert!(matches!(store.insert(&bad), Err(Error::Validation(_))));
        assert_eq!(store.count(None).unwrap(), 0);
    }

    #[test]
    fn list_is_bounded_paginated_and_filtered() {
        let store = Store::open_in_memory().unwrap();
        for i in 0..5 {
            let mut s = sample(&format!("s{i}"));
            s.started_at_ns = 1_700_000_000_000_000_000 + i * 1_000_000_000;
            s.status = if i % 2 == 0 {
                SessionStatus::Completed
            } else {
                SessionStatus::Recording
            };
            s.tags = if i == 1 {
                vec!["dns".to_string()]
            } else {
                vec!["wifi".to_string()]
            };
            store.insert(&s).unwrap();
        }
        let mut opts = ListOptions::new();
        opts.limit = 2;
        let page1 = store.list(&opts).unwrap();
        assert_eq!(page1.len(), 2);
        assert_eq!(page1[0].id, "s4");
        opts.offset = 2;
        assert_eq!(store.list(&opts).unwrap().len(), 2);
        opts.offset = 4;
        assert_eq!(store.list(&opts).unwrap().len(), 1);
        opts.offset = 99;
        assert!(store.list(&opts).unwrap().is_empty());
        let bad = ListOptions {
            limit: 0,
            ..ListOptions::new()
        };
        assert!(matches!(store.list(&bad), Err(Error::Validation(_))));
        let bad = ListOptions {
            limit: MAX_LIST_LIMIT + 1,
            ..ListOptions::new()
        };
        assert!(matches!(store.list(&bad), Err(Error::Validation(_))));
        let filtered = ListOptions {
            status: Some(SessionStatus::Completed),
            ..ListOptions::new()
        };
        assert_eq!(store.list(&filtered).unwrap().len(), 3);
        let tagged = ListOptions {
            tag: Some("dns".to_string()),
            ..ListOptions::new()
        };
        let rows = store.list(&tagged).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id, "s1");
        let injected = ListOptions {
            tag: Some("' OR '1'='1".to_string()),
            ..ListOptions::new()
        };
        assert!(store.list(&injected).unwrap().is_empty());
    }

    #[test]
    fn reopen_persists_and_v1_migrates_to_current() {
        let path = temp_db_path();
        {
            let raw = Connection::open(&path).unwrap();
            raw.execute_batch(MIGRATION_1).unwrap();
            raw.execute_batch("PRAGMA user_version = 1;").unwrap();
            raw.execute("INSERT INTO sessions (id, capture_path, provenance, started_at_ns, ended_at_ns, label, status, capture_loss_count) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)", params!["v1-1", "captures/old.pcapng", "paired", 1_700_000_000_000_000_000_i64, Option::<i64>::None, "old", "completed", 2_i64]).unwrap();
            raw.execute(
                "INSERT INTO session_tags (session_id, tag) VALUES (?1, ?2)",
                params!["v1-1", "wifi"],
            )
            .unwrap();
        }
        let store = Store::open(&path).unwrap();
        assert_eq!(store.schema_version().unwrap(), CURRENT_SCHEMA_VERSION);
        let got = store.get("v1-1").unwrap().unwrap();
        assert_eq!(got.evidence, None);
        assert_eq!(got.capture_loss_count, 2);
        assert_eq!(got.tags, vec!["wifi".to_string()]);
        drop(store);
        let store2 = Store::open(&path).unwrap();
        assert_eq!(store2.get("v1-1").unwrap().unwrap().id, "v1-1");
        drop(store2);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn malformed_stored_rows_are_reported_not_coerced() {
        let path = temp_db_path();
        {
            let store = Store::open(&path).unwrap();
            store.insert(&sample("good")).unwrap();
        }
        {
            let raw = Connection::open(&path).unwrap();
            raw.execute("INSERT INTO sessions (id, capture_path, provenance, started_at_ns, label, status, capture_loss_count) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)", params!["bad-status", "captures/x.pcapng", "local", 1_i64, "x", "bogus", 0_i64]).unwrap();
            raw.execute("INSERT INTO sessions (id, capture_path, provenance, started_at_ns, ended_at_ns, label, status, capture_loss_count) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)", params!["bad-time", "captures/x.pcapng", "local", 10_i64, 5_i64, "x", "completed", 0_i64]).unwrap();
            raw.execute(
                "INSERT INTO session_tags (session_id, tag) VALUES (?1, ?2)",
                params!["good", ""],
            )
            .unwrap();
        }
        let store = Store::open(&path).unwrap();
        assert_malformed_opt(store.get("bad-status"));
        assert_malformed_opt(store.get("bad-time"));
        assert_malformed_opt(store.get("good"));
        drop(store);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn unsupported_schema_version_is_rejected() {
        let path = temp_db_path();
        {
            let raw = Connection::open(&path).unwrap();
            raw.execute_batch("PRAGMA user_version = 99;").unwrap();
        }
        match Store::open(&path) {
            Err(Error::UnsupportedSchemaVersion(99)) => {}
            _ => panic!("expected UnsupportedSchemaVersion(99)"),
        }
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn schema_has_no_packet_bytes_column() {
        let store = Store::open_in_memory().unwrap();
        store.insert(&sample("s1")).unwrap();
        let conn = store.lock().unwrap();
        let sql: String = conn
            .query_row(
                "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = 'sessions'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert!(!sql.to_uppercase().contains("BLOB"));
        assert!(!sql.to_lowercase().contains("packet"));
    }
    #[test]
    fn attribution_and_virtual_vantage_survive_update_and_reopen() {
        let path = temp_db_path();
        let mut session = sample("attribution");
        session.capture_vantage = ProvenanceKind::VirtualInterface;
        session.attribution = Some(Attribution::inferred(
            "investigation app",
            AttributionEvidence::new(
                packet_core::AttributionLevel::Inferred,
                "Endpoint and time-window correlation",
            ),
        ));
        {
            let store = Store::open(&path).unwrap();
            store.insert(&session).unwrap();
            session.capture_vantage = ProvenanceKind::Reconstructed;
            assert!(store.update(&session).unwrap());
        }
        let store = Store::open(&path).unwrap();
        assert_eq!(
            store.get("attribution").unwrap().unwrap().capture_vantage,
            ProvenanceKind::Reconstructed
        );
        assert!(!store
            .get("attribution")
            .unwrap()
            .unwrap()
            .attribution
            .unwrap()
            .is_verified());
        session.attribution.as_mut().unwrap().level = packet_core::AttributionLevel::Verified;
        assert!(store.update(&session).is_err());
        drop(store);
        std::fs::remove_file(path).unwrap();
    }
}
