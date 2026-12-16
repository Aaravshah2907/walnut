use std::path::Path;
use std::sync::Mutex;

use chrono::{DateTime, Utc};
use diesel::connection::SimpleConnection;
use diesel::prelude::*;
use diesel_migrations::{EmbeddedMigrations, MigrationHarness, embed_migrations};
use walnut_core::codec::*;
use walnut_core::model::*;
use walnut_core::rates::RateTable;
use walnut_core::repo::{RepoError, RepoResult, Repository, TxFilter};

pub mod models;
pub mod schema;

use models::*;

pub const MIGRATIONS: EmbeddedMigrations = embed_migrations!("migrations");

trait StorageExt<T> {
    fn storage(self) -> RepoResult<T>;
}

impl<T> StorageExt<T> for Result<T, diesel::result::Error> {
    fn storage(self) -> RepoResult<T> {
        self.map_err(|e| match e {
            diesel::result::Error::NotFound => RepoError::NotFound("record"),
            diesel::result::Error::DatabaseError(diesel::result::DatabaseErrorKind::ForeignKeyViolation, _)
            | diesel::result::Error::DatabaseError(diesel::result::DatabaseErrorKind::CheckViolation, _)
            | diesel::result::Error::DatabaseError(diesel::result::DatabaseErrorKind::NotNullViolation, _)
            | diesel::result::Error::DatabaseError(diesel::result::DatabaseErrorKind::UniqueViolation, _) => {
                RepoError::Invalid(e.to_string())
            }
            _ => RepoError::Storage(e.to_string()),
        })
    }
}

pub struct DieselRepo {
    conn: Mutex<SqliteConnection>,
}

impl DieselRepo {
    pub fn open(path: &Path) -> RepoResult<Self> {
        let database_url = path.to_str().ok_or_else(|| RepoError::Invalid("invalid path".into()))?;
        let conn = SqliteConnection::establish(database_url)
            .map_err(|e| RepoError::Storage(e.to_string()))?;
        Self::init(conn)
    }

    pub fn open_in_memory() -> RepoResult<Self> {
        let conn = SqliteConnection::establish(":memory:")
            .map_err(|e| RepoError::Storage(e.to_string()))?;
        Self::init(conn)
    }

    fn init(mut conn: SqliteConnection) -> RepoResult<Self> {
        conn.batch_execute("PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL; PRAGMA busy_timeout = 5000;")
            .map_err(|e| RepoError::Storage(e.to_string()))?;
        Self::ensure_migration_compatibility(&mut conn)?;
        conn.run_pending_migrations(MIGRATIONS)
            .map_err(|e| RepoError::Storage(e.to_string()))?;
        Ok(Self { conn: Mutex::new(conn) })
    }

    /// If a database was created or migrated by `walnut-sqlite` (which tracks schema version in
    /// SQLite's `user_version` PRAGMA), synchronize Diesel's `__diesel_schema_migrations` table
    /// so Diesel does not attempt to re-run conflicting CREATE TABLE statements.
    fn ensure_migration_compatibility(conn: &mut SqliteConnection) -> RepoResult<()> {
        let version: i64 = diesel::dsl::sql::<diesel::sql_types::BigInt>("PRAGMA user_version")
            .get_result(conn)
            .unwrap_or(0);
        if version > 0 {
            conn.batch_execute(
                "CREATE TABLE IF NOT EXISTS __diesel_schema_migrations ( \
                    version VARCHAR(50) PRIMARY KEY NOT NULL, \
                    run_on TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP \
                 );",
            )
            .map_err(|e| RepoError::Storage(e.to_string()))?;

            if version >= 1 {
                conn.batch_execute(
                    "INSERT OR IGNORE INTO __diesel_schema_migrations (version) VALUES ('20261105000001');",
                )
                .map_err(|e| RepoError::Storage(e.to_string()))?;
            }
            if version >= 2 {
                conn.batch_execute(
                    "INSERT OR IGNORE INTO __diesel_schema_migrations (version) VALUES ('20261105000002');",
                )
                .map_err(|e| RepoError::Storage(e.to_string()))?;
            }
            if version >= 3 {
                conn.batch_execute(
                    "INSERT OR IGNORE INTO __diesel_schema_migrations (version) VALUES ('20261105000003');",
                )
                .map_err(|e| RepoError::Storage(e.to_string()))?;
            }
            if version >= 4 {
                conn.batch_execute(
                    "INSERT OR IGNORE INTO __diesel_schema_migrations (version) VALUES ('20261105000004');",
                )
                .map_err(|e| RepoError::Storage(e.to_string()))?;
            }
        }
        Ok(())
    }

