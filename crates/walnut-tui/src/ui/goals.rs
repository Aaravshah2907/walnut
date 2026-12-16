//! Goals: saving targets, spending limits and loans, each with a progress bar.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};
use walnut_core::model::GoalKind;

use super::{panel, scroll_window, split_line};
use crate::app::App;
use crate::fmt::{category_spans, ellipsize};
use crate::widgets::budget_bar::BudgetBar;

pub fn draw(frame: &mut Frame, area: Rect, app: &mut App) {
    let [list, side] = Layout::horizontal([Constraint::Percentage(58), Constraint::Percentage(42)]).areas(area);

    let visible_ids: Vec<_> = app.visible_goals().into_iter().map(|g| g.id).collect();
    let block = panel(&app.theme, "Goals");
    let inner = block.inner(list);
    let max_visible = ((inner.height as usize) + 1) / 5;
    scroll_window(app.goal_sel, visible_ids.len(), &mut app.goal_scroll, max_visible);

    let (theme, data) = (&app.theme, &app.data);
    let conv = data.converter();
    frame.render_widget(block, list);
    for (row_idx, (i, goal_id)) in visible_ids
        .iter()
        .enumerate()
        .skip(app.goal_scroll)
        .take(max_visible)
        .enumerate()
    {
        let Some(goal) = data.goals.iter().find(|g| g.id == *goal_id) else {
            continue;
        };
        let y = inner.y + row_idx as u16 * 5;
        if y + 4 > inner.bottom() {
            break;
        }
        let item = Rect::new(inner.x, y, inner.width, 4);
        if i == app.goal_sel {
            frame.render_widget(Block::new().style(theme.selected()), item);
        }
        let p = goal.progress(&data.transactions, &conv, data.today);
        let (icon, colour) = match (goal.kind, data.settings.icon_style) {
            (GoalKind::Saving, walnut_core::model::IconStyle::Nerd) => ("\u{f19c}", theme.good),
            (GoalKind::Spending, walnut_core::model::IconStyle::Nerd) => ("\u{f0e7}", theme.warn),
            (GoalKind::Loan, walnut_core::model::IconStyle::Nerd) => ("\u{f0ec}", theme.accent),
            (GoalKind::Saving, _) => ("◆", theme.good),
            (GoalKind::Spending, _) => ("▼", theme.warn),
            (GoalKind::Loan, _) => ("⇄", theme.accent),
        };
        let title = if goal.archived { format!("{} (Archived)", goal.name) } else { goal.name.clone() };
        let left = vec![Span::styled(format!("{icon} "), Style::new().fg(colour)), Span::styled(title, Style::new().add_modifier(Modifier::BOLD))];
        let right = vec![Span::styled(format!("{:.0}%", (p.fraction * 100.0).min(999.0)), Style::new().fg(colour))];
        frame.render_widget(Paragraph::new(split_line(left, right, item.width as usize)), Rect::new(item.x, y, item.width, 1));
        frame.render_widget(
            BudgetBar { fraction: p.fraction, elapsed: None, fill: colour, track: theme.border, marker: theme.text, colour: theme.colour },
            Rect::new(item.x, y + 1, item.width, 1),
        );
        frame.render_widget(
            Paragraph::new(Line::styled(format!("{} of {}   {} to go", p.saved, p.target, p.remaining), theme.muted())),
            Rect::new(item.x, y + 2, item.width, 1),
        );
        let flow_tag = if goal.income { "Income" } else { "Expense" };
        let extra = match (p.monthly_needed, goal.deadline) {
            (Some(m), Some(d)) => format!("{flow_tag} · save {m}/mo by {}", d.format("%b %-d, %Y")),
            _ => format!("{:?} goal · {flow_tag}", goal.kind),
        };
        frame.render_widget(Paragraph::new(Line::styled(extra, theme.muted())), Rect::new(item.x, y + 3, item.width, 1));
    }

    let block = panel(theme, "Contributions");
    let inner = block.inner(side);
    frame.render_widget(block, side);
    let Some(goal) = app.visible_goals().get(app.goal_sel).copied() else { return };
    let mut lines = vec![Line::styled(goal.name.clone(), Style::new().add_modifier(Modifier::BOLD))];
    let linked: Vec<_> = data.transactions.iter().filter(|t| t.goal == Some(goal.id)).collect();
    if linked.is_empty() {
        lines.push(Line::styled("No transactions are linked to this goal yet.", theme.muted()));
    }
    for t in linked.iter().take(inner.height.saturating_sub(1) as usize) {
        let mut left = vec![Span::styled(t.date.format("%b %d  ").to_string(), theme.muted())];
        left.extend(category_spans(theme, data.category(t.category), data.settings.icon_style));
        left.push(Span::raw(format!("  {}", ellipsize(&t.title, 14))));
        lines.push(split_line(left, vec![Span::styled(t.amount.to_string(), theme.amount(t.amount.minor()))], inner.width as usize));
    }
    frame.render_widget(Paragraph::new(lines), inner);
}
