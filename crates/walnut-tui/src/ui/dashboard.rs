//! The dashboard: account cards, spending donut, income vs expense bars, net-worth line,
//! budget bars and upcoming payments, all on one screen.

use chrono::Days;
use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::symbols::Marker;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Axis, Bar, BarChart, BarGroup, Chart, Dataset, GraphType, Paragraph};
use walnut_core::Money;
use walnut_core::model::TxStatus;
use walnut_core::report::{self, CategoryTotal};

use super::{panel, panel_with, split_line};
use crate::app::App;
use crate::fmt::{category_spans, compact, ellipsize, month_abbr};
use crate::widgets::budget_bar::BudgetBar;
use crate::widgets::donut::Donut;

pub fn draw(frame: &mut Frame, area: Rect, app: &App) {
    let alerts = app.status_alerts();
    let (cards, charts, bottom) = if alerts.is_empty() {
        let [cards, charts, bottom] =
            Layout::vertical([Constraint::Length(5), Constraint::Length(13), Constraint::Min(7)]).areas(area);
        (cards, charts, bottom)
    } else {
        let [banner, cards, charts, bottom] =
            Layout::vertical([Constraint::Length(1), Constraint::Length(5), Constraint::Length(13), Constraint::Min(7)])
                .areas(area);
        alert_banner(frame, banner, app, &alerts);
        (cards, charts, bottom)
    };
    accounts(frame, cards, app);
    let [donut_area, bars_area, line_area] = Layout::horizontal([
        Constraint::Percentage(40),
        Constraint::Percentage(28),
        Constraint::Percentage(32),
    ])
    .areas(charts);
    spending_donut(frame, donut_area, app);
    income_vs_expense(frame, bars_area, app);
    net_worth_line(frame, line_area, app);
    let [budgets_area, upcoming_area] =
        Layout::horizontal([Constraint::Percentage(58), Constraint::Percentage(42)]).areas(bottom);
    budgets(frame, budgets_area, app);
    upcoming(frame, upcoming_area, app);
}

fn alert_banner(frame: &mut Frame, area: Rect, app: &App, alerts: &crate::app::StatusAlerts) {
    let theme = &app.theme;
    let has_over = alerts.budgets.iter().any(|b| b.over);
    let badge_color = if has_over { theme.bad } else { theme.warn };
    let mut spans = vec![Span::styled(" ⚠ Alerts ", Style::new().fg(badge_color).add_modifier(Modifier::BOLD))];
    if let Some(due) = &alerts.due_recurring {
        let total_str = if app.config.ui.privacy_mode {
            "••••".to_string()
        } else {
            compact(due.total)
        };
        spans.push(Span::styled("│ ", theme.muted()));
        spans.push(Span::styled(
            format!("{} due recurring ({total_str}) ", due.count),
            Style::new().fg(theme.warn).add_modifier(Modifier::BOLD),
        ));
        spans.push(Span::styled("[J view · M materialize] ", theme.muted()));
    }
    if !alerts.budgets.is_empty() {
        spans.push(Span::styled("│ ", theme.muted()));
        let top: Vec<String> = alerts
            .budgets
            .iter()
            .take(2)
            .map(|b| format!("{} {:.0}%", ellipsize(&b.name, 14), b.fraction * 100.0))
            .collect();
        let extra = alerts.budgets.len().saturating_sub(2);
        let suffix = if extra > 0 { format!(" (+{extra} more)") } else { String::new() };
        spans.push(Span::styled(
            format!("Budgets ≥80%: {}{suffix}", top.join(", ")),
            Style::new().fg(if has_over { theme.bad } else { theme.warn }),
        ));
    }
    frame.render_widget(Paragraph::new(Line::from(spans)).style(theme.panel()), area);
}

