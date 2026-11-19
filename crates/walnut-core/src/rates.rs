//! Exchange rates: a table of "units of currency X per 1 unit of the base currency",
//! a provider trait, and the JSON shape of the open ExchangeRate-API endpoint.

use std::collections::BTreeMap;
use std::str::FromStr;

use chrono::{DateTime, Duration, Utc};
use rust_decimal::Decimal;
use serde::Deserialize;

use crate::currency::Currency;
use crate::money::{Money, MoneyError, Rounding};

/// The open endpoint requires a visible credit wherever its rates are shown.
pub const ATTRIBUTION_TEXT: &str = "Rates By Exchange Rate API";
pub const ATTRIBUTION_URL: &str = "https://www.exchangerate-api.com";

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RateError {
    #[error("no exchange rate between {from} and {to}")]
    NoRate { from: Currency, to: Currency },
    #[error("the rate service reported an error: {0}")]
    Api(String),
    #[error("could not understand the rate service response: {0}")]
    Malformed(String),
    #[error("rate limited by the service; try again in about 20 minutes")]
    RateLimited,
    #[error("network problem: {0}")]
    Http(String),
    #[error(transparent)]
    Money(#[from] MoneyError),
}

// ANCHOR: table
/// Rates relative to a base currency: `rates[EUR] = 0.92` means 1 base unit = 0.92 EUR.
#[derive(Debug, Clone, PartialEq)]
pub struct RateTable {
    base: Currency,
    rates: BTreeMap<Currency, Decimal>,
    fetched_at: Option<DateTime<Utc>>,
    next_update: Option<DateTime<Utc>>,
}

impl RateTable {
    pub fn new(base: Currency) -> RateTable {
        let mut rates = BTreeMap::new();
        rates.insert(base, Decimal::ONE);
        RateTable {
            base,
            rates,
            fetched_at: None,
            next_update: None,
        }
    }

    /// Builder-style insert, handy in tests and demos.
    pub fn with_rate(mut self, currency: Currency, per_base: Decimal) -> RateTable {
        self.rates.insert(currency, per_base);
        self
    }

    pub fn base(&self) -> Currency {
        self.base
    }

    pub fn fetched_at(&self) -> Option<DateTime<Utc>> {
        self.fetched_at
    }

    /// All (currency, units per base) pairs, for saving the table.
    pub fn entries(&self) -> impl Iterator<Item = (Currency, Decimal)> + '_ {
        self.rates.iter().map(|(c, r)| (*c, *r))
    }

    /// Rebuild a table from saved parts.
    pub fn from_parts(
        base: Currency,
        entries: impl IntoIterator<Item = (Currency, Decimal)>,
        fetched_at: Option<DateTime<Utc>>,
        next_update: Option<DateTime<Utc>>,
    ) -> RateTable {
        let mut table = RateTable::new(base);
        table.rates.extend(entries);
        table.fetched_at = fetched_at;
        table.next_update = next_update;
        table
    }

    pub fn next_update(&self) -> Option<DateTime<Utc>> {
        self.next_update
    }

    pub fn currencies(&self) -> impl Iterator<Item = Currency> + '_ {
        self.rates.keys().copied()
    }

    /// Units of `to` per one unit of `from`, going through the base currency.
    pub fn rate(&self, from: Currency, to: Currency) -> Option<Decimal> {
        if from == to {
            return Some(Decimal::ONE);
        }
        let from_rate = *self.rates.get(&from)?;
        let to_rate = *self.rates.get(&to)?;
        if from_rate.is_zero() {
            return None;
        }
        Some(to_rate / from_rate)
    }

    pub fn convert(&self, money: Money, to: Currency, mode: Rounding) -> Result<Money, RateError> {
        let rate = self.rate(money.currency(), to).ok_or(RateError::NoRate {
            from: money.currency(),
            to,
        })?;
        Ok(money.convert(to, rate, mode)?)
    }

    /// The service updates once a day; treat the table as stale after the advertised
    /// next-update time, or after 24 hours if the service did not say.
    pub fn is_stale(&self, now: DateTime<Utc>) -> bool {
        match (self.next_update, self.fetched_at) {
            (Some(next), _) => now >= next,
            (None, Some(at)) => now - at >= Duration::hours(24),
            (None, None) => true,
        }
    }
}
// ANCHOR_END: table

