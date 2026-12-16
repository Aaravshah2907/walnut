//! Budgets and goals: how much of a limit is used, how fast, and what you can still spend.

use chrono::{Datelike, Days, Months, NaiveDate};
use serde::{Deserialize, Serialize};

use crate::model::{Budget, BudgetScope, Category, Goal, Transaction};
use crate::money::Money;
use crate::report::{with_descendants, Converter};

// ANCHOR: period
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Period {
    Daily,
    /// Monday to Sunday.
    Weekly,
    Monthly,
    Yearly,
    Custom { start: NaiveDate, end: NaiveDate },
}

impl Period {
    /// The inclusive date range of the period that contains `today`.
    pub fn window(self, today: NaiveDate) -> (NaiveDate, NaiveDate) {
        self.window_with_fiscal_year(today, 1)
    }

    /// The inclusive date range with optional custom fiscal year start month (1..=12).
    pub fn window_with_fiscal_year(self, today: NaiveDate, fiscal_start_month: u8) -> (NaiveDate, NaiveDate) {
        match self {
            Period::Daily => (today, today),
            Period::Weekly => {
                let start = today - Days::new(u64::from(today.weekday().num_days_from_monday()));
                (start, start + Days::new(6))
            }
            Period::Monthly => {
                let start = today.with_day(1).unwrap();
                (start, start + Months::new(1) - Days::new(1))
            }
            Period::Yearly => {
                let start_month = if (2..=12).contains(&fiscal_start_month) { fiscal_start_month as u32 } else { 1 };
                let year = if today.month() >= start_month { today.year() } else { today.year() - 1 };
                let start = NaiveDate::from_ymd_opt(year, start_month, 1).unwrap();
                let end = start + Months::new(12) - Days::new(1);
                (start, end)
            }
            Period::Custom { start, end } => (start, end),
        }
    }
}
// ANCHOR_END: period

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BudgetStatus {
    OnTrack,
    Warning,
    Over,
}

// ANCHOR: progress
#[derive(Debug, Clone, PartialEq)]
pub struct BudgetProgress {
    pub window: (NaiveDate, NaiveDate),
    pub limit: Money,
    pub spent: Money,
    /// May be negative when over budget.
    pub remaining: Money,
    /// spent / limit (can exceed 1.0)
    pub fraction: f64,
    /// share of the period already elapsed (0.0 to 1.0)
    pub elapsed: f64,
    pub days_left: i64,
    /// What you can spend per remaining day and stay within the limit.
    pub daily_allowance: Money,
    /// Spending at the end of the period if the current pace continues.
    pub projected: Money,
    pub status: BudgetStatus,
}

