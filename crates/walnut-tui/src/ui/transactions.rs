//! The transactions screen: a filterable, searchable, scrollable table with a details pane.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Margin, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span, Text};
use ratatui::widgets::{Cell, Paragraph, Row, Scrollbar, ScrollbarOrientation, ScrollbarState, Table};
use walnut_core::model::{Transaction, TxKind, TxStatus};

use super::panel;
use crate::app::App;
use crate::fmt::{category_spans, describe_recurrence, ellipsize};

pub fn draw(frame: &mut Frame, area: Rect, app: &mut App) {
    if area.width >= 100 {
        let [list, rhs] = Layout::horizontal([Constraint::Min(60), Constraint::Length(38)]).areas(area);
        draw_list(frame, list, app);
        if rhs.height >= 14 {
            let [details, summary] = Layout::vertical([Constraint::Min(8), Constraint::Length(6)]).areas(rhs);
            draw_details(frame, details, app);
            draw_summary(frame, summary, app);
        } else {
            draw_details(frame, rhs, app);
        }
    } else {
        draw_list(frame, area, app);
    }
}

// ANCHOR: list
fn draw_list(frame: &mut Frame, area: Rect, app: &mut App) {
    let rows_data: Vec<Transaction> = app.visible_txs().into_iter().cloned().collect();
    let total = app.data.transactions.len();
    let theme = app.theme.clone();
    let icons = app.data.settings.icon_style;

    let block = panel(&theme, "Transactions");
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let [bar, table_area] = Layout::vertical([Constraint::Length(1), Constraint::Min(2)]).areas(inner);

    // filter / sort / search / counts line
    let chip_style = |active: bool| -> Style {
        if !active {
            Style::new().fg(theme.accent).add_modifier(Modifier::BOLD)
        } else if theme.colour {
            Style::new().fg(theme.bg).bg(theme.accent).add_modifier(Modifier::BOLD)
        } else {
            Style::new().add_modifier(Modifier::REVERSED | Modifier::BOLD)
        }
    };
    let make_chip = |label: String, active: bool| -> Span<'static> {
        let text = if active && theme.colour {
            format!(" {label} ")
        } else if active {
            format!("[{label}]")
        } else {
            label
        };
        Span::styled(text, chip_style(active))
    };

    let mut spans = vec![Span::styled(" filter ", theme.muted())];
    let mut chip_hits: Vec<(u16, u16, crate::app::TxChipKind)> = Vec::new();
    let mut push_chip = |spans: &mut Vec<Span<'static>>, label: String, active: bool, kind: crate::app::TxChipKind| {
        let start_x = bar.x + Line::from(spans.clone()).width() as u16;
        let sp = make_chip(label, active);
        let w = sp.width() as u16;
        spans.push(sp);
        if w > 0 {
            chip_hits.push((start_x, w, kind));
        }
    };

    let flow_active = app.tx.filter != crate::app::FlowFilter::All;
    push_chip(&mut spans, app.tx.filter.label().to_string(), flow_active, crate::app::TxChipKind::Flow);

    if let Some(aid) = app.tx.account_filter {
        spans.push(Span::raw(" "));
        let name = app.data.account(aid).map_or("account", |a| a.name.as_str());
        push_chip(&mut spans, format!("acct:{name} ×"), true, crate::app::TxChipKind::Account);
    }
    if !app.tx.category_filter.is_empty() {
        spans.push(Span::raw(" "));
        let label = if app.tx.category_filter.len() == 1 {
            let name = app.data.category(Some(app.tx.category_filter[0])).map_or("cat", |c| c.name.as_str());
            format!("cat:{name} ×")
        } else {
            format!("cats:{} ×", app.tx.category_filter.len())
        };
        push_chip(&mut spans, label, true, crate::app::TxChipKind::Category);
    }
    if let Some(gid) = app.tx.goal_filter {
        spans.push(Span::raw(" "));
        let name = app.data.goals.iter().find(|g| g.id == gid).map_or("goal", |g| g.name.as_str());
        push_chip(&mut spans, format!("goal:{name} ×"), true, crate::app::TxChipKind::Goal);
    }
    if let Some((start, end)) = app.tx.date_range {
        spans.push(Span::raw(" "));
        push_chip(&mut spans, format!("{start}..{end} ×"), true, crate::app::TxChipKind::DateRange);
    }
    if let Some(ids) = &app.tx.tx_id_filter {
        spans.push(Span::raw(" "));
        push_chip(&mut spans, format!("txs:{} ×", ids.len()), true, crate::app::TxChipKind::TxIds);
    }

    spans.push(Span::styled(" │ ", theme.muted()));
    push_chip(
        &mut spans,
        app.tx.sort.label().to_string(),
        app.tx.sort != crate::app::TxSort::DateDesc,
        crate::app::TxChipKind::Sort,
    );

    spans.push(Span::styled(" │ search ", theme.muted()));
    let search_text = app.tx.search.value().to_string();
    let cursor_x = bar.x + Line::from(spans.clone()).width() as u16 + app.tx.search.view(30).1 as u16;
    spans.push(Span::styled(
        if search_text.is_empty() && !app.tx.searching { "(press /)".to_string() } else { search_text },
        if app.tx.searching { Style::new().add_modifier(Modifier::UNDERLINED) } else { Style::new() },
    ));
    let marked = app.tx.marked.len();
    spans.push(Span::styled(format!(" │ {} of {total}", rows_data.len()), theme.muted()));
    if marked > 0 {
        spans.push(Span::styled(
            format!(" │ {marked} marked"),
            Style::new().fg(theme.accent).add_modifier(Modifier::BOLD),
        ));
        spans.push(Span::styled(" (Esc)", theme.muted()));
    }
    for (x, w, kind) in chip_hits {
        if x < bar.right() {
            app.hits.tx_chips.push((Rect::new(x, bar.y, w.min(bar.right() - x), 1), kind));
        }
    }
    frame.render_widget(Paragraph::new(Line::from(spans)), bar);
    if app.tx.searching {
        frame.set_cursor_position((cursor_x, bar.y));
    }

    let header = Row::new(["", "Date", "Category", "Title", "Account", "Amount"])
        .style(theme.muted().add_modifier(Modifier::BOLD));
    let rows: Vec<Row> = rows_data
        .iter()
        .map(|t| {
            let marker = if app.tx.marked.contains(&t.id) {
                Span::styled("●", Style::new().fg(theme.accent))
            } else if t.recurrence.is_some() {
                Span::styled("↻", Style::new().fg(theme.accent))
            } else if t.status == TxStatus::Upcoming {
                Span::styled("◷", theme.muted())
            } else {
                Span::raw(" ")
            };
            let account = app.data.account(t.account).map_or("?", |a| a.name.as_str()).to_string();
            let row = Row::new(vec![
                Cell::from(marker),
                Cell::from(t.date.format("%d %b %y").to_string()),
                Cell::from(Line::from(category_spans(&theme, app.data.category(t.category), icons))),
                Cell::from(ellipsize(&t.title, 28)),
                Cell::from(account),
                Cell::from(Text::from(Line::styled(t.amount.to_string(), theme.amount(t.amount.minor()))).right_aligned()),
            ]);
            if t.status == TxStatus::Upcoming { row.style(theme.muted()) } else { row }
        })
        .collect();
    let widths = [
        Constraint::Length(2),
        Constraint::Length(9),
        Constraint::Length(17),
        Constraint::Min(14),
        Constraint::Length(11),
        Constraint::Length(14),
    ];
    let table = Table::new(rows, widths).header(header).column_spacing(1).row_highlight_style(theme.selected());
    frame.render_stateful_widget(table, table_area, &mut app.tx.table);
    app.hits.tx_rows = Some(Rect::new(table_area.x, table_area.y + 1, table_area.width, table_area.height.saturating_sub(1)));

    let mut scroll = ScrollbarState::new(rows_data.len()).position(app.tx.table.selected().unwrap_or(0));
    frame.render_stateful_widget(
        Scrollbar::new(ScrollbarOrientation::VerticalRight).begin_symbol(None).end_symbol(None),
        area.inner(Margin { vertical: 1, horizontal: 0 }),
        &mut scroll,
    );
}
// ANCHOR_END: list

