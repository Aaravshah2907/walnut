use chrono::NaiveDate;
use walnut_core::recurrence::{Recurrence, Unit};

fn main() {
    let d = |y, m, day| NaiveDate::from_ymd_opt(y, m, day).unwrap();
    let rent = Recurrence::monthly(d(2026, 1, 31));
    println!("monthly from Jan 31:");
    for n in 0..5 {
        println!("  #{n}: {}", rent.nth(n).unwrap());
    }
    let biweekly = Recurrence { every: 2, unit: Unit::Week, start: d(2026, 11, 6), end: Some(d(2027, 1, 31)) };
    println!("every two weeks until Jan 31: {:?}", biweekly.between(d(2026, 11, 1), d(2027, 3, 1)));
    println!("next after Nov 30: {:?}", biweekly.next_after(d(2026, 11, 30)));
}
