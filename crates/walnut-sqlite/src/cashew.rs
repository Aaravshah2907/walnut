//! Import a Cashew SQLite backup into any Walnut repository.
//!
//! The source is opened read-only and fully parsed before the target is changed. Wallet/category
//! matches are additive; transaction IDs remain source-local and are not reused.

use std::collections::HashMap;
use std::path::Path;

use crate::SqliteRepo;
use chrono::{DateTime, NaiveDate, Utc};
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use rust_decimal::Decimal;
use walnut_core::budget::Period;
use walnut_core::currency::Currency;
use walnut_core::model::*;
use walnut_core::money::{Money, Rounding};
use walnut_core::recurrence::{Recurrence, Unit};
use walnut_core::repo::{RepoError, RepoResult, Repository};

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct CashewImportSummary {
    pub accounts_added: usize,
    pub accounts_reused: usize,
    pub categories_added: usize,
    pub categories_reused: usize,
    pub goals_added: usize,
    pub goals_reused: usize,
    pub transactions_added: usize,
    pub budgets_added: usize,
    pub budgets_reused: usize,
    pub budgets_skipped: usize,
    pub warnings: Vec<String>,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct CashewImportPreview {
    pub wallets: usize,
    pub categories: usize,
    pub goals: usize,
    pub historical_transactions: usize,
    pub transactions: usize,
    pub upcoming_schedules: usize,
    pub transfer_pairs: usize,
    pub supported_budgets: usize,
    pub skipped_income_budgets: usize,
    pub warnings: Vec<String>,
}

#[derive(Debug)]
struct SourceWallet {
    id: String,
    name: String,
    currency: Currency,
    archived: bool,
}
#[derive(Debug)]
struct SourceCategory {
    id: String,
    name: String,
    parent: Option<String>,
    flow: Flow,
    icon: String,
    color: Rgb,
    archived: bool,
}
#[derive(Debug)]
struct SourceGoal {
    id: String,
    name: String,
    kind: GoalKind,
    target: Money,
    deadline: Option<NaiveDate>,
    income: bool,
    archived: bool,
}
#[derive(Debug)]
struct SourceTx {
    id: String,
    account: String,
    category: Option<String>,
    title: String,
    note: String,
    amount: Money,
    date: NaiveDate,
    kind: TxKind,
    status: TxStatus,
    recurrence: Option<Recurrence>,
    goal: Option<String>,
    pair: Option<String>,
    pair_key: Option<String>,
}
#[derive(Debug)]
struct SourceBudget {
    name: String,
    limit: Money,
    period: Period,
    category_ids: Vec<String>,
    added_ids: Vec<String>,
    income: bool,
    archived: bool,
}
#[derive(Debug)]
struct CashewData {
    wallets: Vec<SourceWallet>,
    categories: Vec<SourceCategory>,
    goals: Vec<SourceGoal>,
    txs: Vec<SourceTx>,
    budgets: Vec<SourceBudget>,
    warnings: Vec<String>,
}

fn invalid(message: impl Into<String>) -> RepoError {
    RepoError::Invalid(message.into())
}

fn epoch_date(value: Option<i64>, field: &str) -> RepoResult<NaiveDate> {
    let seconds = value.ok_or_else(|| invalid(format!("Cashew {field} is missing")))?;
    DateTime::<Utc>::from_timestamp(seconds, 0)
        .map(|dt| dt.date_naive())
        .ok_or_else(|| invalid(format!("Cashew {field} has invalid timestamp {seconds}")))
}

fn money(value: f64, currency: Currency, context: &str) -> RepoResult<Money> {
    let decimal = Decimal::from_str_exact(&value.to_string())
        .map_err(|e| invalid(format!("invalid Cashew {context} amount: {e}")))?;
    Money::from_decimal(decimal, currency, Rounding::HalfEven).map_err(|e| invalid(e.to_string()))
}

fn source_color(value: Option<String>, seed: usize) -> Rgb {
    value.as_deref().and_then(Rgb::from_hex).unwrap_or_else(|| {
        const COLORS: [Rgb; 8] = [
            Rgb(75, 126, 190),
            Rgb(76, 160, 123),
            Rgb(205, 139, 59),
            Rgb(164, 104, 178),
            Rgb(66, 156, 166),
            Rgb(196, 91, 91),
            Rgb(120, 130, 150),
            Rgb(190, 148, 88),
        ];
        COLORS[seed % COLORS.len()]
    })
}

fn icon(emoji: &str) -> Icon {
    Icon::new(if emoji.is_empty() { "•" } else { emoji }, '●', '●')
}

fn parse_schedule(
    code: Option<i64>,
    period_length: Option<i64>,
    start: NaiveDate,
    end: Option<i64>,
    context: &str,
    warnings: &mut Vec<String>,
) -> Option<Recurrence> {
    let code = code?;
    let raw_every = period_length.unwrap_or(1);
    if raw_every < 1 || raw_every > u32::MAX as i64 {
        warnings.push(format!("{context}: recurrence interval {raw_every} is out of Walnut's supported range and was clamped."));
    }
    let every = raw_every.max(1).min(u32::MAX as i64) as u32;
    let unit = match code {
        1 => Unit::Day,
        2 => Unit::Week,
        3 => Unit::Month,
        4 => Unit::Year,
        _ => {
            warnings.push(format!("{context}: custom recurrence cannot be represented; imported as a one-off transaction."));
            return None;
        }
    };
    if code == 0 {
        warnings.push(format!(
            "{context}: custom recurrence cannot be represented; imported as a one-off transaction."
        ));
        return None;
    }
    let end = match end {
        Some(timestamp) => match epoch_date(Some(timestamp), "recurrence end date") {
            Ok(date) => Some(date),
            Err(_) => {
                warnings.push(format!(
                    "{context}: invalid recurrence end date was ignored."
                ));
                None
            }
        },
        None => None,
    };
    Some(Recurrence {
        every,
        unit,
        start,
        end,
    })
}

fn load(path: &Path) -> RepoResult<CashewData> {
    let conn = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI,
    )
    .map_err(|e| invalid(format!("cannot open Cashew database read-only: {e}")))?;
    let table: Option<String> = conn
        .query_row(
            "SELECT name FROM sqlite_master WHERE type='table' AND name='wallets'",
            [],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| invalid(e.to_string()))?;
    if table.is_none() {
        return Err(invalid(
            "not a Cashew database: required wallets table is missing",
        ));
    }

    let mut warnings = Vec::new();
    let mut wallets = Vec::new();
    {
        let mut stmt = conn.prepare("SELECT wallet_pk, name, COALESCE(currency, 'USD'), archived FROM wallets ORDER BY \"order\", wallet_pk").map_err(|e| invalid(e.to_string()))?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, bool>(3)?,
                ))
            })
            .map_err(|e| invalid(e.to_string()))?;
        for row in rows {
            let (id, name, code, archived) = row.map_err(|e| invalid(e.to_string()))?;
            let currency =
                Currency::from_code(&code).map_err(|e| invalid(format!("wallet {name:?}: {e}")))?;
            wallets.push(SourceWallet {
                id,
                name,
                currency,
                archived,
            });
        }
    }
    let mut categories = Vec::new();
    {
        let mut stmt = conn.prepare("SELECT category_pk, name, main_category_pk, income, archived, COALESCE(emoji_icon_name, ''), colour FROM categories ORDER BY main_category_pk IS NOT NULL, \"order\", category_pk").map_err(|e| invalid(e.to_string()))?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, bool>(3)?,
                    r.get::<_, bool>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, Option<String>>(6)?,
                ))
            })
            .map_err(|e| invalid(e.to_string()))?;
        for row in rows {
            let (id, name, parent, income, archived, emoji, color) =
                row.map_err(|e| invalid(e.to_string()))?;
            categories.push(SourceCategory {
                id,
                name: name.clone(),
                parent,
                flow: if income { Flow::Income } else { Flow::Expense },
                icon: emoji,
                color: source_color(color, categories.len()),
                archived,
            });
        }
    }
    let mut goals = Vec::new();
    {
        let has_obj_income: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM pragma_table_info('objectives') WHERE name='income')",
                [],
                |r| r.get(0),
            )
            .unwrap_or(false);
        let obj_income_expr = if has_obj_income {
            "COALESCE(income, 0)"
        } else {
            "CASE WHEN type = 0 THEN 1 ELSE 0 END"
        };
        let obj_sql = format!(
            "SELECT objective_pk, name, type, amount, end_date, archived, {obj_income_expr}, COALESCE(wallet_fk, '') FROM objectives ORDER BY \"order\", objective_pk"
        );
        let mut stmt = conn.prepare(&obj_sql).map_err(|e| invalid(e.to_string()))?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, i64>(2)?,
                    r.get::<_, f64>(3)?,
                    r.get::<_, Option<i64>>(4)?,
                    r.get::<_, bool>(5)?,
                    r.get::<_, bool>(6)?,
                    r.get::<_, String>(7)?,
                ))
            })
            .map_err(|e| invalid(e.to_string()))?;
        for row in rows {
            let (id, name, kind, amount, end, archived, income, wallet) =
                row.map_err(|e| invalid(e.to_string()))?;
            let currency = wallets
                .iter()
                .find(|w| w.id == wallet)
                .map(|w| w.currency)
                .unwrap_or(Currency::USD);
            let kind = match kind {
                0 => GoalKind::Saving,
                1 => GoalKind::Loan,
                _ => {
                    warnings.push(format!(
                        "Goal {name:?} has an unsupported Cashew type; imported as a saving goal."
                    ));
                    GoalKind::Saving
                }
            };
            goals.push(SourceGoal {
                id,
                name,
                kind,
                target: money(amount, currency, "goal")?,
                deadline: end.and_then(|e| epoch_date(Some(e), "goal deadline").ok()),
                income,
                archived,
            });
        }
    }
    let mut raw_txs = Vec::new();
    {
        let has_date_created: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM pragma_table_info('transactions') WHERE name='date_created')",
                [],
                |r| r.get(0),
            )
            .unwrap_or(false);
        let date_expr = if has_date_created {
            "CASE WHEN paid = 0 AND original_date_due IS NOT NULL THEN original_date_due ELSE COALESCE(date_created, original_date_due) END"
        } else {
            "original_date_due"
        };
        let query = format!(
            "SELECT transaction_pk, wallet_fk, sub_category_fk, category_fk, name, note, amount, {date_expr} AS effective_date, income, reoccurrence, period_length, end_date, paid, type, objective_fk, objective_loan_fk, paired_transaction_fk, budget_fks_exclude FROM transactions ORDER BY effective_date, transaction_pk"
        );
        let mut stmt = conn.prepare(&query).map_err(|e|invalid(format!("Cashew transaction schema is unsupported: {e}")))?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, f64>(6)?,
                    r.get::<_, Option<i64>>(7)?,
                    r.get::<_, bool>(8)?,
                    r.get::<_, Option<i64>>(9)?,
                    r.get::<_, Option<i64>>(10)?,
                    r.get::<_, Option<i64>>(11)?,
                    r.get::<_, bool>(12)?,
                    r.get::<_, Option<i64>>(13)?,
                    r.get::<_, Option<String>>(14)?,
                    r.get::<_, Option<String>>(15)?,
                    r.get::<_, Option<String>>(16)?,
                    r.get::<_, Option<String>>(17)?,
                ))
            })
            .map_err(|e| invalid(e.to_string()))?;
        for row in rows {
            raw_txs.push(row.map_err(|e| invalid(e.to_string()))?);
        }
    }
    let mut txs = Vec::with_capacity(raw_txs.len());
    for (
        id,
        account,
        subcat,
        cat,
        title,
        note,
        amount,
        ts,
        _income,
        recur,
        length,
        end,
        paid,
        kind,
        goal,
        loan_goal,
        pair,
        budget_exclude,
    ) in raw_txs
    {
        let date = epoch_date(ts, "transaction original_date_due")?;
        let wallet = wallets.iter().find(|w| w.id == account).ok_or_else(|| {
            invalid(format!(
                "transaction {id} references missing wallet {account}"
            ))
        })?;
        let category = subcat.or(Some(cat));
        let is_future_unpaid = !paid && date > Utc::now().date_naive();
        let mut rec = if is_future_unpaid {
            parse_schedule(
                recur,
                length,
                date,
                end,
                &format!("Transaction {id}"),
                &mut warnings,
            )
        } else {
            None
        };
        let status = if paid {
            TxStatus::Paid
        } else if date > Utc::now().date_naive() {
            TxStatus::Upcoming
        } else {
            TxStatus::Paid
        };
        // User decision: historical paid rows are history; only future unpaid rows become schedules.
        if paid || date <= Utc::now().date_naive() {
            rec = None;
        }
        if !paid && date <= Utc::now().date_naive() && recur.is_some() {
            warnings.push(format!(
                "Transaction {id} is an unpaid past occurrence; imported as paid history."
            ));
        }
        if budget_exclude.is_some() {
            warnings.push(format!("Transaction {id}: Cashew budget exclusion rules cannot be represented by Walnut and were ignored."));
        }
        let kind = if pair.is_some() {
            TxKind::Transfer
        } else {
            match kind.unwrap_or(0) {
                1 => TxKind::Subscription,
                2 => TxKind::Repeating,
                3 => TxKind::Borrowed,
                4 => TxKind::Lent,
                _ => TxKind::Normal,
            }
        };
        let goal = goal.or(loan_goal);
        txs.push(SourceTx {
            id,
            account,
            category,
            title,
            note,
            amount: money(amount, wallet.currency, "transaction")?,
            date,
            kind,
            status,
            recurrence: rec,
            goal,
            pair,
            pair_key: None,
        });
    }
    let ids: std::collections::HashSet<_> = txs.iter().map(|tx| tx.id.clone()).collect();
    for tx in &mut txs {
        if let Some(other) = tx.pair.as_deref() {
            if ids.contains(other) {
                let (first, second) = if tx.id.as_str() <= other {
                    (tx.id.as_str(), other)
                } else {
                    (other, tx.id.as_str())
                };
                tx.pair_key = Some(format!("{first}:{second}"));
            } else {
                warnings.push(format!("Transfer transaction {} points to missing Cashew transaction {other}; imported as an unpaired transfer.", tx.id));
            }
        }
    }
    // Pairing is retained as transfer kind; rows stay distinct to preserve both account balances.
    let mut budgets = Vec::new();
    {
        let mut stmt=conn.prepare("SELECT name, amount, start_date, end_date, category_fks, income, added_transactions_only, period_length, reoccurrence, category_fks_exclude, budget_transaction_filters, archived, wallet_fk FROM budgets ORDER BY \"order\", budget_pk").map_err(|e|invalid(e.to_string()))?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, f64>(1)?,
                    r.get::<_, i64>(2)?,
                    r.get::<_, i64>(3)?,
                    r.get::<_, Option<String>>(4)?,
                    r.get::<_, bool>(5)?,
                    r.get::<_, bool>(6)?,
                    r.get::<_, i64>(7)?,
                    r.get::<_, Option<i64>>(8)?,
                    r.get::<_, Option<String>>(9)?,
                    r.get::<_, Option<String>>(10)?,
                    r.get::<_, bool>(11)?,
                    r.get::<_, String>(12)?,
                ))
            })
            .map_err(|e| invalid(e.to_string()))?;
        for row in rows {
            let (
                name,
                amount,
                start,
                end,
                cats,
                income,
                added,
                period_length,
                recurrence,
                exclude,
                filters,
                archived,
                wallet,
            ) = row.map_err(|e| invalid(e.to_string()))?;
            let currency = wallets
                .iter()
                .find(|w| w.id == wallet)
                .map(|w| w.currency)
                .unwrap_or(Currency::USD);
            let start_date = epoch_date(Some(start), "budget start date")?;
            let end_date = epoch_date(Some(end), "budget end date")?;
            let code = recurrence.unwrap_or(3);
            let period = if period_length > 1 {
                Period::Custom {
                    start: start_date,
                    end: end_date,
                }
            } else {
                match code {
                    1 => Period::Daily,
                    2 => Period::Weekly,
                    3 => Period::Monthly,
                    4 => Period::Yearly,
                    _ => {
                        warnings.push(format!("Budget {name:?}: Cashew recurrence {code} is not a standard period; imported as the supported custom date window."));
                        Period::Custom {
                            start: start_date,
                            end: end_date,
                        }
                    }
                }
            };
            let mut dropped = Vec::new();
            if period_length != 1 {
                dropped.push(format!("period length {period_length}"));
            }
            if exclude
                .as_deref()
                .is_some_and(|s| s != "[]" && s != "null" && !s.is_empty())
            {
                dropped.push("excluded categories".to_string());
            }
            if filters
                .as_deref()
                .is_some_and(|s| s != "[]" && s != "null" && !s.is_empty())
            {
                dropped.push("custom transaction filters".to_string());
            }
            if income {
                warnings.push(format!(
                    "Budget {name:?} is an income budget, unsupported by Walnut, so it was skipped."
                ));
            }
            let category_ids = if let Some(json) = cats {
                serde_json::from_str::<Vec<String>>(&json).map_err(|e| {
                    invalid(format!("budget {name:?} category list is invalid: {e}"))
                })?
            } else {
                vec![]
            };
            let added_ids = if added {
                warnings.push(format!("Budget {name:?} selects transactions only; this scope will be imported only for matching transaction IDs present in this import."));
                txs.iter()
                    .filter(|t| t.date >= start_date && t.date <= end_date)
                    .map(|t| t.id.clone())
                    .collect()
            } else {
                vec![]
            };
            if !income && !dropped.is_empty() {
                warnings.push(format!("Budget {name:?}: Walnut cannot represent {}; imported the closest supported scope/period.",dropped.join(", ")));
            }
            budgets.push(SourceBudget {
                name,
                limit: money(amount, currency, "budget")?,
                period,
                category_ids,
                added_ids,
                income,
                archived,
            });
        }
    }
    Ok(CashewData {
        wallets,
        categories,
        goals,
        txs,
        budgets,
        warnings,
    })
}

