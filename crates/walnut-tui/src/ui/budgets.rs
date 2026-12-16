//! Budgets: a list on the left, and for the selected budget the pace, the numbers and a
//! chart of spending against the "ideal" straight line.

use std::collections::BTreeMap;

use chrono::NaiveDate;
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::symbols::Marker;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Axis, Block, Chart, Dataset, GraphType, LegendPosition, Paragraph};
use walnut_core::Money;
use walnut_core::budget::{BudgetProgress, BudgetStatus};
use walnut_core::model::BudgetScope;

use super::{panel, scroll_window, split_line};
use crate::app::App;
use crate::fmt::{category_spans, compact, ellipsize};
use crate::widgets::budget_bar::BudgetBar;

pub fn draw(frame: &mut Frame, area: Rect, app: &mut App) {
    let [list, detail] = Layout::horizontal([Constraint::Length(36), Constraint::Min(40)]).areas(area);
    draw_list(frame, list, app);
    draw_detail(frame, detail, app);
}

fn status_word(s: BudgetStatus) -> &'static str {
    match s {
        BudgetStatus::OnTrack => "on track",
        BudgetStatus::Warning => "watch out",
        BudgetStatus::Over => "over budget",
    }
}

fn draw_list(frame: &mut Frame, area: Rect, app: &mut App) {
    let visible_ids: Vec<_> = app.visible_budgets().into_iter().map(|b| b.id).collect();
    let max_visible = {
        let block = panel(&app.theme, "Budgets");
        ((block.inner(area).height as usize) + 1) / 4
    };
    scroll_window(app.budget_sel, visible_ids.len(), &mut app.budget_scroll, max_visible);

    let (theme, data) = (&app.theme, &app.data);
    let conv = data.converter();
    let block = panel(theme, "Budgets");
    let inner = block.inner(area);
    frame.render_widget(block, area);
    for (row_idx, (i, budget_id)) in visible_ids
        .iter()
        .enumerate()
        .skip(app.budget_scroll)
        .take(max_visible)
        .enumerate()
    {
        let Some(budget) = data.budgets.iter().find(|b| b.id == *budget_id) else {
            continue;
        };
        let y = inner.y + row_idx as u16 * 4;
        if y + 3 > inner.bottom() {
            break;
        }
        let item = Rect::new(inner.x, y, inner.width, 3);
        if i == app.budget_sel {
            frame.render_widget(Block::new().style(theme.selected()), item);
        }
        let p = budget.progress_with_fiscal_year(&data.transactions, &data.categories, &conv, data.today, app.config.general.fiscal_year_start.unwrap_or(1));
        let colour = theme.status_color(p.status);
        let mut title = budget.name.clone();
        if budget.income {
            title.push_str(" [Income]");
        }
        if budget.archived {
            title.push_str(" (Archived)");
        }
        let left = vec![Span::styled("● ", Style::new().fg(colour)), Span::styled(title, Style::new().add_modifier(Modifier::BOLD))];
        let right = vec![Span::styled(format!("{:.0}%", p.fraction * 100.0), Style::new().fg(colour))];
        frame.render_widget(Paragraph::new(split_line(left, right, item.width as usize)), Rect::new(item.x, y, item.width, 1));
        frame.render_widget(
            BudgetBar { fraction: p.fraction, elapsed: Some(p.elapsed), fill: colour, track: theme.border, marker: theme.text, colour: theme.colour },
            Rect::new(item.x, y + 1, item.width, 1),
        );
        let sub = format!("{} of {} · {}d left", compact(p.spent), compact(p.limit), p.days_left);
        frame.render_widget(Paragraph::new(Line::styled(sub, theme.muted())), Rect::new(item.x, y + 2, item.width, 1));
    }
}