    pub fn connection(&self) -> std::sync::MutexGuard<'_, SqliteConnection> {
        self.conn.lock().expect("mutex lock")
    }

    fn with_conn<F, R>(&self, f: F) -> RepoResult<R>
    where
        F: FnOnce(&mut SqliteConnection) -> RepoResult<R>,
    {
        let mut conn = self.conn.lock().map_err(|_| RepoError::Storage("mutex poisoned".into()))?;
        f(&mut conn)
    }

    pub fn in_transaction<F, R>(&self, f: F) -> RepoResult<R>
    where
        F: FnOnce(&mut SqliteConnection) -> RepoResult<R>,
    {
        self.with_conn(|conn| {
            conn.transaction(|c| f(c).map_err(|e| match e {
                RepoError::Invalid(msg) => diesel::result::Error::DatabaseError(
                    diesel::result::DatabaseErrorKind::ForeignKeyViolation,
                    Box::new(msg),
                ),
                RepoError::NotFound(_) => diesel::result::Error::NotFound,
                RepoError::Storage(msg) => diesel::result::Error::DatabaseError(
                    diesel::result::DatabaseErrorKind::Unknown,
                    Box::new(msg),
                ),
            }))
            .storage()
        })
    }
}

fn to_account(r: models::AccountRow) -> RepoResult<Account> {
    Ok(Account {
        id: AccountId(r.id),
        name: r.name,
        kind: enum_from_text(&r.kind)?,
        currency: currency_from_text(&r.currency)?,
        opening_balance: money_from_parts(r.opening_minor, &r.currency)?,
        archived: r.archived,
    })
}

fn to_category(r: models::CategoryRow) -> RepoResult<Category> {
    let nerd_char = char::from_u32(r.icon_nerd as u32).unwrap_or('?');
    let symbol_char = r.icon_symbol.chars().next().unwrap_or('?');
    Ok(Category {
        id: CategoryId(r.id),
        name: r.name,
        parent: r.parent_id.map(CategoryId),
        flow: enum_from_text(&r.flow)?,
        icon: Icon {
            emoji: r.icon_emoji,
            nerd: nerd_char,
            symbol: symbol_char,
        },
        color: Rgb::from_hex(&r.color).unwrap_or(Rgb(128, 128, 128)),
        archived: r.archived,
    })
}

fn to_transaction(r: models::TransactionRow) -> RepoResult<Transaction> {
    Ok(Transaction {
        id: TransactionId(r.id),
        account: AccountId(r.account_id),
        category: r.category_id.map(CategoryId),
        goal: r.goal_id.map(GoalId),
        title: r.title,
        note: r.note,
        amount: money_from_parts(r.amount_minor, &r.currency)?,
        date: date_from_text(&r.date)?,
        kind: enum_from_text(&r.kind)?,
        status: enum_from_text(&r.status)?,
        rate_to_base: r.rate_to_base.as_deref().map(decimal_from_text).transpose()?,
        recurrence: r.recurrence.as_deref().map(json_from_text).transpose()?,
        tags: json_from_text(&r.tags)?,
    })
}

fn to_budget(r: models::BudgetRow) -> RepoResult<Budget> {
    Ok(Budget {
        id: BudgetId(r.id),
        name: r.name,
        limit: money_from_parts(r.limit_minor, &r.currency)?,
        period: json_from_text(&r.period)?,
        scope: json_from_text(&r.scope)?,
        income: r.income,
        archived: r.archived,
    })
}

fn to_goal(r: models::GoalRow) -> RepoResult<Goal> {
    Ok(Goal {
        id: GoalId(r.id),
        name: r.name,
        kind: enum_from_text(&r.kind)?,
        target: money_from_parts(r.target_minor, &r.currency)?,
        deadline: r.deadline.as_deref().map(date_from_text).transpose()?,
        income: r.income,
        archived: r.archived,
    })
}

impl Repository for DieselRepo {
    fn accounts(&self) -> RepoResult<Vec<Account>> {
        use schema::accounts::dsl::*;
        self.with_conn(|conn| {
            let rows = accounts.order(id.asc()).load::<models::AccountRow>(conn).storage()?;
            rows.into_iter().map(to_account).collect()
        })
    }