// ANCHOR: accounts
fn accounts(frame: &mut Frame, area: Rect, app: &App) {
    let (theme, data) = (&app.theme, &app.data);
    let conv = data.converter();
    let accounts: Vec<_> = data.accounts.iter().filter(|a| !a.archived).collect();
    let cells = Layout::horizontal(vec![Constraint::Ratio(1, accounts.len().max(1) as u32); accounts.len()]).split(area);
    let is_private = app.config.ui.privacy_mode;
    for (i, (account, cell)) in accounts.iter().zip(cells.iter()).enumerate() {
        let balance = report::account_balance(account, &data.transactions);
        let bal_str = if is_private { "••••••".to_string() } else { balance.to_string() };
        let second = if is_private {
            Line::default()
        } else if account.currency != conv.base {
            let base = conv.convert(balance).map(|m| m.to_string()).unwrap_or_else(|_| "no rate".into());
            Line::styled(format!("≈ {base}"), theme.muted())
        } else {
            Line::default()
        };
        let count = data.transactions.iter().filter(|t| t.account == account.id).count();
        let lines = vec![
            Line::styled(bal_str, theme.amount(balance.minor()).add_modifier(Modifier::BOLD)),
            second,
            Line::styled(format!("{:?} · {count} items", account.kind), theme.muted()),
        ];
        let title = format!("{} {}", crate::fmt::account_kind_icon(account.kind, data.settings.icon_style), account.name);
        let mut blk = panel(theme, &title);
        if i == app.account_sel {
            blk = blk.border_style(Style::new().fg(theme.accent).add_modifier(Modifier::BOLD));
        }
        frame.render_widget(Paragraph::new(lines).block(blk), *cell);
    }
}
// ANCHOR_END: accounts

// ANCHOR: donut_panel
fn spending_donut(frame: &mut Frame, area: Rect, app: &App) {
    let (theme, data) = (&app.theme, &app.data);
    let conv = data.converter();
    let range = (data.today - Days::new(29), data.today);
    let totals = report::spending_by_category(&data.transactions, &data.categories, range, &conv, true);
    let block = panel(theme, "Spending · last 30 days");
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let grand: i64 = totals.iter().map(|t| t.total.minor()).sum();
    let mut shown: Vec<(String, i64, ratatui::style::Color, bool)> = Vec::new();
    for t in totals.iter().take(5) {
        let cat = data.category(t.category);
        let name = cat.map_or("Other".to_string(), |c| c.name.clone());
        let colour = cat.map_or(theme.border, |c| theme.category(c.color));
        shown.push((name, t.total.minor(), colour, true));
    }
    let rest: i64 = totals.iter().skip(5).map(|t: &CategoryTotal| t.total.minor()).sum();
    if rest > 0 {
        shown.push(("Other".into(), rest, theme.border, false));
    }

    let [ring, legend] = Layout::horizontal([Constraint::Length(22), Constraint::Min(10)]).areas(inner);
    frame.render_widget(
        Donut { slices: shown.iter().map(|(_, v, c, _)| (*v as f64, *c)).collect(), hole: 0.58, background: theme.surface },
        ring,
    );
    let centre = Rect::new(ring.x + ring.width / 2 - 5, ring.y + ring.height / 2 - 1, 10, 2);
    let total = Money::from_minor(grand, conv.base);
    frame.render_widget(
        Paragraph::new(vec![Line::styled(compact(total), Style::new().add_modifier(Modifier::BOLD)), Line::styled("spent", theme.muted())])
            .alignment(Alignment::Center),
        centre,
    );
    let lines: Vec<Line> = shown
        .iter()
        .map(|(name, value, colour, _)| {
            let pct = if grand == 0 { 0.0 } else { *value as f64 * 100.0 / grand as f64 };
            Line::from(vec![
                Span::styled("■ ", Style::new().fg(*colour)),
                Span::raw(format!("{:<9}", ellipsize(name, 9))),
                Span::styled(format!("{pct:>3.0}%"), theme.muted()),
            ])
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), legend);
}
// ANCHOR_END: donut_panel