/// Merge the core Cashew finance entities into a Walnut repository. This operation validates the
/// complete source before writing. Individual repository writes are then made in dependency order.
pub fn import_cashew<R: Repository + ?Sized>(
    repo: &mut R,
    path: &Path,
) -> RepoResult<CashewImportSummary> {
    let data = load(path)?;
    apply_cashew(repo, data)
}

/// Parse a Cashew database and report entity counts and mapping limitations without writing data.
pub fn preview_cashew(path: &Path) -> RepoResult<CashewImportPreview> {
    let data = load(path)?;
    let transfer_pairs = data
        .txs
        .iter()
        .filter_map(|tx| tx.pair_key.as_ref())
        .collect::<std::collections::HashSet<_>>()
        .len();
    let upcoming_schedules = data
        .txs
        .iter()
        .filter(|tx| tx.status == TxStatus::Upcoming && tx.recurrence.is_some())
        .count();
    let historical_transactions = data
        .txs
        .iter()
        .filter(|tx| tx.status != TxStatus::Upcoming)
        .count();
    let skipped_income_budgets = data.budgets.iter().filter(|budget| budget.income).count();
    Ok(CashewImportPreview {
        wallets: data.wallets.len(),
        categories: data.categories.len(),
        goals: data.goals.iter().filter(|goal| !goal.archived).count(),
        historical_transactions,
        transactions: data.txs.len(),
        upcoming_schedules,
        transfer_pairs,
        supported_budgets: data.budgets.len() - skipped_income_budgets,
        skipped_income_budgets,
        warnings: data.warnings,
    })
}

