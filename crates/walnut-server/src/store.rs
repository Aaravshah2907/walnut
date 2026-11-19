//! The authentication database: users, email-verification tokens and sessions.
//! (Each user's *financial* data lives in a separate SQLite file; see `AppState::user_repo`.)

use std::path::Path;
use std::sync::Mutex;

use rusqlite::{Connection, OptionalExtension, params};

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("that email address is already registered")]
    EmailTaken,
    #[error("database error: {0}")]
    Db(#[from] rusqlite::Error),
}

#[derive(Debug, Clone)]
pub struct User {
    pub id: i64,
    pub email: String,
    pub password_hash: String,
    pub email_verified: bool,
    pub totp_secret: Option<String>,
    pub totp_enabled: bool,
    pub totp_last_step: u64,
}

pub const PURPOSE_VERIFY: &str = "verify";
pub const PURPOSE_SESSION: &str = "session";

// ANCHOR: schema
const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS users (
    id              INTEGER PRIMARY KEY,
    email           TEXT    NOT NULL UNIQUE,
    password_hash   TEXT    NOT NULL,
    email_verified  INTEGER NOT NULL DEFAULT 0,
    totp_secret     TEXT,
    totp_enabled    INTEGER NOT NULL DEFAULT 0,
    totp_last_step  INTEGER NOT NULL DEFAULT 0,
    created_at      INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS tokens (
    hash        TEXT    PRIMARY KEY,           -- SHA-256 of the token; the token itself is never stored
    user_id     INTEGER NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    purpose     TEXT    NOT NULL,              -- 'verify' (email link) or 'session' (cookie)
    expires_at  INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_tokens_expiry ON tokens (expires_at);
";
// ANCHOR_END: schema

pub struct AuthStore {
    conn: Mutex<Connection>,
}

const USER_COLUMNS: &str = "id, email, password_hash, email_verified, totp_secret, totp_enabled, totp_last_step";

fn user_from_row(r: &rusqlite::Row) -> rusqlite::Result<User> {
    Ok(User {
        id: r.get(0)?,
        email: r.get(1)?,
        password_hash: r.get(2)?,
        email_verified: r.get::<_, i64>(3)? != 0,
        totp_secret: r.get(4)?,
        totp_enabled: r.get::<_, i64>(5)? != 0,
        totp_last_step: r.get::<_, i64>(6)? as u64,
    })
}

impl AuthStore {
    pub fn open(path: &Path) -> Result<AuthStore, StoreError> {
        Self::init(Connection::open(path)?)
    }

    pub fn open_in_memory() -> Result<AuthStore, StoreError> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> Result<AuthStore, StoreError> {
        conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL; PRAGMA busy_timeout = 5000;")?;
        conn.execute_batch(SCHEMA)?;
        Ok(AuthStore { conn: Mutex::new(conn) })
    }

    fn conn(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.conn.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn create_user(&self, email: &str, password_hash: &str, now: i64) -> Result<i64, StoreError> {
        let result = self.conn().execute(
            "INSERT INTO users (email, password_hash, created_at) VALUES (?1, ?2, ?3)",
            params![email, password_hash, now],
        );
        match result {
            Ok(_) => Ok(self.conn().last_insert_rowid()),
            Err(rusqlite::Error::SqliteFailure(e, _)) if e.code == rusqlite::ErrorCode::ConstraintViolation => Err(StoreError::EmailTaken),
            Err(e) => Err(e.into()),
        }
    }

    pub fn user_by_email(&self, email: &str) -> Result<Option<User>, StoreError> {
        let sql = format!("SELECT {USER_COLUMNS} FROM users WHERE email = ?1");
        Ok(self.conn().query_row(&sql, params![email], user_from_row).optional()?)
    }

    pub fn add_token(&self, hash: &str, user_id: i64, purpose: &str, expires_at: i64) -> Result<(), StoreError> {
        self.conn().execute(
            "INSERT INTO tokens (hash, user_id, purpose, expires_at) VALUES (?1, ?2, ?3, ?4)",
            params![hash, user_id, purpose, expires_at],
        )?;
        Ok(())
    }

    /// Use a one-time token: returns its user and deletes it, so a link works exactly once.
    pub fn consume_token(&self, hash: &str, purpose: &str, now: i64) -> Result<Option<i64>, StoreError> {
        let conn = self.conn();
        let user: Option<i64> = conn
            .query_row("SELECT user_id FROM tokens WHERE hash = ?1 AND purpose = ?2 AND expires_at > ?3", params![hash, purpose, now], |r| r.get(0))
            .optional()?;
        conn.execute("DELETE FROM tokens WHERE hash = ?1", params![hash])?;
        Ok(user)
    }

    /// The user behind a live session token, if any.
    pub fn session_user(&self, hash: &str, now: i64) -> Result<Option<User>, StoreError> {
        let sql = format!(
            "SELECT {} FROM users u JOIN tokens t ON t.user_id = u.id WHERE t.hash = ?1 AND t.purpose = 'session' AND t.expires_at > ?2",
            USER_COLUMNS.split(", ").map(|c| format!("u.{c}")).collect::<Vec<_>>().join(", ")
        );
        Ok(self.conn().query_row(&sql, params![hash, now], user_from_row).optional()?)
    }

    pub fn delete_token(&self, hash: &str) -> Result<(), StoreError> {
        self.conn().execute("DELETE FROM tokens WHERE hash = ?1", params![hash])?;
        Ok(())
    }

    pub fn purge_expired(&self, now: i64) -> Result<usize, StoreError> {
        Ok(self.conn().execute("DELETE FROM tokens WHERE expires_at <= ?1", params![now])?)
    }

    pub fn mark_verified(&self, user_id: i64) -> Result<(), StoreError> {
        self.conn().execute("UPDATE users SET email_verified = 1 WHERE id = ?1", params![user_id])?;
        Ok(())
    }

    pub fn set_totp_secret(&self, user_id: i64, secret: &str) -> Result<(), StoreError> {
        self.conn().execute("UPDATE users SET totp_secret = ?1, totp_enabled = 0, totp_last_step = 0 WHERE id = ?2", params![secret, user_id])?;
        Ok(())
    }

    pub fn enable_totp(&self, user_id: i64, step: u64) -> Result<(), StoreError> {
        self.conn().execute("UPDATE users SET totp_enabled = 1, totp_last_step = ?1 WHERE id = ?2", params![step as i64, user_id])?;
        Ok(())
    }

    // ANCHOR: replay
    /// Record that `step` has been used. Returns false if this step (or a later one) was already
    /// accepted, which blocks replaying a code someone shoulder-surfed or a proxy captured.
    pub fn use_totp_step(&self, user_id: i64, step: u64) -> Result<bool, StoreError> {
        let changed = self.conn().execute(
            "UPDATE users SET totp_last_step = ?1 WHERE id = ?2 AND totp_last_step < ?1",
            params![step as i64, user_id],
        )?;
        Ok(changed == 1)
    }
    // ANCHOR_END: replay
}
