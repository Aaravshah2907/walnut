//! Statistical outlier detection and subscription / recurring cost auditing.
//!
//! Identifies anomalous spending spikes using Z-score thresholds per category,
//! scans repeating subscriptions for silent price creep, and calculates annualized
//! cost burdens.

use std::collections::HashMap;
use chrono::NaiveDate;

use crate::model::{Category, CategoryId, Transaction, TxKind, TxStatus};
use crate::money::Money;
use crate::recurrence::Recurrence;
use crate::report::Converter;

/// A transaction flagged as an expenditure anomaly.
#[derive(Debug, Clone, PartialEq)]
pub struct SpendingAnomaly {
    pub tx_id: crate::model::TransactionId,
    pub title: String,
    pub date: NaiveDate,
    pub amount: Money,
    pub category_name: String,
    /// Historical category average spend.
    pub category_mean: Money,
    /// How many standard deviations this purchase exceeded the category average.
    pub z_score: f64,
}

/// An audited repeating subscription with cost metrics and price creep warnings.
#[derive(Debug, Clone, PartialEq)]
pub struct AuditedSubscription {
    pub title: String,
    pub category_name: String,
    /// Latest billing amount.
    pub latest_amount: Money,
    /// Schedule recurrence.
    pub recurrence: Recurrence,
    /// Projected annualized cost.
    pub annualized_cost: Money,
    /// If price creep was detected, the prior amount it used to cost.
    pub prior_amount: Option<Money>,
    /// Percentage increase if price jumped.
    pub price_increase_pct: Option<f64>,
}

/// Audit repeating expenses to detect active subscriptions, annualized burdens, and price creep.
pub fn audit_subscriptions(
    txs: &[Transaction],
    categories: &[Category],
    converter: &Converter<'_>,
) -> Vec<AuditedSubscription> {
    let mut subscriptions = Vec::new();
    let cat_map: HashMap<CategoryId, &str> = categories.iter().map(|c| (c.id, c.name.as_str())).collect();

    // Group repeating / subscription transactions by normalized title
    let mut by_merchant: HashMap<String, Vec<&Transaction>> = HashMap::new();
    for tx in txs {
        if tx.recurrence.is_some() || matches!(tx.kind, TxKind::Subscription | TxKind::Repeating) {
            let key = tx.title.trim().to_lowercase();
            by_merchant.entry(key).or_default().push(tx);
        }
    }

    for (_, mut group) in by_merchant {
        // Sort newest first
        group.sort_by_key(|t| std::cmp::Reverse(t.date));
        let latest = group[0];
        let Some(rec) = latest.recurrence else { continue };

        let latest_minor = converter.to_base(latest).map(|m| m.minor().abs()).unwrap_or(0);
        let annualized_minor = match rec.unit {
            crate::recurrence::Unit::Day => latest_minor * 365 / rec.every.max(1) as i64,
            crate::recurrence::Unit::Week => latest_minor * 52 / rec.every.max(1) as i64,
            crate::recurrence::Unit::Month => latest_minor * 12 / rec.every.max(1) as i64,
            crate::recurrence::Unit::Year => latest_minor / rec.every.max(1) as i64,
        };

        // Check for price creep against older transactions
        let mut prior_amount = None;
        let mut price_increase_pct = None;
        for older in group.iter().skip(1) {
            let older_minor = converter.to_base(older).map(|m| m.minor().abs()).unwrap_or(0);
            if older_minor > 0 && latest_minor > older_minor {
                let diff = (latest_minor - older_minor) as f64;
                let pct = (diff / older_minor as f64) * 100.0;
                prior_amount = Some(Money::from_minor(older_minor, converter.base));
                price_increase_pct = Some(pct);
                break;
            }
        }

        let cat_name = latest
            .category
            .and_then(|c| cat_map.get(&c).copied())
            .unwrap_or("Uncategorized");

        subscriptions.push(AuditedSubscription {
            title: latest.title.clone(),
            category_name: cat_name.to_string(),
            latest_amount: Money::from_minor(latest_minor, converter.base),
            recurrence: rec,
            annualized_cost: Money::from_minor(annualized_minor, converter.base),
            prior_amount,
            price_increase_pct,
        });
    }

    // Sort by largest annualized burden first
    subscriptions.sort_by_key(|s| std::cmp::Reverse(s.annualized_cost.minor()));
    subscriptions
}

