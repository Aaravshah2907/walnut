//! Read-only calculations over transactions: converting to the base currency, totals per
//! category, monthly series, daily heat-map data and balances. Pure functions: no I/O.

use std::collections::{BTreeMap, HashMap};

use chrono::{Datelike, Days, Months, NaiveDate};

use crate::currency::Currency;
use crate::model::{Account, Category, CategoryId, Transaction};
use crate::money::{Money, Rounding};
use crate::rates::{RateError, RateTable};

// ANCHOR: converter
/// Converts transactions into the user's base currency. A transaction keeps the rate it was
/// entered with (`rate_to_base`); only transactions without one use today's table.
pub struct Converter<'a> {
    pub base: Currency,
    pub rates: &'a RateTable,
}

impl Converter<'_> {
    pub fn to_base(&self, tx: &Transaction) -> Result<Money, RateError> {
        let amount = tx.amount;
        if amount.currency() == self.base {
            return Ok(amount);
        }
        if let Some(rate) = tx.rate_to_base {
            return Ok(amount.convert(self.base, rate, Rounding::HalfUp)?);
        }
        self.rates.convert(amount, self.base, Rounding::HalfUp)
    }

    /// Convert an arbitrary amount with today's rates (balances, budget limits).
    pub fn convert(&self, money: Money) -> Result<Money, RateError> {
        if money.currency() == self.base {
            Ok(money)
        } else {
            self.rates.convert(money, self.base, Rounding::HalfUp)
        }
    }

    /// Base-currency minor units, or 0 when no rate exists (callers can warn separately).
    fn minor(&self, tx: &Transaction) -> i64 {
        self.to_base(tx).map(|m| m.minor()).unwrap_or(0)
    }
}
// ANCHOR_END: converter

/// Every category id in `roots` plus all of their descendants.
pub fn with_descendants(categories: &[Category], roots: &[CategoryId]) -> Vec<CategoryId> {
    let mut out: Vec<CategoryId> = roots.to_vec();
    let mut i = 0;
    while i < out.len() {
        let parent = out[i];
        out.extend(categories.iter().filter(|c| c.parent == Some(parent)).map(|c| c.id));
        i += 1;
    }
    out
}

/// The top-level ancestor of a category (itself if it has no parent).
pub fn root_of(categories: &[Category], id: CategoryId) -> CategoryId {
    let mut current = id;
    while let Some(parent) = categories.iter().find(|c| c.id == current).and_then(|c| c.parent) {
        current = parent;
    }
    current
}

#[derive(Debug, Clone, PartialEq)]
pub struct CategoryTotal {
    pub category: Option<CategoryId>,
    /// Positive amount spent, in the base currency.
    pub total: Money,
    pub count: usize,
}

// ANCHOR: by_category
/// Spending per category inside `range`, largest first. With `rollup`, sub-categories are
/// added to their top-level parent (what a donut chart wants).
pub fn spending_by_category(
    txs: &[Transaction],
    categories: &[Category],
    range: (NaiveDate, NaiveDate),
    conv: &Converter,
    rollup: bool,
) -> Vec<CategoryTotal> {
    let mut sums: HashMap<Option<CategoryId>, (i64, usize)> = HashMap::new();
    for tx in txs.iter().filter(|t| t.counts_as_spending() && t.date >= range.0 && t.date <= range.1) {
        let key = tx.category.map(|c| if rollup { root_of(categories, c) } else { c });
        let entry = sums.entry(key).or_insert((0, 0));
        entry.0 += -conv.minor(tx);
        entry.1 += 1;
    }
    let mut out: Vec<CategoryTotal> = sums
        .into_iter()
        .map(|(category, (minor, count))| CategoryTotal {
            category,
            total: Money::from_minor(minor, conv.base),
            count,
        })
        .collect();
    out.sort_by(|a, b| b.total.minor().cmp(&a.total.minor()).then(a.category.cmp(&b.category)));
    out
}
// ANCHOR_END: by_category