    fn add_account(&mut self, new: NewAccount) -> RepoResult<Account> {
        use schema::accounts::dsl::*;
        self.with_conn(|conn| {
            let kind_str = enum_to_text(&new.kind);
            let curr_str = new.currency.code();
            let new_row = models::NewAccountRow {
                name: &new.name,
                kind: &kind_str,
                currency: curr_str,
                opening_minor: new.opening_balance.minor(),
                archived: new.archived,
            };
            let row = diesel::insert_into(accounts)
                .values(&new_row)
                .returning(AccountRow::as_select())
                .get_result::<models::AccountRow>(conn)
                .storage()?;
            to_account(row)
        })
    }

    fn update_account(&mut self, account: &Account) -> RepoResult<()> {
        use schema::accounts::dsl::*;
        self.with_conn(|conn| {
            let kind_str = enum_to_text(&account.kind);
            let curr_str = account.currency.code();
            let patch = models::UpdateAccountRow {
                name: &account.name,
                kind: &kind_str,
                currency: curr_str,
                opening_minor: account.opening_balance.minor(),
                archived: account.archived,
            };
            let count = diesel::update(accounts.find(account.id.0))
                .set(&patch)
                .execute(conn)
                .storage()?;
            if count == 0 {
                Err(RepoError::NotFound("account"))
            } else {
                Ok(())
            }
        })
    }

    fn delete_account(&mut self, a_id: AccountId) -> RepoResult<()> {
        use schema::accounts::dsl::*;
        self.with_conn(|conn| {
            let count = diesel::delete(accounts.filter(id.eq(a_id.0))).execute(conn).storage()?;
            if count == 0 {
                Err(RepoError::NotFound("account"))
            } else {
                Ok(())
            }
        })
    }

    fn categories(&self) -> RepoResult<Vec<Category>> {
        use schema::categories::dsl::*;
        self.with_conn(|conn| {
            let rows = categories.order(id.asc()).load::<models::CategoryRow>(conn).storage()?;
            rows.into_iter().map(to_category).collect()
        })
    }

    fn add_category(&mut self, new: NewCategory) -> RepoResult<Category> {
        use schema::categories::dsl::*;
        self.with_conn(|conn| {
            let flow_str = enum_to_text(&new.flow);
            let hex = new.color.to_hex();
            let nerd_val = new.icon.nerd as i64;
            let symbol_str = new.icon.symbol.to_string();
            let new_row = models::NewCategoryRow {
                name: &new.name,
                parent_id: new.parent.map(|p| p.0),
                flow: &flow_str,
                icon_emoji: &new.icon.emoji,
                icon_nerd: nerd_val,
                icon_symbol: &symbol_str,
                color: &hex,
                archived: new.archived,
            };
            let row = diesel::insert_into(categories)
                .values(&new_row)
                .returning(CategoryRow::as_select())
                .get_result::<models::CategoryRow>(conn)
                .storage()?;
            to_category(row)
        })
    }

    fn update_category(&mut self, cat: &Category) -> RepoResult<()> {
        use schema::categories::dsl::*;
        self.with_conn(|conn| {
            let flow_str = enum_to_text(&cat.flow);
            let hex = cat.color.to_hex();
            let nerd_val = cat.icon.nerd as i64;
            let symbol_str = cat.icon.symbol.to_string();
            let patch = models::UpdateCategoryRow {
                name: &cat.name,
                parent_id: cat.parent.map(|p| p.0),
                flow: &flow_str,
                icon_emoji: &cat.icon.emoji,
                icon_nerd: nerd_val,
                icon_symbol: &symbol_str,
                color: &hex,
                archived: cat.archived,
            };
            let count = diesel::update(categories.filter(id.eq(cat.id.0)))
                .set(&patch)
                .execute(conn)
                .storage()?;
            if count == 0 {
                Err(RepoError::NotFound("category"))
            } else {
                Ok(())
            }
        })
    }

    fn delete_category(&mut self, c_id: CategoryId) -> RepoResult<()> {
        use schema::categories::dsl::*;
        self.with_conn(|conn| {
            let count = diesel::delete(categories.filter(id.eq(c_id.0))).execute(conn).storage()?;
            if count == 0 {
                Err(RepoError::NotFound("category"))
            } else {
                Ok(())
            }
        })
    }

