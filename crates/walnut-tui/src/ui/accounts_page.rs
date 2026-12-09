//! Dedicated Accounts management page: accounts roster on the left,
//! and full account details, cashflow metrics, and transaction history on the right.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};
use walnut_core::model::{AccountKind, IconStyle, TxStatus};
use walnut_core::Money;

use super::{panel, split_line};
use crate::app::App;
use crate::fmt::{category_spans, ellipsize, format_date};

pub fn draw(frame: &mut Frame, area: Rect, app: &mut App) {
    let [list, detail] = Layout::horizontal([Constraint::Length(40), Constraint::Min(44)]).areas(area);
    draw_accounts_list(frame, list, app);
    draw_account_detail(frame, detail, app);
}

fn kind_icon(kind: AccountKind, style: IconStyle) -> &'static str {
    match style {
        IconStyle::Emoji => match kind {
            AccountKind::Cash => "💵",
            AccountKind::Checking => "💳",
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
            AccountKind::Savings => "◆",
            AccountKind::CreditCard => "▫",
            AccountKind::Investment => "▲",
            AccountKind::Loan => "⇄",
            AccountKind::Mortgage => "⌂",
            AccountKind::Other => "•",
        },
    }
}

fn draw_accounts_list(frame: &mut Frame, area: Rect, app: &mut App) {
    let show_archived = app.config.ui.show_archived_accounts;
    let is_private = app.config.ui.privacy_mode;
    let visible_ids: Vec<_> = app.visible_accounts().into_iter().map(|a| a.id).collect();
    let max_visible = {
        let block = panel(&app.theme, "");
        ((block.inner(area).height as usize) + 1) / 4
    };
    if max_visible > 0 && !visible_ids.is_empty() {
        let sel = app.account_sel.min(visible_ids.len() - 1);
        if sel < app.account_scroll {
            app.account_scroll = sel;
        } else if sel >= app.account_scroll + max_visible {
            app.account_scroll = sel + 1 - max_visible;
        }
    } else {
        app.account_scroll = 0;
    }

    let (theme, data) = (&app.theme, &app.data);
    let conv = data.converter();
    let title = format!(
        "Accounts · Sort: {} · Archived: {}",
        app.account_sort.label(),
        if show_archived { "Shown (v)" } else { "Hidden (v)" }
    );
    let block = panel(theme, &title);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if visible_ids.is_empty() {
        let empty = vec![
            Line::styled("No accounts found.", theme.muted()),
            Line::raw(""),
            Line::styled("Press 'a' to add a new account.", Style::new().fg(theme.accent)),
        ];
        frame.render_widget(Paragraph::new(empty), inner);
        return;
    }

    for (row_idx, (i, acct_id)) in visible_ids
        .iter()
        .enumerate()
        .skip(app.account_scroll)
        .take(max_visible)
        .enumerate()
    {
        let Some(account) = data.accounts.iter().find(|a| a.id == *acct_id) else {
            continue;
        };
        let y = inner.y + row_idx as u16 * 4;
        if y + 3 > inner.bottom() {
            break;
        }
        let item = Rect::new(inner.x, y, inner.width, 3);
        let selected = app.account_sel == i;
        if selected {
            frame.render_widget(Block::new().style(theme.selected()), item);
        }

        let balance = walnut_core::report::account_balance(account, &data.transactions);
        let icon = kind_icon(account.kind, data.settings.icon_style);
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

fn draw_account_detail(frame: &mut Frame, area: Rect, app: &mut App) {
    let Some(account) = app.selected_account().cloned() else {
        frame.render_widget(panel(&app.theme, "Account Details"), area);
        return;
    };
    let (theme, data) = (&app.theme, &app.data);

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
    let icon = kind_icon(account.kind, data.settings.icon_style);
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
    let balance = walnut_core::report::account_balance(&account, &data.transactions);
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
    let tx_title = if app.accounts_focus_tx {
        format!("Transactions in this Account ({}) · ← Accounts", linked_txs.len())
    } else if linked_txs.is_empty() {
        "Transactions in this Account".into()
    } else {
        format!("Transactions in this Account ({}) · → Scroll", linked_txs.len())
    };
    let tx_block = panel(theme, &tx_title);
    let tx_inner = tx_block.inner(tx_area);
    frame.render_widget(tx_block, tx_area);

    if linked_txs.is_empty() {
        frame.render_widget(
            Paragraph::new(Line::styled("No transactions recorded for this account.", theme.muted())),
            tx_inner,
        );
        return;
    }

    let max_rows = tx_inner.height as usize;
    if max_rows > 0 {
        let sel = app.account_tx_sel.min(linked_txs.len() - 1);
        if sel < app.account_tx_scroll {
            app.account_tx_scroll = sel;
        } else if sel >= app.account_tx_scroll + max_rows {
            app.account_tx_scroll = sel + 1 - max_rows;
        }
    } else {
        app.account_tx_scroll = 0;
    }

    let date_fmt = &app.config.formatting.date_format;
    for (row_idx, (i, t)) in linked_txs
        .iter()
        .enumerate()
        .skip(app.account_tx_scroll)
        .take(max_rows)
        .enumerate()
    {
        let row_area = Rect::new(tx_inner.x, tx_inner.y + row_idx as u16, tx_inner.width, 1);
        if app.accounts_focus_tx && i == app.account_tx_sel {
            frame.render_widget(Block::new().style(theme.selected()), row_area);
        }
        let date_str = format!("{}  ", format_date(t.date, date_fmt));
        let mut left = vec![Span::styled(date_str, theme.muted())];
        left.extend(category_spans(theme, data.category(t.category), data.settings.icon_style));
        left.push(Span::raw(format!("  {}", ellipsize(&t.title, 22))));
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
    use walnut_core::model::{AccountKind, NewAccount, NewTransaction, TxKind, TxStatus};
    use walnut_core::repo::{MemoryRepo, Repository};
    use walnut_core::{Currency, Money};

    use crate::app::{App, Tab};
    use crate::config::AppConfig;
    use crate::keymap::Keymap;

    #[test]
    fn accounts_list_and_transactions_pane_scroll_when_navigating() {
        let mut repo = MemoryRepo::new();
        let today = NaiveDate::from_ymd_opt(2026, 6, 1).unwrap();
        let mut first_id = None;
        for i in 0..8 {
            let acct = repo
                .add_account(NewAccount {
                    name: format!("Account {i}"),
                    kind: AccountKind::Checking,
                    currency: Currency::USD,
                    opening_balance: Money::from_minor(0, Currency::USD),
                    archived: false,
                })
                .unwrap();
            if i == 0 {
                first_id = Some(acct.id);
            }
        }
        let acct_id = first_id.unwrap();
        for i in 0..15 {
            repo.add_transaction(NewTransaction {
                account: acct_id,
                category: None,
                title: format!("Tx {i}"),
                note: String::new(),
                amount: Money::from_minor(-1000, Currency::USD),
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
        app.tab = Tab::Accounts;
        let mut terminal = Terminal::new(TestBackend::new(100, 18)).unwrap();

        // Scroll accounts list past visible area (~3 items fit in height 18)
        for _ in 0..5 {
            app.move_selection(1);
        }
        terminal.draw(|f| super::draw(f, f.area(), &mut app)).unwrap();
        assert_eq!(app.account_sel, 5);
        assert!(app.account_scroll > 0, "expected account_scroll > 0, got {}", app.account_scroll);

        // Return to Account 0 (which has 15 transactions), focus transactions pane, and scroll
        app.account_sel = 0;
        app.account_scroll = 0;
        app.change_value(1);
        assert!(app.accounts_focus_tx);
        for _ in 0..10 {
            app.move_selection(1);
        }
        terminal.draw(|f| super::draw(f, f.area(), &mut app)).unwrap();
        assert_eq!(app.account_tx_sel, 10);
        assert!(app.account_tx_scroll > 0, "expected account_tx_scroll > 0, got {}", app.account_tx_scroll);

        // Left returns focus to accounts list
        app.change_value(-1);
        assert!(!app.accounts_focus_tx);
    }
}