/// Detect spending anomalies where transaction spend exceeds category mean by `threshold_z` standard deviations (default 2.5).
pub fn detect_anomalies(
    txs: &[Transaction],
    categories: &[Category],
    converter: &Converter<'_>,
    threshold_z: f64,
) -> Vec<SpendingAnomaly> {
    let cat_map: HashMap<CategoryId, &str> = categories.iter().map(|c| (c.id, c.name.as_str())).collect();
    let mut by_cat: HashMap<Option<CategoryId>, Vec<(i64, &Transaction)>> = HashMap::new();

    for tx in txs {
        if tx.status != TxStatus::Paid || !tx.amount.is_negative() {
            continue;
        }
        if matches!(tx.kind, TxKind::Transfer | TxKind::Borrowed | TxKind::Lent) {
            continue;
        }
        let minor = converter.to_base(tx).map(|m| m.minor().abs()).unwrap_or(0);
        if minor > 0 {
            by_cat.entry(tx.category).or_default().push((minor, tx));
        }
    }

    let mut anomalies = Vec::new();

    for (cat_id, items) in by_cat {
        // Need at least 4 transactions in a category for standard deviation to be statistically meaningful
        if items.len() < 4 {
            continue;
        }

        let n = items.len() as f64;
        let sum: f64 = items.iter().map(|(val, _)| *val as f64).sum();
        let mean = sum / n;

        let variance: f64 = items.iter().map(|(val, _)| {
            let diff = *val as f64 - mean;
            diff * diff
        }).sum::<f64>() / n;

        let std_dev = variance.sqrt();
        if std_dev <= 1.0 {
            continue;
        }

        let cat_name = cat_id.and_then(|c| cat_map.get(&c).copied()).unwrap_or("Uncategorized");

        for (val, tx) in items {
            let z = (val as f64 - mean) / std_dev;
            if z >= threshold_z {
                anomalies.push(SpendingAnomaly {
                    tx_id: tx.id,
                    title: tx.title.clone(),
                    date: tx.date,
                    amount: Money::from_minor(val, converter.base),
                    category_name: cat_name.to_string(),
                    category_mean: Money::from_minor(mean.round() as i64, converter.base),
                    z_score: (z * 100.0).round() / 100.0,
                });
            }
        }
    }

    // Sort newest first
    anomalies.sort_by_key(|a| std::cmp::Reverse(a.date));
    anomalies
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::currency::Currency;
    use crate::model::*;
    use crate::rates::RateTable;
    use crate::recurrence::{Recurrence, Unit};

    fn make_tx(title: &str, minor: i64, date: &str, cat: Option<CategoryId>) -> Transaction {
        Transaction {
            id: TransactionId(1),
            account: AccountId(1),
            category: cat,
            title: title.into(),
            note: String::new(),
            amount: Money::from_minor(minor, Currency::USD),
            date: NaiveDate::parse_from_str(date, "%Y-%m-%d").unwrap(),
            kind: TxKind::Normal,
            status: TxStatus::Paid,
            rate_to_base: None,
            recurrence: None,
            tags: vec![],
            goal: None,
        }
    }

    #[test]
    fn detects_spending_spikes_by_z_score() {
        let rates = RateTable::new(Currency::USD);
        let conv = Converter { base: Currency::USD, rates: &rates };
        let cat_id = CategoryId(1);
        let category = Category {
            id: cat_id,
            name: "Dining".into(),
            parent: None,
            flow: Flow::Expense,
            icon: Icon::new("🍜", '•', '•'),
            color: Rgb(10, 10, 10),
            archived: false,
        };

        // 9 transactions of ~$15-$25 ($20 avg)
        let mut txs = Vec::new();
        for i in 1..=9 {
            txs.push(make_tx("Lunch", -2_000, &format!("2026-11-0{i}"), Some(cat_id)));
        }
        // 1 extreme anomalous spike of $300
        txs.push(make_tx("Fancy Steakhouse", -30_000, "2026-11-10", Some(cat_id)));

        let spikes = detect_anomalies(&txs, &[category], &conv, 2.5);
        assert_eq!(spikes.len(), 1);
        assert_eq!(spikes[0].title, "Fancy Steakhouse");
        assert!(spikes[0].z_score >= 2.5);
    }

    #[test]
    fn audits_subscription_price_creep() {
        let rates = RateTable::new(Currency::USD);
        let conv = Converter { base: Currency::USD, rates: &rates };
        let rec = Recurrence { every: 1, unit: Unit::Month, start: NaiveDate::from_ymd_opt(2026, 1, 1).unwrap(), end: None };

        let mut tx1 = make_tx("Netflix", -1_499, "2026-10-01", None);
        tx1.kind = TxKind::Subscription;
        tx1.recurrence = Some(rec);

        let mut tx2 = make_tx("Netflix", -1_999, "2026-11-01", None);
        tx2.kind = TxKind::Subscription;
        tx2.recurrence = Some(rec);

        let subs = audit_subscriptions(&[tx1, tx2], &[], &conv);
        assert_eq!(subs.len(), 1);
        assert_eq!(subs[0].title, "Netflix");
        assert_eq!(subs[0].latest_amount, Money::from_minor(1_999, Currency::USD));
        assert_eq!(subs[0].annualized_cost, Money::from_minor(1_999 * 12, Currency::USD));
        assert!(subs[0].prior_amount.is_some());
        assert!(subs[0].price_increase_pct.unwrap() > 30.0);
    }
}