impl Budget {
    /// The transactions that count toward this budget inside `window`.
    pub fn counted<'a>(
        &self,
        txs: &'a [Transaction],
        categories: &[Category],
        window: (NaiveDate, NaiveDate),
    ) -> Vec<&'a Transaction> {
        let allowed = match &self.scope {
            BudgetScope::Categories(ids) => Some(with_descendants(categories, ids)),
            _ => None,
        };
        txs.iter()
            .filter(|t| {
                let flow_ok = if self.income { t.counts_as_income() } else { t.counts_as_spending() };
                flow_ok
                    && t.date >= window.0
                    && t.date <= window.1
                    && match &self.scope {
                        BudgetScope::AllSpending => true,
                        BudgetScope::Categories(_) => {
                            t.category.is_some_and(|c| allowed.as_ref().is_some_and(|a| a.contains(&c)))
                        }
                        BudgetScope::Added(ids) => ids.contains(&t.id),
                    }
            })
            .collect()
    }

    pub fn progress(
        &self,
        txs: &[Transaction],
        categories: &[Category],
        conv: &Converter,
        today: NaiveDate,
    ) -> BudgetProgress {
        self.progress_with_fiscal_year(txs, categories, conv, today, 1)
    }

    pub fn progress_with_fiscal_year(
        &self,
        txs: &[Transaction],
        categories: &[Category],
        conv: &Converter,
        today: NaiveDate,
        fiscal_start_month: u8,
    ) -> BudgetProgress {
        let window = self.period.window_with_fiscal_year(today, fiscal_start_month);
        let limit = conv.convert(self.limit).unwrap_or(self.limit);
        let spent_minor: i64 = self
            .counted(txs, categories, window)
            .iter()
            .map(|t| {
                let minor = conv.to_base(t).map_or(0, |m| m.minor());
                if self.income { minor } else { -minor }
            })
            .sum();

        let total_days = (window.1 - window.0).num_days() + 1;
        let elapsed_days = ((today - window.0).num_days() + 1).clamp(0, total_days);
        let days_left = if today > window.1 {
            0
        } else if today < window.0 {
            total_days
        } else {
            (window.1 - today).num_days() + 1
        };

        let remaining_minor = limit.minor() - spent_minor;
        let fraction = if limit.minor() == 0 { 0.0 } else { spent_minor as f64 / limit.minor() as f64 };
        let projected_minor = if elapsed_days > 0 {
            (i128::from(spent_minor) * i128::from(total_days) / i128::from(elapsed_days)) as i64
        } else {
            spent_minor
        };
        let allowance = if remaining_minor > 0 && days_left > 0 { remaining_minor / days_left } else { 0 };
        let status = if spent_minor > limit.minor() {
            BudgetStatus::Over
        } else if fraction >= 0.85 || projected_minor > limit.minor() {
            BudgetStatus::Warning
        } else {
            BudgetStatus::OnTrack
        };
        BudgetProgress {
            window,
            limit,
            spent: Money::from_minor(spent_minor, limit.currency()),
            remaining: Money::from_minor(remaining_minor, limit.currency()),
            fraction,
            elapsed: elapsed_days as f64 / total_days as f64,
            days_left,
            daily_allowance: Money::from_minor(allowance, limit.currency()),
            projected: Money::from_minor(projected_minor, limit.currency()),
            status,
        }
    }
}
// ANCHOR_END: progress

#[derive(Debug, Clone, PartialEq)]
pub struct GoalProgress {
    pub saved: Money,
    pub target: Money,
    pub remaining: Money,
    pub fraction: f64,
    /// How much to put aside per month to reach the target by the deadline.
    pub monthly_needed: Option<Money>,
}

impl Goal {
    /// Transactions linked to the goal count toward it according to `income` (inflows vs outflows).
    pub fn progress(&self, txs: &[Transaction], conv: &Converter, today: NaiveDate) -> GoalProgress {
        let target = conv.convert(self.target).unwrap_or(self.target);
        let saved_minor: i64 = txs
            .iter()
            .filter(|t| t.goal == Some(self.id) && t.status == crate::model::TxStatus::Paid)
            .map(|t| {
                conv.to_base(t).map_or(0, |m| if self.income { m.minor() } else { -m.minor() })
            })
            .sum::<i64>()
            .max(0);
        let remaining = (target.minor() - saved_minor).max(0);
        let fraction = if target.minor() == 0 { 1.0 } else { saved_minor as f64 / target.minor() as f64 };
        let monthly_needed = self.deadline.filter(|d| *d > today).map(|d| {
            let months = ((d.year() - today.year()) * 12 + d.month() as i32 - today.month() as i32).max(1);
            Money::from_minor((remaining + i64::from(months) - 1) / i64::from(months), target.currency())
        });
        GoalProgress {
            saved: Money::from_minor(saved_minor, target.currency()),
            target,
            remaining: Money::from_minor(remaining, target.currency()),
            fraction,
            monthly_needed,
        }
    }
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;

    use super::*;
    use crate::currency::Currency;
    use crate::model::{AccountId, NewTransaction, TransactionId, TxKind, TxStatus};
    use crate::rates::RateTable;
    use crate::model::{BudgetId, NewBudget};

