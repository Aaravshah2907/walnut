//! Small formatting helpers shared by the screens.

use ratatui::style::Style;
use ratatui::text::Span;
use walnut_core::model::{AccountKind, Category, IconStyle};
use walnut_core::money::Money;

use crate::theme::Theme;

/// `$1.2k`, `€845`, `¥27.5k`: short money for chart labels where space is tight.
pub fn compact(m: Money) -> String {
    let places = m.currency().minor_units();
    let value = m.minor() as f64 / 10f64.powi(places as i32);
    let (n, suffix) = match value.abs() {
        v if v >= 1_000_000.0 => (value / 1_000_000.0, "M"),
        v if v >= 1_000.0 => (value / 1_000.0, "k"),
        _ => (value, ""),
    };
    let digits = if suffix.is_empty() { 0 } else { 1 };
    let sign = if n < 0.0 { "-" } else { "" };
    format!("{sign}{}{:.*}{suffix}", m.currency().symbol(), digits, n.abs())
}

pub fn month_abbr(month: u32) -> &'static str {
    ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][(month as usize + 11) % 12]
}

/// Icon glyph for an account kind in the active icon style.
pub fn account_kind_icon(kind: AccountKind, style: IconStyle) -> &'static str {
    match style {
        IconStyle::Emoji => match kind {
            AccountKind::Cash => "💵",
            AccountKind::Checking => "💳",
            AccountKind::Current => "🏛️",
            AccountKind::Salaried => "💼",
            AccountKind::Expense => "🧾",
            AccountKind::Savings => "🏦",
            AccountKind::CreditCard => "💳",
            AccountKind::Investment => "📈",
            AccountKind::Loan => "📑",
            AccountKind::Mortgage => "🏠",
            AccountKind::Other => "🏷️",
        },
        IconStyle::Nerd => match kind {
            AccountKind::Cash => "\u{f0d6}",
            AccountKind::Checking => "\u{f09d}",
            AccountKind::Current => "\u{f19c}",
            AccountKind::Salaried => "\u{f0b1}",
            AccountKind::Expense => "\u{f15b}",
            AccountKind::Savings => "\u{f19c}",
            AccountKind::CreditCard => "\u{f09d}",
            AccountKind::Investment => "\u{f201}",
            AccountKind::Loan => "\u{f15c}",
            AccountKind::Mortgage => "\u{f015}",
            AccountKind::Other => "\u{f02b}",
        },
        IconStyle::Symbol => match kind {
            AccountKind::Cash => "$",
            AccountKind::Checking => "▪",
            AccountKind::Current => "◈",
            AccountKind::Salaried => "◉",
            AccountKind::Expense => "▾",
            AccountKind::Savings => "◆",
            AccountKind::CreditCard => "▫",
            AccountKind::Investment => "▲",
            AccountKind::Loan => "⇄",
            AccountKind::Mortgage => "⌂",
            AccountKind::Other => "•",
        },
    }
}

/// `🍕 Food` coloured with the category's own colour.
pub fn category_spans(theme: &Theme, cat: Option<&Category>, icons: IconStyle) -> Vec<Span<'static>> {
    match cat {
        Some(c) => {
            let colour = theme.category(c.color);
            vec![
                Span::styled(c.icon.glyph(icons), Style::new().fg(colour)),
                Span::raw(" "),
                Span::styled(c.name.clone(), Style::new().fg(colour)),
            ]
        }
        None => vec![Span::styled("— uncategorised", theme.muted())],
    }
}

/// "every month", "every 2 weeks": a readable description of a schedule.
pub fn describe_recurrence(r: &walnut_core::recurrence::Recurrence) -> String {
    use walnut_core::recurrence::Unit;
    let unit = match r.unit {
        Unit::Day => "day",
        Unit::Week => "week",
        Unit::Month => "month",
        Unit::Year => "year",
    };
    let base = if r.every == 1 { format!("every {unit}") } else { format!("every {} {unit}s", r.every) };
    if let Some(end) = r.end {
        format!("{base} until {end}")
    } else {
        base
    }
}

/// Cut `text` to `width` columns, adding `…` when it does not fit.
pub fn ellipsize(text: &str, width: usize) -> String {
    use unicode_width::UnicodeWidthStr;
    if text.width() <= width {
        return text.to_string();
    }
    let mut out = String::new();
    let mut used = 0;
    for ch in text.chars() {
        let w = unicode_width::UnicodeWidthChar::width(ch).unwrap_or(0);
        if used + w + 1 > width {
            break;
        }
        out.push(ch);
        used += w;
    }
    out.push('…');
    out
}

/// Format a date according to user configuration: "YYYY-MM-DD", "DD/MM/YYYY", or "MM/DD/YYYY".
pub fn format_date(d: chrono::NaiveDate, pattern: &str) -> String {
    match pattern {
        "DD/MM/YYYY" => d.format("%d/%m/%Y").to_string(),
        "MM/DD/YYYY" => d.format("%m/%d/%Y").to_string(),
        _ => d.format("%Y-%m-%d").to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;
    use walnut_core::Currency;

    #[test]
    fn formats_dates_per_pattern() {
        let d = NaiveDate::from_ymd_opt(2026, 11, 15).unwrap();
        assert_eq!(format_date(d, "YYYY-MM-DD"), "2026-11-15");
        assert_eq!(format_date(d, "DD/MM/YYYY"), "15/11/2026");
        assert_eq!(format_date(d, "MM/DD/YYYY"), "11/15/2026");
    }

    #[test]
    fn compact_money() {
        assert_eq!(compact(Money::from_minor(123_456, Currency::USD)), "$1.2k");
        assert_eq!(compact(Money::from_minor(84_500, Currency::EUR)), "€845");
        assert_eq!(compact(Money::from_minor(-27_500, Currency::JPY)), "-¥27.5k");
    }

    #[test]
    fn ellipsize_counts_columns() {
        assert_eq!(ellipsize("Restaurants", 6), "Resta…");
        assert_eq!(ellipsize("abc", 6), "abc");
    }
}