// ANCHOR: detail
fn draw_detail(frame: &mut Frame, area: Rect, app: &App) {
    let (theme, data) = (&app.theme, &app.data);
    let Some(budget) = app.visible_budgets().get(app.budget_sel).copied() else {
        frame.render_widget(panel(theme, "Budget"), area);
        return;
    };
    let conv = data.converter();
    let p: BudgetProgress = budget.progress_with_fiscal_year(&data.transactions, &data.categories, &conv, data.today, app.config.general.fiscal_year_start.unwrap_or(1));
    let colour = theme.status_color(p.status);
    let block = panel(theme, &budget.name);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let [head, bar, stats, chart_area, top] = Layout::vertical([
        Constraint::Length(2),
        Constraint::Length(2),
        Constraint::Length(3),
        Constraint::Min(6),
        Constraint::Length(7),
    ])
    .areas(inner);

    let scope = match &budget.scope {
        BudgetScope::AllSpending => if budget.income { "all income".to_string() } else { "all spending".to_string() },
        BudgetScope::Categories(ids) => {
            let names: Vec<String> = ids.iter().filter_map(|id| data.category(Some(*id))).map(|c| c.name.clone()).collect();
            format!("categories: {}", names.join(", "))
        }
        BudgetScope::Added(ids) => format!("{} hand-picked transactions", ids.len()),
    };
    let flow_badge = if budget.income { "Income" } else { "Expense" };
    frame.render_widget(
        Paragraph::new(vec![
            Line::from(vec![
                Span::styled(format!("{} → {}", p.window.0.format("%b %-d"), p.window.1.format("%b %-d")), Style::new().add_modifier(Modifier::BOLD)),
                Span::styled(format!("   [{flow_badge}] {scope}"), theme.muted()),
            ]),
            Line::from(vec![Span::styled(format!("● {}", status_word(p.status)), Style::new().fg(colour).add_modifier(Modifier::BOLD))]),
        ]),
        head,
    );

    frame.render_widget(
        Paragraph::new(split_line(
            vec![Span::raw(format!("{} of {}", p.spent, p.limit))],
            vec![Span::styled(format!("{:.0}%", p.fraction * 100.0), Style::new().fg(colour).add_modifier(Modifier::BOLD))],
            bar.width as usize,
        )),
        Rect::new(bar.x, bar.y, bar.width, 1),
    );
    frame.render_widget(
        BudgetBar { fraction: p.fraction, elapsed: Some(p.elapsed), fill: colour, track: theme.border, marker: theme.text, colour: theme.colour },
        Rect::new(bar.x, bar.y + 1, bar.width, 1),
    );

    let cols = Layout::horizontal([Constraint::Ratio(1, 3); 3]).split(stats);
    let stat = |label: &str, value: String, style: Style| {
        Paragraph::new(vec![Line::styled(label.to_string(), theme.muted()), Line::styled(value, style.add_modifier(Modifier::BOLD))])
    };
    let rem_style = if p.remaining.is_negative() { Style::new().fg(theme.bad) } else { Style::new() };
    frame.render_widget(stat("Remaining", p.remaining.to_string(), rem_style), cols[0]);
    frame.render_widget(stat("Per day from now", p.daily_allowance.to_string(), Style::new()), cols[1]);
    let proj_style = if p.projected.minor() > p.limit.minor() { Style::new().fg(theme.warn) } else { Style::new() };
    frame.render_widget(stat("Projected at this pace", p.projected.to_string(), proj_style), cols[2]);

    // Cumulative spending vs the straight "ideal" line
    let counted = budget.counted(&data.transactions, &data.categories, p.window);
    let mut by_day: BTreeMap<NaiveDate, i64> = BTreeMap::new();
    for t in &counted {
        *by_day.entry(t.date).or_insert(0) += -conv.to_base(t).map_or(0, |m| m.minor());
    }
    let scale = 10_f64.powi(conv.base.minor_units() as i32);
    let days = (p.window.1 - p.window.0).num_days().max(1);
    let upto = (data.today - p.window.0).num_days().clamp(0, days);
    let mut running = 0.0;
    let actual: Vec<(f64, f64)> = (0..=upto)
        .map(|d| {
            let date = p.window.0 + chrono::Days::new(d as u64);
            running += by_day.get(&date).copied().unwrap_or(0) as f64 / scale;
            (d as f64, running)
        })
        .collect();
    let limit = p.limit.minor() as f64 / scale;
    let ideal = vec![(0.0, 0.0), (days as f64, limit)];
    let top_y = limit.max(running) * 1.1;
    let money = |v: f64| compact(Money::from_minor((v * scale) as i64, conv.base));
    let chart = Chart::new(vec![
        Dataset::default().name("ideal").marker(Marker::Braille).graph_type(GraphType::Line).style(theme.muted()).data(&ideal),
        Dataset::default().name("spent").marker(Marker::Braille).graph_type(GraphType::Line).style(Style::new().fg(colour)).data(&actual),
    ])
    .style(theme.panel())
    .legend_position(Some(LegendPosition::TopLeft))
    .x_axis(Axis::default().bounds([0.0, days as f64]).style(theme.muted()).labels(vec![
        Span::raw(p.window.0.format("%b %-d").to_string()),
        Span::raw(p.window.1.format("%b %-d").to_string()),
    ]))
    .y_axis(Axis::default().bounds([0.0, top_y]).style(theme.muted()).labels(vec![Span::raw("0"), Span::raw(money(limit))]));
    frame.render_widget(chart, chart_area);

    // Biggest contributors
    let mut biggest = counted.clone();
    biggest.sort_by_key(|t| conv.to_base(t).map_or(0, |m| m.minor()));
    let mut lines = vec![Line::styled("Largest items in this budget", theme.muted())];
    for t in biggest.iter().take(top.height.saturating_sub(1) as usize) {
        let mut left = vec![Span::styled(t.date.format("%b %d  ").to_string(), theme.muted())];
        left.extend(category_spans(theme, data.category(t.category), data.settings.icon_style));
        left.push(Span::raw(format!("  {}", ellipsize(&t.title, 22))));
        lines.push(split_line(left, vec![Span::styled(t.amount.to_string(), theme.amount(t.amount.minor()))], top.width as usize));
    }
    frame.render_widget(Paragraph::new(lines), top);
}
// ANCHOR_END: detail
