//! `Money`: an integer count of minor units (cents, pence, yen...) plus a currency.
//!
//! Why not `f64`? Because `0.1 + 0.2 != 0.3`. Money must be exact, so we store whole
//! minor units in an `i64` and only use `Decimal` for rates and for parsing/display.

use std::cmp::Ordering;
use std::fmt;

use rust_decimal::prelude::*;
use rust_decimal::RoundingStrategy;
use serde::{Deserialize, Serialize};

use crate::currency::Currency;

// ANCHOR: rounding
/// How to round when a calculation produces a fraction of a minor unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Rounding {
    /// 2.5 -> 3, -2.5 -> -3 (what people expect from a calculator)
    HalfUp,
    /// 2.5 -> 2, 3.5 -> 4 ("banker's rounding": no systematic bias over many operations)
    HalfEven,
    /// 2.9 -> 2, -2.9 -> -2 (truncate)
    TowardZero,
}

impl Rounding {
    fn strategy(self) -> RoundingStrategy {
        match self {
            Rounding::HalfUp => RoundingStrategy::MidpointAwayFromZero,
            Rounding::HalfEven => RoundingStrategy::MidpointNearestEven,
            Rounding::TowardZero => RoundingStrategy::ToZero,
        }
    }
}
// ANCHOR_END: rounding

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MoneyError {
    #[error("cannot combine {left} and {right} without a conversion rate")]
    CurrencyMismatch { left: Currency, right: Currency },
    #[error("amount is too large")]
    Overflow,
    #[error("{0:?} is not a valid amount")]
    Invalid(String),
    #[error("{currency} allows at most {allowed} decimal places")]
    TooManyDecimals { currency: Currency, allowed: u32 },
}

// ANCHOR: money
/// An amount of money. Negative values are expenses or debts, positive are income.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Money {
    minor: i64,
    currency: Currency,
}

impl Money {
    pub const fn from_minor(minor: i64, currency: Currency) -> Money {
        Money { minor, currency }
    }

    pub const fn zero(currency: Currency) -> Money {
        Money { minor: 0, currency }
    }

    pub const fn minor(self) -> i64 {
        self.minor
    }

    pub const fn currency(self) -> Currency {
        self.currency
    }

    pub fn is_negative(self) -> bool {
        self.minor < 0
    }

    pub fn abs(self) -> Money {
        Money { minor: self.minor.abs(), ..self }
    }

    #[allow(clippy::should_implement_trait)]
    pub fn neg(self) -> Money {
        Money { minor: -self.minor, ..self }
    }

    /// Exact decimal value: 12345 minor units of USD is `123.45`.
    pub fn to_decimal(self) -> Decimal {
        Decimal::new(self.minor, self.currency.minor_units())
    }

    /// Build from a decimal amount, rounding to the currency's precision.
    pub fn from_decimal(amount: Decimal, currency: Currency, mode: Rounding) -> Result<Money, MoneyError> {
        let factor = Decimal::from(10_i64.pow(currency.minor_units()));
        let scaled = amount.checked_mul(factor).ok_or(MoneyError::Overflow)?;
        let minor = scaled
            .round_dp_with_strategy(0, mode.strategy())
            .to_i64()
            .ok_or(MoneyError::Overflow)?;
        Ok(Money { minor, currency })
    }

    pub fn checked_add(self, other: Money) -> Result<Money, MoneyError> {
        self.same_currency(other)?;
        let minor = self.minor.checked_add(other.minor).ok_or(MoneyError::Overflow)?;
        Ok(Money { minor, ..self })
    }

    pub fn checked_sub(self, other: Money) -> Result<Money, MoneyError> {
        self.same_currency(other)?;
        let minor = self.minor.checked_sub(other.minor).ok_or(MoneyError::Overflow)?;
        Ok(Money { minor, ..self })
    }

    fn same_currency(self, other: Money) -> Result<(), MoneyError> {
        if self.currency == other.currency {
            Ok(())
        } else {
            Err(MoneyError::CurrencyMismatch { left: self.currency, right: other.currency })
        }
    }

    /// Sum an iterator of amounts that must all be in `currency`.
    pub fn sum<I: IntoIterator<Item = Money>>(items: I, currency: Currency) -> Result<Money, MoneyError> {
        items.into_iter().try_fold(Money::zero(currency), Money::checked_add)
    }

    /// Convert with an exchange rate (`rate` = units of the new currency per unit of this one).
    pub fn convert(self, to: Currency, rate: Decimal, mode: Rounding) -> Result<Money, MoneyError> {
        let amount = self.to_decimal().checked_mul(rate).ok_or(MoneyError::Overflow)?;
        Money::from_decimal(amount, to, mode)
    }
}
// ANCHOR_END: money

