//! Drawing. `draw` is called once per frame; it only *reads* the app (plus a few cached
//! rectangles for mouse hit-testing) and paints widgets into the frame.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Paragraph};

use crate::app::{App, Overlay, Tab, ToastKind};
use crate::theme::Theme;

pub mod accounts_page;
pub mod budgets;
pub mod categories_page;
pub mod dashboard;
pub mod goals;
pub mod overlays;
pub mod reports;
pub mod settings;
pub mod transactions;

// ANCHOR: panel
/// A rounded, titled box: the building block of every screen.
/// Adjust `scroll` so `selected` stays within `[scroll, scroll + max_visible)`.
pub fn scroll_window(selected: usize, len: usize, scroll: &mut usize, max_visible: usize) {
    if max_visible == 0 || len == 0 {
        *scroll = 0;
        return;
    }
    let sel = selected.min(len - 1);
    if sel < *scroll {
        *scroll = sel;
    } else if sel >= *scroll + max_visible {
        *scroll = sel + 1 - max_visible;
    }
}

pub fn panel<'a>(theme: &Theme, title: &str) -> Block<'a> {
    panel_with(theme, Line::from(vec![Span::raw(" "), Span::styled(title.to_string(), theme.title()), Span::raw(" ")]))
}

/// Like `panel`, but with a title you styled yourself (for legends inside the title).
pub fn panel_with<'a>(theme: &Theme, title: Line<'a>) -> Block<'a> {
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(theme.border))
        .title(title)
        .style(theme.panel())
}

/// Put `left` at the start of the line and `right` at the end, padding in between.
pub fn split_line<'a>(left: Vec<Span<'a>>, right: Vec<Span<'a>>, width: usize) -> Line<'a> {
    let used = Line::from(left.clone()).width() + Line::from(right.clone()).width();
    let gap = width.saturating_sub(used).max(1);
    let mut spans = left;
    spans.push(Span::raw(" ".repeat(gap)));
    spans.extend(right);
    Line::from(spans)
}

/// A rectangle of the given size centred in `area` (clamped to fit).
pub fn centered(area: Rect, width: u16, height: u16) -> Rect {
    let w = width.min(area.width);
    let h = height.min(area.height);
    Rect::new(area.x + (area.width - w) / 2, area.y + (area.height - h) / 2, w, h)
}
// ANCHOR_END: panel

// ANCHOR: draw
pub fn draw(frame: &mut Frame, app: &mut App) {
    let area = frame.area();
    frame.render_widget(Block::new().style(app.theme.base()), area);
    let [header, body, footer] =
        Layout::vertical([Constraint::Length(1), Constraint::Min(0), Constraint::Length(1)]).areas(area);

    draw_header(frame, header, app);
    app.hits.tx_rows = None;
    app.hits.tx_chips.clear();
    match app.tab {
        Tab::Dashboard => dashboard::draw(frame, body, app),
        Tab::Transactions => transactions::draw(frame, body, app),
        Tab::Accounts => accounts_page::draw(frame, body, app),
        Tab::Categories => categories_page::draw(frame, body, app),
        Tab::Budgets => budgets::draw(frame, body, app),
        Tab::Goals => goals::draw(frame, body, app),
        Tab::Reports => reports::draw(frame, body, app),
        Tab::Settings => settings::draw(frame, body, app),
    }
    draw_footer(frame, footer, app);

    match &app.overlay {
        Overlay::None => {}
        Overlay::Help => overlays::help(frame, area, app),
        Overlay::Palette(p) => overlays::palette(frame, area, app, p),
        Overlay::Confirm(c) => overlays::confirm(frame, area, app, c),
        Overlay::CategoryPicker(p) => overlays::category_picker(frame, area, app, p),
        Overlay::Form(form) => crate::ui::overlays::form(frame, area, app, form),
        Overlay::AccountForm(form) => crate::ui::overlays::account_form(frame, area, app, form),
        Overlay::CategoryForm(form) => crate::ui::overlays::category_form(frame, area, app, form),
        Overlay::BudgetForm(form) => crate::ui::overlays::budget_form(frame, area, app, form),
        Overlay::GoalForm(form) => crate::ui::overlays::goal_form(frame, area, app, form),
        Overlay::FilePicker(fp, _) => overlays::file_picker(frame, area, app, fp),
        Overlay::QuickAdd(input) => overlays::quick_add(frame, area, app, input),
        Overlay::ThemePicker(tp) => overlays::theme_picker(frame, area, app, tp),
    }
}
// ANCHOR_END: draw

