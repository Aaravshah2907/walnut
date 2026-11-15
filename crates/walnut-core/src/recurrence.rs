//! Repeating schedules: "every 2 weeks", "monthly on the 31st", "yearly".

use chrono::{Days, Months, NaiveDate};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Unit {
    Day,
    Week,
    Month,
    Year,
}

// ANCHOR: recurrence
/// A schedule anchored at `start`: occurrence `n` happens `n * every` units after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Recurrence {
    pub every: u32,
    pub unit: Unit,
    pub start: NaiveDate,
    pub end: Option<NaiveDate>,
}

impl Recurrence {
    pub fn monthly(start: NaiveDate) -> Recurrence {
        Recurrence { every: 1, unit: Unit::Month, start, end: None }
    }

    /// Date of occurrence `n` (0 is `start`). Computed from the anchor each time instead of
    /// stepping from the previous date, so month-end clamping never drifts:
    /// Jan 31, Feb 28, Mar 31 (not Mar 28).
    pub fn nth(&self, n: u32) -> Option<NaiveDate> {
        let steps = self.every.checked_mul(n)?;
        let date = match self.unit {
            Unit::Day => self.start.checked_add_days(Days::new(u64::from(steps)))?,
            Unit::Week => self.start.checked_add_days(Days::new(u64::from(steps) * 7))?,
            Unit::Month => self.start.checked_add_months(Months::new(steps))?,
            Unit::Year => self.start.checked_add_months(Months::new(steps.checked_mul(12)?))?,
        };
        match self.end {
            Some(end) if date > end => None,
            _ => Some(date),
        }
    }

    /// All occurrences with `from <= date <= to`.
    pub fn between(&self, from: NaiveDate, to: NaiveDate) -> Vec<NaiveDate> {
        let mut out = Vec::new();
        for n in 0..10_000 {
            match self.nth(n) {
                Some(d) if d > to => break,
                Some(d) if d >= from => out.push(d),
                Some(_) => {}
                None => break,
            }
        }
        out
    }

    /// The first occurrence strictly after `date`.
    pub fn next_after(&self, date: NaiveDate) -> Option<NaiveDate> {
        (0..10_000).map_while(|n| self.nth(n)).find(|d| *d > date)
    }

    /// End the schedule after a fixed number of installments (`count >= 1`).
    pub fn with_count(mut self, count: u32) -> Self {
        if count == 0 {
            self.end = Some(self.start);
            return self;
        }
        let unbounded = Recurrence { end: None, ..self };
        self.end = unbounded.nth(count - 1);
        self
    }

    /// Total number of installments if an end date is defined.
    pub fn count(&self) -> Option<u32> {
        let end = self.end?;
        if end < self.start {
            return Some(0);
        }
        Some(self.between(self.start, end).len() as u32)
    }
}
// ANCHOR_END: recurrence

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    #[test]
    fn month_end_clamps_without_drifting() {
        let r = Recurrence::monthly(d(2026, 1, 31));
        let dates: Vec<_> = (0..4).map(|n| r.nth(n).unwrap()).collect();
        assert_eq!(dates, vec![d(2026, 1, 31), d(2026, 2, 28), d(2026, 3, 31), d(2026, 4, 30)]);
    }

    #[test]
    fn weekly_and_yearly() {
        let w = Recurrence { every: 2, unit: Unit::Week, start: d(2026, 1, 1), end: None };
        assert_eq!(w.between(d(2026, 1, 1), d(2026, 2, 1)), vec![d(2026, 1, 1), d(2026, 1, 15), d(2026, 1, 29)]);
        let y = Recurrence { every: 1, unit: Unit::Year, start: d(2024, 2, 29), end: None };
        assert_eq!(y.nth(1), Some(d(2025, 2, 28)));
        assert_eq!(y.nth(4), Some(d(2028, 2, 29)));
    }

    #[test]
    fn end_date_stops_the_schedule() {
        let r = Recurrence { end: Some(d(2026, 3, 15)), ..Recurrence::monthly(d(2026, 1, 10)) };
        assert_eq!(r.between(d(2026, 1, 1), d(2026, 12, 31)).len(), 3);
        assert_eq!(r.next_after(d(2026, 3, 10)), None);
        assert_eq!(r.next_after(d(2026, 1, 10)), Some(d(2026, 2, 10)));
    }

    #[test]
    fn fixed_installment_count_sets_proper_end_date() {
        let r = Recurrence::monthly(d(2026, 1, 1)).with_count(4);
        assert_eq!(r.end, Some(d(2026, 4, 1)));
        assert_eq!(r.count(), Some(4));
        let occs = r.between(d(2026, 1, 1), d(2026, 12, 31));
        assert_eq!(occs, vec![d(2026, 1, 1), d(2026, 2, 1), d(2026, 3, 1), d(2026, 4, 1)]);
        assert_eq!(r.nth(4), None);
    }
}