// ANCHOR: parse
impl Money {
    /// Parse user input such as `"1,234.56"`, `"-12"`, `"+0.5"` or `"  7.250 "`.
    /// Rejects more decimal places than the currency allows instead of silently rounding.
    pub fn parse(input: &str, currency: Currency) -> Result<Money, MoneyError> {
        let invalid = || MoneyError::Invalid(input.to_string());
        let mut s = input.trim();
        let negative = match s.chars().next() {
            Some('-') => { s = &s[1..]; true }
            Some('+') => { s = &s[1..]; false }
            _ => false,
        };
        let (int_part, frac_part) = s.split_once('.').unwrap_or((s, ""));
        let int_digits: String = int_part.chars().filter(|c| *c != ',').collect();
        let digits_ok = |t: &str| t.chars().all(|c| c.is_ascii_digit());
        if (int_digits.is_empty() && frac_part.is_empty())
            || !digits_ok(&int_digits)
            || !digits_ok(frac_part)
        {
            return Err(invalid());
        }
        let allowed = currency.minor_units();
        if frac_part.len() as u32 > allowed {
            return Err(MoneyError::TooManyDecimals { currency, allowed });
        }
        let padded = format!("{:0<width$}", frac_part, width = allowed as usize);
        let whole = if int_digits.is_empty() { "0" } else { int_digits.as_str() };
        let magnitude: i128 = format!("{whole}{padded}").parse().map_err(|_| invalid())?;
        let signed = if negative { -magnitude } else { magnitude };
        let minor = i64::try_from(signed).map_err(|_| MoneyError::Overflow)?;
        Ok(Money { minor, currency })
    }
}
// ANCHOR_END: parse

// ANCHOR: format
/// Display options. `Display` uses the defaults: symbol, comma thousands, dot decimals.
#[derive(Debug, Clone, Copy)]
pub struct MoneyFormat {
    pub symbol: bool,
    pub thousands: Option<char>,
    pub decimal: char,
    pub plus_sign: bool,
}

impl Default for MoneyFormat {
    fn default() -> Self {
        MoneyFormat { symbol: true, thousands: Some(','), decimal: '.', plus_sign: false }
    }
}

impl Money {
    pub fn format(self, style: MoneyFormat) -> String {
        let places = self.currency.minor_units();
        let divisor = 10_u64.pow(places);
        let magnitude = self.minor.unsigned_abs();
        let (whole, frac) = (magnitude / divisor, magnitude % divisor);

        let mut digits = whole.to_string();
        if let Some(sep) = style.thousands {
            let mut grouped = String::new();
            for (i, ch) in digits.chars().rev().enumerate() {
                if i > 0 && i % 3 == 0 {
                    grouped.push(sep);
                }
                grouped.push(ch);
            }
            digits = grouped.chars().rev().collect();
        }
        let mut number = digits;
        if places > 0 {
            number.push(style.decimal);
            number.push_str(&format!("{:0width$}", frac, width = places as usize));
        }

        let sign = match (self.minor.cmp(&0), style.plus_sign) {
            (Ordering::Less, _) => "-",
            (Ordering::Greater, true) => "+",
            _ => "",
        };
        if !style.symbol {
            return format!("{sign}{number}");
        }
        let symbol = self.currency.symbol();
        // Letter symbols ("CHF", "kr") read better with a space: "CHF 12.00"; "$" does not.
        let gap = if symbol.chars().last().is_some_and(char::is_alphabetic) { " " } else { "" };
        format!("{sign}{symbol}{gap}{number}")
    }
}

impl fmt::Display for Money {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.format(MoneyFormat::default()))
    }
}

impl fmt::Debug for Money {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Money({} {})", self.minor, self.currency)
    }
}

// Different currencies are not comparable: partial_cmp returns None, so `<` is false both ways.
impl PartialOrd for Money {
    fn partial_cmp(&self, other: &Money) -> Option<Ordering> {
        (self.currency == other.currency).then(|| self.minor.cmp(&other.minor))
    }
}
// ANCHOR_END: format

// ANCHOR: allocate
impl Money {
    /// Split this amount proportionally to `ratios` without losing or inventing a single minor unit.
    /// Uses the "largest remainder" idea in its simplest form: floor each share, then hand the
    /// leftover units out one at a time from the front. `100.00 / [1, 1, 1]` -> `33.34, 33.33, 33.33`.
    pub fn allocate(self, ratios: &[u32]) -> Vec<Money> {
        let total: u64 = ratios.iter().map(|&r| u64::from(r)).sum();
        if total == 0 {
            return vec![Money::zero(self.currency); ratios.len()];
        }
        let magnitude = i128::from(self.minor.unsigned_abs());
        let mut shares: Vec<i128> =
            ratios.iter().map(|&r| magnitude * i128::from(r) / i128::from(total)).collect();
        let mut leftover = magnitude - shares.iter().sum::<i128>();
        for (share, &ratio) in shares.iter_mut().zip(ratios) {
            if leftover == 0 {
                break;
            }
            if ratio > 0 {
                *share += 1;
                leftover -= 1;
            }
        }
        let sign = if self.minor < 0 { -1 } else { 1 };
        shares
            .into_iter()
            .map(|s| Money { minor: (s as i64) * sign, currency: self.currency })
            .collect()
    }
}
// ANCHOR_END: allocate

