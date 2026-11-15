//! Dedicated Categories management page: category tree hierarchy on the left,
//! and category details, spending breakdown, and transactions on the right.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};
use walnut_core::model::{Flow, TxStatus};
use walnut_core::Money;

use super::{panel, split_line};
use crate::app::App;
use crate::fmt::{ellipsize, format_date};

pub fn draw(frame: &mut Frame, area: Rect, app: &mut App) {
    let [list, detail] = Layout::horizontal([Constraint::Length(42), Constraint::Min(44)]).areas(area);
    draw_categories_list(frame, list, app);
    draw_category_detail(frame, detail, app);
}

fn flow_badge(flow: Flow, theme: &crate::theme::Theme) -> (&'static str, Style) {
    match flow {
        Flow::Expense => ("EXP", Style::new().fg(theme.warn)),
        Flow::Income => ("INC", Style::new().fg(theme.good)),
        Flow::Investment => ("INV", Style::new().fg(theme.accent)),
        Flow::Transfer => ("XFR", Style::new().fg(theme.text)),
    }
}

fn draw_categories_list(frame: &mut Frame, area: Rect, app: &App) {
    let (theme, data) = (&app.theme, &app.data);
    let block = panel(theme, "Categories");
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if data.categories.is_empty() {
        let empty = vec![
            Line::styled("No categories found.", theme.muted()),
            Line::raw(""),
            Line::styled("Press 'a' to add a category.", Style::new().fg(theme.accent)),
        ];
        frame.render_widget(Paragraph::new(empty), inner);
        return;
    }

    // Filtered category tree with collapse tracking
    let mut visible: Vec<(&walnut_core::model::Category, usize)> = Vec::new();
    let tree = data.category_tree();
    for (cat, depth) in &tree {
        let mut cur = cat.parent;
        let mut hidden = false;
        while let Some(pid) = cur {
            if app.collapsed_categories.contains(&pid) {
                hidden = true;
                break;
            }
            cur = data.categories.iter().find(|c| c.id == pid).and_then(|c| c.parent);
        }
        if !hidden {
            visible.push((*cat, *depth));
        }
    }

    for (i, (cat, depth)) in visible.iter().enumerate() {
        let y = inner.y + i as u16 * 2;
        if y + 1 > inner.bottom() {
            break;
        }
        let item = Rect::new(inner.x, y, inner.width, 2);
        let selected = app.category_sel == i || data.categories.get(app.category_sel).is_some_and(|c| c.id == cat.id);
        if selected {
            frame.render_widget(Block::new().style(theme.selected()), item);
        }

        let has_children = data.categories.iter().any(|c| c.parent == Some(cat.id));
        let fold = if has_children {
            if app.collapsed_categories.contains(&cat.id) { "▶ " } else { "▼ " }
        } else {
            "  "
        };

        let indent = if *depth == 0 {
            "".to_string()
        } else {
            format!("{}└─", "  ".repeat(*depth - 1))
        };

        let (badge_text, badge_style) = flow_badge(cat.flow, theme);
        let count = data.transactions.iter().filter(|t| t.category == Some(cat.id)).count();

        let left = vec![
            Span::styled(format!("{indent}{fold}"), theme.muted()),
            Span::raw(format!("{} ", cat.icon.emoji)),
            Span::styled(cat.name.clone(), Style::new().add_modifier(Modifier::BOLD)),
        ];

        let rgb = cat.color;
        let dot_style = Style::new().fg(ratatui::style::Color::Rgb(rgb.0, rgb.1, rgb.2));
        let right = vec![
            Span::styled("● ", dot_style),
            Span::styled(format!("[{badge_text}] "), badge_style),
            Span::styled(format!("{count} items"), theme.muted()),
        ];

        frame.render_widget(
            Paragraph::new(split_line(left, right, item.width as usize)),
            Rect::new(item.x, y, item.width, 1),
        );
    }
}

