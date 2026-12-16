//! `SqliteRepo`: Walnut's `Repository` implemented with plain SQL through `rusqlite`.

use std::path::Path;

use chrono::{DateTime, NaiveDate, Utc};
use rusqlite::types::Value;
use rusqlite::{Connection, ErrorCode, OptionalExtension, Row, params, params_from_iter};
use walnut_core::codec::*;
use walnut_core::model::*;
use walnut_core::rates::RateTable;
use walnut_core::repo::{RepoError, RepoResult, Repository, TxFilter};
use walnut_core::{Currency, Money};

pub mod migrations;
pub mod cashew;

// ANCHOR: errors
/// Map rusqlite errors into the repository's error type. A broken constraint (a foreign key,
/// a CHECK) is the caller's mistake (`Invalid`); anything else is a storage failure.
trait StorageExt<T> {
    fn storage(self) -> RepoResult<T>;
}

impl<T> StorageExt<T> for rusqlite::Result<T> {
    fn storage(self) -> RepoResult<T> {
        self.map_err(|e| match &e {
            rusqlite::Error::SqliteFailure(f, _) if f.code == ErrorCode::ConstraintViolation => {
                RepoError::Invalid(e.to_string())
            }
            _ => RepoError::Storage(e.to_string()),
        })
    }
}

/// Row-mapping closures must return `rusqlite::Result`; this wraps our own errors for them.
fn conv<T>(result: Result<T, RepoError>) -> rusqlite::Result<T> {
    result.map_err(|e| rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e)))
}
// ANCHOR_END: errors

pub struct SqliteRepo {
    conn: Connection,
}

impl SqliteRepo {
    // ANCHOR: open
    pub fn open(path: &Path) -> RepoResult<SqliteRepo> {
        let existed = path.exists() && path.metadata().map(|m| m.len() > 0).unwrap_or(false);
        let conn = Connection::open(path).storage()?;
        if existed {
            let current = migrations::schema_version(&conn).unwrap_or(0);
            let target = migrations::MIGRATIONS.len() as i64;
            if current > 0 && current < target {
                let dir = path.parent().map(|p| p.join("backups")).unwrap_or_else(|| std::path::PathBuf::from("backups"));
                if std::fs::create_dir_all(&dir).is_ok() {
                    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("walnut");
                    let stamp = chrono::Local::now().format("%Y-%m-%d_%H-%M-%S");
                    let backup_path = dir.join(format!("{stem}-pre-v{target}-{stamp}.db"));
                    let _ = std::fs::copy(path, backup_path);
                }
            }
        }
        SqliteRepo::init(conn)
    }

    pub fn open_in_memory() -> RepoResult<SqliteRepo> {
        SqliteRepo::init(Connection::open_in_memory().storage()?)
    }

    fn init(mut conn: Connection) -> RepoResult<SqliteRepo> {
        // Foreign keys are OFF by default in SQLite: turn them on for every connection.
        conn.pragma_update(None, "foreign_keys", true).storage()?;
        // Write-ahead logging lets the TUI and a web server read while the other writes.
        conn.pragma_update(None, "journal_mode", "WAL").storage()?;
        conn.busy_timeout(std::time::Duration::from_secs(5)).storage()?;
        migrations::run(&mut conn).storage()?;
        Ok(SqliteRepo { conn })
    }
    // ANCHOR_END: open

    pub fn schema_version(&self) -> RepoResult<i64> {
        migrations::schema_version(&self.conn).storage()
    }

    // ANCHOR: batch
    /// Run `work` inside one SQL transaction: all of it happens, or none of it does.
    /// Calls can nest: an inner call becomes a SAVEPOINT, so it can roll back on its own.
    pub fn in_transaction<T>(&mut self, work: impl FnOnce(&mut Self) -> RepoResult<T>) -> RepoResult<T> {
        let nested = !self.conn.is_autocommit(); // already inside BEGIN ... COMMIT?
        let (begin, commit, rollback) = if nested {
            ("SAVEPOINT walnut_nested", "RELEASE walnut_nested", "ROLLBACK TO walnut_nested; RELEASE walnut_nested")
        } else {
            ("BEGIN IMMEDIATE", "COMMIT", "ROLLBACK")
        };
        self.conn.execute_batch(begin).storage()?;
        match work(self) {
            Ok(value) => {
                self.conn.execute_batch(commit).storage()?;
                Ok(value)
            }
            Err(e) => {
                let _ = self.conn.execute_batch(rollback);
                Err(e)
            }
        }
    }
    // ANCHOR_END: batch

