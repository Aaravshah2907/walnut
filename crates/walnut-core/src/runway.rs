//! Runway clock and operational cash burn-rate metrics.
//!
//! Measures net burn rate across liquid operational accounts (Cash and Checking)
//! and calculates the exact calendar days and target dates until cash reaches zero
//! (or a configurable safety cushion threshold), including worst-case zero-income runway.

use chrono::{Days, NaiveDate};

use crate::currency::Currency;
use crate::forecast::calculate_velocity;
use crate::model::{Account, AccountKind, Transaction};
use crate::money::Money;
use crate::report::{Converter, account_balance};

/// Health status of liquid operational runway.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunwayStatus {
    /// Net cashflow is positive (surplus / accumulating).
    Surplus,
    /// Runway exceeds 180 days (sustainable).
    Comfortable,
    /// Runway between 60 and 180 days (monitor spending).
    Moderate,
    /// Runway under 60 days (urgent burn rate alert).
    Critical,
}

/// Operational runway analysis.
#[derive(Debug, Clone, PartialEq)]
pub struct RunwayAnalysis {
    pub currency: Currency,
    pub as_of: NaiveDate,
    /// Total balance in liquid accounts (Cash and Checking).
    pub liquid_balance: Money,
    /// Average net daily burn (`Daily Spend - Daily Income`), positive if burning cash.
    pub net_daily_burn: Money,
    /// Average monthly operational burn (`net_daily_burn * 30.4375`).
    pub net_monthly_burn: Money,
    /// Gross daily spend (operational cost of living).
    pub gross_daily_spend: Money,
    /// Gross monthly spend (`gross_daily_spend * 30.4375`).
    pub gross_monthly_spend: Money,
    /// Days until liquid balance hits zero based on net burn (None if net surplus).
    pub days_until_zero: Option<u32>,
    /// Calendar date when liquid funds are depleted under current net flow.
    pub depletion_date: Option<NaiveDate>,
    /// Survival runway in days if all operational income ceases today.
    pub zero_income_runway_days: u32,
    /// Date when liquid funds hit zero if income ceases today.
    pub zero_income_depletion_date: NaiveDate,
    /// Overall runway health classification.
    pub status: RunwayStatus,
}

