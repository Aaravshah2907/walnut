//! Turning raw user input (strings from a form or JSON body) into trusted values.
//! Errors carry a machine-readable `code` (for APIs and tests) and a human message (for forms).

use std::collections::BTreeMap;

use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::Serialize;

use crate::model::{Account, AccountId, Category, CategoryId, NewTransaction, TxKind, TxStatus};
use crate::money::{Money, MoneyError};

// ANCHOR: errors
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Code {
    Required,
    TooLong,
    InvalidAmount,
    TooManyDecimals,
    ZeroAmount,
    InvalidDate,
    DateOutOfRange,
    UnknownAccount,
    UnknownCategory,
    InvalidRate,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FieldError {
    pub field: &'static str,
    pub code: Code,
    pub message: String,
}

/// All problems found in one submission (a form shows every error at once).
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct ValidationErrors(pub Vec<FieldError>);

impl ValidationErrors {
    fn push(&mut self, field: &'static str, code: Code, message: impl Into<String>) {
        self.0.push(FieldError { field, code, message: message.into() });
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// First message per field, for inline display next to each input.
    pub fn by_field(&self) -> BTreeMap<&'static str, &str> {
        let mut map = BTreeMap::new();
        for e in &self.0 {
            map.entry(e.field).or_insert(e.message.as_str());
        }
        map
    }
}

impl std::fmt::Display for ValidationErrors {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let parts: Vec<String> = self.0.iter().map(|e| format!("{}: {}", e.field, e.message)).collect();
        f.write_str(&parts.join("; "))
    }
}

impl std::error::Error for ValidationErrors {}
// ANCHOR_END: errors

/// Everything the validator needs to know about the outside world.
pub struct Context<'a> {
    pub today: NaiveDate,
    pub accounts: &'a [Account],
    pub categories: &'a [Category],
}

// ANCHOR: input
/// What a form or request delivers: all text, nothing trusted yet.
#[derive(Debug, Clone, Default)]
pub struct TransactionInput {
    pub account: Option<AccountId>,
    pub category: Option<CategoryId>,
    pub title: String,
    pub amount: String,
    /// `YYYY-MM-DD`
    pub date: String,
    pub note: String,
    /// `true` for money going out
    pub expense: bool,
    /// Optional exchange rate to the base currency, as typed.
    pub rate: String,
}

pub fn validate_transaction(input: &TransactionInput, ctx: &Context) -> Result<NewTransaction, ValidationErrors> {
    let mut errors = ValidationErrors::default();

    let title = input.title.trim();
    if title.is_empty() {
        errors.push("title", Code::Required, "Title is required");
    } else if title.chars().count() > 80 {
        errors.push("title", Code::TooLong, "Title must be 80 characters or fewer");
    }

    let account = input.account.and_then(|id| ctx.accounts.iter().find(|a| a.id == id));
    if account.is_none() {
        errors.push("account", Code::UnknownAccount, "Choose an account");
    }
    if let Some(c) = input.category
        && !ctx.categories.iter().any(|x| x.id == c) {
            errors.push("category", Code::UnknownCategory, "That category does not exist");
        }

    let date = match NaiveDate::parse_from_str(input.date.trim(), "%Y-%m-%d") {
        Ok(d) if (d - ctx.today).num_days().abs() > 366 * 5 => {
            errors.push("date", Code::DateOutOfRange, "Date must be within five years of today");
            None
        }
        Ok(d) => Some(d),
        Err(_) => {
            errors.push("date", Code::InvalidDate, "Use the format YYYY-MM-DD");
            None
        }
    };

    let mut amount = None;
    if let Some(acct) = account {
        match Money::parse(&input.amount, acct.currency) {
            Ok(m) if m.minor() == 0 => errors.push("amount", Code::ZeroAmount, "Amount cannot be zero"),
            Ok(m) => amount = Some(if input.expense { m.abs().neg() } else { m.abs() }),
            Err(MoneyError::TooManyDecimals { currency, allowed }) => errors.push(
                "amount",
                Code::TooManyDecimals,
                format!("{currency} allows at most {allowed} decimal places"),
            ),
            Err(_) => errors.push("amount", Code::InvalidAmount, "Enter a number such as 12.50"),
        }
    }

    let rate = match input.rate.trim() {
        "" => None,
        text => match text.parse::<Decimal>() {
            Ok(r) if r > Decimal::ZERO => Some(r),
            _ => {
                errors.push("rate", Code::InvalidRate, "Rate must be a positive number");
                None
            }
        },
    };

    match (errors.is_empty(), account, date, amount) {
        (true, Some(account), Some(date), Some(amount)) => {
            let mut tags = Vec::new();
            for word in input.note.split_whitespace().chain(title.split_whitespace()) {
                if let Some(tag) = word.strip_prefix('#') {
                    let clean: String = tag.chars().filter(|c| c.is_alphanumeric() || *c == '-' || *c == '_').collect();
                    if !clean.is_empty() && !tags.contains(&clean) {
                        tags.push(clean);
                    }
                }
            }
            Ok(NewTransaction {
                account: account.id,
                category: input.category,
                title: title.to_string(),
                note: input.note.trim().to_string(),
                amount,
                date,
                kind: TxKind::Normal,
                status: if date > ctx.today { TxStatus::Upcoming } else { TxStatus::Paid },
                rate_to_base: rate,
                recurrence: None,
                tags,
                goal: None,
            })
        }
        _ => Err(errors),
    }
}
// ANCHOR_END: input