#[derive(Debug, Clone, PartialEq)]
pub struct MonthTotal {
    pub year: i32,
    pub month: u32,
    pub income: Money,
    pub expense: Money,
}

impl MonthTotal {
    pub fn net(&self) -> Money {
        Money::from_minor(self.income.minor() - self.expense.minor(), self.income.currency())
    }
}

/// Income and spending for each of the `months` calendar months ending with the month of `last`.
pub fn monthly_totals(txs: &[Transaction], conv: &Converter, last: NaiveDate, months: u32) -> Vec<MonthTotal> {
    let first = last.with_day(1).unwrap() - Months::new(months.saturating_sub(1));
    (0..months)
        .map(|i| {
            let start = first + Months::new(i);
            let in_month = |t: &&Transaction| t.date.year() == start.year() && t.date.month() == start.month();
            let income: i64 = txs.iter().filter(in_month).filter(|t| t.counts_as_income()).map(|t| conv.minor(t)).sum();
            let spent: i64 = txs.iter().filter(in_month).filter(|t| t.counts_as_spending()).map(|t| -conv.minor(t)).sum();
            MonthTotal {
                year: start.year(),
                month: start.month(),
                income: Money::from_minor(income, conv.base),
                expense: Money::from_minor(spent, conv.base),
            }
        })
        .collect()
}

/// Spending per day (positive, base currency): the data behind a calendar heat-map.
pub fn daily_spending(
    txs: &[Transaction],
    conv: &Converter,
    range: (NaiveDate, NaiveDate),
) -> BTreeMap<NaiveDate, Money> {
    let mut days: BTreeMap<NaiveDate, i64> = BTreeMap::new();
    for tx in txs.iter().filter(|t| t.counts_as_spending() && t.date >= range.0 && t.date <= range.1) {
        *days.entry(tx.date).or_insert(0) += -conv.minor(tx);
    }
    days.into_iter().map(|(d, m)| (d, Money::from_minor(m, conv.base))).collect()
}

/// Balance of one account in its own currency: opening balance plus every paid transaction.
pub fn account_balance(account: &Account, txs: &[Transaction]) -> Money {
    let delta: i64 = txs
        .iter()
        .filter(|t| t.account == account.id && t.status == crate::model::TxStatus::Paid)
        .map(|t| t.amount.minor())
        .sum();
    Money::from_minor(account.opening_balance.minor() + delta, account.currency)
}

/// Total of all non-archived accounts in the base currency (today's rates).
pub fn net_worth(accounts: &[Account], txs: &[Transaction], conv: &Converter) -> Money {
    let total: i64 = accounts
        .iter()
        .filter(|a| !a.archived)
        .filter_map(|a| conv.convert(account_balance(a, txs)).ok())
        .map(|m| m.minor())
        .sum();
    Money::from_minor(total, conv.base)
}

// ANCHOR: series
/// Net worth at the end of each day in `range`, for a line chart.
pub fn balance_series(
    accounts: &[Account],
    txs: &[Transaction],
    conv: &Converter,
    range: (NaiveDate, NaiveDate),
) -> Vec<(NaiveDate, Money)> {
    let opening: i64 = accounts
        .iter()
        .filter(|a| !a.archived)
        .filter_map(|a| conv.convert(a.opening_balance).ok())
        .map(|m| m.minor())
        .sum();
    let mut by_day: BTreeMap<NaiveDate, i64> = BTreeMap::new();
    for tx in txs.iter().filter(|t| t.status == crate::model::TxStatus::Paid) {
        *by_day.entry(tx.date).or_insert(0) += conv.minor(tx);
    }
    let mut running = opening + by_day.range(..range.0).map(|(_, v)| *v).sum::<i64>();
    let mut out = Vec::new();
    let mut day = range.0;
    while day <= range.1 {
        running += by_day.get(&day).copied().unwrap_or(0);
        out.push((day, Money::from_minor(running, conv.base)));
        day = day + Days::new(1);
    }
    out
}
// ANCHOR_END: series