fn income_vs_expense(frame: &mut Frame, area: Rect, app: &App) {
    let (theme, data) = (&app.theme, &app.data);
    let conv = data.converter();
    let months = report::monthly_totals(&data.transactions, &conv, data.today, 6);
    let major = |m: Money| (m.minor() / 10_i64.pow(m.currency().minor_units())).max(0) as u64;
    let mut chart = BarChart::default().style(theme.panel()).bar_width(2).bar_gap(0).group_gap(1).label_style(theme.muted());
    for m in &months {
        let group = BarGroup::default().label(Line::from(month_abbr(m.month))).bars(&[
            Bar::default().value(major(m.income)).style(Style::new().fg(theme.income)).text_value(String::new()),
            Bar::default().value(major(m.expense)).style(Style::new().fg(theme.expense)).text_value(String::new()),
        ]);
        chart = chart.data(group);
    }
    let title = Line::from(vec![
        Span::raw(" "),
        Span::styled("Cash flow ", theme.title()),
        Span::styled("■", Style::new().fg(theme.income)),
        Span::styled(" in ", theme.muted()),
        Span::styled("■", Style::new().fg(theme.expense)),
        Span::styled(" out ", theme.muted()),
    ]);
    let block = panel_with(theme, title);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    frame.render_widget(chart, inner);
}

// ANCHOR: net_worth
fn net_worth_line(frame: &mut Frame, area: Rect, app: &App) {
    let (theme, data) = (&app.theme, &app.data);
    let conv = data.converter();
    let scale = 10_f64.powi(conv.base.minor_units() as i32);
    let money = |v: f64| compact(Money::from_minor((v * scale) as i64, conv.base));

    if app.forecast_mode {
        let forecast = walnut_core::forecast::generate_forecast(
            &data.accounts,
            &data.transactions,
            &conv,
            data.today,
            90,
            None,
        );
        let safe = forecast.safe_to_spend(30);
        let safe_str = if app.config.ui.privacy_mode { "••••••".to_string() } else { compact(safe) };

        let start_y = forecast.starting_balance.minor() as f64 / scale;
        let exp_points: Vec<(f64, f64)> = std::iter::once((0.0, start_y))
            .chain(forecast.trajectory.iter().map(|p| (p.day_offset as f64, p.expected_balance.minor() as f64 / scale)))
            .collect();
        let cons_points: Vec<(f64, f64)> = std::iter::once((0.0, start_y))
            .chain(forecast.trajectory.iter().map(|p| (p.day_offset as f64, p.conservative_balance.minor() as f64 / scale)))
            .collect();

        let (lo, hi) = exp_points
            .iter()
            .chain(cons_points.iter())
            .fold((f64::MAX, f64::MIN), |(lo, hi), (_, y)| (lo.min(*y), hi.max(*y)));
        let pad = ((hi - lo) * 0.08).max(1.0);

        let d1 = Dataset::default()
            .name("Expected")
            .marker(Marker::Braille)
            .graph_type(GraphType::Line)
            .style(Style::new().fg(theme.accent))
            .data(&exp_points);
        let d2 = Dataset::default()
            .name("Conservative")
            .marker(Marker::Braille)
            .graph_type(GraphType::Line)
            .style(Style::new().fg(theme.expense))
            .data(&cons_points);

        let chart = Chart::new(vec![d2, d1])
            .block(panel(theme, &format!("Forecast 90d · Safe: {safe_str}")))
            .style(theme.panel())
            .x_axis(Axis::default().bounds([0.0, 90.0]).style(theme.muted()).labels(vec![
                Span::raw("today"),
                Span::raw("+30d"),
                Span::raw("+90d"),
            ]))
            .y_axis(Axis::default().bounds([lo - pad, hi + pad]).style(theme.muted()).labels(vec![
                Span::raw(money(lo)),
                Span::raw(money(hi)),
            ]));
        frame.render_widget(chart, area);
    } else {
        let range = (data.today - Days::new(89), data.today);
        let series = report::balance_series(&data.accounts, &data.transactions, &conv, range);
        let points: Vec<(f64, f64)> = series.iter().enumerate().map(|(i, (_, m))| (i as f64, m.minor() as f64 / scale)).collect();
        let (lo, hi) = points.iter().fold((f64::MAX, f64::MIN), |(lo, hi), (_, y)| (lo.min(*y), hi.max(*y)));
        let pad = ((hi - lo) * 0.08).max(1.0);
        let dataset = Dataset::default()
            .marker(Marker::Braille)
            .graph_type(GraphType::Line)
            .style(Style::new().fg(theme.accent))
            .data(&points);
        let chart = Chart::new(vec![dataset])
            .block(panel(theme, "Net worth · 90 days"))
            .style(theme.panel())
            .x_axis(Axis::default().bounds([0.0, 89.0]).style(theme.muted()).labels(vec![
                Span::raw(range.0.format("%b %d").to_string()),
                Span::raw("today"),
            ]))
            .y_axis(Axis::default().bounds([lo - pad, hi + pad]).style(theme.muted()).labels(vec![
                Span::raw(money(lo)),
                Span::raw(money(hi)),
            ]));
        frame.render_widget(chart, area);
    }
}
// ANCHOR_END: net_worth