    fn transactions(&self, filter: &TxFilter) -> RepoResult<Vec<Transaction>> {
        use schema::transactions::dsl::*;
        self.with_conn(|conn| {
            let mut query = transactions.into_boxed();
            if let Some(d) = filter.from {
                query = query.filter(date.ge(date_to_text(d)));
            }
            if let Some(d) = filter.to {
                query = query.filter(date.le(date_to_text(d)));
            }
            if let Some(a) = filter.account {
                query = query.filter(account_id.eq(a.0));
            }
            if let Some(c) = filter.category {
                query = query.filter(category_id.eq(c.0));
            }
            if let Some(k) = filter.kind {
                query = query.filter(kind.eq(enum_to_text(&k)));
            }
            if let Some(s) = filter.status {
                query = query.filter(status.eq(enum_to_text(&s)));
            }
            if let Some(text) = &filter.text {
                let pattern = format!("%{}%", text.to_lowercase().replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_"));
                query = query.filter(
                    title.like(pattern.clone())
                        .or(note.like(pattern.clone()))
                        .or(tags.like(pattern)),
                );
            }
            let rows = query.order((date.desc(), id.desc())).load::<models::TransactionRow>(conn).storage()?;
            rows.into_iter().map(to_transaction).collect()
        })
    }

    fn transaction(&self, tx_id: TransactionId) -> RepoResult<Transaction> {
        use schema::transactions::dsl::*;
        self.with_conn(|conn| {
            let row = transactions.find(tx_id.0).first::<models::TransactionRow>(conn).optional().storage()?;
            match row {
                Some(r) => to_transaction(r),
                None => Err(RepoError::NotFound("transaction")),
            }
        })
    }

    fn add_transaction(&mut self, new: NewTransaction) -> RepoResult<Transaction> {
        use schema::transactions::dsl::*;
        self.with_conn(|conn| {
            let kind_str = enum_to_text(&new.kind);
            let status_str = enum_to_text(&new.status);
            let date_str = date_to_text(new.date);
            let curr_str = new.amount.currency().code();
            let rate_str = new.rate_to_base.map(|r| r.to_string());
            let rec_str = new.recurrence.as_ref().map(json_to_text);
            let tags_str = json_to_text(&new.tags);

            let new_row = models::NewTransactionRow {
                account_id: new.account.0,
                category_id: new.category.map(|c| c.0),
                goal_id: new.goal.map(|g| g.0),
                title: &new.title,
                note: &new.note,
                amount_minor: new.amount.minor(),
                currency: curr_str,
                date: &date_str,
                kind: &kind_str,
                status: &status_str,
                rate_to_base: rate_str.as_deref(),
                recurrence: rec_str.as_deref(),
                tags: &tags_str,
            };

            let row = diesel::insert_into(transactions)
                .values(&new_row)
                .returning(TransactionRow::as_select())
                .get_result::<models::TransactionRow>(conn)
                .storage()?;
            to_transaction(row)
        })
    }

    fn add_transactions_atomic(&mut self, batch: Vec<NewTransaction>) -> RepoResult<Vec<Transaction>> {
        self.in_transaction(|conn| {
            batch.into_iter().map(|new| {
                use schema::transactions::dsl::*;
                let kind_str = enum_to_text(&new.kind);
                let status_str = enum_to_text(&new.status);
                let date_str = date_to_text(new.date);
                let curr_str = new.amount.currency().code();
                let rate_str = new.rate_to_base.map(|r| r.to_string());
                let rec_str = new.recurrence.as_ref().map(json_to_text);
                let tags_str = json_to_text(&new.tags);
                let row = models::NewTransactionRow {
                    account_id: new.account.0, category_id: new.category.map(|c| c.0), goal_id: new.goal.map(|g| g.0),
                    title: &new.title, note: &new.note, amount_minor: new.amount.minor(), currency: curr_str,
                    date: &date_str, kind: &kind_str, status: &status_str, rate_to_base: rate_str.as_deref(),
                    recurrence: rec_str.as_deref(), tags: &tags_str,
                };
                diesel::insert_into(transactions).values(&row).returning(TransactionRow::as_select())
                    .get_result::<models::TransactionRow>(conn).storage().and_then(to_transaction)
            }).collect()
        })
    }

    fn update_transaction(&mut self, tx: &Transaction) -> RepoResult<()> {
        use schema::transactions::dsl::*;
        self.with_conn(|conn| {
            let kind_str = enum_to_text(&tx.kind);
            let status_str = enum_to_text(&tx.status);
            let date_str = date_to_text(tx.date);
            let curr_str = tx.amount.currency().code();
            let rate_str = tx.rate_to_base.map(|r| r.to_string());
            let rec_str = tx.recurrence.as_ref().map(json_to_text);
            let tags_str = json_to_text(&tx.tags);

            let patch = models::UpdateTransactionRow {
                account_id: tx.account.0,
                category_id: tx.category.map(|c| c.0),
                goal_id: tx.goal.map(|g| g.0),
                title: &tx.title,
                note: &tx.note,
                amount_minor: tx.amount.minor(),
                currency: curr_str,
                date: &date_str,
                kind: &kind_str,
                status: &status_str,
                rate_to_base: rate_str.as_deref(),
                recurrence: rec_str.as_deref(),
                tags: &tags_str,
            };

            let count = diesel::update(transactions.find(tx.id.0))
                .set(&patch)
                .execute(conn)
                .storage()?;
            if count == 0 {
                Err(RepoError::NotFound("transaction"))
            } else {
                Ok(())
            }
        })
    }

    fn delete_transaction(&mut self, tx_id: TransactionId) -> RepoResult<()> {
        use schema::transactions::dsl::*;
        self.with_conn(|conn| {
            let count = diesel::delete(transactions.find(tx_id.0)).execute(conn).storage()?;
            if count == 0 {
                Err(RepoError::NotFound("transaction"))
            } else {
                Ok(())
            }
        })
    }

    fn budgets(&self) -> RepoResult<Vec<Budget>> {
        use schema::budgets::dsl::*;
        self.with_conn(|conn| {
            let rows = budgets.order(id.asc()).load::<models::BudgetRow>(conn).storage()?;
            rows.into_iter().map(to_budget).collect()
        })
    }

    fn add_budget(&mut self, new: NewBudget) -> RepoResult<Budget> {
        use schema::budgets::dsl::*;
        self.with_conn(|conn| {
            let curr_str = new.limit.currency().code();
            let period_str = json_to_text(&new.period);
            let scope_str = json_to_text(&new.scope);

            let new_row = models::NewBudgetRow {
                name: &new.name,
                limit_minor: new.limit.minor(),
                currency: curr_str,
                period: &period_str,
                scope: &scope_str,
                income: new.income,
                archived: new.archived,
            };

            let row = diesel::insert_into(budgets)
                .values(&new_row)
                .returning(BudgetRow::as_select())
                .get_result::<models::BudgetRow>(conn)
                .storage()?;
            to_budget(row)
        })
    }

    fn update_budget(&mut self, b: &Budget) -> RepoResult<()> {
        use schema::budgets::dsl::*;
        self.with_conn(|conn| {
            let curr_str = b.limit.currency().code();
            let period_str = json_to_text(&b.period);
            let scope_str = json_to_text(&b.scope);
            let patch = models::UpdateBudgetRow {
                name: &b.name,
                limit_minor: b.limit.minor(),
                currency: curr_str,
                period: &period_str,
                scope: &scope_str,
                income: b.income,
                archived: b.archived,
            };
            let count = diesel::update(budgets.filter(id.eq(b.id.0)))
                .set(&patch)
                .execute(conn)
                .storage()?;
            if count == 0 {
                Err(RepoError::NotFound("budget"))
            } else {
                Ok(())
            }
        })
    }

    fn delete_budget(&mut self, b_id: BudgetId) -> RepoResult<()> {
        use schema::budgets::dsl::*;
        self.with_conn(|conn| {
            let count = diesel::delete(budgets.find(b_id.0)).execute(conn).storage()?;
            if count == 0 {
                Err(RepoError::NotFound("budget"))
            } else {
                Ok(())
            }
        })
    }

    fn goals(&self) -> RepoResult<Vec<Goal>> {
        use schema::goals::dsl::*;
        self.with_conn(|conn| {
            let rows = goals.order(id.asc()).load::<models::GoalRow>(conn).storage()?;
            rows.into_iter().map(to_goal).collect()
        })
    }

    fn add_goal(&mut self, new: NewGoal) -> RepoResult<Goal> {
        use schema::goals::dsl::*;
        self.with_conn(|conn| {
            let kind_str = enum_to_text(&new.kind);
            let curr_str = new.target.currency().code();
            let deadline_str = new.deadline.map(date_to_text);

            let new_row = models::NewGoalRow {
                name: &new.name,
                kind: &kind_str,
                target_minor: new.target.minor(),
                currency: curr_str,
                deadline: deadline_str.as_deref(),
                income: new.income,
                archived: new.archived,
            };

            let row = diesel::insert_into(goals)
                .values(&new_row)
                .returning(GoalRow::as_select())
                .get_result::<models::GoalRow>(conn)
                .storage()?;
            to_goal(row)
        })
    }

    fn update_goal(&mut self, g: &Goal) -> RepoResult<()> {
        use schema::goals::dsl::*;
        self.with_conn(|conn| {
            let kind_str = enum_to_text(&g.kind);
            let curr_str = g.target.currency().code();
            let deadline_str = g.deadline.map(date_to_text);
            let patch = models::UpdateGoalRow {
                name: &g.name,
                kind: &kind_str,
                target_minor: g.target.minor(),
                currency: curr_str,
                deadline: deadline_str.as_deref(),
                income: g.income,
                archived: g.archived,
            };
            let count = diesel::update(goals.filter(id.eq(g.id.0)))
                .set(&patch)
                .execute(conn)
                .storage()?;
            if count == 0 {
                Err(RepoError::NotFound("goal"))
            } else {
                Ok(())
            }
        })
    }

    fn delete_goal(&mut self, g_id: GoalId) -> RepoResult<()> {
        use schema::goals::dsl::*;
        self.with_conn(|conn| {
            let count = diesel::delete(goals.find(g_id.0)).execute(conn).storage()?;
            if count == 0 {
                Err(RepoError::NotFound("goal"))
            } else {
                Ok(())
            }
        })
    }

    fn settings(&self) -> RepoResult<Settings> {
        use schema::settings::dsl::*;
        self.with_conn(|conn| {
            let row = settings.find("settings").first::<models::SettingRow>(conn).optional().storage()?;
            match row {
                Some(r) => json_from_text(&r.value),
                None => Ok(Settings::default()),
            }
        })
    }

    fn save_settings(&mut self, s: &Settings) -> RepoResult<()> {
        use schema::settings::dsl::*;
        self.with_conn(|conn| {
            let val = json_to_text(s);
            let row = models::SettingRow {
                key: "settings".into(),
                value: val,
            };
            diesel::insert_into(settings)
                .values(&row)
                .on_conflict(key)
                .do_update()
                .set(value.eq(&row.value))
                .execute(conn)
                .storage()?;
            Ok(())
        })
    }

    fn rates(&self) -> RepoResult<Option<RateTable>> {
        use schema::rate_meta::dsl as rm;
        use schema::rates::dsl as r;
        self.with_conn(|conn| {
            let meta = rm::rate_meta.find(1).first::<models::RateMetaRow>(conn).optional().storage()?;
            let Some(meta_row) = meta else { return Ok(None) };

            let rate_rows = r::rates.load::<models::RateRow>(conn).storage()?;
            let mut entries = Vec::new();
            for item in rate_rows {
                entries.push((currency_from_text(&item.currency)?, decimal_from_text(&item.per_base)?));
            }
            let parse = |t: Option<String>| t.and_then(|s| DateTime::parse_from_rfc3339(&s).ok()).map(|d| d.with_timezone(&Utc));
            Ok(Some(RateTable::from_parts(
                currency_from_text(&meta_row.base)?,
                entries,
                parse(meta_row.fetched_at),
                parse(meta_row.next_update),
            )))
        })
    }

    fn save_rates(&mut self, table: &RateTable) -> RepoResult<()> {
        use schema::rate_meta::dsl as rm;
        use schema::rates::dsl as r;
        self.with_conn(|conn| {
            conn.transaction(|c| {
                diesel::delete(r::rates).execute(c)?;
                for (curr, per_base) in table.entries() {
                    let rate_entry = models::RateRow {
                        currency: curr.code().into(),
                        per_base: per_base.to_string(),
                    };
                    diesel::insert_into(r::rates).values(&rate_entry).execute(c)?;
                }
                let meta_entry = models::RateMetaRow {
                    id: 1,
                    base: table.base().code().into(),
                    fetched_at: table.fetched_at().map(|d| d.to_rfc3339()),
                    next_update: table.next_update().map(|d| d.to_rfc3339()),
                };
                diesel::insert_into(rm::rate_meta)
                    .values(&meta_entry)
                    .on_conflict(rm::id)
                    .do_update()
                    .set((
                        rm::base.eq(&meta_entry.base),
                        rm::fetched_at.eq(&meta_entry.fetched_at),
                        rm::next_update.eq(&meta_entry.next_update),
                    ))
                    .execute(c)?;
                Ok(())
            })
            .storage()
        })
    }

    fn search(&self, query: &str, limit: usize) -> RepoResult<Vec<TransactionId>> {
        let fts: Vec<String> = query
            .split_whitespace()
            .map(|w| format!("\"{}\"*", w.replace('"', "")))
            .collect();
        if fts.is_empty() {
            return Ok(Vec::new());
        }
        self.with_conn(|conn| {
            let sql_query = "SELECT rowid FROM transactions_fts WHERE transactions_fts MATCH ?1 ORDER BY bm25(transactions_fts) LIMIT ?2";
            let rows = diesel::sql_query(sql_query)
                .bind::<diesel::sql_types::Text, _>(fts.join(" "))
                .bind::<diesel::sql_types::BigInt, _>(limit as i64)
                .load::<RowIdOnly>(conn)
                .storage()?;
            Ok(rows.into_iter().map(|r| TransactionId(r.rowid)).collect())
        })
    }
}

#[derive(QueryableByName)]
struct RowIdOnly {
    #[diesel(sql_type = diesel::sql_types::BigInt)]
    rowid: i64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use walnut_core::Currency;
    use walnut_core::repo::testing;
    use walnut_sqlite::SqliteRepo;