    /// Full-text search (SQLite FTS5): words match as prefixes, best matches first.
    pub fn search(&self, query: &str, limit: usize) -> RepoResult<Vec<TransactionId>> {
        let fts: Vec<String> = query
            .split_whitespace()
            .map(|w| format!("\"{}\"*", w.replace('"', "")))
            .collect();
        if fts.is_empty() {
            return Ok(Vec::new());
        }
        let mut stmt = self
            .conn
            .prepare(
                "SELECT rowid FROM transactions_fts WHERE transactions_fts MATCH ?1 \
                 ORDER BY bm25(transactions_fts) LIMIT ?2",
            )
            .storage()?;
        let rows = stmt
            .query_map(params![fts.join(" "), limit as i64], |r| r.get::<_, i64>(0).map(TransactionId))
            .storage()?;
        rows.collect::<rusqlite::Result<Vec<_>>>().storage()
    }

    /// A consistent copy of the whole database in one file (safe while the app is running).
    pub fn backup_to(&self, path: &Path) -> RepoResult<()> {
        if path.exists() {
            return Err(RepoError::Invalid(format!("{} already exists", path.display())));
        }
        self.conn.execute("VACUUM INTO ?1", params![path.to_string_lossy()]).storage()?;
        Ok(())
    }

    pub fn integrity_ok(&self) -> RepoResult<bool> {
        let result: String = self.conn.query_row("PRAGMA integrity_check", [], |r| r.get(0)).storage()?;
        Ok(result == "ok")
    }

    /// Check foreign keys, quick check, and vacuum the database
    pub fn doctor_check(&self) -> RepoResult<Vec<String>> {
        let mut issues = Vec::new();

        // 1. PRAGMA integrity_check
        let integrity: String = self.conn.query_row("PRAGMA integrity_check", [], |r| r.get(0)).storage()?;
        if integrity != "ok" {
            issues.push(format!("Integrity check failure: {integrity}"));
        }

        // 2. PRAGMA foreign_key_check
        let mut fk_stmt = self.conn.prepare("PRAGMA foreign_key_check").storage()?;
        let fk_rows = fk_stmt.query_map([], |r| {
            let table: String = r.get(0)?;
            let rowid: i64 = r.get(1)?;
            let parent: String = r.get(2)?;
            let fkid: i64 = r.get(3)?;
            Ok(format!("Foreign key violation in table '{table}' rowid {rowid} pointing to '{parent}' (fkid {fkid})"))
        }).storage()?;
        for issue in fk_rows.flatten() {
            issues.push(issue);
        }

        Ok(issues)
    }

    /// Rebuilds the FTS5 index from the raw transactions table.
    pub fn rebuild_fts(&self) -> RepoResult<()> {
        self.conn.execute("INSERT INTO transactions_fts(transactions_fts) VALUES('rebuild')", []).storage()?;
        Ok(())
    }

    /// Defragments the SQLite database and shrinks file size.
    pub fn vacuum(&self) -> RepoResult<()> {
        self.conn.execute("VACUUM", []).storage()?;
        Ok(())
    }

    fn expect_changed(&self, changed: usize, what: &'static str) -> RepoResult<()> {
        if changed == 0 { Err(RepoError::NotFound(what)) } else { Ok(()) }
    }
}

// ---- row mapping ---------------------------------------------------------------------------

fn account_row(r: &Row) -> rusqlite::Result<Account> {
    Ok(Account {
        id: AccountId(r.get(0)?),
        name: r.get(1)?,
        kind: conv(enum_from_text(&r.get::<_, String>(2)?))?,
        currency: conv(currency_from_text(&r.get::<_, String>(3)?))?,
        opening_balance: conv(money_from_parts(r.get(4)?, &r.get::<_, String>(3)?))?,
        archived: r.get::<_, i64>(5)? != 0,
    })
}

fn category_row(r: &Row) -> rusqlite::Result<Category> {
    let color: String = r.get(7)?;
    Ok(Category {
        id: CategoryId(r.get(0)?),
        name: r.get(1)?,
        parent: r.get::<_, Option<i64>>(2)?.map(CategoryId),
        flow: conv(enum_from_text(&r.get::<_, String>(3)?))?,
        icon: Icon {
            emoji: r.get(4)?,
            nerd: char::from_u32(r.get::<_, i64>(5)? as u32).unwrap_or('?'),
            symbol: r.get::<_, String>(6)?.chars().next().unwrap_or('?'),
        },
        color: Rgb::from_hex(&color).unwrap_or(Rgb(128, 128, 128)),
        archived: r.get::<_, i64>(8)? != 0,
    })
}