fn draw_details(frame: &mut Frame, area: Rect, app: &App) {
    let (theme, data) = (&app.theme, &app.data);
    let block = panel(theme, "Details");
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let Some(tx) = app.selected_tx() else {
        frame.render_widget(Paragraph::new(Line::styled("Nothing selected", theme.muted())), inner);
        return;
    };
    let label = |s: &str| Span::styled(format!("{s:<9}"), theme.muted());
    let mut lines = vec![
        Line::styled(tx.title.clone(), Style::new().add_modifier(Modifier::BOLD)),
        Line::styled(tx.amount.to_string(), theme.amount(tx.amount.minor()).add_modifier(Modifier::BOLD)),
    ];
    let conv = data.converter();
    if tx.currency() != conv.base {
        // 1. Purchase rate conversion
        if let Some(purchase_rate) = tx.rate_to_base {
            let at_purchase = tx.amount.convert(conv.base, purchase_rate, walnut_core::Rounding::HalfUp);
            if let Ok(amt) = at_purchase {
                lines.push(Line::from(vec![
                    Span::styled("At purchase: ", theme.muted()),
                    Span::styled(format!("≈ {amt} "), Style::new().fg(theme.accent)),
                    Span::styled(format!("(@ {})", purchase_rate.round_dp(4)), theme.muted()),
                ]));
            }
        }

        // 2. Today's live rate conversion
        if let Some(live_rate) = data.rates.rate(tx.currency(), conv.base) {
            let today_amt = data.rates.convert(tx.amount, conv.base, walnut_core::Rounding::HalfUp);
            if let Ok(amt) = today_amt {
                let diff_note = if let Some(purchase_rate) = tx.rate_to_base {
                    if let Ok(p_amt) = tx.amount.convert(conv.base, purchase_rate, walnut_core::Rounding::HalfUp) {
                        let diff_minor = amt.minor() - p_amt.minor();
                        let sign = if diff_minor > 0 { "+" } else { "" };
                        format!(" ({sign}{})", walnut_core::Money::from_minor(diff_minor, conv.base))
                    } else {
                        String::new()
                    }
                } else {
                    String::new()
                };

                lines.push(Line::from(vec![
                    Span::styled("Today's rate: ", theme.muted()),
                    Span::styled(format!("≈ {amt}"), Style::new().add_modifier(Modifier::BOLD)),
                    Span::styled(diff_note, theme.muted()),
                ]));
                lines.push(Line::styled(format!("1 {} = {} {}", tx.currency(), live_rate.round_dp(4), conv.base), theme.muted()));
            }
        } else {
            lines.push(Line::styled("no live exchange rate available", Style::new().fg(theme.warn)));
        }
    }
    lines.push(Line::raw(""));
    lines.push(Line::from(vec![label("Date"), Span::raw(tx.date.format("%a %-d %b %Y").to_string())]));
    let account = data.account(tx.account).map_or("?".to_string(), |a| format!("{} ({})", a.name, a.currency));
    lines.push(Line::from(vec![label("Account"), Span::raw(account)]));
    let mut cat = vec![label("Category")];
    cat.extend(category_spans(theme, data.category(tx.category), data.settings.icon_style));
    lines.push(Line::from(cat));
    let kind = match (tx.kind, &tx.recurrence) {
        (_, Some(r)) => format!("Recurring ({})", describe_recurrence(r)),
        (TxKind::Normal, None) => "One-off".to_string(),
        (k, None) => format!("{k:?}"),
    };
    lines.push(Line::from(vec![label("Kind"), Span::raw(kind)]));
    let status = match tx.status {
        TxStatus::Paid => "Paid".to_string(),
        TxStatus::Upcoming => format!("Upcoming, in {} days", (tx.date - data.today).num_days()),
    };
    lines.push(Line::from(vec![label("Status"), Span::raw(status)]));
    if !tx.note.is_empty() {
        lines.push(Line::from(vec![label("Note"), Span::raw(tx.note.clone())]));
    }
    if !tx.tags.is_empty() {
        lines.push(Line::from(vec![label("Tags"), Span::raw(tx.tags.join(", "))]));
    }
    if let Some(goal) = tx.goal.and_then(|g| data.goals.iter().find(|x| x.id == g)) {
        lines.push(Line::from(vec![label("Goal"), Span::raw(goal.name.clone())]));
    }
    frame.render_widget(Paragraph::new(lines).wrap(ratatui::widgets::Wrap { trim: true }), inner);
}