    #[test]
    fn passes_the_shared_conformance_suite() {
        testing::run_all(&mut DieselRepo::open_in_memory().unwrap());
    }

    #[test]
    fn atomic_transaction_batch_rolls_back_on_constraint_failure() {
        let mut repo = DieselRepo::open_in_memory().unwrap();
        let account = repo.add_account(testing::sample_account("Checking", Currency::USD)).unwrap();
        let valid = testing::sample_tx(account.id, "Valid", -100, "2026-01-01");
        let invalid = testing::sample_tx(walnut_core::model::AccountId(999), "Invalid", -200, "2026-01-01");
        assert!(repo.add_transactions_atomic(vec![valid, invalid]).is_err());
        assert!(repo.transactions(&TxFilter::default()).unwrap().is_empty());
    }

    #[test]
    fn compatibility_with_sqlite_repo_database() {
        let dir = std::env::temp_dir().join(format!("walnut-compat-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let db_path = dir.join("shared.db");

        // 1. Create and seed with SqliteRepo
        {
            let mut sqlite = SqliteRepo::open(&db_path).unwrap();
            let a = sqlite.add_account(testing::sample_account("Checking", Currency::USD)).unwrap();
            sqlite.add_transaction(testing::sample_tx(a.id, "Coffee", -450, "2026-11-01")).unwrap();
        }

        // 2. Open with DieselRepo without failing migrations
        {
            let diesel_repo = DieselRepo::open(&db_path).unwrap();
            let all = diesel_repo.accounts().unwrap();
            assert_eq!(all.len(), 1);
            assert_eq!(all[0].name, "Checking");
            let txs = diesel_repo.transactions(&TxFilter::default()).unwrap();
            assert_eq!(txs.len(), 1);
            assert_eq!(txs[0].title, "Coffee");
        }
    }

    #[test]
    fn migrations_down_and_up_round_trip() {
        use diesel_migrations::MigrationHarness;
        let repo = DieselRepo::open_in_memory().unwrap();
        let mut conn = repo.connection();
        let c = &mut *conn;

        // Revert both migrations
        c.revert_all_migrations(MIGRATIONS).unwrap();

        // Check tables dropped
        let table_count: i64 = diesel::dsl::sql::<diesel::sql_types::BigInt>(
            "SELECT count(*) FROM sqlite_master WHERE type='table' AND name IN ('accounts', 'transactions');",
        )
        .get_result(c)
        .unwrap();
        assert_eq!(table_count, 0);

        // Re-run migrations up
        c.run_pending_migrations(MIGRATIONS).unwrap();
        let table_count_after: i64 = diesel::dsl::sql::<diesel::sql_types::BigInt>(
            "SELECT count(*) FROM sqlite_master WHERE type='table' AND name IN ('accounts', 'transactions');",
        )
        .get_result(c)
        .unwrap();
        assert_eq!(table_count_after, 2);
    }
}