/// Import all Cashew entities within one SQLite transaction. Parsing happens before the target
/// transaction starts; a failed account/category/goal/transaction/budget write rolls everything back.
pub fn import_cashew_atomic(repo: &mut SqliteRepo, path: &Path) -> RepoResult<CashewImportSummary> {
    let data = load(path)?;
    let mut summary = None;
    repo.in_transaction(|target| {
        summary = Some(apply_cashew_inner(target, data, false)?);
        Ok(())
    })?;
    summary.ok_or_else(|| RepoError::Storage("Cashew import transaction did not complete".into()))
}

/// Update an existing Walnut SQLite database from a Cashew backup: updates `archived` and metadata
/// on matched accounts/categories/goals/budgets and appends any new records/transactions atomically.
pub fn update_cashew_atomic(repo: &mut SqliteRepo, path: &Path) -> RepoResult<CashewImportSummary> {
    let data = load(path)?;
    let mut summary = None;
    repo.in_transaction(|target| {
        summary = Some(apply_cashew_inner(target, data, true)?);
        Ok(())
    })?;
    summary.ok_or_else(|| RepoError::Storage("Cashew update transaction did not complete".into()))
}

fn apply_cashew<R: Repository + ?Sized>(
    repo: &mut R,
    data: CashewData,
) -> RepoResult<CashewImportSummary> {
    apply_cashew_inner(repo, data, false)
}

