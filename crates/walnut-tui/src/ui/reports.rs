//! Reports: spending by category, monthly cash flow, a daily heat-map and the net-worth curve.

use chrono::Days;
use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::symbols::Marker;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Axis, Bar, BarChart, BarGroup, Chart, Dataset, GraphType, Paragraph};
use walnut_core::Money;
use walnut_core::report;

use super::panel;
use crate::app::App;
use crate::fmt::{compact, ellipsize, month_abbr};
use crate::widgets::donut::Donut;
use crate::widgets::heatmap::CalendarHeatmap;

pub fn draw(frame: &mut Frame, area: Rect, app: &mut App) {
    let (theme, data) = (&app.theme, &app.data);
    let conv = data.converter();
    let days = app.report_days;
    let [strip, top, bottom] =
        Layout::vertical([Constraint::Length(1), Constraint::Length(15), Constraint::Min(11)]).areas(area);

    // range selector
    let mut spans = vec![Span::styled(" Range ", theme.muted())];
    for d in [30, 90, 180, 365] {
        let style = if d == days {
            Style::new().fg(theme.accent).add_modifier(Modifier::BOLD | Modifier::UNDERLINED)
        } else {
            theme.muted()
        };
        spans.push(Span::styled(format!(" {d} days "), style));
    }
    spans.push(Span::styled("  (←/→ range · f forecast)", theme.muted()));
    frame.render_widget(Paragraph::new(Line::from(spans)), strip);

    let [donut_area, bars_area] = Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)]).areas(top);
    let [heat_area, line_area] = Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)]).areas(bottom);

    // --- donut + legend
    let range = (data.today - Days::new(days as u64 - 1), data.today);
    let totals = report::spending_by_category(&data.transactions, &data.categories, range, &conv, true);
    let block = panel(theme, "Where the money went");
    let inner = block.inner(donut_area);
    frame.render_widget(block, donut_area);
    let grand: i64 = totals.iter().map(|t| t.total.minor()).sum();
    let [ring, legend] = Layout::horizontal([Constraint::Length(26), Constraint::Min(10)]).areas(inner);
    let slices: Vec<(f64, Color)> = totals
        .iter()
        .map(|t| (t.total.minor() as f64, data.category(t.category).map_or(theme.border, |c| theme.category(c.color))))
        .collect();
    frame.render_widget(Donut { slices, hole: 0.6, background: theme.surface }, ring);
    let centre = Rect::new(ring.x + ring.width / 2 - 5, ring.y + ring.height / 2 - 1, 10, 2);
    frame.render_widget(
        Paragraph::new(vec![
            Line::styled(compact(Money::from_minor(grand, conv.base)), Style::new().add_modifier(Modifier::BOLD)),
            Line::styled(format!("{days} days"), theme.muted()),
        ])
        .alignment(Alignment::Center),
        centre,
    );
    let lines: Vec<Line> = totals
        .iter()
        .take(legend.height as usize)
        .map(|t| {
            let cat = data.category(t.category);
            let pct = if grand == 0 { 0.0 } else { t.total.minor() as f64 * 100.0 / grand as f64 };
            Line::from(vec![
                Span::styled("■ ", Style::new().fg(cat.map_or(theme.border, |c| theme.category(c.color)))),
                Span::raw(format!("{:<10}", ellipsize(cat.map_or("Other", |c| c.name.as_str()), 10))),
                Span::styled(format!("{:>9} {pct:>3.0}%", compact(t.total)), theme.muted()),
            ])
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), legend);

    // --- monthly bars (12 months)
    let months = report::monthly_totals(&data.transactions, &conv, data.today, 12);
    let major = |m: Money| (m.minor() / 10_i64.pow(m.currency().minor_units())).max(0) as u64;
    let mut chart = BarChart::default().style(theme.panel()).bar_width(2).bar_gap(0).group_gap(1).label_style(theme.muted());
    for m in &months {
        chart = chart.data(BarGroup::default().label(Line::from(month_abbr(m.month))).bars(&[
            Bar::default().value(major(m.income)).style(Style::new().fg(theme.income)).text_value(String::new()),
            Bar::default().value(major(m.expense)).style(Style::new().fg(theme.expense)).text_value(String::new()),
        ]));
    }
    let block = panel(theme, "Cash flow · 12 months (green in, red out)");
    let inner = block.inner(bars_area);
    frame.render_widget(block, bars_area);
    frame.render_widget(chart, inner);

    // --- heat-map
    let daily = report::daily_spending(&data.transactions, &conv, (data.today - Days::new(370), data.today));
    let values: std::collections::BTreeMap<_, _> = daily.into_iter().map(|(d, m)| (d, m.minor())).collect();
    let block = panel(theme, "Daily spending");
    let inner = block.inner(heat_area);
    frame.render_widget(block, heat_area);
    let ramp = [theme.selection_bg, shade(theme.accent, 0.35), shade(theme.accent, 0.6), shade(theme.accent, 0.82), theme.accent];
    frame.render_widget(CalendarHeatmap { values: &values, end: data.today, ramp, label: theme.muted, colour: theme.colour }, inner);

    // --- net worth line or runway forecast projection
    let scale = 10_f64.powi(conv.base.minor_units() as i32);
    let money = |v: f64| compact(Money::from_minor((v * scale) as i64, conv.base));

    if app.forecast_mode {
        let horizon_days = (days as u32).min(90);
        let forecast = walnut_core::forecast::generate_forecast(
            &data.accounts,
            &data.transactions,
            &conv,
            data.today,
            horizon_days,
            None,
        );
        let safe = forecast.safe_to_spend(30.min(horizon_days));
        let safe_str = if app.config.ui.privacy_mode { "••••••".to_string() } else { compact(safe) };

        let start_y = forecast.starting_balance.minor() as f64 / scale;
        let exp_points: Vec<(f64, f64)> = std::iter::once((0.0, start_y))
            .chain(forecast.trajectory.iter().map(|p| (p.day_offset as f64, p.expected_balance.minor() as f64 / scale)))
            .collect();
        let cons_points: Vec<(f64, f64)> = std::iter::once((0.0, start_y))
            .chain(forecast.trajectory.iter().map(|p| (p.day_offset as f64, p.conservative_balance.minor() as f64 / scale)))
            .collect();
        let opt_points: Vec<(f64, f64)> = std::iter::once((0.0, start_y))
            .chain(forecast.trajectory.iter().map(|p| (p.day_offset as f64, p.optimistic_balance.minor() as f64 / scale)))
            .collect();

        let (lo, hi) = cons_points
            .iter()
            .chain(opt_points.iter())
            .fold((f64::MAX, f64::MIN), |(l, h), (_, y)| (l.min(*y), h.max(*y)));
        let pad = ((hi - lo) * 0.08).max(1.0);

        let d_cons = Dataset::default()
            .name("Conservative")
            .marker(Marker::Braille)
            .graph_type(GraphType::Line)
            .style(Style::new().fg(theme.expense))
            .data(&cons_points);
        let d_exp = Dataset::default()
            .name("Expected")
            .marker(Marker::Braille)
            .graph_type(GraphType::Line)
            .style(Style::new().fg(theme.accent))
            .data(&exp_points);
        let d_opt = Dataset::default()
            .name("Optimistic")
            .marker(Marker::Braille)
            .graph_type(GraphType::Line)
            .style(Style::new().fg(theme.good))
            .data(&opt_points);

        let chart = Chart::new(vec![d_cons, d_exp, d_opt])
            .block(panel(theme, &format!("Cashflow & Runway Forecast · Safe: {safe_str}")))
            .style(theme.panel())
            .x_axis(Axis::default().bounds([0.0, horizon_days as f64]).style(theme.muted()).labels(vec![
                Span::raw("today"),
                Span::raw("+30d"),
                Span::raw(format!("+{horizon_days}d")),
            ]))
            .y_axis(Axis::default().bounds([lo - pad, hi + pad]).style(theme.muted()).labels(vec![
                Span::raw(money(lo)),
                Span::raw(money(hi)),
            ]));
        frame.render_widget(chart, line_area);
    } else {
        let series = report::balance_series(&data.accounts, &data.transactions, &conv, range);
        let points: Vec<(f64, f64)> = series.iter().enumerate().map(|(i, (_, m))| (i as f64, m.minor() as f64 / scale)).collect();
        let (lo, hi) = points.iter().fold((f64::MAX, f64::MIN), |(l, h), (_, y)| (l.min(*y), h.max(*y)));
        let pad = ((hi - lo) * 0.08).max(1.0);
        let chart = Chart::new(vec![Dataset::default().marker(Marker::Braille).graph_type(GraphType::Line).style(Style::new().fg(theme.accent)).data(&points)])
            .block(panel(theme, "Net worth · 90 days"))
            .style(theme.panel())
            .x_axis(Axis::default().bounds([0.0, (days - 1) as f64]).style(theme.muted()).labels(vec![Span::raw(range.0.format("%b %d").to_string()), Span::raw("today")]))
            .y_axis(Axis::default().bounds([lo - pad, hi + pad]).style(theme.muted()).labels(vec![Span::raw(money(lo)), Span::raw(money(hi))]));
        frame.render_widget(chart, line_area);
    }
}

/// Mix a colour toward black: `0.0` is black, `1.0` the colour itself (for heat-map shades).
fn shade(c: Color, amount: f32) -> Color {
    match c {
        Color::Rgb(r, g, b) => Color::Rgb((f32::from(r) * amount) as u8, (f32::from(g) * amount) as u8, (f32::from(b) * amount) as u8),
        other => other,
    }
}
