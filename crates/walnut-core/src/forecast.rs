//! Cashflow velocity and future horizon trajectory forecasting.
//!
//! Projects daily net cash flow and account balances 30, 60, and 90 days into the future
//! using historical daily spend velocity (including 7-day and 30-day EMAs) combined with
//! scheduled recurring commitments.

use std::collections::HashMap;
use chrono::{Days, NaiveDate};

use crate::currency::Currency;
use crate::model::{Account, AccountId, Transaction, TxKind, TxStatus};
use crate::money::Money;
use crate::report::{Converter, account_balance};

/// Spend and income velocity metrics derived from historical transactions.
#[derive(Debug, Clone, PartialEq)]
pub struct CashflowVelocity {
    pub currency: Currency,
    pub lookback_days: u32,
    /// Average daily operational expenditure in base/specified currency.
    pub daily_avg_spend: Money,
    /// Average daily operational income.
    pub daily_avg_income: Money,
    /// Net daily flow (`income - spend`).
    pub daily_net_velocity: Money,
    /// 7-day exponential moving average of daily expenses (faster reaction).
    pub ema_7d_spend: Money,
    /// 30-day exponential moving average of daily expenses (smoother baseline).
    pub ema_30d_spend: Money,
}

/// A discrete point along a future forecast horizon.
#[derive(Debug, Clone, PartialEq)]
pub struct ForecastPoint {
    pub date: NaiveDate,
    /// Days elapsed from starting date.
    pub day_offset: u32,
    /// Expected projected balance.
    pub expected_balance: Money,
    /// Conservative / pessimistic projection (higher spending variance).
    pub conservative_balance: Money,
    /// Optimistic projection (lower spending variance).
    pub optimistic_balance: Money,
    /// Scheduled commitments (e.g. rent, bills, subscriptions) falling on this date.
    pub scheduled_commitments: Money,
}

/// Forecast summary across 30, 60, and 90-day horizons.
#[derive(Debug, Clone, PartialEq)]
pub struct CashflowForecast {
    pub currency: Currency,
    pub start_date: NaiveDate,
    pub starting_balance: Money,
    pub velocity: CashflowVelocity,
    pub trajectory: Vec<ForecastPoint>,
}

impl CashflowForecast {
    /// Retrieve projection point at horizon (or nearest available).
    pub fn point_at(&self, days: u32) -> Option<&ForecastPoint> {
        self.trajectory.iter().find(|p| p.day_offset == days)
    }

    /// Projected balance at 30 days.
    pub fn balance_30d(&self) -> Option<Money> {
        self.point_at(30).map(|p| p.expected_balance)
    }

    /// Projected balance at 60 days.
    pub fn balance_60d(&self) -> Option<Money> {
        self.point_at(60).map(|p| p.expected_balance)
    }

    /// Projected balance at 90 days.
    pub fn balance_90d(&self) -> Option<Money> {
        self.point_at(90).map(|p| p.expected_balance)
    }

    /// Safe-to-spend limit before upcoming major bills or discretionary drawdowns.
    /// Returns the lowest projected conservative balance over the next `window_days`
    /// (e.g. 30 days), clamped to at least zero.
    pub fn safe_to_spend(&self, window_days: u32) -> Money {
        self.safe_to_spend_with_buffer(window_days, 0)
    }

    /// Safe-to-spend limit maintaining a safety buffer in minor currency units.
    pub fn safe_to_spend_with_buffer(&self, window_days: u32, buffer_minor: i64) -> Money {
        let window = (window_days.max(1) as usize).min(self.trajectory.len());
        if window == 0 {
            return Money::from_minor(self.starting_balance.minor().saturating_sub(buffer_minor).max(0), self.currency);
        }
        let mut min_minor = self.starting_balance.minor();
        for p in self.trajectory.iter().take(window) {
            if p.conservative_balance.minor() < min_minor {
                min_minor = p.conservative_balance.minor();
            }
        }
        Money::from_minor(min_minor.saturating_sub(buffer_minor).max(0), self.currency)
    }
}

