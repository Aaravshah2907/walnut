//! Walnut core: the domain logic shared by every front-end (TUI, web server, CLI).
//!
//! Nothing in this crate knows about terminals, HTTP or databases.

pub mod anomaly;
pub mod budget;
pub mod codec;
pub mod currency;
pub mod forecast;
pub mod impex;
pub mod model;
pub mod money;
pub mod rates;
pub mod recurrence;
pub mod repo;
pub mod report;
pub mod rules;
pub mod runway;
pub mod sample;
pub mod scheduler;
pub mod validate;

pub use currency::Currency;
pub use money::{Money, MoneyError, MoneyFormat, Rounding};
