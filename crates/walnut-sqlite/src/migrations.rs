//! A tiny migration runner: numbered SQL files applied in order, with the number of the last
//! applied file stored in SQLite's built-in `user_version` header field.

use rusqlite::Connection;

// ANCHOR: migrations
/// (name, SQL). Never edit an applied migration: add a new one at the end.
pub const MIGRATIONS: &[(&str, &str)] = &[
    ("001_init", include_str!("../sql/001_init.sql")),
    ("002_search", include_str!("../sql/002_search.sql")),
    ("003_archived", include_str!("../sql/003_archived.sql")),
    ("004_budget_goal_income", include_str!("../sql/004_budget_goal_income.sql")),
];

pub fn schema_version(conn: &Connection) -> rusqlite::Result<i64> {
    conn.pragma_query_value(None, "user_version", |row| row.get(0))
}

/// Apply every migration newer than the database's `user_version`. Each one runs in its own
/// transaction, so a failure leaves the database exactly at the last good version.
pub fn run(conn: &mut Connection) -> rusqlite::Result<i64> {
    let current = schema_version(conn)?;
    if current > MIGRATIONS.len() as i64 {
        return Err(rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_MISMATCH),
            Some(format!("database schema version {current} is newer than this program understands")),
        ));
    }
    for (index, (_name, sql)) in MIGRATIONS.iter().enumerate().skip(current as usize) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", index as i64 + 1)?;
        tx.commit()?;
    }
    schema_version(conn)
}
// ANCHOR_END: migrations
