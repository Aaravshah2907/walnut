//! CSV and JSON transaction import and export utilities.

use std::str::FromStr;
use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use crate::currency::Currency;
use crate::model::*;
use crate::money::{Money, Rounding};
use crate::repo::{RepoError, RepoResult, Repository, TxFilter};

#[derive(Debug, Serialize, Deserialize)]
pub struct CsvTxRecord {
    pub date: String,
    pub title: String,
    pub amount: String,
    pub currency: String,
    pub account: String,
    pub category: Option<String>,
    pub kind: Option<String>,
    pub status: Option<String>,
    pub note: Option<String>,
    pub tags: Option<String>,
}

/// Export transactions matching the filter to JSON string.
pub fn export_json(repo: &dyn Repository, filter: &TxFilter) -> RepoResult<String> {
    let txs = repo.transactions(filter)?;
    serde_json::to_string_pretty(&txs).map_err(|e| RepoError::Storage(e.to_string()))
}

/// Import transactions from a JSON string.
pub fn import_json(repo: &mut dyn Repository, json_str: &str) -> RepoResult<usize> {
    let txs: Vec<NewTransaction> = serde_json::from_str(json_str)
        .map_err(|e| RepoError::Invalid(format!("invalid JSON transactions: {e}")))?;
    let count = txs.len();
    for tx in txs {
        repo.add_transaction(tx)?;
    }
    Ok(count)
}

/// Export transactions matching the filter to standard CSV text.
pub fn export_csv(repo: &dyn Repository, filter: &TxFilter) -> RepoResult<String> {
    let txs = repo.transactions(filter)?;
    let accounts = repo.accounts()?;
    let categories = repo.categories()?;

    let acct_name = |id: AccountId| -> String {
        accounts.iter().find(|a| a.id == id).map(|a| a.name.clone()).unwrap_or_else(|| id.0.to_string())
    };
    let cat_name = |id: Option<CategoryId>| -> String {
        id.and_then(|cid| categories.iter().find(|c| c.id == cid).map(|c| c.name.clone())).unwrap_or_default()
    };

    let mut out = String::from("date,title,amount,currency,account,category,kind,status,note,tags\n");
    for t in txs {
        let tags_str = t.tags.join(";");
        let escape = |s: &str| -> String {
            if s.contains(',') || s.contains('"') || s.contains('\n') {
                format!("\"{}\"", s.replace('"', "\"\""))
            } else {
                s.to_string()
            }
        };

        out.push_str(&format!(
            "{},{},{},{},{},{},{:?},{:?},{},{}\n",
            t.date.format("%Y-%m-%d"),
            escape(&t.title),
            t.amount.to_string().replace(['$', '€', '£', '¥'], "").trim(),
            t.amount.currency().code(),
            escape(&acct_name(t.account)),
            escape(&cat_name(t.category)),
            t.kind,
            t.status,
            escape(&t.note),
            escape(&tags_str)
        ));
    }
    Ok(out)
}

/// Simple CSV line splitter supporting quoted values.
fn parse_csv_line(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut chars = line.chars().peekable();

    while let Some(c) = chars.next() {
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    cur.push('"');
                    chars.next();
                } else {
                    in_quotes = false;
                }
            } else {
                cur.push(c);
            }
        } else if c == '"' {
            in_quotes = true;
        } else if c == ',' {
            fields.push(cur.trim().to_string());
            cur = String::new();
        } else {
            cur.push(c);
        }
    }
    fields.push(cur.trim().to_string());
    fields
}