fn draw_category_detail(frame: &mut Frame, area: Rect, app: &App) {
    let (theme, data) = (&app.theme, &app.data);
    let conv = data.converter();
    let Some(cat) = data.categories.get(app.category_sel) else {
        frame.render_widget(panel(theme, "Category Details"), area);
        return;
    };

    let title = format!("{} Details", cat.name);
    let block = panel(theme, &title);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let tracking_budget = data.budgets.iter().find(|b| match &b.scope {
        walnut_core::model::BudgetScope::AllSpending => true,
        walnut_core::model::BudgetScope::Categories(cats) => cats.contains(&cat.id),
        walnut_core::model::BudgetScope::Added(_) => false,
    });

    let [head, gauge_area, stats_area, tx_area] = Layout::vertical([
        Constraint::Length(2),
        Constraint::Length(if tracking_budget.is_some() { 2 } else { 0 }),
        Constraint::Length(4),
        Constraint::Min(8),
    ])
    .areas(inner);

    let parent_name = match cat.parent.and_then(|p| data.category(Some(p))) {
        Some(p) => p.name.as_str(),
        None => "(Root Category)",
    };

    let (badge_text, badge_style) = flow_badge(cat.flow, theme);
    let budget_span = match tracking_budget {
        Some(b) => {
            let prog = b.progress(&data.transactions, &data.categories, &conv, data.today);
            let pct = (prog.fraction * 100.0) as u32;
            Span::styled(format!("{} ({}%)", b.name, pct), if pct > 100 { Style::new().fg(theme.warn) } else { Style::new().fg(theme.good) })
        }
        None => Span::styled("none", theme.muted()),
    };

    let head_line = Line::from(vec![
        Span::raw(format!("{} ", cat.icon.emoji)),
        Span::styled(format!("{}   ", cat.name), Style::new().add_modifier(Modifier::BOLD)),
        Span::styled("Flow: ", theme.muted()),
        Span::styled(format!("{badge_text:?}   "), badge_style.add_modifier(Modifier::BOLD)),
        Span::styled("Parent: ", theme.muted()),
        Span::styled(format!("{parent_name}   "), Style::new().add_modifier(Modifier::BOLD)),
        Span::styled("Budget: ", theme.muted()),
        budget_span,
    ]);
    frame.render_widget(Paragraph::new(head_line), head);

    if let Some(b) = tracking_budget {
        let prog = b.progress(&data.transactions, &data.categories, &conv, data.today);
        let colour = theme.status_color(prog.status);
        let bar_widget = crate::widgets::budget_bar::BudgetBar {
            fraction: prog.fraction,
            elapsed: Some(prog.elapsed),
            fill: colour,
            track: theme.selection_bg,
            marker: theme.text,
            colour: theme.colour,
        };
        frame.render_widget(bar_widget, Rect::new(gauge_area.x + 1, gauge_area.y, gauge_area.width.saturating_sub(2), 1));
    }

    // Compute activity metrics
    let mut total_minor = 0_i64;
    let mut this_month_minor = 0_i64;
    let mut cat_txs = Vec::new();

    let this_month = data.today.format("%Y-%m").to_string();
    for t in &data.transactions {
        if t.category == Some(cat.id) && t.status == TxStatus::Paid {
            let base_minor = conv.to_base(t).map(|m| m.minor().abs()).unwrap_or(0);
            total_minor += base_minor;
            if t.date.format("%Y-%m").to_string() == this_month {
                this_month_minor += base_minor;
            }
            cat_txs.push(t);
        }
    }

    let total_money = Money::from_minor(total_minor, conv.base);
    let month_money = Money::from_minor(this_month_minor, conv.base);
    let is_private = app.config.ui.privacy_mode;

    let stat_cells = Layout::horizontal([
        Constraint::Percentage(33),
        Constraint::Percentage(33),
        Constraint::Percentage(34),
    ]).split(stats_area);

    let cards = [
        ("Current Month", if is_private { "••••••".into() } else { month_money.to_string() }, Style::new().fg(theme.accent)),
        ("All-Time Total", if is_private { "••••••".into() } else { total_money.to_string() }, theme.muted()),
        ("Recorded Transactions", cat_txs.len().to_string(), Style::new().fg(theme.text)),
    ];

    for ((label, val, style), cell) in cards.iter().zip(stat_cells.iter()) {
        let p = Paragraph::new(vec![
            Line::styled(*label, theme.muted()),
            Line::styled(val.clone(), style.add_modifier(Modifier::BOLD)),
        ])
        .block(Block::new().style(theme.panel()));
        frame.render_widget(p, *cell);
    }

    // Recent transactions in this category
    let tx_block = panel(theme, "Recent Transactions in this Category");
    let tx_inner = tx_block.inner(tx_area);
    frame.render_widget(tx_block, tx_area);

    if cat_txs.is_empty() {
        frame.render_widget(
            Paragraph::new(Line::styled("No transactions categorized under this category.", theme.muted())),
            tx_inner,
        );
        return;
    }

    let mut lines = Vec::new();
    let date_fmt = &app.config.formatting.date_format;
    for t in cat_txs.iter().take(tx_inner.height as usize) {
        let acc_name = data.account(t.account).map(|a| a.name.as_str()).unwrap_or("unknown");
        let date_str = format!("{}  ", format_date(t.date, date_fmt));
        let left = vec![
            Span::styled(date_str, theme.muted()),
            Span::styled(format!("{acc_name}  "), theme.muted()),
            Span::raw(ellipsize(&t.title, 24)),
        ];
        let amt_str = if is_private { "••••••".into() } else { t.amount.to_string() };
        lines.push(split_line(
            left,
            vec![Span::styled(amt_str, theme.amount(t.amount.minor()))],
            tx_inner.width as usize,
        ));
    }
    frame.render_widget(Paragraph::new(lines), tx_inner);
}
