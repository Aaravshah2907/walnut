//! Converting domain values to and from the plain text/number columns every SQL backend uses.
//! One shared implementation means the SQLite, Diesel and sqlx stores can never disagree.

use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::currency::Currency;
use crate::money::Money;
use crate::repo::RepoError;

fn bad(what: &str, text: &str) -> RepoError {
    RepoError::Storage(format!("cannot read {what} from {text:?}"))
}

// ANCHOR: codec
/// A fieldless enum as its serde name: `TxKind::Subscription` <-> `"Subscription"`.
pub fn enum_to_text<T: Serialize>(value: &T) -> String {
    serde_json::to_string(value).unwrap_or_default().trim_matches('"').to_string()
}

pub fn enum_from_text<T: DeserializeOwned>(text: &str) -> Result<T, RepoError> {
    serde_json::from_str(&format!("\"{text}\"")).map_err(|_| bad("enum", text))
}

/// Anything with structure (a budget period, a recurrence, a list of tags) as JSON text.
pub fn json_to_text<T: Serialize>(value: &T) -> String {
    serde_json::to_string(value).unwrap_or_default()
}

pub fn json_from_text<T: DeserializeOwned>(text: &str) -> Result<T, RepoError> {
    serde_json::from_str(text).map_err(|_| bad("JSON", text))
}

/// Dates as ISO text (`2026-11-05`): sorts correctly as text, and SQL date functions understand it.
pub fn date_to_text(date: NaiveDate) -> String {
    date.format("%Y-%m-%d").to_string()
}

pub fn date_from_text(text: &str) -> Result<NaiveDate, RepoError> {
    NaiveDate::parse_from_str(text, "%Y-%m-%d").map_err(|_| bad("date", text))
}

/// Exchange rates as decimal text: exact, unlike a SQL `REAL`.
pub fn decimal_from_text(text: &str) -> Result<Decimal, RepoError> {
    text.parse().map_err(|_| bad("decimal", text))
}

pub fn currency_from_text(text: &str) -> Result<Currency, RepoError> {
    Currency::from_code(text).map_err(|_| bad("currency", text))
}

/// Money is stored as two columns: the integer minor units and the currency code.
pub fn money_from_parts(minor: i64, currency: &str) -> Result<Money, RepoError> {
    Ok(Money::from_minor(minor, currency_from_text(currency)?))
}
// ANCHOR_END: codec

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::TxKind;

    #[test]
    fn enums_round_trip_as_plain_text() {
        assert_eq!(enum_to_text(&TxKind::Subscription), "Subscription");
        assert_eq!(enum_from_text::<TxKind>("Lent").unwrap(), TxKind::Lent);
        assert!(enum_from_text::<TxKind>("Nonsense").is_err());
    }

    #[test]
    fn dates_and_money_round_trip() {
        let d = NaiveDate::from_ymd_opt(2026, 11, 5).unwrap();
        assert_eq!(date_from_text(&date_to_text(d)).unwrap(), d);
        assert_eq!(money_from_parts(-450, "usd").unwrap(), Money::from_minor(-450, Currency::USD));
        assert!(money_from_parts(1, "???").is_err());
    }
}