// ANCHOR: response
/// The JSON returned by `GET https://open.er-api.com/v6/latest/USD`. Every field we do not
/// list is ignored by serde. Success and failure share one shape, so most fields are optional.
#[derive(Debug, Deserialize)]
pub struct ApiResponse {
    pub result: String,
    pub base_code: Option<String>,
    pub rates: Option<BTreeMap<String, f64>>,
    pub time_last_update_unix: Option<i64>,
    pub time_next_update_unix: Option<i64>,
    #[serde(rename = "error-type")]
    pub error_type: Option<String>,
}

/// `0.919_f64` is really 0.91900000000000003908...; its shortest printed form is "0.919".
/// Going through that string gives the decimal a human meant.
fn decimal_from_f64(x: f64) -> Option<Decimal> {
    Decimal::from_str(&x.to_string()).ok()
}

impl RateTable {
    pub fn from_response(resp: ApiResponse) -> Result<RateTable, RateError> {
        if resp.result != "success" {
            return Err(RateError::Api(
                resp.error_type.unwrap_or_else(|| resp.result.clone()),
            ));
        }
        let base_code = resp
            .base_code
            .ok_or_else(|| RateError::Malformed("missing base_code".into()))?;
        let base =
            Currency::from_code(&base_code).map_err(|e| RateError::Malformed(e.to_string()))?;
        let raw = resp
            .rates
            .ok_or_else(|| RateError::Malformed("missing rates".into()))?;

        let mut table = RateTable::new(base);
        for (code, value) in raw {
            // The service lists ~160 currencies; we keep only the ones Walnut supports.
            if let (Ok(currency), Some(rate)) =
                (Currency::from_code(&code), decimal_from_f64(value))
            {
                table.rates.insert(currency, rate);
            }
        }
        let to_utc = |secs: i64| DateTime::<Utc>::from_timestamp(secs, 0);
        table.fetched_at = resp.time_last_update_unix.and_then(to_utc);
        table.next_update = resp.time_next_update_unix.and_then(to_utc);
        Ok(table)
    }

    pub fn from_json(json: &str) -> Result<RateTable, RateError> {
        let resp: ApiResponse =
            serde_json::from_str(json).map_err(|e| RateError::Malformed(e.to_string()))?;
        RateTable::from_response(resp)
    }
}
// ANCHOR_END: response

// ANCHOR: provider
/// Anything that can produce a rate table. Tests and offline mode use `StaticRates`;
/// the real network implementation is `ExchangeRateApi` (behind the `http` feature).
pub trait RateProvider {
    fn latest(&self, base: Currency) -> Result<RateTable, RateError>;
}

/// A provider that always returns the same table (offline mode, tests, demos).
pub struct StaticRates(pub RateTable);

impl RateProvider for StaticRates {
    fn latest(&self, _base: Currency) -> Result<RateTable, RateError> {
        Ok(self.0.clone())
    }
}

#[cfg(feature = "http")]
pub use http::ExchangeRateApi;

#[cfg(feature = "http")]
mod http {
    use super::*;

    /// Blocking client for the open (no API key) ExchangeRate-API endpoint.
    pub struct ExchangeRateApi {
        base_url: String,
        agent: ureq::Agent,
    }

    impl ExchangeRateApi {
        pub fn new() -> Self {
            Self::with_base_url("https://open.er-api.com/v6/latest")
        }

        /// Point the client somewhere else (a local test server, a mirror).
        pub fn with_base_url(url: &str) -> Self {
            ExchangeRateApi {
                base_url: url.trim_end_matches('/').to_string(),
                agent: ureq::Agent::new_with_defaults(),
            }
        }
    }

    impl Default for ExchangeRateApi {
        fn default() -> Self {
            Self::new()
        }
    }

    pub(super) fn parse_http_response(status: u16, body: &str) -> Result<RateTable, RateError> {
        if status == 429 {
            return Err(RateError::RateLimited);
        }
        if !(200..300).contains(&status) {
            return Err(RateError::Http(format!("HTTP status {status}")));
        }
        RateTable::from_json(body)
    }