/// Import transactions from standard CSV text (date,title,amount,currency,account,category...).
pub fn import_csv(repo: &mut dyn Repository, csv_text: &str) -> RepoResult<usize> {
    let mut lines = csv_text.lines().map(str::trim).filter(|l| !l.is_empty());
    let header_line = lines.next().ok_or_else(|| RepoError::Invalid("empty CSV".into()))?;
    let headers: Vec<String> = parse_csv_line(header_line).into_iter().map(|h| h.to_lowercase()).collect();

    let pos = |name: &str| -> Option<usize> {
        headers.iter().position(|h| h == name)
    };

    let date_idx = pos("date").ok_or_else(|| RepoError::Invalid("missing 'date' column".into()))?;
    let title_idx = pos("title").ok_or_else(|| RepoError::Invalid("missing 'title' column".into()))?;
    let amount_idx = pos("amount").ok_or_else(|| RepoError::Invalid("missing 'amount' column".into()))?;
    let curr_idx = pos("currency");
    let acct_idx = pos("account");
    let cat_idx = pos("category");
    let note_idx = pos("note");

    let accounts = repo.accounts()?;
    let categories = repo.categories()?;
    let default_acct = accounts.first().map(|a| a.id).ok_or_else(|| RepoError::Invalid("no account found in database to associate transactions".into()))?;

    let mut imported = 0;
    for line in lines {
        let cols = parse_csv_line(line);
        if cols.len() <= amount_idx || cols.len() <= date_idx || cols.len() <= title_idx {
            continue;
        }

        let date = NaiveDate::parse_from_str(&cols[date_idx], "%Y-%m-%d")
            .map_err(|e| RepoError::Invalid(format!("invalid date {}: {e}", &cols[date_idx])))?;
        let title = cols[title_idx].clone();

        let raw_amt = cols[amount_idx].replace(['$', '€', '£', '¥', ','], "");
        let cur = curr_idx.and_then(|i| cols.get(i)).and_then(|c| Currency::from_code(c).ok()).unwrap_or(Currency::USD);

        let parsed_money = Money::parse(&raw_amt, cur)
            .or_else(|_| {
                let dec = Decimal::from_str(&raw_amt).map_err(|e| RepoError::Invalid(e.to_string()))?;
                Money::from_decimal(dec, cur, Rounding::HalfEven).map_err(|e| RepoError::Invalid(e.to_string()))
            })
            .map_err(|e: RepoError| RepoError::Invalid(format!("invalid amount {raw_amt}: {e}")))?;

        let account = if let Some(idx) = acct_idx.and_then(|i| cols.get(i)) {
            accounts.iter().find(|a| a.name.eq_ignore_ascii_case(idx) || a.id.0.to_string() == *idx).map(|a| a.id).unwrap_or(default_acct)
        } else {
            default_acct
        };

        let category = cat_idx.and_then(|i| cols.get(i)).and_then(|cat_name| {
            categories.iter().find(|c| c.name.eq_ignore_ascii_case(cat_name) || c.id.0.to_string() == *cat_name).map(|c| c.id)
        });

        let note = note_idx.and_then(|i| cols.get(i)).cloned().unwrap_or_default();

        repo.add_transaction(NewTransaction {
            account,
            category,
            title,
            note,
            amount: parsed_money,
            date,
            kind: TxKind::Normal,
            status: TxStatus::Paid,
            rate_to_base: None,
            recurrence: None,
            tags: vec![],
            goal: None,
        })?;
        imported += 1;
    }
    Ok(imported)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::repo::{MemoryRepo, testing};

    #[test]
    fn csv_and_json_round_trip() {
        let mut repo = MemoryRepo::new();
        let acct = repo.add_account(testing::sample_account("Checking", Currency::USD)).unwrap();
        repo.add_transaction(testing::sample_tx(acct.id, "Coffee", -450, "2026-11-01")).unwrap();
        repo.add_transaction(testing::sample_tx(acct.id, "Groceries", -3200, "2026-11-02")).unwrap();

        // CSV export
        let csv = export_csv(&repo, &TxFilter::default()).unwrap();
        assert!(csv.contains("Coffee"));
        assert!(csv.contains("Groceries"));

        // CSV import into clean repo
        let mut target = MemoryRepo::new();
        target.add_account(testing::sample_account("Checking", Currency::USD)).unwrap();
        let count = import_csv(&mut target, &csv).unwrap();
        assert_eq!(count, 2);
        assert_eq!(target.transactions(&TxFilter::default()).unwrap().len(), 2);

        // JSON export & import
        let json = export_json(&repo, &TxFilter::default()).unwrap();
        let mut json_target = MemoryRepo::new();
        json_target.add_account(testing::sample_account("Checking", Currency::USD)).unwrap();
        let json_count = import_json(&mut json_target, &json).unwrap();
        assert_eq!(json_count, 2);
    }
}