#[cfg(test)]
mod tests {
    use super::*;
    use crate::currency::Currency;
    use crate::model::AccountKind;

    fn ctx_accounts() -> Vec<Account> {
        vec![
            Account { id: AccountId(1), name: "Checking".into(), kind: AccountKind::Checking, currency: Currency::USD, opening_balance: Money::zero(Currency::USD), archived: false },
            Account { id: AccountId(2), name: "Yen".into(), kind: AccountKind::Cash, currency: Currency::JPY, opening_balance: Money::zero(Currency::JPY), archived: false },
        ]
    }

    fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 11, 5).unwrap()
    }

    fn good() -> TransactionInput {
        TransactionInput {
            account: Some(AccountId(1)),
            title: "  Coffee ".into(),
            amount: "4.50".into(),
            date: "2026-11-04".into(),
            expense: true,
            ..Default::default()
        }
    }

    #[test]
    fn accepts_valid_input_and_normalizes_it() {
        let accounts = ctx_accounts();
        let ctx = Context { today: today(), accounts: &accounts, categories: &[] };
        let tx = validate_transaction(&good(), &ctx).unwrap();
        assert_eq!(tx.title, "Coffee");
        assert_eq!(tx.amount.minor(), -450);
        assert_eq!(tx.status, TxStatus::Paid);
    }

    #[test]
    fn future_dates_become_upcoming() {
        let accounts = ctx_accounts();
        let ctx = Context { today: today(), accounts: &accounts, categories: &[] };
        let tx = validate_transaction(&TransactionInput { date: "2026-12-01".into(), ..good() }, &ctx).unwrap();
        assert_eq!(tx.status, TxStatus::Upcoming);
    }

    #[test]
    fn reports_every_problem_at_once() {
        let accounts = ctx_accounts();
        let ctx = Context { today: today(), accounts: &accounts, categories: &[] };
        let bad = TransactionInput { account: Some(AccountId(9)), title: " ".into(), amount: "x".into(), date: "5/11/26".into(), ..good() };
        let errs = validate_transaction(&bad, &ctx).unwrap_err();
        let codes: Vec<Code> = errs.0.iter().map(|e| e.code).collect();
        assert_eq!(codes, vec![Code::Required, Code::UnknownAccount, Code::InvalidDate]);
    }

    #[test]
    fn amount_rules_depend_on_the_account_currency() {
        let accounts = ctx_accounts();
        let ctx = Context { today: today(), accounts: &accounts, categories: &[] };
        let yen = TransactionInput { account: Some(AccountId(2)), amount: "12.5".into(), ..good() };
        assert_eq!(validate_transaction(&yen, &ctx).unwrap_err().0[0].code, Code::TooManyDecimals);
        let zero = TransactionInput { amount: "0.00".into(), ..good() };
        assert_eq!(validate_transaction(&zero, &ctx).unwrap_err().0[0].code, Code::ZeroAmount);
        let rate = TransactionInput { rate: "-1".into(), ..good() };
        assert_eq!(validate_transaction(&rate, &ctx).unwrap_err().0[0].code, Code::InvalidRate);
    }

    #[test]
    fn extracts_hashtags_into_tags() {
        let accounts = ctx_accounts();
        let ctx = Context { today: today(), accounts: &accounts, categories: &[] };
        let input = TransactionInput {
            title: "Tokyo Flight #vacation".into(),
            note: "Booked early #tax-deductible #vacation".into(),
            ..good()
        };
        let tx = validate_transaction(&input, &ctx).unwrap();
        assert_eq!(tx.tags, vec!["tax-deductible".to_string(), "vacation".to_string()]);
    }
}