fn apply_cashew_inner<R: Repository + ?Sized>(
    repo: &mut R,
    data: CashewData,
    update_existing: bool,
) -> RepoResult<CashewImportSummary> {
    let mut summary = CashewImportSummary {
        warnings: data.warnings,
        ..Default::default()
    };
    let mut account_map = HashMap::new();
    let existing_accounts = repo.accounts()?;
    for w in &data.wallets {
        if let Some(a) = existing_accounts
            .iter()
            .find(|a| a.name.eq_ignore_ascii_case(&w.name) && a.currency == w.currency)
        {
            if update_existing && a.archived != w.archived {
                let mut updated = a.clone();
                updated.archived = w.archived;
                repo.update_account(&updated)?;
            }
            account_map.insert(w.id.clone(), a.id);
            summary.accounts_reused += 1;
        } else {
            let a = repo.add_account(NewAccount {
                name: w.name.clone(),
                kind: AccountKind::Other,
                currency: w.currency,
                opening_balance: Money::zero(w.currency),
                archived: w.archived,
            })?;
            account_map.insert(w.id.clone(), a.id);
            summary.accounts_added += 1;
        }
    }
    let existing_categories = repo.categories()?;
    let mut category_map: HashMap<String, CategoryId> = HashMap::new();
    for c in &data.categories {
        let parent = c
            .parent
            .as_ref()
            .and_then(|id| category_map.get(id).copied());
        if let Some(existing) = existing_categories.iter().find(|x| {
            x.name.eq_ignore_ascii_case(&c.name) && x.parent == parent && x.flow == c.flow
        }) {
            if update_existing && existing.archived != c.archived {
                let mut updated = existing.clone();
                updated.archived = c.archived;
                repo.update_category(&updated)?;
            }
            category_map.insert(c.id.clone(), existing.id);
            summary.categories_reused += 1;
        } else {
            let new = repo.add_category(NewCategory {
                name: c.name.clone(),
                parent,
                flow: c.flow,
                icon: icon(&c.icon),
                color: c.color,
                archived: c.archived,
            })?;
            category_map.insert(c.id.clone(), new.id);
            summary.categories_added += 1;
        }
    }
    let mut goal_map = HashMap::new();
    let existing_goals = repo.goals()?;
    for g in &data.goals {
        if let Some(goal) = existing_goals.iter().find(|goal| {
            goal.name.eq_ignore_ascii_case(&g.name) && goal.kind == g.kind
        }) {
            if update_existing
                && (goal.archived != g.archived || goal.income != g.income || goal.target != g.target || goal.deadline != g.deadline)
            {
                let mut updated = goal.clone();
                updated.archived = g.archived;
                updated.income = g.income;
                updated.target = g.target;
                updated.deadline = g.deadline;
                repo.update_goal(&updated)?;
            }
            goal_map.insert(g.id.clone(), goal.id);
            summary.goals_reused += 1;
        } else {
            let goal = repo.add_goal(NewGoal {
                name: g.name.clone(),
                kind: g.kind,
                target: g.target,
                deadline: g.deadline,
                income: g.income,
                archived: g.archived,
            })?;
            goal_map.insert(g.id.clone(), goal.id);
            summary.goals_added += 1;
        }
    }
    let mut tx_map = HashMap::new();
    let mut pending = Vec::new();
    let existing_txs = repo.transactions(&Default::default())?;
    for tx in &existing_txs {
        for tag in &tx.tags {
            if let Some(source_id) = tag.strip_prefix("cashew:") {
                tx_map.insert(source_id.to_string(), tx.id);
            }
        }
    }
    for t in &data.txs {
        if tx_map.contains_key(&t.id) {
            continue;
        }
        let category = t
            .category
            .as_ref()
            .and_then(|id| category_map.get(id).copied());
        let goal = t.goal.as_ref().and_then(|id| goal_map.get(id).copied());
        let mut tags = vec![format!("cashew:{}", t.id)];
        if let Some(pair_key) = &t.pair_key {
            tags.push(format!("cashew-transfer:{pair_key}"));
        }
        let tx = NewTransaction {
            account: *account_map
                .get(&t.account)
                .ok_or_else(|| invalid(format!("unknown wallet {}", t.account)))?,
            category,
            title: t.title.clone(),
            note: t.note.clone(),
            amount: t.amount,
            date: t.date,
            kind: t.kind,
            status: t.status,
            rate_to_base: None,
            recurrence: t.recurrence,
            tags,
            goal,
        };
        pending.push((t.id.clone(), tx, t.pair.clone()));
    }
    // Add all rows in one repository-supported batch so transfer pairs cannot partially persist.
    let inserted =
        repo.add_transactions_atomic(pending.iter().map(|(_, tx, _)| tx.clone()).collect())?;
    summary.transactions_added = inserted.len();
    for ((source_id, _, _), stored) in pending.iter().zip(inserted) {
        tx_map.insert(source_id.clone(), stored.id);
    }
    let existing_budgets = repo.budgets()?;
    for b in &data.budgets {
        let scope = if !b.added_ids.is_empty() {
            BudgetScope::Added(
                b.added_ids
                    .iter()
                    .filter_map(|id| tx_map.get(id).copied())
                    .collect(),
            )
        } else if !b.category_ids.is_empty() {
            BudgetScope::Categories(
                b.category_ids
                    .iter()
                    .filter_map(|id| category_map.get(id).copied())
                    .collect(),
            )
        } else {
            BudgetScope::AllSpending
        };
        let new_budget = NewBudget {
            name: b.name.clone(),
            limit: b.limit,
            period: b.period,
            scope,
            income: b.income,
            archived: b.archived,
        };
        if let Some(existing) = existing_budgets
            .iter()
            .find(|budget| budget.name.eq_ignore_ascii_case(&new_budget.name))
        {
            if update_existing
                && (existing.archived != new_budget.archived
                    || existing.income != new_budget.income
                    || existing.limit != new_budget.limit
                    || existing.period != new_budget.period
                    || existing.scope != new_budget.scope)
            {
                let mut updated = existing.clone();
                updated.archived = new_budget.archived;
                updated.income = new_budget.income;
                updated.limit = new_budget.limit;
                updated.period = new_budget.period;
                updated.scope = new_budget.scope;
                repo.update_budget(&updated)?;
            }
            summary.budgets_reused += 1;
        } else {
            repo.add_budget(new_budget)?;
            summary.budgets_added += 1;
        }
    }
    Ok(summary)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SqliteRepo;
    use std::time::{SystemTime, UNIX_EPOCH};
    use walnut_core::repo::MemoryRepo;

    static NEXT_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

    fn unique_temp_path(prefix: &str, ext: &str) -> std::path::PathBuf {
        let seq = NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("{prefix}-{}-{nanos}-{seq}{ext}", std::process::id()))
    }

    fn source() -> (std::path::PathBuf, Connection) {
        let path = unique_temp_path("walnut-cashew", ".sqlite");
        let c = Connection::open(&path).unwrap();
        c.execute_batch("CREATE TABLE wallets(wallet_pk TEXT PRIMARY KEY,name TEXT,currency TEXT,archived INTEGER,\"order\" INTEGER);CREATE TABLE categories(category_pk TEXT PRIMARY KEY,name TEXT,main_category_pk TEXT,income INTEGER,archived INTEGER,emoji_icon_name TEXT,colour TEXT,\"order\" INTEGER);CREATE TABLE objectives(objective_pk TEXT PRIMARY KEY,name TEXT,type INTEGER,amount REAL,end_date INTEGER,archived INTEGER,wallet_fk TEXT,\"order\" INTEGER);CREATE TABLE transactions(transaction_pk TEXT PRIMARY KEY,wallet_fk TEXT,sub_category_fk TEXT,category_fk TEXT,name TEXT,note TEXT,amount REAL,original_date_due INTEGER,income INTEGER,reoccurrence INTEGER,period_length INTEGER,end_date INTEGER,paid INTEGER,type INTEGER,objective_fk TEXT,objective_loan_fk TEXT,paired_transaction_fk TEXT,budget_fks_exclude TEXT);CREATE TABLE budgets(budget_pk TEXT PRIMARY KEY,name TEXT,amount REAL,start_date INTEGER,end_date INTEGER,category_fks TEXT,income INTEGER,added_transactions_only INTEGER,period_length INTEGER,reoccurrence INTEGER,category_fks_exclude TEXT,budget_transaction_filters TEXT,archived INTEGER,wallet_fk TEXT,\"order\" INTEGER);") .unwrap();
        (path, c)
    }

    #[test]
    fn merges_wallets_categories_and_history_and_preserves_duplicate_names_by_parent() {
        let (path, c) = source();
        let date = NaiveDate::from_ymd_opt(2024, 1, 15).unwrap();
        let epoch = date.and_hms_opt(12, 0, 0).unwrap().and_utc().timestamp();
        c.execute("INSERT INTO wallets VALUES('w1','Checking','INR',0,0)", [])
            .unwrap();
        c.execute(
            "INSERT INTO categories VALUES('root','Food',NULL,0,0,'🍲','#123456',0)",
            [],
        )
        .unwrap();
        c.execute(
            "INSERT INTO categories VALUES('child1','Other','root',0,0,'','',1)",
            [],
        )
        .unwrap();
        c.execute(
            "INSERT INTO categories VALUES('root2','Travel',NULL,0,0,'','',2)",
            [],
        )
        .unwrap();
        c.execute(
            "INSERT INTO categories VALUES('child2','Other','root2',0,0,'','',3)",
            [],
        )
        .unwrap();
        c.execute("INSERT INTO transactions VALUES('t1','w1','child1','root','Lunch','note',-12.50, {epoch},0,3,1,NULL,1,NULL,NULL,NULL,NULL,NULL)".replace("{epoch}",&epoch.to_string()).as_str(),[]).unwrap();
        c.execute(
            "INSERT INTO budgets VALUES('b1','Food',500.0,?1,?2,'[\"root\"]',0,0,1,3,NULL,NULL,0,'w1',0)",
            [epoch, epoch],
        )
        .unwrap();
        let mut repo = MemoryRepo::new();
        let summary = import_cashew(&mut repo, &path).unwrap();
        assert_eq!(summary.accounts_added, 1);
        assert_eq!(summary.categories_added, 4);
        assert_eq!(summary.transactions_added, 1);
        assert_eq!(summary.budgets_added, 1);
        let categories = repo.categories().unwrap();
        assert_eq!(categories.iter().filter(|x| x.name == "Other").count(), 2);
        let txs = repo.transactions(&Default::default()).unwrap();
        assert_eq!(txs[0].amount.minor(), -1250);
        assert_eq!(txs[0].status, TxStatus::Paid);
        assert_eq!(txs[0].recurrence, None);
        assert_eq!(txs[0].tags, vec!["cashew:t1"]);
        let second = import_cashew(&mut repo, &path).unwrap();
        assert_eq!(second.accounts_added, 0);
        assert_eq!(second.accounts_reused, 1);
        assert_eq!(second.categories_reused, 4);
        assert_eq!(second.transactions_added, 0);
        assert_eq!(second.budgets_reused, 1);
        assert_eq!(repo.transactions(&Default::default()).unwrap().len(), 1);
        drop(c);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn rejects_non_cashew_sqlite_before_target_mutation() {
        let (path, c) = source();
        drop(c);
        let other = unique_temp_path("walnut-not-cashew", "");
        let db = Connection::open(&other).unwrap();
        db.execute_batch("CREATE TABLE unrelated(id INTEGER)")
            .unwrap();
        drop(db);
        let mut repo = MemoryRepo::new();
        assert!(import_cashew(&mut repo, &other).is_err());
        assert!(repo.accounts().unwrap().is_empty());
        let _ = std::fs::remove_file(path);
        let _ = std::fs::remove_file(other);
    }

    #[test]
    fn future_unpaid_recurring_row_becomes_an_upcoming_schedule() {
        let (path, c) = source();
        let date = Utc::now().date_naive().succ_opt().unwrap();
        let epoch = date.and_hms_opt(12, 0, 0).unwrap().and_utc().timestamp();
        c.execute("INSERT INTO wallets VALUES('w1','Checking','INR',0,0)", [])
            .unwrap();
        c.execute(
            "INSERT INTO categories VALUES('c1','Bills',NULL,0,0,'','',0)",
            [],
        )
        .unwrap();
        c.execute(
            "INSERT INTO transactions VALUES('future','w1',NULL,'c1','Internet','',1200.0,?1,0,3,1,NULL,0,NULL,NULL,NULL,NULL,NULL)",
            [epoch],
        )
        .unwrap();

        let mut repo = MemoryRepo::new();
        let summary = import_cashew(&mut repo, &path).unwrap();
        assert_eq!(summary.transactions_added, 1);
        let tx = repo.transactions(&Default::default()).unwrap().remove(0);
        assert_eq!(tx.status, TxStatus::Upcoming);
        assert_eq!(tx.recurrence, Some(Recurrence::monthly(date)));
        assert_eq!(tx.date, date);

        drop(c);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn sqlite_import_rolls_back_every_entity_if_a_late_budget_write_fails() {
        let (source_path, source) = source();
        let date = NaiveDate::from_ymd_opt(2024, 1, 15).unwrap();
        let epoch = date.and_hms_opt(12, 0, 0).unwrap().and_utc().timestamp();
        source
            .execute("INSERT INTO wallets VALUES('w1','Checking','INR',0,0)", [])
            .unwrap();
        source
            .execute(
                "INSERT INTO categories VALUES('c1','Food',NULL,0,0,'','',0)",
                [],
            )
            .unwrap();
        source.execute("INSERT INTO transactions VALUES('t1','w1',NULL,'c1','Lunch','',-10.0,?1,0,NULL,NULL,NULL,1,NULL,NULL,NULL,NULL,NULL)", [epoch]).unwrap();
        source.execute("INSERT INTO budgets VALUES('b1','Food',100.0,?1,?2,'[\"c1\"]',0,0,1,3,NULL,NULL,0,'w1',0)", [epoch, epoch]).unwrap();
        drop(source);

        let target_path = unique_temp_path("walnut-cashew-rollback", ".sqlite");
        let mut target = SqliteRepo::open(&target_path).unwrap();
        let trigger_conn = Connection::open(&target_path).unwrap();
        trigger_conn.execute_batch("CREATE TRIGGER fail_cashew_budget BEFORE INSERT ON budgets BEGIN SELECT RAISE(ABORT, 'forced budget failure'); END;").unwrap();
        drop(trigger_conn);

        assert!(import_cashew_atomic(&mut target, &source_path).is_err());
        assert!(target.accounts().unwrap().is_empty());
        assert!(target.categories().unwrap().is_empty());
        assert!(target.transactions(&Default::default()).unwrap().is_empty());
        assert!(target.goals().unwrap().is_empty());
        assert!(target.budgets().unwrap().is_empty());

        drop(target);
        let _ = std::fs::remove_file(source_path);
        let _ = std::fs::remove_file(&target_path);
        let _ = std::fs::remove_file(target_path.with_extension("sqlite-wal"));
        let _ = std::fs::remove_file(target_path.with_extension("sqlite-shm"));
    }

    #[test]
    fn paired_cashew_transfer_legs_keep_a_shared_walnut_link_tag() {
        let (path, source) = source();
        let date = NaiveDate::from_ymd_opt(2024, 1, 15).unwrap();
        let epoch = date.and_hms_opt(12, 0, 0).unwrap().and_utc().timestamp();
        source
            .execute("INSERT INTO wallets VALUES('w1','Checking','INR',0,0)", [])
            .unwrap();
        source
            .execute("INSERT INTO wallets VALUES('w2','Savings','INR',0,1)", [])
            .unwrap();
        source
            .execute(
                "INSERT INTO categories VALUES('c1','Transfer',NULL,0,0,'','',0)",
                [],
            )
            .unwrap();
        source.execute("INSERT INTO transactions VALUES('out','w1',NULL,'c1','Move','',-100.0,?1,0,NULL,NULL,NULL,1,NULL,NULL,NULL,'in',NULL)", [epoch]).unwrap();
        source.execute("INSERT INTO transactions VALUES('in','w2',NULL,'c1','Move','',100.0,?1,0,NULL,NULL,NULL,1,NULL,NULL,NULL,'out',NULL)", [epoch]).unwrap();

        let mut repo = MemoryRepo::new();
        let preview = preview_cashew(&path).unwrap();
        assert_eq!(preview.transfer_pairs, 1);
        import_cashew(&mut repo, &path).unwrap();
        let transfers = repo.transactions(&Default::default()).unwrap();
        assert_eq!(transfers.len(), 2);
        assert!(transfers.iter().all(|tx| tx.kind == TxKind::Transfer));
        let link = transfers[0]
            .tags
            .iter()
            .find(|tag| tag.starts_with("cashew-transfer:"))
            .unwrap();
        assert!(transfers[1].tags.contains(link));

        drop(source);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn paid_transactions_prefer_date_created_over_stale_original_date_due() {
        let source_path = unique_temp_path("walnut-cashew-dates", ".sqlite");
        let c = Connection::open(&source_path).unwrap();
        c.execute_batch("CREATE TABLE wallets(wallet_pk TEXT PRIMARY KEY,name TEXT,currency TEXT,archived INTEGER,\"order\" INTEGER);CREATE TABLE categories(category_pk TEXT PRIMARY KEY,name TEXT,main_category_pk TEXT,income INTEGER,archived INTEGER,emoji_icon_name TEXT,colour TEXT,\"order\" INTEGER);CREATE TABLE objectives(objective_pk TEXT PRIMARY KEY,name TEXT,type INTEGER,amount REAL,end_date INTEGER,archived INTEGER,wallet_fk TEXT,\"order\" INTEGER);CREATE TABLE transactions(transaction_pk TEXT PRIMARY KEY,wallet_fk TEXT,sub_category_fk TEXT,category_fk TEXT,name TEXT,note TEXT,amount REAL,date_created INTEGER,original_date_due INTEGER,income INTEGER,reoccurrence INTEGER,period_length INTEGER,end_date INTEGER,paid INTEGER,type INTEGER,objective_fk TEXT,objective_loan_fk TEXT,paired_transaction_fk TEXT,budget_fks_exclude TEXT);CREATE TABLE budgets(budget_pk TEXT PRIMARY KEY,name TEXT,amount REAL,start_date INTEGER,end_date INTEGER,category_fks TEXT,income INTEGER,added_transactions_only INTEGER,period_length INTEGER,reoccurrence INTEGER,category_fks_exclude TEXT,budget_transaction_filters TEXT,archived INTEGER,wallet_fk TEXT,\"order\" INTEGER);").unwrap();
        let created = NaiveDate::from_ymd_opt(2025, 6, 23).unwrap().and_hms_opt(12, 0, 0).unwrap().and_utc().timestamp();
        let stale_due = NaiveDate::from_ymd_opt(2025, 1, 29).unwrap().and_hms_opt(12, 0, 0).unwrap().and_utc().timestamp();
        c.execute("INSERT INTO wallets VALUES('w1','Checking','INR',0,0)", []).unwrap();
        c.execute("INSERT INTO categories VALUES('c1','Food',NULL,0,0,'','',0)", []).unwrap();
        c.execute(
            "INSERT INTO transactions VALUES('t1','w1',NULL,'c1','Lunch','',-100.0,?1,?2,0,NULL,NULL,NULL,1,NULL,NULL,NULL,NULL,NULL)",
            [created, stale_due],
        )
        .unwrap();
        drop(c);

        let target_path = unique_temp_path("walnut-cashew-dates-target", ".sqlite");
        let mut target = SqliteRepo::open(&target_path).unwrap();
        import_cashew_atomic(&mut target, &source_path).unwrap();
        let txs = target.transactions(&Default::default()).unwrap();
        assert_eq!(txs.len(), 1);
        assert_eq!(txs[0].date, NaiveDate::from_ymd_opt(2025, 6, 23).unwrap());
        let _ = std::fs::remove_file(source_path);
        let _ = std::fs::remove_file(target_path);
    }

    #[test]
    fn update_cashew_syncs_archived_flags_and_appends_new_records() {
        let source_path = unique_temp_path("walnut-cashew-update", ".sqlite");
        let c = Connection::open(&source_path).unwrap();
        c.execute_batch("CREATE TABLE wallets(wallet_pk TEXT PRIMARY KEY,name TEXT,currency TEXT,archived INTEGER,\"order\" INTEGER);CREATE TABLE categories(category_pk TEXT PRIMARY KEY,name TEXT,main_category_pk TEXT,income INTEGER,archived INTEGER,emoji_icon_name TEXT,colour TEXT,\"order\" INTEGER);CREATE TABLE objectives(objective_pk TEXT PRIMARY KEY,name TEXT,type INTEGER,amount REAL,end_date INTEGER,archived INTEGER,wallet_fk TEXT,\"order\" INTEGER);CREATE TABLE transactions(transaction_pk TEXT PRIMARY KEY,wallet_fk TEXT,sub_category_fk TEXT,category_fk TEXT,name TEXT,note TEXT,amount REAL,date_created INTEGER,original_date_due INTEGER,income INTEGER,reoccurrence INTEGER,period_length INTEGER,end_date INTEGER,paid INTEGER,type INTEGER,objective_fk TEXT,objective_loan_fk TEXT,paired_transaction_fk TEXT,budget_fks_exclude TEXT);CREATE TABLE budgets(budget_pk TEXT PRIMARY KEY,name TEXT,amount REAL,start_date INTEGER,end_date INTEGER,category_fks TEXT,income INTEGER,added_transactions_only INTEGER,period_length INTEGER,reoccurrence INTEGER,category_fks_exclude TEXT,budget_transaction_filters TEXT,archived INTEGER,wallet_fk TEXT,\"order\" INTEGER);").unwrap();
        c.execute("INSERT INTO wallets VALUES('w1','Checking','USD',0,0)", []).unwrap();
        c.execute("INSERT INTO categories VALUES('c1','Food',NULL,0,0,'🍔','#ff0000',0)", []).unwrap();
        c.execute("INSERT INTO objectives VALUES('g1','Laptop',0,1000.0,NULL,0,'w1',0)", []).unwrap();
        c.execute("INSERT INTO budgets VALUES('b1','Monthly',500.0,1700000000,1702592000,NULL,0,0,1,3,NULL,NULL,0,'w1',0)", []).unwrap();

        let target_path = unique_temp_path("walnut-cashew-update-target", ".sqlite");
        let mut target = SqliteRepo::open(&target_path).unwrap();
        import_cashew_atomic(&mut target, &source_path).unwrap();
        assert!(!target.categories().unwrap()[0].archived);
        assert!(!target.goals().unwrap()[0].archived);
        assert!(!target.budgets().unwrap()[0].archived);

        // Now archive category, goal, and budget in Cashew and add a transaction
        c.execute("UPDATE categories SET archived = 1 WHERE category_pk = 'c1'", []).unwrap();
        c.execute("UPDATE objectives SET archived = 1 WHERE objective_pk = 'g1'", []).unwrap();
        c.execute("UPDATE budgets SET archived = 1 WHERE budget_pk = 'b1'", []).unwrap();
        let created = NaiveDate::from_ymd_opt(2025, 6, 23).unwrap().and_hms_opt(12, 0, 0).unwrap().and_utc().timestamp();
        c.execute(
            "INSERT INTO transactions VALUES('t1','w1',NULL,'c1','Dinner','',-25.0,?1,?1,0,NULL,NULL,NULL,1,NULL,NULL,NULL,NULL,NULL)",
            [created],
        ).unwrap();
        drop(c);

        let summary = update_cashew_atomic(&mut target, &source_path).unwrap();
        assert_eq!(summary.transactions_added, 1);
        assert!(target.categories().unwrap()[0].archived);
        assert!(target.goals().unwrap()[0].archived);
        assert!(target.budgets().unwrap()[0].archived);

        let _ = std::fs::remove_file(source_path);
        let _ = std::fs::remove_file(target_path);
    }

    #[test]
    fn imports_and_updates_budget_and_goal_income_flags() {
        let source_path = unique_temp_path("walnut-cashew-income-flags", ".sqlite");
        let c = Connection::open(&source_path).unwrap();
        c.execute_batch("CREATE TABLE wallets(wallet_pk TEXT PRIMARY KEY,name TEXT,currency TEXT,archived INTEGER,\"order\" INTEGER);CREATE TABLE categories(category_pk TEXT PRIMARY KEY,name TEXT,main_category_pk TEXT,income INTEGER,archived INTEGER,emoji_icon_name TEXT,colour TEXT,\"order\" INTEGER);CREATE TABLE objectives(objective_pk TEXT PRIMARY KEY,name TEXT,type INTEGER,amount REAL,end_date INTEGER,archived INTEGER,income INTEGER,wallet_fk TEXT,\"order\" INTEGER);CREATE TABLE transactions(transaction_pk TEXT PRIMARY KEY,wallet_fk TEXT,sub_category_fk TEXT,category_fk TEXT,name TEXT,note TEXT,amount REAL,date_created INTEGER,original_date_due INTEGER,income INTEGER,reoccurrence INTEGER,period_length INTEGER,end_date INTEGER,paid INTEGER,type INTEGER,objective_fk TEXT,objective_loan_fk TEXT,paired_transaction_fk TEXT,budget_fks_exclude TEXT);CREATE TABLE budgets(budget_pk TEXT PRIMARY KEY,name TEXT,amount REAL,start_date INTEGER,end_date INTEGER,category_fks TEXT,income INTEGER,added_transactions_only INTEGER,period_length INTEGER,reoccurrence INTEGER,category_fks_exclude TEXT,budget_transaction_filters TEXT,archived INTEGER,wallet_fk TEXT,\"order\" INTEGER);").unwrap();
        c.execute("INSERT INTO wallets VALUES('w1','Checking','USD',0,0)", []).unwrap();
        c.execute("INSERT INTO objectives VALUES('g1','Salary Goal',0,5000.0,NULL,0,1,'w1',0)", []).unwrap();
        c.execute("INSERT INTO objectives VALUES('g2','Debt Goal',1,1000.0,NULL,0,0,'w1',1)", []).unwrap();
        c.execute("INSERT INTO budgets VALUES('b1','Income Target',4000.0,1700000000,1702592000,NULL,1,0,1,3,NULL,NULL,0,'w1',0)", []).unwrap();
        c.execute("INSERT INTO budgets VALUES('b2','Expense Cap',1200.0,1700000000,1702592000,NULL,0,0,1,3,NULL,NULL,0,'w1',1)", []).unwrap();

        let target_path = unique_temp_path("walnut-cashew-income-target", ".sqlite");
        let mut target = SqliteRepo::open(&target_path).unwrap();
        let summary = import_cashew_atomic(&mut target, &source_path).unwrap();
        assert_eq!(summary.budgets_added, 2);
        assert_eq!(summary.budgets_skipped, 0);
        assert_eq!(summary.goals_added, 2);

        let goals = target.goals().unwrap();
        assert!(goals.iter().find(|g| g.name == "Salary Goal").unwrap().income);
        assert!(!goals.iter().find(|g| g.name == "Debt Goal").unwrap().income);

        let budgets = target.budgets().unwrap();
        assert!(budgets.iter().find(|b| b.name == "Income Target").unwrap().income);
        assert!(!budgets.iter().find(|b| b.name == "Expense Cap").unwrap().income);

        // Flip income flags in Cashew and verify --update syncs them
        c.execute("UPDATE objectives SET income = 0 WHERE objective_pk = 'g1'", []).unwrap();
        c.execute("UPDATE budgets SET income = 1 WHERE budget_pk = 'b2'", []).unwrap();
        drop(c);

        update_cashew_atomic(&mut target, &source_path).unwrap();
        assert!(!target.goals().unwrap().iter().find(|g| g.name == "Salary Goal").unwrap().income);
        assert!(target.budgets().unwrap().iter().find(|b| b.name == "Expense Cap").unwrap().income);

        let _ = std::fs::remove_file(source_path);
        let _ = std::fs::remove_file(target_path);
    }
}
