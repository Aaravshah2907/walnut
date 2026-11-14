//! A tour of `Money`: exactness, parsing, formatting, rounding, conversion and splitting.
use rust_decimal_macros::dec;
use walnut_core::{Currency, Money, MoneyFormat, Rounding};

fn main() {
    // 1. Why not floats?
    println!("f64: 0.1 + 0.2 = {}", 0.1_f64 + 0.2_f64);
    println!("dec: 0.1 + 0.2 = {}", dec!(0.1) + dec!(0.2));

    // 2. Minor units differ per currency.
    for c in [Currency::USD, Currency::JPY, Currency::KWD] {
        let m = Money::parse("1234.5", c).unwrap_or(Money::zero(c));
        println!("{}: {} decimals, parse(\"1234.5\") -> {:?}", c, c.minor_units(), m);
    }
    println!("{:?}", Money::parse("1234.567", Currency::USD));

    // 3. Formatting.
    let m = Money::from_minor(-123_456_789, Currency::USD);
    println!("{}   {}", m, m.format(MoneyFormat { symbol: false, thousands: None, ..Default::default() }));
    println!("{}   {}", Money::from_minor(1_500, Currency::JPY), Money::from_minor(12_345, Currency::KWD));

    // 4. Rounding modes on a midpoint (0.125 USD).
    for mode in [Rounding::HalfUp, Rounding::HalfEven, Rounding::TowardZero] {
        let r = Money::from_decimal(dec!(0.125), Currency::USD, mode).unwrap();
        println!("{:<10} 0.125 -> {} ({} minor)", format!("{mode:?}"), r, r.minor());
    }

    // 5. Conversion with a rate (units of target per unit of source).
    let usd = Money::from_minor(10_000, Currency::USD);
    let yen = usd.convert(Currency::JPY, dec!(149.5), Rounding::HalfUp).unwrap();
    println!("{} -> {}", usd, yen);

    // 6. Splitting a bill without losing a cent.
    let parts = Money::from_minor(10_000, Currency::USD).allocate(&[1, 1, 1]);
    println!("{}", parts.iter().map(|p| p.to_string()).collect::<Vec<_>>().join(" + "));

    // 7. Currencies cannot be mixed by accident.
    println!("{:?}", usd.checked_add(yen).unwrap_err().to_string());
}