fn draw_summary(frame: &mut Frame, area: Rect, app: &App) {
    let (theme, data) = (&app.theme, &app.data);
    let conv = data.converter();
    let marked_mode = !app.tx.marked.is_empty();
    let txs: Vec<&Transaction> = if marked_mode {
        data.transactions
            .iter()
            .filter(|t| app.tx.marked.contains(&t.id))
            .collect()
    } else {
        app.visible_txs()
    };

    let title = if marked_mode {
        format!("Selected ({} marked)", txs.len())
    } else {
        format!("Summary ({} shown)", txs.len())
    };
    let block = panel(theme, &title);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let mut income_minor: i64 = 0;
    let mut expense_minor: i64 = 0;
    for tx in &txs {
        let base_amt = conv.to_base(tx).unwrap_or(tx.amount);
        if base_amt.minor() >= 0 {
            income_minor = income_minor.saturating_add(base_amt.minor());
        } else {
            expense_minor = expense_minor.saturating_add(base_amt.minor());
        }
    }
    let net_minor = income_minor.saturating_add(expense_minor);
    let mask = |m: walnut_core::Money| {
        if app.config.ui.privacy_mode {
            "••••".to_string()
        } else {
            m.to_string()
        }
    };
    let income = walnut_core::Money::from_minor(income_minor, conv.base);
    let expense = walnut_core::Money::from_minor(expense_minor, conv.base);
    let net = walnut_core::Money::from_minor(net_minor, conv.base);

    let lines = vec![
        super::split_line(
            vec![Span::styled("Income", theme.muted())],
            vec![Span::styled(mask(income), theme.amount(income_minor))],
            inner.width as usize,
        ),
        super::split_line(
            vec![Span::styled("Expense", theme.muted())],
            vec![Span::styled(mask(expense), theme.amount(expense_minor))],
            inner.width as usize,
        ),
        super::split_line(
            vec![Span::styled("Net", Style::new().add_modifier(Modifier::BOLD))],
            vec![Span::styled(mask(net), theme.amount(net_minor).add_modifier(Modifier::BOLD))],
            inner.width as usize,
        ),
    ];
    frame.render_widget(Paragraph::new(lines), inner);
}
