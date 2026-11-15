//! Dedicated Accounts management page: accounts roster on the left,
//! and full account details, cashflow metrics, and transaction history on the right.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};
use walnut_core::model::{AccountKind, TxStatus};
use walnut_core::Money;

use super::{panel, split_line};
use crate::app::App;
use crate::fmt::{category_spans, ellipsize, format_date};

pub fn draw(frame: &mut Frame, area: Rect, app: &mut App) {
    let [list, detail] = Layout::horizontal([Constraint::Length(40), Constraint::Min(44)]).areas(area);
    draw_accounts_list(frame, list, app);
    draw_account_detail(frame, detail, app);
}

fn kind_icon(kind: AccountKind) -> &'static str {
    match kind {
        AccountKind::Cash => "💵",
        AccountKind::Checking => "💳",
        AccountKind::Savings => "🏦",
        AccountKind::CreditCard => "💳",
        AccountKind::Investment => "📈",
        AccountKind::Loan => "📑",
        AccountKind::Mortgage => "🏠",
        AccountKind::Other => "🏷️",
    }
}

fn draw_accounts_list(frame: &mut Frame, area: Rect, app: &App) {
    let (theme, data) = (&app.theme, &app.data);
    let conv = data.converter();
    let show_archived = app.config.ui.show_archived_accounts;
    let is_private = app.config.ui.privacy_mode;

    let title = format!(
        "Accounts · Sort: {} · Archived: {}",
        app.account_sort.label(),
        if show_archived { "Shown (v)" } else { "Hidden (v)" }
    );
    let block = panel(theme, &title);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if data.accounts.is_empty() {
        let empty = vec![
            Line::styled("No accounts found.", theme.muted()),
            Line::raw(""),
            Line::styled("Press 'a' to add a new account.", Style::new().fg(theme.accent)),
        ];
        frame.render_widget(Paragraph::new(empty), inner);
        return;
    }

    let mut visible: Vec<&walnut_core::model::Account> = data
        .accounts
        .iter()
        .filter(|a| show_archived || !a.archived)
        .collect();

    match app.account_sort {
        crate::app::AccountSort::Default => {}
        crate::app::AccountSort::BalanceDesc => {
            visible.sort_by_key(|a| {
                let bal = walnut_core::report::account_balance(a, &data.transactions);
                -conv.convert(bal).map(|m| m.minor()).unwrap_or(bal.minor())
            });
        }
        crate::app::AccountSort::Kind => {
            visible.sort_by_key(|a| format!("{:?}", a.kind));
        }
        crate::app::AccountSort::Name => {
            visible.sort_by_key(|a| a.name.to_lowercase());
        }
    }

    for (i, account) in visible.iter().enumerate() {
        let y = inner.y + i as u16 * 4;
        if y + 3 > inner.bottom() {
            break;
        }
        let item = Rect::new(inner.x, y, inner.width, 3);
        let selected = app.account_sel == i || data.accounts.get(app.account_sel).is_some_and(|a| a.id == account.id);
        if selected {
            frame.render_widget(Block::new().style(theme.selected()), item);
        }

        let balance = walnut_core::report::account_balance(account, &data.transactions);
        let icon = kind_icon(account.kind);
        let name_span = Span::styled(format!("{icon} {}", account.name), Style::new().add_modifier(Modifier::BOLD));
        let bal_span = if is_private {
            Span::styled("••••••", theme.muted())
        } else {
            Span::styled(balance.to_string(), theme.amount(balance.minor()))
        };
        frame.render_widget(
            Paragraph::new(split_line(vec![name_span], vec![bal_span], item.width as usize)),
            Rect::new(item.x, y, item.width, 1),
        );

        let conv_str = if is_private {
            String::new()
        } else if account.currency != conv.base {
            let base_equiv = conv.convert(balance).map(|m| m.to_string()).unwrap_or_else(|_| "-".into());
            format!("≈ {base_equiv}")
        } else {
            String::new()
        };

        let tx_count = data.transactions.iter().filter(|t| t.account == account.id).count();
        let status_str = if account.archived { " · (Archived)" } else { "" };
        let sub_left = vec![Span::styled(format!("{:?}{status_str} · {tx_count} txs", account.kind), theme.muted())];
        let sub_right = if conv_str.is_empty() { vec![] } else { vec![Span::styled(conv_str, theme.muted())] };

        frame.render_widget(
            Paragraph::new(split_line(sub_left, sub_right, item.width as usize)),
            Rect::new(item.x, y + 1, item.width, 1),
        );
    }
}