    impl RateProvider for ExchangeRateApi {
        fn latest(&self, base: Currency) -> Result<RateTable, RateError> {
            let url = format!("{}/{}", self.base_url, base.code());
            let response = match self.agent.get(&url).call() {
                Ok(r) => r,
                Err(ureq::Error::StatusCode(429)) => return Err(RateError::RateLimited),
                Err(e) => return Err(RateError::Http(e.to_string())),
            };
            let status = response.status().as_u16();
            let body = response
                .into_body()
                .read_to_string()
                .map_err(|e| RateError::Malformed(e.to_string()))?;
            parse_http_response(status, &body)
        }
    }
}
// ANCHOR_END: provider

#[cfg(test)]
mod tests {
    use rust_decimal_macros::dec;

    use super::*;

    const SAMPLE: &str = r#"{
        "result": "success",
        "provider": "https://www.exchangerate-api.com",
        "time_last_update_unix": 1585872397,
        "time_next_update_unix": 1585959987,
        "base_code": "USD",
        "rates": { "USD": 1, "EUR": 0.919, "JPY": 149.5, "ZZZ": 3.0, "GBP": 0.806 }
    }"#;

    #[test]
    fn parses_the_documented_shape() {
        let t = RateTable::from_json(SAMPLE).unwrap();
        assert_eq!(t.base(), Currency::USD);
        assert_eq!(t.rate(Currency::USD, Currency::EUR), Some(dec!(0.919)));
        assert_eq!(t.currencies().count(), 4); // ZZZ is not a supported currency
        assert_eq!(t.fetched_at().unwrap().timestamp(), 1_585_872_397);
    }

    #[test]
    fn cross_rates_go_through_the_base() {
        let t = RateTable::from_json(SAMPLE).unwrap();
        let eur_to_jpy = t.rate(Currency::EUR, Currency::JPY).unwrap();
        assert_eq!(eur_to_jpy.round_dp(2), dec!(162.68));
        assert_eq!(t.rate(Currency::EUR, Currency::EUR), Some(Decimal::ONE));
        assert_eq!(t.rate(Currency::EUR, Currency::INR), None);
    }

    #[test]
    fn converts_money() {
        let t = RateTable::from_json(SAMPLE).unwrap();
        let usd = Money::from_minor(10_000, Currency::USD);
        let yen = t.convert(usd, Currency::JPY, Rounding::HalfUp).unwrap();
        assert_eq!(yen.minor(), 14_950);
        assert!(matches!(
            t.convert(usd, Currency::INR, Rounding::HalfUp),
            Err(RateError::NoRate { .. })
        ));
    }

    #[test]
    fn api_errors_are_reported() {
        let err = RateTable::from_json(r#"{"result":"error","error-type":"unsupported-code"}"#)
            .unwrap_err();
        assert_eq!(err, RateError::Api("unsupported-code".into()));
        assert!(matches!(
            RateTable::from_json("not json"),
            Err(RateError::Malformed(_))
        ));
    }

    #[test]
    fn staleness_follows_the_next_update_time() {
        let t = RateTable::from_json(SAMPLE).unwrap();
        let before = DateTime::<Utc>::from_timestamp(1_585_900_000, 0).unwrap();
        let after = DateTime::<Utc>::from_timestamp(1_585_960_000, 0).unwrap();
        assert!(!t.is_stale(before));
        assert!(t.is_stale(after));
        assert!(RateTable::new(Currency::USD).is_stale(after));
    }

    #[cfg(feature = "http")]
    #[test]
    fn http_response_parser_handles_success_and_bad_payloads() {
        let table = http::parse_http_response(200, SAMPLE).unwrap();
        assert_eq!(table.base(), Currency::USD);
        assert_eq!(table.rate(Currency::USD, Currency::EUR), Some(dec!(0.919)));
        assert_eq!(table.rate(Currency::USD, Currency::INR), None);
        assert!(matches!(
            http::parse_http_response(200, "not json"),
            Err(RateError::Malformed(_))
        ));
    }

    #[cfg(feature = "http")]
    #[test]
    fn http_provider_maps_rate_limit_responses() {
        assert_eq!(
            http::parse_http_response(429, ""),
            Err(RateError::RateLimited)
        );
        assert_eq!(
            http::parse_http_response(503, ""),
            Err(RateError::Http("HTTP status 503".into()))
        );
    }
}
