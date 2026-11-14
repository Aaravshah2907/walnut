//! ISO 4217 currencies. A `Currency` is a tiny `Copy` value: an index into a static table.

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

// ANCHOR: info
/// Static facts about a currency. `minor_units` is the number of decimal places
/// (USD 2, JPY 0, KWD 3): the exponent that turns a major amount into the smallest unit.
#[derive(Debug, PartialEq, Eq)]
pub struct CurrencyInfo {
    pub code: &'static str,
    pub name: &'static str,
    pub symbol: &'static str,
    pub minor_units: u32,
}

static TABLE: &[CurrencyInfo] = &[
    CurrencyInfo { code: "USD", name: "US Dollar", symbol: "$", minor_units: 2 },
    CurrencyInfo { code: "EUR", name: "Euro", symbol: "€", minor_units: 2 },
    CurrencyInfo { code: "GBP", name: "Pound Sterling", symbol: "£", minor_units: 2 },
    CurrencyInfo { code: "INR", name: "Indian Rupee", symbol: "₹", minor_units: 2 },
    CurrencyInfo { code: "JPY", name: "Japanese Yen", symbol: "¥", minor_units: 0 },
    CurrencyInfo { code: "KWD", name: "Kuwaiti Dinar", symbol: "KD", minor_units: 3 },
    CurrencyInfo { code: "CAD", name: "Canadian Dollar", symbol: "C$", minor_units: 2 },
    CurrencyInfo { code: "AUD", name: "Australian Dollar", symbol: "A$", minor_units: 2 },
    CurrencyInfo { code: "CHF", name: "Swiss Franc", symbol: "CHF", minor_units: 2 },
    CurrencyInfo { code: "CNY", name: "Chinese Yuan", symbol: "CN¥", minor_units: 2 },
    CurrencyInfo { code: "SGD", name: "Singapore Dollar", symbol: "S$", minor_units: 2 },
    CurrencyInfo { code: "AED", name: "UAE Dirham", symbol: "AED", minor_units: 2 },
    CurrencyInfo { code: "KRW", name: "South Korean Won", symbol: "₩", minor_units: 0 },
    CurrencyInfo { code: "BRL", name: "Brazilian Real", symbol: "R$", minor_units: 2 },
    CurrencyInfo { code: "MXN", name: "Mexican Peso", symbol: "Mex$", minor_units: 2 },
    CurrencyInfo { code: "SEK", name: "Swedish Krona", symbol: "kr", minor_units: 2 },
];
// ANCHOR_END: info

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("unknown currency code {0:?}")]
pub struct UnknownCurrency(pub String);

// ANCHOR: currency
/// A currency, stored as an index into the static table: 1 byte, `Copy`, `Hash`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Currency(u8);

impl Currency {
    pub const USD: Currency = Currency(0);
    pub const EUR: Currency = Currency(1);
    pub const GBP: Currency = Currency(2);
    pub const INR: Currency = Currency(3);
    pub const JPY: Currency = Currency(4);
    pub const KWD: Currency = Currency(5);

    /// Look a currency up by its ISO code, ignoring case and surrounding spaces.
    pub fn from_code(code: &str) -> Result<Currency, UnknownCurrency> {
        let wanted = code.trim();
        TABLE
            .iter()
            .position(|c| c.code.eq_ignore_ascii_case(wanted))
            .map(|i| Currency(i as u8))
            .ok_or_else(|| UnknownCurrency(code.to_string()))
    }

    /// Every currency we support, in table order.
    pub fn all() -> impl Iterator<Item = Currency> {
        (0..TABLE.len()).map(|i| Currency(i as u8))
    }

    pub fn info(self) -> &'static CurrencyInfo {
        &TABLE[self.0 as usize]
    }
    pub fn code(self) -> &'static str {
        self.info().code
    }
    pub fn symbol(self) -> &'static str {
        self.info().symbol
    }
    pub fn minor_units(self) -> u32 {
        self.info().minor_units
    }
}

impl fmt::Debug for Currency {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Currency({})", self.code())
    }
}

impl fmt::Display for Currency {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

impl std::str::FromStr for Currency {
    type Err = UnknownCurrency;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Currency::from_code(s)
    }
}

// Serialize as the ISO code ("USD"), never as the internal index.
impl Serialize for Currency {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.code())
    }
}

impl<'de> Deserialize<'de> for Currency {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let code = String::deserialize(d)?;
        Currency::from_code(&code).map_err(serde::de::Error::custom)
    }
}
// ANCHOR_END: currency

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lookup_is_case_insensitive() {
        assert_eq!(Currency::from_code(" eur ").unwrap(), Currency::EUR);
        assert!(Currency::from_code("XXX").is_err());
    }

    #[test]
    fn constants_match_the_table() {
        assert_eq!(Currency::USD.code(), "USD");
        assert_eq!(Currency::JPY.minor_units(), 0);
        assert_eq!(Currency::KWD.minor_units(), 3);
    }

    #[test]
    fn serde_uses_the_code() {
        let json = serde_json::to_string(&Currency::GBP).unwrap();
        assert_eq!(json, "\"GBP\"");
        assert_eq!(serde_json::from_str::<Currency>("\"inr\"").unwrap(), Currency::INR);
    }
}
