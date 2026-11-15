//! Recurrence materializer: generates due transaction occurrences from recurring templates.

use chrono::NaiveDate;
use crate::model::*;
use crate::repo::{RepoResult, Repository, TxFilter};

/// Find all transactions with a recurrence rule, and for each occurrence due between
/// the transaction start and `until_date`, ensure an entry exists.
/// Returns the number of new occurrences materialized.
pub fn materialize_recurring(repo: &mut dyn Repository, until_date: NaiveDate) -> RepoResult<usize> {
    let all = repo.transactions(&TxFilter::default())?;
    let mut templates: Vec<Transaction> = Vec::new();

    for t in all {
        if t.recurrence.is_some() {
            templates.push(t);
        }
    }

    let mut materialized = 0;
    for t in templates {
        let rec = t.recurrence.unwrap();
        let occurrences = rec.between(rec.start, until_date);
        let skipped: Vec<NaiveDate> = t.tags.iter().filter_map(|tag| {
            tag.strip_prefix("__walnut_skip:")
                .and_then(|date| NaiveDate::parse_from_str(date, "%Y-%m-%d").ok())
        }).collect();

        // Fetch existing transactions matching title, account and amount
        let filter = TxFilter {
            account: Some(t.account),
            kind: Some(t.kind),
            ..Default::default()
        };
        let existing = repo.transactions(&filter)?;

        for occ_date in occurrences {
            if skipped.contains(&occ_date) { continue; }
            // Check if already created
            let already_exists = existing.iter().any(|e| {
                e.title == t.title && e.date == occ_date && e.amount == t.amount
            });

            if !already_exists {
                let status = if occ_date > until_date {
                    TxStatus::Upcoming
                } else {
                    TxStatus::Paid
                };

                repo.add_transaction(NewTransaction {
                    account: t.account,
                    category: t.category,
                    title: t.title.clone(),
                    note: t.note.clone(),
                    amount: t.amount,
                    date: occ_date,
                    kind: t.kind,
                    status,
                    rate_to_base: t.rate_to_base,
                    // The source row is the schedule template; generated rows are occurrences.
                    recurrence: None,
                    tags: t.tags.iter().filter(|tag| !tag.starts_with("__walnut_skip:")).cloned().collect(),
                    goal: t.goal,
                })?;
                materialized += 1;
            }
        }
    }
    Ok(materialized)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::currency::Currency;
    use crate::recurrence::{Recurrence, Unit};
    use crate::repo::{MemoryRepo, testing};

    #[test]
    fn materializes_missing_recurring_entries() {
        let mut repo = MemoryRepo::new();
        let acct = repo.add_account(testing::sample_account("Checking", Currency::USD)).unwrap();

        let start = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
        let rec = Recurrence {
            every: 1,
            unit: Unit::Month,
            start,
            end: None,
        };

        let mut tx = testing::sample_tx(acct.id, "Rent", -145_000, "2026-01-01");
        tx.recurrence = Some(rec);
        tx.kind = TxKind::Repeating;
        repo.add_transaction(tx).unwrap();

        // Materialize up to March 15, 2026 (Jan 1, Feb 1, Mar 1) -> 2 new ones
        let until = NaiveDate::from_ymd_opt(2026, 3, 15).unwrap();
        let count = materialize_recurring(&mut repo, until).unwrap();
        assert_eq!(count, 2);

        // Calling again does not duplicate
        let count2 = materialize_recurring(&mut repo, until).unwrap();
        assert_eq!(count2, 0);

        let all = repo.transactions(&TxFilter::default()).unwrap();
        assert_eq!(all.len(), 3);
    }

    #[test]
    fn skipped_dates_do_not_shift_or_materialize_the_schedule() {
        let mut repo = MemoryRepo::new();
        let acct = repo.add_account(testing::sample_account("Checking", Currency::USD)).unwrap();
        let start = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
        let skip = NaiveDate::from_ymd_opt(2026, 2, 1).unwrap();
        let until = NaiveDate::from_ymd_opt(2026, 3, 2).unwrap();
        let mut tx = testing::sample_tx(acct.id, "Rent", -145_000, "2026-01-01");
        tx.recurrence = Some(crate::recurrence::Recurrence::monthly(start));
        tx.kind = TxKind::Repeating;
        tx.tags.push(format!("__walnut_skip:{skip}"));
        repo.add_transaction(tx).unwrap();

        assert_eq!(materialize_recurring(&mut repo, until).unwrap(), 1);
        let all = repo.transactions(&TxFilter::default()).unwrap();
        assert!(!all.iter().any(|entry| entry.date == skip));
        let march = all.iter().find(|entry| entry.date == NaiveDate::from_ymd_opt(2026, 3, 1).unwrap()).unwrap();
        assert!(!march.tags.iter().any(|tag| tag.starts_with("__walnut_skip:")));
        assert!(march.recurrence.is_none(), "materialized rows are occurrences, not schedule templates");
        assert_eq!(materialize_recurring(&mut repo, until).unwrap(), 0);
    }
}