fn draw_account_detail(frame: &mut Frame, area: Rect, app: &App) {
    let (theme, data) = (&app.theme, &app.data);
    let Some(account) = data.accounts.get(app.account_sel) else {
        frame.render_widget(panel(theme, "Account Details"), area);
        return;
    };

    let title = format!("{} Details ({})", account.name, account.currency.code());
    let block = panel(theme, &title);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let [head, stats_area, tx_area] = Layout::vertical([
        Constraint::Length(2),
        Constraint::Length(4),
        Constraint::Min(8),
    ])
    .areas(inner);

    // Header line
    let icon = kind_icon(account.kind);
    let status = if account.archived { "Archived" } else { "Active" };
    let head_line = Line::from(vec![
        Span::styled(format!("{icon} Type: "), theme.muted()),
        Span::styled(format!("{:?}   ", account.kind), Style::new().add_modifier(Modifier::BOLD)),
        Span::styled("Currency: ", theme.muted()),
        Span::styled(format!("{} · {}   ", account.currency.code(), account.currency.info().name), Style::new().add_modifier(Modifier::BOLD)),
        Span::styled("Status: ", theme.muted()),
        Span::styled(status, if account.archived { theme.muted() } else { Style::new().fg(theme.good) }),
    ]);
    frame.render_widget(Paragraph::new(head_line), head);

    // Compute metrics
    let balance = walnut_core::report::account_balance(account, &data.transactions);
    let mut inflow_minor = 0_i64;
    let mut outflow_minor = 0_i64;
    let mut linked_txs = Vec::new();

    for t in &data.transactions {
        if t.account == account.id && t.status == TxStatus::Paid {
            if t.amount.minor() > 0 {
                inflow_minor += t.amount.minor();
            } else {
                outflow_minor += t.amount.minor().abs();
            }
            linked_txs.push(t);
        }
    }

    let inflow = Money::from_minor(inflow_minor, account.currency);
    let outflow = Money::from_minor(outflow_minor, account.currency);

    // 4 metric cards
    let stat_cells = Layout::horizontal([
        Constraint::Percentage(25),
        Constraint::Percentage(25),
        Constraint::Percentage(25),
        Constraint::Percentage(25),
    ]).split(stats_area);

    let is_private = app.config.ui.privacy_mode;
    let cards = [
        ("Opening Balance", if is_private { "••••••".into() } else { account.opening_balance.to_string() }, theme.muted()),
        ("Current Balance", if is_private { "••••••".into() } else { balance.to_string() }, theme.amount(balance.minor())),
        ("Total Inflow", if is_private { "••••••".into() } else { format!("+{inflow}") }, Style::new().fg(theme.good)),
        ("Total Outflow", if is_private { "••••••".into() } else { format!("-{outflow}") }, Style::new().fg(theme.warn)),
    ];

    for ((label, val, style), cell) in cards.iter().zip(stat_cells.iter()) {
        let p = Paragraph::new(vec![
            Line::styled(*label, theme.muted()),
            Line::styled(val.clone(), style.add_modifier(Modifier::BOLD)),
        ])
        .block(Block::new().style(theme.panel()));
        frame.render_widget(p, *cell);
    }

    // Transactions list for this account
    let tx_block = panel(theme, "Transactions in this Account");
    let tx_inner = tx_block.inner(tx_area);
    frame.render_widget(tx_block, tx_area);

    if linked_txs.is_empty() {
        frame.render_widget(
            Paragraph::new(Line::styled("No transactions recorded for this account.", theme.muted())),
            tx_inner,
        );
        return;
    }

    let mut lines = Vec::new();
    let date_fmt = &app.config.formatting.date_format;
    for t in linked_txs.iter().take(tx_inner.height as usize) {
        let date_str = format!("{}  ", format_date(t.date, date_fmt));
        let mut left = vec![Span::styled(date_str, theme.muted())];
        left.extend(category_spans(theme, data.category(t.category), data.settings.icon_style));
        left.push(Span::raw(format!("  {}", ellipsize(&t.title, 22))));
        let amt_str = if is_private { "••••••".into() } else { t.amount.to_string() };
        lines.push(split_line(
            left,
            vec![Span::styled(amt_str, theme.amount(t.amount.minor()))],
            tx_inner.width as usize,
        ));
    }
    frame.render_widget(Paragraph::new(lines), tx_inner);
}
