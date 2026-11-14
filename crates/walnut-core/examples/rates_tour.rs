use chrono::{DateTime, Utc};
use walnut_core::rates::RateTable;
use walnut_core::{Currency, Money, Rounding};

const JSON: &str = r#"{
  "result": "success",
  "provider": "https://www.exchangerate-api.com",
  "time_last_update_unix": 1585872397,
  "time_next_update_unix": 1585959987,
  "base_code": "USD",
  "rates": { "USD": 1, "EUR": 0.919, "JPY": 149.5, "GBP": 0.806, "XAU": 0.0004 }
}"#;

fn main() {
    let table = RateTable::from_json(JSON).unwrap();
    println!("base {}, {} supported currencies kept", table.base(), table.currencies().count());
    println!("1 USD = {} EUR", table.rate(Currency::USD, Currency::EUR).unwrap());
    println!("1 EUR = {} JPY (cross rate via USD)", table.rate(Currency::EUR, Currency::JPY).unwrap().round_dp(4));
    let hundred = Money::from_minor(10_000, Currency::USD);
    println!("{} = {}", hundred, table.convert(hundred, Currency::JPY, Rounding::HalfUp).unwrap());
    println!("{:?}", table.convert(hundred, Currency::INR, Rounding::HalfUp).unwrap_err().to_string());
    let now = DateTime::<Utc>::from_timestamp(1_585_900_000, 0).unwrap();
    let later = DateTime::<Utc>::from_timestamp(1_586_000_000, 0).unwrap();
    println!("stale at {now}? {}", table.is_stale(now));
    println!("stale at {later}? {}", table.is_stale(later));
    let err = RateTable::from_json(r#"{"result":"error","error-type":"unsupported-code"}"#);
    println!("{:?}", err.unwrap_err().to_string());
}
