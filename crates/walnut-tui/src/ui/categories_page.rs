//! Dedicated Categories management page: category tree hierarchy on the left,
//! and category details, spending breakdown, and transactions on the right.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};
use walnut_core::model::Flow;
use walnut_core::Money;

use super::{panel, scroll_window, split_line};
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

fn draw_categories_list(frame: &mut Frame, area: Rect, app: &mut App) {
    let visible_ids: Vec<_> = app.visible_categories().into_iter().map(|(c, d)| (c.id, d)).collect();
    let max_visible = {
        let block = panel(&app.theme, "");
        (block.inner(area).height as usize).div_ceil(2)
    };
    scroll_window(app.category_sel, visible_ids.len(), &mut app.category_scroll, max_visible);

    let (theme, data) = (&app.theme, &app.data);
    let block = panel(theme, "Categories");
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if visible_ids.is_empty() {
        let empty = vec![
            Line::styled("No categories found.", theme.muted()),
            Line::raw(""),
            Line::styled("Press 'a' to add a category.", Style::new().fg(theme.accent)),
        ];
        frame.render_widget(Paragraph::new(empty), inner);
        return;
    }

    for (row_idx, (i, (cat_id, depth))) in visible_ids
        .iter()
        .enumerate()
        .skip(app.category_scroll)
        .take(max_visible)
        .enumerate()
    {
        let Some(cat) = data.category(Some(*cat_id)) else {
            continue;
        };
        let y = inner.y + row_idx as u16 * 2;
        if y + 1 > inner.bottom() {
            break;
        }
        let item = Rect::new(inner.x, y, inner.width, 2);
        let selected = app.category_sel == i;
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

        let label = if cat.archived { format!("{} (Archived)", cat.name) } else { cat.name.clone() };
        let left = vec![
            Span::styled(format!("{indent}{fold}"), theme.muted()),
            Span::raw(format!("{} ", cat.icon.glyph(data.settings.icon_style))),
            Span::styled(label, Style::new().add_modifier(Modifier::BOLD)),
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

fn draw_category_detail(frame: &mut Frame, area: Rect, app: &mut App) {
    let Some(cat) = app.selected_category().cloned() else {
        frame.render_widget(panel(&app.theme, "Category Details"), area);
        return;
    };
    let cat_tx_ids: Vec<_> = app.selected_category_txs().into_iter().map(|t| t.id).collect();
    let (theme, data) = (&app.theme, &app.data);
    let conv = data.converter();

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
        Span::raw(format!("{} ", cat.icon.glyph(data.settings.icon_style))),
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

    // Compute activity metrics (includes collapsed subcategories when collapsed)
    let mut total_minor = 0_i64;
    let mut this_month_minor = 0_i64;
    let cat_txs: Vec<_> = cat_tx_ids
        .iter()
        .filter_map(|id| data.transactions.iter().find(|t| t.id == *id))
        .collect();

    let this_month = data.today.format("%Y-%m").to_string();
    for t in &cat_txs {
        let base_minor = conv.to_base(t).map(|m| m.minor().abs()).unwrap_or(0);
        total_minor += base_minor;
        if t.date.format("%Y-%m").to_string() == this_month {
            this_month_minor += base_minor;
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
    let tx_title = if app.categories_focus_tx {
        format!("Recent Transactions in this Category ({}) · ← Categories", cat_txs.len())
    } else if cat_txs.is_empty() {
        "Recent Transactions in this Category".into()
    } else {
        format!("Recent Transactions in this Category ({}) · → Scroll", cat_txs.len())
    };
    let tx_block = panel(theme, &tx_title);
    let tx_inner = tx_block.inner(tx_area);
    frame.render_widget(tx_block, tx_area);

    if cat_txs.is_empty() {
        frame.render_widget(
            Paragraph::new(Line::styled("No transactions categorized under this category.", theme.muted())),
            tx_inner,
        );
        return;
    }

    let max_rows = tx_inner.height as usize;
    scroll_window(app.category_tx_sel, cat_txs.len(), &mut app.category_tx_scroll, max_rows);

    let date_fmt = &app.config.formatting.date_format;
    for (row_idx, (i, t)) in cat_txs
        .iter()
        .enumerate()
        .skip(app.category_tx_scroll)
        .take(max_rows)
        .enumerate()
    {
        let row_area = Rect::new(tx_inner.x, tx_inner.y + row_idx as u16, tx_inner.width, 1);
        if app.categories_focus_tx && i == app.category_tx_sel {
            frame.render_widget(Block::new().style(theme.selected()), row_area);
        }
        let acc_name = data.account(t.account).map(|a| a.name.as_str()).unwrap_or("unknown");
        let date_str = format!("{}  ", format_date(t.date, date_fmt));
        let left = vec![
            Span::styled(date_str, theme.muted()),
            Span::styled(format!("{acc_name}  "), theme.muted()),
            Span::raw(ellipsize(&t.title, 24)),
        ];
        let amt_str = if is_private { "••••••".into() } else { t.amount.to_string() };
        frame.render_widget(
            Paragraph::new(split_line(
                left,
                vec![Span::styled(amt_str, theme.amount(t.amount.minor()))],
                tx_inner.width as usize,
            )),
            row_area,
        );
    }
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use walnut_core::model::{AccountKind, Flow, Icon, NewAccount, NewCategory, NewTransaction, Rgb, TxKind, TxStatus};
    use walnut_core::repo::{MemoryRepo, Repository};
    use walnut_core::{Currency, Money};

    use crate::app::{App, Tab};
    use crate::config::AppConfig;
    use crate::keymap::Keymap;

    #[test]
    fn categories_list_and_transactions_pane_scroll_in_collapsed_and_uncollapsed_views() {
        let mut repo = MemoryRepo::new();
        let today = NaiveDate::from_ymd_opt(2026, 6, 1).unwrap();
        let acct = repo
            .add_account(NewAccount {
                name: "Checking".into(),
                kind: AccountKind::Checking,
                currency: Currency::USD,
                opening_balance: Money::from_minor(0, Currency::USD),
                archived: false,
            })
            .unwrap();
        let parent = repo
            .add_category(NewCategory {
                name: "Parent".into(),
                parent: None,
                flow: Flow::Expense,
                icon: Icon::new("📁", '\u{f07b}', 'F'),
                color: Rgb(100, 150, 200),
                archived: false,
            })
            .unwrap();
        let child = repo
            .add_category(NewCategory {
                name: "Child".into(),
                parent: Some(parent.id),
                flow: Flow::Expense,
                icon: Icon::new("🏷️", '\u{f02b}', 'C'),
                color: Rgb(120, 160, 210),
                archived: false,
            })
            .unwrap();
        for i in 0..8 {
            repo.add_category(NewCategory {
                name: format!("Extra {i}"),
                parent: None,
                flow: Flow::Expense,
                icon: Icon::new("🏷️", '\u{f02b}', 'E'),
                color: Rgb(100, 100, 100),
                archived: false,
            })
            .unwrap();
        }
        for i in 0..15 {
            repo.add_transaction(NewTransaction {
                account: acct.id,
                category: Some(child.id),
                title: format!("Child Tx {i}"),
                note: String::new(),
                amount: Money::from_minor(-500, Currency::USD),
                date: today,
                kind: TxKind::Normal,
                status: TxStatus::Paid,
                rate_to_base: None,
                recurrence: None,
                tags: vec![],
                goal: None,
            })
            .unwrap();
        }

        let mut app = App::new_with_config(Box::new(repo), today, Keymap::default(), AppConfig::default()).unwrap();
        app.tab = Tab::Categories;
        let mut terminal = Terminal::new(TestBackend::new(100, 14)).unwrap();

        // Scroll category list past visible area
        for _ in 0..7 {
            app.move_selection(1);
        }
        terminal.draw(|f| super::draw(f, f.area(), &mut app)).unwrap();
        assert_eq!(app.category_sel, 7);
        assert!(app.category_scroll > 0);

        // Uncollapsed: select Child (index 1 under Parent) and scroll its transactions via Right/Down
        app.category_sel = 1;
        app.category_scroll = 0;
        app.change_value(1);
        assert!(app.categories_focus_tx);
        for _ in 0..10 {
            app.move_selection(1);
        }
        terminal.draw(|f| super::draw(f, f.area(), &mut app)).unwrap();
        assert_eq!(app.category_tx_sel, 10);
        assert!(app.category_tx_scroll > 0);
        app.change_value(-1);
        assert!(!app.categories_focus_tx);

        // Collapsed: collapse Parent, verify aggregated child txs are shown & scrollable
        app.category_sel = 0;
        app.category_tx_sel = 0;
        app.category_tx_scroll = 0;
        app.change_value(-1);
        assert!(app.collapsed_categories.contains(&parent.id));
        assert_eq!(app.selected_category_txs().len(), 15);
        app.categories_focus_tx = true;
        for _ in 0..10 {
            app.move_selection(1);
        }
        terminal.draw(|f| super::draw(f, f.area(), &mut app)).unwrap();
        assert_eq!(app.category_tx_sel, 10);
        assert!(app.category_tx_scroll > 0);
        app.change_value(-1);
        assert!(!app.categories_focus_tx);
    }
}