const TX_COLUMNS: &str = "id, account_id, category_id, goal_id, title, note, amount_minor, currency, \
                          date, kind, status, rate_to_base, recurrence, tags";

fn transaction_row(r: &Row) -> rusqlite::Result<Transaction> {
    Ok(Transaction {
        id: TransactionId(r.get(0)?),
        account: AccountId(r.get(1)?),
        category: r.get::<_, Option<i64>>(2)?.map(CategoryId),
        goal: r.get::<_, Option<i64>>(3)?.map(GoalId),
        title: r.get(4)?,
        note: r.get(5)?,
        amount: conv(money_from_parts(r.get(6)?, &r.get::<_, String>(7)?))?,
        date: conv(date_from_text(&r.get::<_, String>(8)?))?,
        kind: conv(enum_from_text(&r.get::<_, String>(9)?))?,
        status: conv(enum_from_text(&r.get::<_, String>(10)?))?,
        rate_to_base: r.get::<_, Option<String>>(11)?.map(|t| conv(decimal_from_text(&t))).transpose()?,
        recurrence: r.get::<_, Option<String>>(12)?.map(|t| conv(json_from_text(&t))).transpose()?,
        tags: conv(json_from_text(&r.get::<_, String>(13)?))?,
    })
}

fn budget_row(r: &Row) -> rusqlite::Result<Budget> {
    Ok(Budget {
        id: BudgetId(r.get(0)?),
        name: r.get(1)?,
        limit: conv(money_from_parts(r.get(2)?, &r.get::<_, String>(3)?))?,
        period: conv(json_from_text(&r.get::<_, String>(4)?))?,
        scope: conv(json_from_text(&r.get::<_, String>(5)?))?,
        income: r.get::<_, i64>(6)? != 0,
        archived: r.get::<_, i64>(7)? != 0,
    })
}

fn goal_row(r: &Row) -> rusqlite::Result<Goal> {
    Ok(Goal {
        id: GoalId(r.get(0)?),
        name: r.get(1)?,
        kind: conv(enum_from_text(&r.get::<_, String>(2)?))?,
        target: conv(money_from_parts(r.get(3)?, &r.get::<_, String>(4)?))?,
        deadline: r.get::<_, Option<String>>(5)?.map(|t| conv(date_from_text(&t))).transpose()?,
        income: r.get::<_, i64>(6)? != 0,
        archived: r.get::<_, i64>(7)? != 0,
    })
}

fn opt_i64<T>(id: Option<T>, get: impl Fn(T) -> i64) -> Option<i64> {
    id.map(get)
}

// ---- the Repository implementation -----------------------------------------------------------