fn draw_header(frame: &mut Frame, area: Rect, app: &mut App) {
    let theme = &app.theme;
    let brand = " 🌰 Walnut ";
    let net = walnut_core::report::net_worth(&app.data.accounts, &app.data.transactions, &app.data.converter());
    let right = if app.config.ui.privacy_mode {
        " net worth •••••• ".to_string()
    } else {
        format!(" net worth {net} ")
    };

    let mut spans = vec![Span::styled(brand, theme.title())];
    let mut x = area.x + Line::from(brand).width() as u16;
    let compact = area.width < 130;
    app.hits.tabs.clear();
    for (i, tab) in Tab::ALL.iter().enumerate() {
        let title = if compact { tab.short_title() } else { tab.title() };
        let label = format!(" {} {} ", i + 1, title);
        let width = Line::from(label.as_str()).width() as u16;
        let style = if *tab == app.tab {
            if theme.colour {
                Style::new().fg(theme.bg).bg(theme.accent).add_modifier(Modifier::BOLD)
            } else {
                Style::new().add_modifier(Modifier::REVERSED | Modifier::BOLD)
            }
        } else {
            theme.muted()
        };
        app.hits.tabs.push((Rect::new(x, area.y, width, 1), *tab));
        spans.push(Span::styled(label, style));
        x += width;
    }
    let alerts = app.status_alerts();
    let mut alert_parts = Vec::new();
    if let Some(due) = &alerts.due_recurring {
        alert_parts.push(format!("{} due", due.count));
    }
    if !alerts.budgets.is_empty() {
        let label = if alerts.budgets.len() == 1 { "budget" } else { "budgets" };
        alert_parts.push(format!("{} {label}", alerts.budgets.len()));
    }
    let alert_badge = if alert_parts.is_empty() {
        String::new()
    } else {
        format!(" ⚠ {} ", alert_parts.join(" · "))
    };
    let alert_width = Line::from(alert_badge.as_str()).width();
    let right_width = Line::from(right.as_str()).width();
    let used = Line::from(spans.clone()).width();
    let avail = (area.width as usize).saturating_sub(used + right_width);
    if !alert_badge.is_empty() && avail > alert_width {
        spans.push(Span::raw(" ".repeat(avail - alert_width)));
        let alert_color = if alerts.budgets.iter().any(|b| b.over) { theme.bad } else { theme.warn };
        spans.push(Span::styled(alert_badge, Style::new().fg(alert_color).add_modifier(Modifier::BOLD)));
    } else {
        spans.push(Span::raw(" ".repeat(avail)));
    }
    spans.push(Span::styled(right, Style::new().fg(theme.text).add_modifier(Modifier::BOLD)));
    frame.render_widget(Paragraph::new(Line::from(spans)).style(theme.panel()), area);
}

fn draw_footer(frame: &mut Frame, area: Rect, app: &App) {
    let theme = &app.theme;
    if let Some(toast) = &app.toast {
        let colour = if toast.kind == ToastKind::Error { theme.bad } else { theme.good };
        let style = if theme.colour {
            Style::new().fg(theme.bg).bg(colour).add_modifier(Modifier::BOLD)
        } else {
            Style::new().add_modifier(Modifier::REVERSED)
        };
        frame.render_widget(Paragraph::new(format!(" {} ", toast.text)).style(style), area);
        return;
    }
    let hint = |keys: &str, what: &str| -> Vec<Span<'static>> {
        vec![
            Span::styled(format!(" {keys} "), Style::new().fg(theme.accent).add_modifier(Modifier::BOLD)),
            Span::styled(format!("{what} "), theme.muted()),
        ]
    };
    let mut common: Vec<(&str, &str)> = vec![("1-8", "tabs")];
    if matches!(app.tab, Tab::Dashboard | Tab::Transactions) {
        common.push(("a", "add"));
        common.push(("T", "transfer"));
    }
    common.extend([("/", "search"), (":", "commands"), ("?", "help"), ("q", "quit")]);

    let tab_specific: &[(&str, &str)] = match app.tab {
        Tab::Transactions if !app.tx.marked.is_empty() => &[
            ("c", "categorize"), ("p", "paid"), ("d", "delete"), ("esc", "clear"), ("space", "toggle"),
        ],
        Tab::Transactions => &[("j/k", "move"), ("e", "edit"), ("d", "delete"), ("space", "mark"), ("f", "filter"), ("p", "pay")],
        Tab::Accounts => &[("j/k", "select"), ("←/→", "pane"), ("a", "add account"), ("e", "edit"), ("d", "delete"), ("s", "sort"), ("v", "archived")],
        Tab::Categories => &[("j/k", "select"), ("←/→", "pane"), ("space", "expand/collapse"), ("a", "add category"), ("e", "edit"), ("d", "delete"), ("v", "archived")],
        Tab::Budgets => &[("j/k", "select"), ("a", "add budget"), ("e", "edit"), ("d", "delete"), ("v", "archived")],
        Tab::Goals => &[("j/k", "select"), ("a", "add goal"), ("e", "edit"), ("d", "delete"), ("v", "archived")],
        Tab::Reports => &[("←/→", "range"), ("f", "forecast")],
        Tab::Settings => &[("j/k", "row"), ("←/→", "change"), ("enter", "refresh rates")],
        Tab::Dashboard => &[("←/→", "select account"), ("e", "edit account"), ("f", "forecast")],
    };
    // Show as many hints as fit: the common ones come first, the tab-specific ones fill the rest.
    let mut spans: Vec<Span> = Vec::new();
    let mut used = 0;
    for (k, w) in common.iter().chain(tab_specific.iter()) {
        let hint_spans = hint(k, w);
        let width = Line::from(hint_spans.clone()).width();
        if used + width > area.width as usize {
            break;
        }
        used += width;
        spans.extend(hint_spans);
    }
    frame.render_widget(Paragraph::new(Line::from(spans)).style(theme.panel()), area);
}