/// Calculate historical cashflow velocity over `lookback_days` preceding `as_of`.
pub fn calculate_velocity(
    txs: &[Transaction],
    converter: &Converter<'_>,
    as_of: NaiveDate,
    lookback_days: u32,
    account_filter: Option<AccountId>,
) -> CashflowVelocity {
    let days = lookback_days.max(7);
    let start_date = as_of.checked_sub_days(Days::new(u64::from(days))).unwrap_or(as_of);

    // Map daily total spend and income
    let mut daily_spend: HashMap<NaiveDate, i64> = HashMap::new();
    let mut daily_income: HashMap<NaiveDate, i64> = HashMap::new();

    for tx in txs {
        if tx.date < start_date || tx.date > as_of || tx.status != TxStatus::Paid {
            continue;
        }
        if let Some(acc) = account_filter
            && tx.account != acc {
                continue;
            }
        // Exclude internal transfers and non-operational debt
        if matches!(tx.kind, TxKind::Transfer | TxKind::Borrowed | TxKind::Lent) {
            continue;
        }

        let minor = converter.to_base(tx).map(|m| m.minor()).unwrap_or(0);
        if minor < 0 {
            *daily_spend.entry(tx.date).or_insert(0) += minor.abs();
        } else if minor > 0 {
            *daily_income.entry(tx.date).or_insert(0) += minor;
        }
    }

    let total_spend_minor: i64 = daily_spend.values().sum();
    let total_income_minor: i64 = daily_income.values().sum();

    let avg_spend_minor = total_spend_minor / i64::from(days);
    let avg_income_minor = total_income_minor / i64::from(days);
    let net_velocity_minor = avg_income_minor - avg_spend_minor;

    // Calculate EMA over the chronologically sorted daily spend series
    let mut sorted_dates: Vec<NaiveDate> = Vec::with_capacity(days as usize);
    let mut cur = start_date;
    while cur <= as_of {
        sorted_dates.push(cur);
        if let Some(next) = cur.checked_add_days(Days::new(1)) {
            cur = next;
        } else {
            break;
        }
    }

    let mut ema_7 = avg_spend_minor as f64;
    let mut ema_30 = avg_spend_minor as f64;
    let alpha_7 = 2.0 / (7.0 + 1.0);
    let alpha_30 = 2.0 / (30.0 + 1.0);

    for d in &sorted_dates {
        let val = *daily_spend.get(d).unwrap_or(&0) as f64;
        ema_7 = alpha_7 * val + (1.0 - alpha_7) * ema_7;
        ema_30 = alpha_30 * val + (1.0 - alpha_30) * ema_30;
    }

    CashflowVelocity {
        currency: converter.base,
        lookback_days: days,
        daily_avg_spend: Money::from_minor(avg_spend_minor, converter.base),
        daily_avg_income: Money::from_minor(avg_income_minor, converter.base),
        daily_net_velocity: Money::from_minor(net_velocity_minor, converter.base),
        ema_7d_spend: Money::from_minor(ema_7.round() as i64, converter.base),
        ema_30d_spend: Money::from_minor(ema_30.round() as i64, converter.base),
    }
}