    fn date(d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 11, d).unwrap()
    }

    fn spend(id: i64, day: u32, minor: i64) -> Transaction {
        NewTransaction {
            account: AccountId(1), category: None, title: "x".into(), note: String::new(),
            amount: Money::from_minor(-minor, Currency::USD), date: date(day), kind: TxKind::Normal,
            status: TxStatus::Paid, rate_to_base: None, recurrence: None, tags: vec![], goal: None,
        }
        .with_id(TransactionId(id))
    }

    fn monthly(limit: i64) -> Budget {
        NewBudget {
            name: "Test".into(), limit: Money::from_minor(limit, Currency::USD),
            period: Period::Monthly, scope: BudgetScope::AllSpending, income: false, archived: false,
        }
        .with_id(BudgetId(1))
    }

    #[test]
    fn windows_cover_the_right_days() {
        let today = date(5); // Thursday 2026-11-05
        assert_eq!(Period::Monthly.window(today), (date(1), date(30)));
        assert_eq!(Period::Weekly.window(today), (date(2), date(8)));
        assert_eq!(Period::Daily.window(today), (today, today));
    }

    #[test]
    fn progress_tracks_pace_and_allowance() {
        let rates = RateTable::new(Currency::USD);
        let conv = Converter { base: Currency::USD, rates: &rates };
        let txs = [spend(1, 2, 3_000), spend(2, 8, 3_000)];
        let p = monthly(10_000).progress(&txs, &[], &conv, date(10)); // day 10 of 30
        assert_eq!(p.spent.minor(), 6_000);
        assert_eq!(p.remaining.minor(), 4_000);
        assert_eq!(p.days_left, 21);
        assert_eq!(p.daily_allowance.minor(), 190); // 4000 / 21
        assert_eq!(p.projected.minor(), 18_000); // pace: 60.00 in 10 days -> 180.00 in 30
        assert_eq!(p.status, BudgetStatus::Warning);
    }

    #[test]
    fn over_budget_is_flagged() {
        let rates = RateTable::new(Currency::USD);
        let conv = Converter { base: Currency::USD, rates: &rates };
        let p = monthly(1_000).progress(&[spend(1, 3, 1_500)], &[], &conv, date(4));
        assert_eq!(p.status, BudgetStatus::Over);
        assert_eq!(p.remaining.minor(), -500);
        assert_eq!(p.daily_allowance.minor(), 0);
    }

    #[test]
    fn income_budget_and_goal_track_matching_flow_only() {
        use crate::model::{GoalId, GoalKind, NewGoal};

        let rates = RateTable::new(Currency::USD);
        let conv = Converter { base: Currency::USD, rates: &rates };
        let income_tx = NewTransaction {
            account: AccountId(1), category: None, title: "Salary".into(), note: String::new(),
            amount: Money::from_minor(40_000, Currency::USD), date: date(5), kind: TxKind::Normal,
            status: TxStatus::Paid, rate_to_base: None, recurrence: None, tags: vec![], goal: Some(GoalId(1)),
        }
        .with_id(TransactionId(10));
        let mut expense_tx = spend(11, 6, 10_000);
        expense_tx.goal = Some(GoalId(2));

        let income_budget = NewBudget {
            name: "Salary Target".into(),
            limit: Money::from_minor(50_000, Currency::USD),
            period: Period::Monthly,
            scope: BudgetScope::AllSpending,
            income: true,
            archived: false,
        }
        .with_id(BudgetId(2));
        let bp = income_budget.progress(&[income_tx.clone(), expense_tx.clone()], &[], &conv, date(10));
        assert_eq!(bp.spent.minor(), 40_000, "income budget should count only positive income");
        assert_eq!(bp.remaining.minor(), 10_000);

        let income_goal = NewGoal {
            name: "Save".into(),
            kind: GoalKind::Saving,
            target: Money::from_minor(100_000, Currency::USD),
            deadline: None,
            income: true,
            archived: false,
        }
        .with_id(GoalId(1));
        assert_eq!(income_goal.progress(&[income_tx.clone(), expense_tx.clone()], &conv, date(10)).saved.minor(), 40_000);

        let expense_goal = NewGoal {
            name: "Payoff".into(),
            kind: GoalKind::Loan,
            target: Money::from_minor(50_000, Currency::USD),
            deadline: None,
            income: false,
            archived: false,
        }
        .with_id(GoalId(2));
        assert_eq!(expense_goal.progress(&[income_tx, expense_tx], &conv, date(10)).saved.minor(), 10_000);
    }
}