#[cfg(test)]
mod tests {
    use rust_decimal_macros::dec;

    use super::*;

    const USD: Currency = Currency::USD;
    const JPY: Currency = Currency::JPY;
    const KWD: Currency = Currency::KWD;

    #[test]
    fn minor_units_follow_the_currency() {
        assert_eq!(Money::parse("12.34", USD).unwrap().minor(), 1234);
        assert_eq!(Money::parse("1234", JPY).unwrap().minor(), 1234);
        assert_eq!(Money::parse("1.234", KWD).unwrap().minor(), 1234);
    }

    #[test]
    fn parse_accepts_common_shapes() {
        for (text, minor) in [("1,234.5", 123_450), ("-0.99", -99), ("+7", 700), (".5", 50), (" 3. ", 300)] {
            assert_eq!(Money::parse(text, USD).unwrap().minor(), minor, "input {text:?}");
        }
    }

    #[test]
    fn parse_rejects_bad_input() {
        for text in ["", "abc", "1.2.3", "--1", "1e5", "$5", "."] {
            assert!(matches!(Money::parse(text, USD), Err(MoneyError::Invalid(_))), "input {text:?}");
        }
        assert_eq!(
            Money::parse("1.234", USD),
            Err(MoneyError::TooManyDecimals { currency: USD, allowed: 2 })
        );
        assert_eq!(Money::parse("99999999999999999999", USD), Err(MoneyError::Overflow));
    }

    #[test]
    fn display_groups_and_signs() {
        assert_eq!(Money::from_minor(123_456_789, USD).to_string(), "$1,234,567.89");
        assert_eq!(Money::from_minor(-5, USD).to_string(), "-$0.05");
        assert_eq!(Money::from_minor(1_234_567, JPY).to_string(), "¥1,234,567");
        assert_eq!(Money::from_minor(12_345, KWD).to_string(), "KD 12.345");
        let plain = MoneyFormat { symbol: false, thousands: None, plus_sign: true, ..Default::default() };
        assert_eq!(Money::from_minor(250_000, USD).format(plain), "+2500.00");
    }

    #[test]
    fn arithmetic_checks_currency_and_overflow() {
        let a = Money::from_minor(500, USD);
        assert_eq!(a.checked_add(Money::from_minor(250, USD)).unwrap().minor(), 750);
        assert!(matches!(a.checked_add(Money::from_minor(1, JPY)), Err(MoneyError::CurrencyMismatch { .. })));
        assert_eq!(Money::from_minor(i64::MAX, USD).checked_add(a), Err(MoneyError::Overflow));
        assert_eq!(a.partial_cmp(&Money::from_minor(1, JPY)), None);
        assert!(a > Money::from_minor(499, USD));
    }

    #[test]
    fn rounding_modes_differ_only_on_midpoints() {
        let half = dec!(0.125);
        let up = Money::from_decimal(half, USD, Rounding::HalfUp).unwrap();
        let even = Money::from_decimal(half, USD, Rounding::HalfEven).unwrap();
        let down = Money::from_decimal(dec!(0.129), USD, Rounding::TowardZero).unwrap();
        assert_eq!((up.minor(), even.minor(), down.minor()), (13, 12, 12));
        let neg = Money::from_decimal(dec!(-0.125), USD, Rounding::HalfUp).unwrap();
        assert_eq!(neg.minor(), -13);
    }

    #[test]
    fn conversion_uses_the_target_precision() {
        let usd = Money::from_minor(10_000, USD); // $100.00
        let yen = usd.convert(JPY, dec!(149.5), Rounding::HalfUp).unwrap();
        assert_eq!(yen.minor(), 14_950);
        let back = yen.convert(USD, dec!(1) / dec!(149.5), Rounding::HalfUp).unwrap();
        assert_eq!(back.minor(), 10_000);
    }

    #[test]
    fn allocate_never_loses_a_cent() {
        let parts = Money::from_minor(10_000, USD).allocate(&[1, 1, 1]);
        let minors: Vec<i64> = parts.iter().map(|m| m.minor()).collect();
        assert_eq!(minors, vec![3334, 3333, 3333]);
        let weighted = Money::from_minor(-1000, USD).allocate(&[3, 1]);
        assert_eq!(weighted.iter().map(|m| m.minor()).collect::<Vec<_>>(), vec![-750, -250]);
        assert_eq!(Money::from_minor(5, USD).allocate(&[0, 0]), vec![Money::zero(USD); 2]);
    }

    #[test]
    fn sum_helper() {
        let items = [Money::from_minor(100, USD), Money::from_minor(-30, USD)];
        assert_eq!(Money::sum(items, USD).unwrap().minor(), 70);
        assert!(Money::sum([Money::from_minor(1, JPY)], USD).is_err());
    }
}