/// Project cashflow trajectory up to `horizon_days` (default 90) into the future.
pub fn generate_forecast(
    accounts: &[Account],
    txs: &[Transaction],
    converter: &Converter<'_>,
    as_of: NaiveDate,
    horizon_days: u32,
    account_filter: Option<AccountId>,
) -> CashflowForecast {
    let velocity = calculate_velocity(txs, converter, as_of, 90, account_filter);

    // Calculate current starting balance
    let starting_minor: i64 = match account_filter {
        Some(acc_id) => {
            if let Some(acc) = accounts.iter().find(|a| a.id == acc_id) {
                let bal = account_balance(acc, txs);
                converter.convert(bal).map(|m| m.minor()).unwrap_or(0)
            } else {
                0
            }
        }
        None => {
            // Sum across non-archived liquid accounts
            accounts
                .iter()
                .filter(|a| !a.archived)
                .map(|a| {
                    let bal = account_balance(a, txs);
                    converter.convert(bal).map(|m| m.minor()).unwrap_or(0)
                })
                .sum()
        }
    };

    let horizon = horizon_days.clamp(7, 365);
    let end_date = as_of.checked_add_days(Days::new(u64::from(horizon))).unwrap_or(as_of);

    // Map scheduled future commitments between (as_of + 1) and end_date
    let mut scheduled_map: HashMap<NaiveDate, i64> = HashMap::new();
    for tx in txs {
        if let Some(acc) = account_filter
            && tx.account != acc {
                continue;
            }
        let minor = converter.to_base(tx).map(|m| m.minor()).unwrap_or(0);
        // 1. One-off future upcoming transactions already recorded
        if tx.status == TxStatus::Upcoming && tx.date > as_of && tx.date <= end_date {
            *scheduled_map.entry(tx.date).or_insert(0) += minor;
        }
        // 2. Future recurrences
        if let Some(rec) = tx.recurrence {
            let next_start = as_of.checked_add_days(Days::new(1)).unwrap_or(as_of);
            for occ in rec.between(next_start, end_date) {
                // If this occurrence is not already captured as an upcoming tx on this date
                let already_present = txs.iter().any(|t| {
                    t.account == tx.account && t.date == occ && t.title == tx.title && t.amount == tx.amount
                });
                if !already_present {
                    *scheduled_map.entry(occ).or_insert(0) += minor;
                }
            }
        }
    }

    // Blend: Weight 7-day EMA 40% and 30-day lookback average 60% for daily baseline spend
    let weighted_daily_spend_minor = ((velocity.ema_7d_spend.minor() as f64 * 0.4)
        + (velocity.daily_avg_spend.minor() as f64 * 0.6))
        .round() as i64;
    let baseline_daily_net = velocity.daily_avg_income.minor() - weighted_daily_spend_minor;

    let mut trajectory = Vec::with_capacity(horizon as usize);
    let mut expected_accum = starting_minor;
    let mut conservative_accum = starting_minor;
    let mut optimistic_accum = starting_minor;

    for day in 1..=horizon {
        let current_date = match as_of.checked_add_days(Days::new(u64::from(day))) {
            Some(d) => d,
            None => break,
        };

        let scheduled = *scheduled_map.get(&current_date).unwrap_or(&0);

        // Expected uses baseline net + scheduled commitments
        expected_accum += baseline_daily_net + scheduled;

        // Conservative assumes 25% higher discretionary spend
        let cons_spend = (weighted_daily_spend_minor as f64 * 1.25).round() as i64;
        conservative_accum += (velocity.daily_avg_income.minor() - cons_spend) + scheduled;

        // Optimistic assumes 15% lower discretionary spend
        let opt_spend = (weighted_daily_spend_minor as f64 * 0.85).round() as i64;
        optimistic_accum += (velocity.daily_avg_income.minor() - opt_spend) + scheduled;

        trajectory.push(ForecastPoint {
            date: current_date,
            day_offset: day,
            expected_balance: Money::from_minor(expected_accum, converter.base),
            conservative_balance: Money::from_minor(conservative_accum, converter.base),
            optimistic_balance: Money::from_minor(optimistic_accum, converter.base),
            scheduled_commitments: Money::from_minor(scheduled, converter.base),
        });
    }

    CashflowForecast {
        currency: converter.base,
        start_date: as_of,
        starting_balance: Money::from_minor(starting_minor, converter.base),
        velocity,
        trajectory,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::currency::Currency;
    use crate::model::*;
    use crate::rates::RateTable;
    use crate::recurrence::{Recurrence, Unit};

    fn sample_tx(acct: AccountId, title: &str, minor: i64, date: &str, status: TxStatus, rec: Option<Recurrence>) -> Transaction {
        Transaction {
            id: TransactionId(1),
            account: acct,
            category: None,
            title: title.into(),
            note: String::new(),
            amount: Money::from_minor(minor, Currency::USD),
            date: NaiveDate::parse_from_str(date, "%Y-%m-%d").unwrap(),
            kind: TxKind::Normal,
            status,
            rate_to_base: None,
            recurrence: rec,
            tags: vec![],
            goal: None,
        }
    }

    #[test]
    fn velocity_computes_daily_averages_and_emas() {
        let rates = RateTable::new(Currency::USD);
        let conv = Converter { base: Currency::USD, rates: &rates };
        let acct = AccountId(1);
        let today = NaiveDate::from_ymd_opt(2026, 11, 15).unwrap();

        // 30 days of transactions: $100 income and $50 daily spend
        let mut txs = Vec::new();
        for i in 0..30 {
            let d = today.checked_sub_days(Days::new(i)).unwrap();
            let d_str = d.format("%Y-%m-%d").to_string();
            txs.push(sample_tx(acct, "Salary", 10_000, &d_str, TxStatus::Paid, None));
            txs.push(sample_tx(acct, "Daily Groceries", -5_000, &d_str, TxStatus::Paid, None));
        }

        let vel = calculate_velocity(&txs, &conv, today, 30, Some(acct));
        assert!(vel.daily_avg_spend.minor() > 0);
        assert!(vel.daily_avg_income.minor() > 0);
        assert!(vel.daily_net_velocity.minor() > 0);
        assert!(vel.ema_7d_spend.minor() > 0);
    }

    #[test]
    fn forecast_projects_discrete_trajectories_with_commitments() {
        let rates = RateTable::new(Currency::USD);
        let conv = Converter { base: Currency::USD, rates: &rates };
        let acct = Account {
            id: AccountId(1),
            name: "Checking".into(),
            kind: AccountKind::Checking,
            currency: Currency::USD,
            opening_balance: Money::from_minor(100_000, Currency::USD), // $1,000 opening
            archived: false,
        };
        let today = NaiveDate::from_ymd_opt(2026, 11, 15).unwrap();

        let mut txs = Vec::new();
        // Add past 30 days baseline: $100 income, $50 spend
        for i in 0..30 {
            let d = today.checked_sub_days(Days::new(i)).unwrap();
            let d_str = d.format("%Y-%m-%d").to_string();
            txs.push(sample_tx(acct.id, "Income", 10_000, &d_str, TxStatus::Paid, None));
            txs.push(sample_tx(acct.id, "Spend", -5_000, &d_str, TxStatus::Paid, None));
        }

        // Add monthly recurring rent of $500 on the 1st of each month
        let rec = Recurrence {
            every: 1,
            unit: Unit::Month,
            start: NaiveDate::from_ymd_opt(2026, 11, 1).unwrap(),
            end: None,
        };
        txs.push(sample_tx(acct.id, "Rent", -50_000, "2026-11-01", TxStatus::Paid, Some(rec)));

        let forecast = generate_forecast(&[acct], &txs, &conv, today, 90, Some(AccountId(1)));
        assert_eq!(forecast.trajectory.len(), 90);
        assert!(forecast.balance_30d().is_some());
        assert!(forecast.balance_60d().is_some());
        assert!(forecast.balance_90d().is_some());

        let safe = forecast.safe_to_spend(30);
        assert!(safe.minor() > 0);
        // Safe to spend accounts for the upcoming Dec 1 $500 rent commitment
        assert!(safe.minor() <= forecast.starting_balance.minor());

        // Check that conservative <= expected <= optimistic
        let pt = forecast.point_at(30).unwrap();
        assert!(pt.conservative_balance.minor() <= pt.expected_balance.minor());
        assert!(pt.expected_balance.minor() <= pt.optimistic_balance.minor());
    }
}