// ANCHOR: budget_panel
fn budgets(frame: &mut Frame, area: Rect, app: &App) {
    let (theme, data) = (&app.theme, &app.data);
    let conv = data.converter();
    let block = panel(theme, "Budgets");
    let inner = block.inner(area);
    frame.render_widget(block, area);
    for (i, budget) in data.budgets.iter().filter(|b| !b.archived).enumerate() {
        let y = inner.y + i as u16 * 3;
        if y + 1 >= inner.bottom() {
            break;
        }
        let p = budget.progress_with_fiscal_year(&data.transactions, &data.categories, &conv, data.today, app.config.general.fiscal_year_start.unwrap_or(1));
        let colour = theme.status_color(p.status);
        let left = vec![Span::styled("● ", Style::new().fg(colour)), Span::styled(budget.name.clone(), Style::new().add_modifier(Modifier::BOLD))];
        let right = vec![
            Span::raw(format!("{} / {}", compact(p.spent), compact(p.limit))),
            Span::styled(format!("  {:>3.0}%", p.fraction * 100.0), Style::new().fg(colour)),
        ];
        frame.render_widget(Paragraph::new(split_line(left, right, inner.width as usize)), Rect::new(inner.x, y, inner.width, 1));
        let bar = Rect::new(inner.x, y + 1, inner.width, 1);
        frame.render_widget(
            BudgetBar { fraction: p.fraction, elapsed: Some(p.elapsed), fill: colour, track: theme.selection_bg, marker: theme.text, colour: theme.colour },
            bar,
        );
    }
}
// ANCHOR_END: budget_panel

fn upcoming(frame: &mut Frame, area: Rect, app: &App) {
    let (theme, data) = (&app.theme, &app.data);
    let conv = data.converter();
    let forecast = walnut_core::forecast::generate_forecast(&data.accounts, &data.transactions, &conv, data.today, 30, None);
    let safe = forecast.safe_to_spend(30);
    let safe_str = if app.config.ui.privacy_mode { "••••••".to_string() } else { compact(safe) };
    let block = panel(theme, &format!("Upcoming · Safe: {safe_str}"));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let mut items: Vec<_> = data.transactions.iter().filter(|t| t.status == TxStatus::Upcoming).collect();
    items.sort_by_key(|t| t.date);
    let lines: Vec<Line> = items
        .iter()
        .take(inner.height as usize)
        .map(|t| {
            let days = (t.date - data.today).num_days();
            let (when, when_style) = if days < 0 {
                (format!("{}d late", days.abs()), Style::new().fg(theme.bad).add_modifier(Modifier::BOLD))
            } else if days == 0 {
                ("today".to_string(), Style::new().fg(theme.warn).add_modifier(Modifier::BOLD))
            } else {
                (format!("in {days}d"), theme.muted())
            };
            let mut left = vec![Span::styled(format!("{when:<8}"), when_style)];
            left.extend(category_spans(theme, data.category(t.category), data.settings.icon_style));
            left.push(Span::raw(format!("  {}", ellipsize(&t.title, 14))));
            split_line(left, vec![Span::styled(t.amount.to_string(), theme.amount(t.amount.minor()))], inner.width as usize)
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), inner);
}