/// Calculate operational burn rate and runway clock.
pub fn calculate_runway(
    accounts: &[Account],
    txs: &[Transaction],
    converter: &Converter<'_>,
    as_of: NaiveDate,
    lookback_days: u32,
    safety_buffer: Option<Money>,
) -> RunwayAnalysis {
    // 1. Isolate liquid operational accounts (Cash, Checking)
    let liquid_accounts: Vec<&Account> = accounts
        .iter()
        .filter(|a| {
            !a.archived
                && matches!(
                    a.kind,
                    AccountKind::Cash | AccountKind::Checking | AccountKind::Current | AccountKind::Salaried
                )
        })
        .collect();

    let total_liquid_minor: i64 = liquid_accounts
        .iter()
        .map(|a| {
            let bal = account_balance(a, txs);
            converter.convert(bal).map(|m| m.minor()).unwrap_or(0)
        })
        .sum();

    let buffer_minor = safety_buffer
        .and_then(|b| converter.convert(b).ok())
        .map(|m| m.minor())
        .unwrap_or(0);

    let effective_liquid_minor = total_liquid_minor.saturating_sub(buffer_minor).max(0);

    // 2. Velocity across all transactions (excluding internal movements)
    let velocity = calculate_velocity(txs, converter, as_of, lookback_days, None);

    let daily_spend_minor = velocity.daily_avg_spend.minor();
    let daily_income_minor = velocity.daily_avg_income.minor();

    let net_burn_minor = (daily_spend_minor - daily_income_minor).max(0);
    let net_surplus = daily_income_minor > daily_spend_minor;

    // Days per average month = 365.25 / 12 = 30.4375
    let monthly_factor = 30.4375;
    let net_monthly_minor = (net_burn_minor as f64 * monthly_factor).round() as i64;
    let gross_monthly_minor = (daily_spend_minor as f64 * monthly_factor).round() as i64;

    // 3. Days until depletion
    let (days_until_zero, depletion_date, status) = if net_surplus || net_burn_minor == 0 {
        (None, None, RunwayStatus::Surplus)
    } else {
        let days = (effective_liquid_minor / net_burn_minor) as u32;
        let date = as_of.checked_add_days(Days::new(u64::from(days)));
        let status = if days < 60 {
            RunwayStatus::Critical
        } else if days <= 180 {
            RunwayStatus::Moderate
        } else {
            RunwayStatus::Comfortable
        };
        (Some(days), date, status)
    };

    // 4. Zero-income runway (if income drops to 0 today)
    let zero_income_days = if daily_spend_minor > 0 {
        (effective_liquid_minor / daily_spend_minor) as u32
    } else {
        3650 // > 10 years fallback if 0 spend
    };
    let zero_income_date = as_of
        .checked_add_days(Days::new(u64::from(zero_income_days)))
        .unwrap_or(as_of);

    RunwayAnalysis {
        currency: converter.base,
        as_of,
        liquid_balance: Money::from_minor(total_liquid_minor, converter.base),
        net_daily_burn: Money::from_minor(net_burn_minor, converter.base),
        net_monthly_burn: Money::from_minor(net_monthly_minor, converter.base),
        gross_daily_spend: Money::from_minor(daily_spend_minor, converter.base),
        gross_monthly_spend: Money::from_minor(gross_monthly_minor, converter.base),
        days_until_zero,
        depletion_date,
        zero_income_runway_days: zero_income_days,
        zero_income_depletion_date: zero_income_date,
        status,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::currency::Currency;
    use crate::model::*;
    use crate::rates::RateTable;

    fn make_account(id: i64, kind: AccountKind, minor: i64) -> Account {
        Account {
            id: AccountId(id),
            name: "Test Account".into(),
            kind,
            currency: Currency::USD,
            opening_balance: Money::from_minor(minor, Currency::USD),
            archived: false,
        }
    }

    fn make_tx(acct: AccountId, minor: i64, date: NaiveDate) -> Transaction {
        Transaction {
            id: TransactionId(1),
            account: acct,
            category: None,
            title: "Tx".into(),
            note: String::new(),
            amount: Money::from_minor(minor, Currency::USD),
            date,
            kind: TxKind::Normal,
            status: TxStatus::Paid,
            rate_to_base: None,
            recurrence: None,
            tags: vec![],
            goal: None,
        }
    }

    #[test]
    fn calculates_burn_rate_and_depletion_clock() {
        let rates = RateTable::new(Currency::USD);
        let conv = Converter { base: Currency::USD, rates: &rates };
        let today = NaiveDate::from_ymd_opt(2026, 11, 15).unwrap();

        // Checking account with $3,000 opening balance
        let acc1 = make_account(1, AccountKind::Checking, 300_000);
        // Investment account with $50,000 (should be excluded from liquid operational balance)
        let acc2 = make_account(2, AccountKind::Investment, 5_000_000);

        // Past 30 days: $50 daily spend, $0 income -> Net burn $50/day (5,000 minor/day)
        let mut txs = Vec::new();
        for i in 0..30 {
            let d = today.checked_sub_days(Days::new(i)).unwrap();
            txs.push(make_tx(AccountId(1), -5_000, d));
        }

        // Liquid balance after spending $1,500 is $1,500 (150,000 minor)
        // At $50/day burn, runway is exactly 150,000 / 5,000 = 30 days
        let analysis = calculate_runway(&[acc1, acc2], &txs, &conv, today, 30, None);

        assert_eq!(analysis.liquid_balance, Money::from_minor(150_000, Currency::USD));
        assert_eq!(analysis.net_daily_burn, Money::from_minor(5_000, Currency::USD));
        assert_eq!(analysis.days_until_zero, Some(30));
        assert_eq!(analysis.depletion_date, Some(today.checked_add_days(Days::new(30)).unwrap()));
        assert_eq!(analysis.status, RunwayStatus::Critical);
    }

    #[test]
    fn surplus_shows_no_depletion() {
        let rates = RateTable::new(Currency::USD);
        let conv = Converter { base: Currency::USD, rates: &rates };
        let today = NaiveDate::from_ymd_opt(2026, 11, 15).unwrap();

        let acc = make_account(1, AccountKind::Checking, 100_000);
        let mut txs = Vec::new();
        for i in 0..30 {
            let d = today.checked_sub_days(Days::new(i)).unwrap();
            txs.push(make_tx(AccountId(1), 10_000, d)); // $100 income
            txs.push(make_tx(AccountId(1), -2_000, d)); // $20 spend
        }

        let analysis = calculate_runway(&[acc], &txs, &conv, today, 30, None);
        assert_eq!(analysis.status, RunwayStatus::Surplus);
        assert_eq!(analysis.days_until_zero, None);
        assert_eq!(analysis.depletion_date, None);
        assert!(analysis.zero_income_runway_days > 0);
    }
}