impl Repository for SqliteRepo {
    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }

    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }

    fn accounts(&self) -> RepoResult<Vec<Account>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name, kind, currency, opening_minor, archived FROM accounts ORDER BY id")
            .storage()?;
        stmt.query_map([], account_row).storage()?.collect::<rusqlite::Result<_>>().storage()
    }

    fn add_account(&mut self, new: NewAccount) -> RepoResult<Account> {
        self.conn
            .execute(
                "INSERT INTO accounts (name, kind, currency, opening_minor, archived) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![new.name, enum_to_text(&new.kind), new.currency.code(), new.opening_balance.minor(), new.archived],
            )
            .storage()?;
        Ok(new.with_id(AccountId(self.conn.last_insert_rowid())))
    }

    fn update_account(&mut self, a: &Account) -> RepoResult<()> {
        let changed = self
            .conn
            .execute(
                "UPDATE accounts SET name = ?1, kind = ?2, currency = ?3, opening_minor = ?4, archived = ?5 WHERE id = ?6",
                params![a.name, enum_to_text(&a.kind), a.currency.code(), a.opening_balance.minor(), a.archived, a.id.0],
            )
            .storage()?;
        self.expect_changed(changed, "account")
    }

    fn delete_account(&mut self, id: AccountId) -> RepoResult<()> {
        let changed = self.conn.execute("DELETE FROM accounts WHERE id = ?1", params![id.0]).storage()?;
        self.expect_changed(changed, "account")
    }

    fn categories(&self) -> RepoResult<Vec<Category>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name, parent_id, flow, icon_emoji, icon_nerd, icon_symbol, color, archived FROM categories ORDER BY id")
            .storage()?;
        stmt.query_map([], category_row).storage()?.collect::<rusqlite::Result<_>>().storage()
    }

    fn add_category(&mut self, new: NewCategory) -> RepoResult<Category> {
        self.conn
            .execute(
                "INSERT INTO categories (name, parent_id, flow, icon_emoji, icon_nerd, icon_symbol, color, archived) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    new.name,
                    opt_i64(new.parent, |p| p.0),
                    enum_to_text(&new.flow),
                    new.icon.emoji,
                    new.icon.nerd as i64,
                    new.icon.symbol.to_string(),
                    new.color.to_hex(),
                    new.archived as i64
                ],
            )
            .storage()?;
        Ok(new.with_id(CategoryId(self.conn.last_insert_rowid())))
    }

    fn update_category(&mut self, c: &Category) -> RepoResult<()> {
        let changed = self
            .conn
            .execute(
                "UPDATE categories SET name = ?1, parent_id = ?2, flow = ?3, icon_emoji = ?4, icon_nerd = ?5, icon_symbol = ?6, color = ?7, archived = ?8 WHERE id = ?9",
                params![
                    c.name,
                    opt_i64(c.parent, |p| p.0),
                    enum_to_text(&c.flow),
                    c.icon.emoji,
                    c.icon.nerd as i64,
                    c.icon.symbol.to_string(),
                    c.color.to_hex(),
                    c.archived as i64,
                    c.id.0
                ],
            )
            .storage()?;
        self.expect_changed(changed, "category")
    }

    fn delete_category(&mut self, id: CategoryId) -> RepoResult<()> {
        let changed = self.conn.execute("DELETE FROM categories WHERE id = ?1", params![id.0]).storage()?;
        self.expect_changed(changed, "category")
    }

    // ANCHOR: filter_sql
    /// Turn a `TxFilter` into SQL. Values always go through `?` placeholders, never into the SQL
    /// text, so no input can change the meaning of the query (no SQL injection).
    fn transactions(&self, f: &TxFilter) -> RepoResult<Vec<Transaction>> {
        let mut clauses: Vec<String> = Vec::new();
        let mut args: Vec<Value> = Vec::new();
        let mut add = |clause: &str, value: Value| {
            args.push(value);
            clauses.push(clause.replace('?', &format!("?{}", args.len())));
        };
        if let Some(d) = f.from {
            add("date >= ?", Value::Text(date_to_text(d)));
        }
        if let Some(d) = f.to {
            add("date <= ?", Value::Text(date_to_text(d)));
        }
        if let Some(a) = f.account {
            add("account_id = ?", Value::Integer(a.0));
        }
        if let Some(c) = f.category {
            add("category_id = ?", Value::Integer(c.0));
        }
        if let Some(k) = f.kind {
            add("kind = ?", Value::Text(enum_to_text(&k)));
        }
        if let Some(s) = f.status {
            add("status = ?", Value::Text(enum_to_text(&s)));
        }
        if let Some(text) = &f.text {
            let pattern = format!("%{}%", text.to_lowercase().replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_"));
            add(
                "(lower(title) LIKE ? ESCAPE '\\' OR lower(note) LIKE ? ESCAPE '\\' OR lower(tags) LIKE ? ESCAPE '\\')",
                Value::Text(pattern),
            );
        }
        let where_sql = if clauses.is_empty() { String::new() } else { format!(" WHERE {}", clauses.join(" AND ")) };
        let sql = format!("SELECT {TX_COLUMNS} FROM transactions{where_sql} ORDER BY date DESC, id DESC");
        let mut stmt = self.conn.prepare_cached(&sql).storage()?;
        stmt.query_map(params_from_iter(args.iter()), transaction_row).storage()?.collect::<rusqlite::Result<_>>().storage()
    }
    // ANCHOR_END: filter_sql

    fn transaction(&self, id: TransactionId) -> RepoResult<Transaction> {
        self.conn
            .query_row(&format!("SELECT {TX_COLUMNS} FROM transactions WHERE id = ?1"), params![id.0], transaction_row)
            .optional()
            .storage()?
            .ok_or(RepoError::NotFound("transaction"))
    }

    fn add_transaction(&mut self, new: NewTransaction) -> RepoResult<Transaction> {
        self.conn
            .execute(
                "INSERT INTO transactions (account_id, category_id, goal_id, title, note, amount_minor, currency, \
                 date, kind, status, rate_to_base, recurrence, tags) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13)",
                params![
                    new.account.0,
                    opt_i64(new.category, |c| c.0),
                    opt_i64(new.goal, |g| g.0),
                    new.title,
                    new.note,
                    new.amount.minor(),
                    new.amount.currency().code(),
                    date_to_text(new.date),
                    enum_to_text(&new.kind),
                    enum_to_text(&new.status),
                    new.rate_to_base.map(|r| r.to_string()),
                    new.recurrence.as_ref().map(json_to_text),
                    json_to_text(&new.tags),
                ],
            )
            .storage()?;
        Ok(new.with_id(TransactionId(self.conn.last_insert_rowid())))
    }

    fn add_transactions_atomic(&mut self, batch: Vec<NewTransaction>) -> RepoResult<Vec<Transaction>> {
        self.in_transaction(|repo| batch.into_iter().map(|tx| repo.add_transaction(tx)).collect())
    }

    fn update_transaction(&mut self, t: &Transaction) -> RepoResult<()> {
        let changed = self
            .conn
            .execute(
                "UPDATE transactions SET account_id=?1, category_id=?2, goal_id=?3, title=?4, note=?5, amount_minor=?6, \
                 currency=?7, date=?8, kind=?9, status=?10, rate_to_base=?11, recurrence=?12, tags=?13 WHERE id=?14",
                params![
                    t.account.0,
                    opt_i64(t.category, |c| c.0),
                    opt_i64(t.goal, |g| g.0),
                    t.title,
                    t.note,
                    t.amount.minor(),
                    t.amount.currency().code(),
                    date_to_text(t.date),
                    enum_to_text(&t.kind),
                    enum_to_text(&t.status),
                    t.rate_to_base.map(|r| r.to_string()),
                    t.recurrence.as_ref().map(json_to_text),
                    json_to_text(&t.tags),
                    t.id.0,
                ],
            )
            .storage()?;
        self.expect_changed(changed, "transaction")
    }

    fn delete_transaction(&mut self, id: TransactionId) -> RepoResult<()> {
        let changed = self.conn.execute("DELETE FROM transactions WHERE id = ?1", params![id.0]).storage()?;
        self.expect_changed(changed, "transaction")
    }

    fn budgets(&self) -> RepoResult<Vec<Budget>> {
        let mut stmt = self.conn.prepare("SELECT id, name, limit_minor, currency, period, scope, income, archived FROM budgets ORDER BY id").storage()?;
        stmt.query_map([], budget_row).storage()?.collect::<rusqlite::Result<_>>().storage()
    }

    fn add_budget(&mut self, new: NewBudget) -> RepoResult<Budget> {
        self.conn
            .execute(
                "INSERT INTO budgets (name, limit_minor, currency, period, scope, income, archived) VALUES (?1,?2,?3,?4,?5,?6,?7)",
                params![new.name, new.limit.minor(), new.limit.currency().code(), json_to_text(&new.period), json_to_text(&new.scope), new.income as i64, new.archived as i64],
            )
            .storage()?;
        Ok(new.with_id(BudgetId(self.conn.last_insert_rowid())))
    }

    fn update_budget(&mut self, b: &Budget) -> RepoResult<()> {
        let changed = self
            .conn
            .execute(
                "UPDATE budgets SET name = ?1, limit_minor = ?2, currency = ?3, period = ?4, scope = ?5, income = ?6, archived = ?7 WHERE id = ?8",
                params![b.name, b.limit.minor(), b.limit.currency().code(), json_to_text(&b.period), json_to_text(&b.scope), b.income as i64, b.archived as i64, b.id.0],
            )
            .storage()?;
        self.expect_changed(changed, "budget")
    }

    fn delete_budget(&mut self, id: BudgetId) -> RepoResult<()> {
        let changed = self.conn.execute("DELETE FROM budgets WHERE id = ?1", params![id.0]).storage()?;
        self.expect_changed(changed, "budget")
    }

    fn goals(&self) -> RepoResult<Vec<Goal>> {
        let mut stmt = self.conn.prepare("SELECT id, name, kind, target_minor, currency, deadline, income, archived FROM goals ORDER BY id").storage()?;
        stmt.query_map([], goal_row).storage()?.collect::<rusqlite::Result<_>>().storage()
    }

    fn add_goal(&mut self, new: NewGoal) -> RepoResult<Goal> {
        self.conn
            .execute(
                "INSERT INTO goals (name, kind, target_minor, currency, deadline, income, archived) VALUES (?1,?2,?3,?4,?5,?6,?7)",
                params![new.name, enum_to_text(&new.kind), new.target.minor(), new.target.currency().code(), new.deadline.map(date_to_text), new.income as i64, new.archived as i64],
            )
            .storage()?;
        Ok(new.with_id(GoalId(self.conn.last_insert_rowid())))
    }

    fn update_goal(&mut self, g: &Goal) -> RepoResult<()> {
        let changed = self
            .conn
            .execute(
                "UPDATE goals SET name = ?1, kind = ?2, target_minor = ?3, currency = ?4, deadline = ?5, income = ?6, archived = ?7 WHERE id = ?8",
                params![g.name, enum_to_text(&g.kind), g.target.minor(), g.target.currency().code(), g.deadline.map(date_to_text), g.income as i64, g.archived as i64, g.id.0],
            )
            .storage()?;
        self.expect_changed(changed, "goal")
    }

    fn delete_goal(&mut self, id: GoalId) -> RepoResult<()> {
        let changed = self.conn.execute("DELETE FROM goals WHERE id = ?1", params![id.0]).storage()?;
        self.expect_changed(changed, "goal")
    }

    fn settings(&self) -> RepoResult<Settings> {
        let json: Option<String> =
            self.conn.query_row("SELECT value FROM settings WHERE key = 'settings'", [], |r| r.get(0)).optional().storage()?;
        match json {
            Some(text) => json_from_text(&text),
            None => Ok(Settings::default()),
        }
    }

    fn save_settings(&mut self, settings: &Settings) -> RepoResult<()> {
        self.conn
            .execute(
                "INSERT INTO settings (key, value) VALUES ('settings', ?1) \
                 ON CONFLICT (key) DO UPDATE SET value = excluded.value",
                params![json_to_text(settings)],
            )
            .storage()?;
        Ok(())
    }

    fn rates(&self) -> RepoResult<Option<RateTable>> {
        let meta: Option<(String, Option<String>, Option<String>)> = self
            .conn
            .query_row("SELECT base, fetched_at, next_update FROM rate_meta WHERE id = 1", [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .optional()
            .storage()?;
        let Some((base, fetched, next)) = meta else { return Ok(None) };
        let mut stmt = self.conn.prepare("SELECT currency, per_base FROM rates").storage()?;
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
            .storage()?
            .collect::<rusqlite::Result<Vec<_>>>()
            .storage()?;
        let mut entries = Vec::new();
        for (code, text) in rows {
            entries.push((currency_from_text(&code)?, decimal_from_text(&text)?));
        }
        let parse = |t: Option<String>| t.and_then(|s| DateTime::parse_from_rfc3339(&s).ok()).map(|d| d.with_timezone(&Utc));
        Ok(Some(RateTable::from_parts(currency_from_text(&base)?, entries, parse(fetched), parse(next))))
    }

    fn save_rates(&mut self, table: &RateTable) -> RepoResult<()> {
        self.in_transaction(|repo| {
            repo.conn.execute("DELETE FROM rates", []).storage()?;
            for (currency, per_base) in table.entries() {
                repo.conn.execute("INSERT INTO rates (currency, per_base) VALUES (?1, ?2)", params![currency.code(), per_base.to_string()]).storage()?;
            }
            repo.conn
                .execute(
                    "INSERT INTO rate_meta (id, base, fetched_at, next_update) VALUES (1, ?1, ?2, ?3) \
                     ON CONFLICT (id) DO UPDATE SET base = excluded.base, fetched_at = excluded.fetched_at, next_update = excluded.next_update",
                    params![table.base().code(), table.fetched_at().map(|d| d.to_rfc3339()), table.next_update().map(|d| d.to_rfc3339())],
                )
                .storage()?;
            Ok(())
        })
    }

    fn search(&self, query: &str, limit: usize) -> RepoResult<Vec<TransactionId>> {
        self.search(query, limit)
    }
}

#[allow(dead_code)]
fn _types(_: NaiveDate, _: Currency, _: Money) {}

#[cfg(test)]
mod tests {
    use walnut_core::repo::{MemoryRepo, testing};
    use walnut_core::sample::{demo_today, populate};

    use super::*;

    fn temp_db(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("walnut-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("walnut.db")
    }

    #[test]
    fn passes_the_shared_conformance_suite() {
        testing::run_all(&mut SqliteRepo::open_in_memory().unwrap());
    }

    #[test]
    fn atomic_transaction_batch_rolls_back_on_constraint_failure() {
        let mut repo = SqliteRepo::open_in_memory().unwrap();
        let account = repo.add_account(testing::sample_account("Checking", Currency::USD)).unwrap();
        let valid = testing::sample_tx(account.id, "Valid", -100, "2026-01-01");
        let invalid = testing::sample_tx(AccountId(999), "Invalid", -200, "2026-01-01");
        assert!(repo.add_transactions_atomic(vec![valid, invalid]).is_err());
        assert!(repo.transactions(&TxFilter::default()).unwrap().is_empty());
    }

    #[test]
    fn migrations_are_idempotent_and_versioned() {
        let path = temp_db("migrate");
        let first = SqliteRepo::open(&path).unwrap();
        assert_eq!(first.schema_version().unwrap(), migrations::MIGRATIONS.len() as i64);
        drop(first);
        let again = SqliteRepo::open(&path).unwrap(); // re-opening must not re-run anything
        assert_eq!(again.schema_version().unwrap(), migrations::MIGRATIONS.len() as i64);
        assert!(again.integrity_ok().unwrap());
    }

    #[test]
    fn data_survives_closing_the_database() {
        let path = temp_db("persist");
        let mut repo = SqliteRepo::open(&path).unwrap();
        let account = repo.add_account(testing::sample_account("Checking", Currency::USD)).unwrap();
        repo.add_transaction(testing::sample_tx(account.id, "Coffee", -450, "2026-11-01")).unwrap();
        drop(repo);
        let repo = SqliteRepo::open(&path).unwrap();
        assert_eq!(repo.transactions(&TxFilter::default()).unwrap()[0].title, "Coffee");
    }

    #[test]
    fn demo_data_is_identical_in_memory_and_in_sqlite() {
        let mut memory = MemoryRepo::new();
        populate(&mut memory, demo_today(), 7).unwrap();
        let mut sql = SqliteRepo::open_in_memory().unwrap();
        sql.in_transaction(|r| populate(r, demo_today(), 7)).unwrap();
        assert_eq!(memory.accounts().unwrap(), sql.accounts().unwrap());
        assert_eq!(memory.categories().unwrap(), sql.categories().unwrap());
        assert_eq!(memory.goals().unwrap(), sql.goals().unwrap());
        assert_eq!(memory.budgets().unwrap(), sql.budgets().unwrap());
        assert_eq!(memory.transactions(&TxFilter::default()).unwrap(), sql.transactions(&TxFilter::default()).unwrap());
        assert_eq!(memory.rates().unwrap(), sql.rates().unwrap());
    }

    #[test]
    fn full_text_search_ranks_prefix_matches() {
        let mut repo = SqliteRepo::open_in_memory().unwrap();
        let a = repo.add_account(testing::sample_account("Checking", Currency::USD)).unwrap();
        for (title, date) in [("Blue Bottle Coffee", "2026-11-01"), ("Whole Foods", "2026-11-02"), ("Coffee beans", "2026-11-03")] {
            repo.add_transaction(testing::sample_tx(a.id, title, -500, date)).unwrap();
        }
        assert_eq!(repo.search("coff", 10).unwrap().len(), 2);
        assert_eq!(repo.search("whole food", 10).unwrap().len(), 1);
        assert!(repo.search("", 10).unwrap().is_empty());
        // deleting a row removes it from the index too (the triggers at work)
        let id = repo.search("beans", 10).unwrap()[0];
        repo.delete_transaction(id).unwrap();
        assert_eq!(repo.search("coff", 10).unwrap().len(), 1);
    }

    #[test]
    fn user_input_cannot_inject_sql() {
        let mut repo = SqliteRepo::open_in_memory().unwrap();
        let a = repo.add_account(testing::sample_account("Checking", Currency::USD)).unwrap();
        repo.add_transaction(testing::sample_tx(a.id, "Coffee", -450, "2026-11-01")).unwrap();
        let hostile = TxFilter { text: Some("x'; DROP TABLE transactions; --".into()), ..Default::default() };
        assert!(repo.transactions(&hostile).unwrap().is_empty());
        assert_eq!(repo.transactions(&TxFilter::default()).unwrap().len(), 1); // still there
        let percent = TxFilter { text: Some("%".into()), ..Default::default() };
        assert!(repo.transactions(&percent).unwrap().is_empty(), "a literal % must not act as a wildcard");
    }

    #[test]
    fn transactions_roll_back_on_error() {
        let mut repo = SqliteRepo::open_in_memory().unwrap();
        let result: RepoResult<()> = repo.in_transaction(|r| {
            r.add_account(testing::sample_account("Temp", Currency::USD))?;
            Err(RepoError::Invalid("changed my mind".into()))
        });
        assert!(result.is_err());
        assert!(repo.accounts().unwrap().is_empty(), "the account insert must have been rolled back");
    }

    #[test]
    fn backup_makes_a_readable_copy() {
        let path = temp_db("backup");
        let mut repo = SqliteRepo::open(&path).unwrap();
        repo.add_account(testing::sample_account("Checking", Currency::USD)).unwrap();
        let copy = path.with_file_name("copy.db");
        repo.backup_to(&copy).unwrap();
        assert!(repo.backup_to(&copy).is_err(), "must not overwrite an existing file");
        assert_eq!(SqliteRepo::open(&copy).unwrap().accounts().unwrap().len(), 1);
    }

    #[test]
    fn doctor_and_vacuum_succeed() {
        let mut repo = SqliteRepo::open_in_memory().unwrap();
        let acc = repo.add_account(testing::sample_account("Checking", Currency::USD)).unwrap();
        repo.add_transaction(testing::sample_tx(acc.id, "Coffee", -450, "2026-11-01")).unwrap();

        // Check doctor check
        let issues = repo.doctor_check().unwrap();
        assert!(issues.is_empty());

        // Rebuild FTS
        assert!(repo.rebuild_fts().is_ok());

        // Vacuum
        assert!(repo.vacuum().is_ok());
    }

    #[test]
    fn auto_backups_before_migrating_existing_v2_database() {
        let path = temp_db("auto-backup-v2");
        {
            let mut conn = Connection::open(&path).unwrap();
            for (index, (_name, sql)) in migrations::MIGRATIONS.iter().take(2).enumerate() {
                let tx = conn.transaction().unwrap();
                tx.execute_batch(sql).unwrap();
                tx.pragma_update(None, "user_version", index as i64 + 1).unwrap();
                tx.commit().unwrap();
            }
            assert_eq!(migrations::schema_version(&conn).unwrap(), 2);
        }

        let repo = SqliteRepo::open(&path).unwrap();
        assert_eq!(repo.schema_version().unwrap(), migrations::MIGRATIONS.len() as i64);
        assert!(repo.integrity_ok().unwrap());

        let backups_dir = path.parent().unwrap().join("backups");
        assert!(backups_dir.exists(), "backups directory should be created before migration");
        let expected_tag = format!("pre-v{}", migrations::MIGRATIONS.len());
        let has_pre_backup = std::fs::read_dir(&backups_dir)
            .unwrap()
            .filter_map(Result::ok)
            .any(|e| e.file_name().to_string_lossy().contains(&expected_tag));
        assert!(has_pre_backup, "expected a {expected_tag} backup file in {}", backups_dir.display());
    }

    #[test]
    fn v3_to_v4_migration_backs_up_and_adds_income_columns() {
        let path = temp_db("migrate-v3-v4");
        {
            let mut conn = Connection::open(&path).unwrap();
            for (index, (_name, sql)) in migrations::MIGRATIONS.iter().take(3).enumerate() {
                let tx = conn.transaction().unwrap();
                tx.execute_batch(sql).unwrap();
                tx.pragma_update(None, "user_version", index as i64 + 1).unwrap();
                tx.commit().unwrap();
            }
            conn.execute(
                "INSERT INTO budgets (name, limit_minor, currency, period, scope, archived) VALUES ('Food', 50000, 'USD', '\"Monthly\"', '\"AllSpending\"', 0)",
                [],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO goals (name, kind, target_minor, currency, deadline, archived) VALUES ('Laptop', 'Saving', 200000, 'USD', NULL, 0)",
                [],
            )
            .unwrap();
            assert_eq!(migrations::schema_version(&conn).unwrap(), 3);
        }

        let repo = SqliteRepo::open(&path).unwrap();
        assert_eq!(repo.schema_version().unwrap(), 4);
        assert!(!repo.budgets().unwrap()[0].income);
        assert!(!repo.goals().unwrap()[0].income);

        let backups_dir = path.parent().unwrap().join("backups");
        assert!(
            std::fs::read_dir(&backups_dir)
                .unwrap()
                .filter_map(Result::ok)
                .any(|e| e.file_name().to_string_lossy().contains("pre-v4")),
            "expected pre-v4 backup"
        );
    }
}
