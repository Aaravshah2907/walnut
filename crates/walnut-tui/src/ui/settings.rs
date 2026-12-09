//! Settings: theme, base currency, icon style, and the exchange-rate status with the
//! attribution the rate service requires.

use chrono::Utc;
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};
use walnut_core::model::IconStyle;
use walnut_core::rates::{ATTRIBUTION_TEXT, ATTRIBUTION_URL};
use walnut_core::{Currency, Rounding};

use super::{panel, scroll_window};
use crate::app::App;
use crate::fmt::category_spans;

pub fn draw(frame: &mut Frame, area: Rect, app: &mut App) {
    let (theme, data) = (&app.theme, &app.data);
    let [left, right] = Layout::horizontal([Constraint::Length(56), Constraint::Min(30)]).areas(area);

    // ---- editable settings
    let block = panel(theme, "Settings");
    let inner = block.inner(left);
    frame.render_widget(block, left);
    let base = data.settings.base_currency;
    let icon_name = match data.settings.icon_style {
        IconStyle::Emoji => "Emoji",
        IconStyle::Nerd => "Nerd Font",
        IconStyle::Symbol => "Plain symbols",
    };
    let rates_note = match data.rates.fetched_at() {
        Some(at) => {
            let hours = (Utc::now() - at).num_hours();
            format!("updated {hours} h ago{}", if data.rates.is_stale(Utc::now()) { " (stale)" } else { "" })
        }
        None => "demo rates (never fetched)".to_string(),
    };
    let def_acc = app.config.general.default_account.clone().unwrap_or_else(|| "None".into());
    let def_cat = app.config.general.default_category.clone().unwrap_or_else(|| "None".into());
    let def_flow = app.config.general.default_flow.clone().unwrap_or_else(|| "expense".into());
    let date_fmt = app.config.formatting.date_format.clone();
    let priv_mode = if app.config.ui.privacy_mode { "Enabled (Masked)" } else { "Disabled" };
    let arch_mode = if app.config.ui.show_archived_accounts { "Shown" } else { "Hidden" };
    let fiscal_month = match app.config.general.fiscal_year_start.unwrap_or(1) {
        1 => "January (1)", 2 => "February (2)", 3 => "March (3)", 4 => "April (4)",
        5 => "May (5)", 6 => "June (6)", 7 => "July (7)", 8 => "August (8)",
        9 => "September (9)", 10 => "October (10)", 11 => "November (11)", 12 => "December (12)",
        _ => "January (1)",
    };

    let rows: [(&str, String, bool); 11] = [
        ("Theme", data.settings.theme.clone(), true),
        ("Base currency", format!("{} · {}", base, base.info().name), true),
        ("Icon style", icon_name.to_string(), true),
        ("Exchange rates", if app.refreshing { "refreshing...".into() } else { format!("press Enter · {rates_note}") }, false),
        ("Default account", def_acc, true),
        ("Default category", def_cat, true),
        ("Default flow type", def_flow, true),
        ("Date format", date_fmt, true),
        ("Privacy mode (F2/P)", priv_mode.to_string(), true),
        ("Archived accounts (v)", arch_mode.to_string(), true),
        ("Fiscal year start", fiscal_month.to_string(), true),
    ];
    let max_rows = (inner.height as usize) / 2;
    scroll_window(app.settings_sel, rows.len(), &mut app.settings_scroll, max_rows);

    let mut rendered_rows = 0_u16;
    for (row_idx, (i, (label, value, cyclic))) in rows
        .iter()
        .enumerate()
        .skip(app.settings_scroll)
        .take(max_rows)
        .enumerate()
    {
        let y = inner.y + row_idx as u16 * 2;
        if y + 1 >= inner.bottom() {
            break;
        }
        rendered_rows += 1;
        let item = Rect::new(inner.x, y, inner.width, 2);
        if i == app.settings_sel {
            frame.render_widget(Block::new().style(theme.selected()), item);
        }
        frame.render_widget(Paragraph::new(Line::styled(*label, theme.muted())), Rect::new(item.x + 1, y, item.width, 1));
        let spans = if *cyclic {
            vec![Span::styled("◀ ", theme.muted()), Span::styled(value.clone(), Style::new().add_modifier(Modifier::BOLD)), Span::styled(" ▶", theme.muted())]
        } else {
            vec![Span::styled(value.clone(), Style::new().add_modifier(Modifier::BOLD))]
        };
        frame.render_widget(Paragraph::new(Line::from(spans)), Rect::new(item.x + 1, y + 1, item.width, 1));
    }
    // live icon preview
    let py = inner.y + rendered_rows * 2 + 1;
    if py + 1 < inner.bottom() {
        frame.render_widget(Paragraph::new(Line::styled("Icon preview", theme.muted())), Rect::new(inner.x + 1, py, inner.width, 1));
        let mut preview: Vec<Span> = Vec::new();
        for (cat, _) in data.category_tree().into_iter().filter(|(c, d)| *d == 0 && c.parent.is_none()).take(5) {
            preview.extend(category_spans(theme, Some(cat), data.settings.icon_style));
            preview.push(Span::raw("   "));
        }
        frame.render_widget(Paragraph::new(Line::from(preview)), Rect::new(inner.x + 1, py + 1, inner.width, 1));
        if data.settings.icon_style == IconStyle::Nerd && py + 2 < inner.bottom() {
            frame.render_widget(
                Paragraph::new(Line::styled("Nerd Font icons need a patched font in your terminal.", theme.muted())),
                Rect::new(inner.x + 1, py + 2, inner.width, 1),
            );
        }
    }

    // Terminal Mascot Graphic (24-bit half-block pixel display)
    let mascot_y = py + 3;
    if inner.bottom() > mascot_y + 5 {
        frame.render_widget(
            Paragraph::new(Line::styled("Mascot Graphic (ANSI Half-Block Pixel Display)", theme.muted())),
            Rect::new(inner.x + 1, mascot_y, inner.width, 1),
        );
        let graphic_rect = Rect::new(inner.x + 2, mascot_y + 1, 18, 5);
        frame.render_widget(crate::widgets::graphic::TerminalGraphic::chestnut(theme.accent), graphic_rect);
    }

    // ---- exchange rates
    let block = panel(theme, "Exchange rates");
    let inner = block.inner(right);
    frame.render_widget(block, right);
    let mut lines = vec![
        Line::from(vec![Span::styled("Base       ", theme.muted()), Span::raw(data.rates.base().to_string())]),
        Line::from(vec![Span::styled("Status     ", theme.muted()), Span::raw(rates_note)]),
        Line::raw(""),
        Line::styled(format!("1 {base} ="), theme.muted()),
    ];

    let currencies_to_show: Vec<Currency> = if let Some(ref list) = app.config.general.displayed_currencies {
        list.iter()
            .filter_map(|code| Currency::from_code(code).ok())
            .filter(|c| *c != base)
            .collect()
    } else {
        Currency::all().filter(|c| *c != base).collect()
    };

    for c in currencies_to_show {
        if let Some(rate) = data.rates.rate(base, c) {
            let example = data.rates.convert(walnut_core::Money::from_minor(10_i64.pow(base.minor_units()), base), c, Rounding::HalfUp);
            lines.push(Line::from(vec![
                Span::styled(format!("  {c}  "), Style::new().add_modifier(Modifier::BOLD)),
                Span::raw(format!("{:<12}", rate.round_dp(4).to_string())),
                Span::styled(example.map(|m| m.to_string()).unwrap_or_default(), theme.muted()),
            ]));
        }
    }
    let credit_y = inner.bottom().saturating_sub(2);
    frame.render_widget(Paragraph::new(lines), Rect::new(inner.x, inner.y, inner.width, inner.height.saturating_sub(3)));
    frame.render_widget(
        Paragraph::new(vec![
            Line::styled(ATTRIBUTION_TEXT, Style::new().fg(theme.accent)),
            Line::styled(ATTRIBUTION_URL, theme.muted()),
        ]),
        Rect::new(inner.x, credit_y, inner.width, 2),
    );
}
