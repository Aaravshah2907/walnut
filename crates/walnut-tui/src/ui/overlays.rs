//! Modal overlays: help, command palette, confirm dialog, category picker and the transaction form.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear, Paragraph};

use super::{centered, panel, split_line};
use crate::app::{App, CategoryPicker, Confirm, PaletteState, ThemePickerState};
use crate::fmt::category_spans;
use crate::form::{Field, Form};
use crate::keymap::Action;

pub fn help(frame: &mut Frame, area: Rect, app: &App) {
    let theme = &app.theme;
    let rows = app.keymap.help_rows();
    let rect = centered(area, 74, (rows.len() as u16 + 6).min(area.height));
    frame.render_widget(Clear, rect);
    let block = panel(theme, "Help — press any key to close");
    let inner = block.inner(rect);
    frame.render_widget(block, rect);
    let lines: Vec<Line> = rows
        .iter()
        .map(|(keys, what)| {
            Line::from(vec![
                Span::styled(format!(" {keys:<24}"), Style::new().fg(theme.accent).add_modifier(Modifier::BOLD)),
                Span::raw(what.to_string()),
            ])
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), inner);
    let _ = Action::Quit;
}

// ANCHOR: palette
pub fn palette(frame: &mut Frame, area: Rect, app: &App, p: &PaletteState) {
    let theme = &app.theme;
    let matches = app.palette_matches_in(p.scope, p.query.value());
    let rect = centered(area, 62.min(area.width), 16.min(area.height));
    frame.render_widget(Clear, rect);
    let base_title = match p.scope {
        Some(group) => format!("Command palette › {}", group.title()),
        None => "Command palette".to_string(),
    };
    let title = if matches.is_empty() {
        base_title
    } else {
        format!("{base_title} ({}/{})", p.selected + 1, matches.len())
    };
    let block = panel(theme, &title);
    let inner = block.inner(rect);
    frame.render_widget(block, rect);
    let [input, list] = Layout::vertical([Constraint::Length(2), Constraint::Min(1)]).areas(inner);
    let (shown, cursor) = p.query.view(input.width.saturating_sub(4) as usize);
    frame.render_widget(
        Paragraph::new(Line::from(vec![Span::styled(" › ", Style::new().fg(theme.accent)), Span::raw(shown)])),
        input,
    );
    frame.set_cursor_position((input.x + 3 + cursor as u16, input.y));
    let visible = list.height as usize;
    let start = if p.selected >= visible && visible > 0 {
        p.selected + 1 - visible
    } else {
        0
    };
    let max_text = list.width.saturating_sub(3) as usize;
    for (row_idx, (i, (name, _))) in matches.iter().enumerate().skip(start).take(visible).enumerate() {
        let row = Rect::new(list.x, list.y + row_idx as u16, list.width, 1);
        let style = if i == p.selected { theme.selected() } else { Style::new() };
        let label = crate::fmt::ellipsize(name, max_text);
        frame.render_widget(Paragraph::new(format!("  {label}")).style(style), row);
    }
    if matches.is_empty() {
        frame.render_widget(Paragraph::new(Line::styled("  no matching command", theme.muted())), list);
    }
}
// ANCHOR_END: palette

pub fn theme_picker(frame: &mut Frame, area: Rect, app: &App, tp: &ThemePickerState) {
    let theme = &app.theme;
    let rect = centered(area, 48.min(area.width), 16.min(area.height));
    frame.render_widget(Clear, rect);
    let title = format!("Theme ({}/{})", tp.selected + 1, tp.themes.len().max(1));
    let block = panel(theme, &title);
    let inner = block.inner(rect);
    frame.render_widget(block, rect);
    let [list, help] = Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).areas(inner);
    let visible = list.height as usize;
    let start = if tp.selected >= visible && visible > 0 {
        tp.selected + 1 - visible
    } else {
        0
    };
    let max_text = list.width.saturating_sub(4) as usize;
    for (row_idx, (i, name)) in tp.themes.iter().enumerate().skip(start).take(visible).enumerate() {
        let row = Rect::new(list.x, list.y + row_idx as u16, list.width, 1);
        let style = if i == tp.selected { theme.selected() } else { Style::new() };
        let marker = if name.eq_ignore_ascii_case(&tp.original_name) { "●" } else { " " };
        let label = crate::fmt::ellipsize(name, max_text);
        frame.render_widget(Paragraph::new(format!(" {marker} {label}")).style(style), row);
    }
    frame.render_widget(
        Paragraph::new(Line::styled(" ↑↓ preview · Enter save · Esc cancel", theme.muted())),
        help,
    );
}

pub fn quick_add(frame: &mut Frame, area: Rect, app: &App, input: &crate::widgets::input::InputState) {
    let theme = &app.theme;
    let rect = centered(area, 64, 5.min(area.height));
    frame.render_widget(Clear, rect);
    let block = panel(theme, "Quick add (e.g. 250 coffee @Cash #Food)");
    let inner = block.inner(rect);
    frame.render_widget(block, rect);
    let [line_area, hint_area] = Layout::vertical([Constraint::Length(1), Constraint::Min(1)]).areas(inner);
    let (shown, cursor) = input.view(line_area.width.saturating_sub(4) as usize);
    frame.render_widget(
        Paragraph::new(Line::from(vec![Span::styled(" › ", Style::new().fg(theme.accent)), Span::raw(shown)])),
        line_area,
    );
    frame.set_cursor_position((line_area.x + 3 + cursor as u16, line_area.y));
    frame.render_widget(
        Paragraph::new(Line::styled("  Enter open form · Esc cancel", theme.muted())),
        hint_area,
    );
}

pub fn confirm(frame: &mut Frame, area: Rect, app: &App, c: &Confirm) {
    let theme = &app.theme;
    let rect = centered(area, 46, 6);
    frame.render_widget(Clear, rect);
    let block = panel(theme, "Please confirm");
    let inner = block.inner(rect);
    frame.render_widget(block, rect);
    frame.render_widget(
        Paragraph::new(vec![
            Line::styled(c.message.clone(), Style::new().add_modifier(Modifier::BOLD)),
            Line::raw(""),
            Line::from(vec![
                Span::styled(" y ", Style::new().fg(theme.accent).add_modifier(Modifier::BOLD)),
                Span::raw("yes     "),
                Span::styled(" n ", Style::new().fg(theme.accent).add_modifier(Modifier::BOLD)),
                Span::raw("no (you can undo with u)"),
            ]),
        ]),
        inner,
    );
}

pub fn category_picker(frame: &mut Frame, area: Rect, app: &App, p: &CategoryPicker) {
    let (theme, data) = (&app.theme, &app.data);
    let tree = data.active_category_tree();
    let rect = centered(area, 40, (tree.len() as u16 + 4).min(area.height));
    frame.render_widget(Clear, rect);
    let block = panel(theme, &format!("Set category for {} item(s)", p.ids.len()));
    let inner = block.inner(rect);
    frame.render_widget(block, rect);
    let height = inner.height as usize;
    let start = p.selected.saturating_sub(height.saturating_sub(1));
    for (row, (cat, depth)) in tree.iter().enumerate().skip(start).take(height) {
        let mut spans = vec![Span::raw(format!(" {}", "  ".repeat(*depth)))];
        spans.extend(category_spans(theme, Some(cat), data.settings.icon_style));
        let style = if row == p.selected { theme.selected() } else { Style::new() };
        let r = Rect::new(inner.x, inner.y + (row - start) as u16, inner.width, 1);
        frame.render_widget(Paragraph::new(Line::from(spans)).style(style), r);
    }
}

pub fn file_picker(frame: &mut Frame, area: Rect, app: &App, fp: &crate::widgets::file_picker::FilePickerState) {
    let theme = &app.theme;
    let rect = centered(area, 72, 18.min(area.height));
    frame.render_widget(Clear, rect);

    let title = format!("Browse Files: {} ({} items)", fp.cwd.display(), fp.entries.len());
    let block = panel(theme, &title);
    let inner = block.inner(rect);
    frame.render_widget(block, rect);

    let [list_area, help_area] = Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).areas(inner);

    let visible_rows = list_area.height as usize;
    let start = fp.selected.saturating_sub(visible_rows.saturating_sub(1));

    for (i, entry) in fp.entries.iter().enumerate().skip(start).take(visible_rows) {
        let is_selected = i == fp.selected;
        let style = if is_selected { theme.selected() } else { Style::new() };

        let icon = match entry.kind {
            crate::widgets::file_picker::FileKind::Directory => {
                if entry.is_parent { "📁 .." } else { "📁" }
            }
            crate::widgets::file_picker::FileKind::RegularFile => "📄",
        };

        let size_str = if entry.kind == crate::widgets::file_picker::FileKind::RegularFile {
            if entry.size_bytes < 1024 {
                format!("{} B", entry.size_bytes)
            } else if entry.size_bytes < 1024 * 1024 {
                format!("{:.1} KB", entry.size_bytes as f64 / 1024.0)
            } else {
                format!("{:.1} MB", entry.size_bytes as f64 / (1024.0 * 1024.0))
            }
        } else {
            String::new()
        };

        let row_rect = Rect::new(list_area.x, list_area.y + (i - start) as u16, list_area.width, 1);
        let left_spans = vec![
            Span::styled(format!(" {icon} "), if is_selected { style } else { Style::new().fg(theme.accent) }),
            Span::styled(format!("{:<38}", entry.name), style),
        ];
        let right_spans = vec![Span::styled(format!("{size_str:>10} "), theme.muted())];

        let line = split_line(left_spans, right_spans, list_area.width as usize);
        frame.render_widget(Paragraph::new(line).style(style), row_rect);
    }

    if fp.entries.is_empty() {
        frame.render_widget(
            Paragraph::new(Line::styled("  (empty folder or no matching files)", theme.muted())),
            list_area,
        );
    }

    let help_line = split_line(
        vec![
            Span::styled("Enter", Style::new().fg(theme.accent)),
            Span::styled(" open  ", theme.muted()),
            Span::styled("Backspace", Style::new().fg(theme.accent)),
            Span::styled(" parent  ", theme.muted()),
            Span::styled(".", Style::new().fg(theme.accent)),
            Span::styled(" hidden  ", theme.muted()),
            Span::styled("Esc", Style::new().fg(theme.accent)),
            Span::styled(" close", theme.muted()),
        ],
        vec![],
        help_area.width as usize,
    );
    frame.render_widget(Paragraph::new(help_line), help_area);
}

// ANCHOR: form_draw
pub fn form(frame: &mut Frame, area: Rect, app: &App, form: &Form) {
    let (theme, data) = (&app.theme, &app.data);
    let fields = form.fields(data);
    let rect = centered(area, 70, (fields.len() as u16 * 2 + 5).min(area.height));
    frame.render_widget(Clear, rect);
    let title = if form.editing.is_some() { "Edit transaction" } else { "New transaction" };
    let block = panel(theme, title);
    let inner = block.inner(rect);
    frame.render_widget(block, rect);
    let errors = form.errors.by_field();
    let value_x = inner.x + 15;
    let value_w = inner.width.saturating_sub(17).min(40);
    let mut cursor = None;

    for (i, field) in fields.iter().enumerate() {
        let y = inner.y + 1 + i as u16 * 2;
        let focused = *field == form.field;
        let label_style = if focused { Style::new().fg(theme.accent).add_modifier(Modifier::BOLD) } else { theme.muted() };
        let label_text = match field {
            Field::Account if form.is_transfer(data) => "From account",
            Field::TransferTo => "To account",
            f => f.label(),
        };
        frame.render_widget(Paragraph::new(Span::styled(label_text, label_style)), Rect::new(inner.x + 1, y, 14, 1));
        let slot = Rect::new(value_x, y, value_w, 1);

        let mut text_input = |state: &crate::widgets::input::InputState, suffix: Span<'static>| {
            let (shown, col) = state.view(value_w.saturating_sub(8) as usize);
            let bg = if focused { theme.selection_bg } else { theme.bg };
            let pad = " ".repeat((value_w as usize).saturating_sub(shown.chars().count() + 1));
            frame.render_widget(
                Paragraph::new(Line::from(vec![Span::raw(format!(" {shown}{pad}"))])).style(Style::new().bg(bg)),
                slot,
            );
            frame.render_widget(Paragraph::new(Line::from(suffix)), Rect::new(slot.right() + 1, y, 12, 1));
            if focused {
                cursor = Some((slot.x + 1 + col as u16, y));
            }
        };
        match field {
            Field::Kind => {
                let on = Style::new().add_modifier(Modifier::BOLD);
                let (e_sym, i_sym, t_sym) = match form.kind {
                    crate::form::FormKind::Expense => ("(●)", "( )", "( )"),
                    crate::form::FormKind::Income => ("( )", "(●)", "( )"),
                    crate::form::FormKind::Transfer => ("( )", "( )", "(●)"),
                };
                let line = Line::from(vec![
                    Span::styled(format!("{e_sym} Expense"), if form.kind == crate::form::FormKind::Expense { on } else { theme.muted() }),
                    Span::raw("   "),
                    Span::styled(format!("{i_sym} Income"), if form.kind == crate::form::FormKind::Income { on } else { theme.muted() }),
                    Span::raw("   "),
                    Span::styled(format!("{t_sym} Transfer"), if form.kind == crate::form::FormKind::Transfer { on } else { theme.muted() }),
                ]);
                let line_slot = Rect::new(value_x, y, inner.width.saturating_sub(17), 1);
                frame.render_widget(Paragraph::new(line), line_slot);
            }
            Field::Account => {
                let text = form.selected_account(data).map_or("(none)".to_string(), |a| format!("{} ({})", a.name, a.currency));
                frame.render_widget(Paragraph::new(Line::from(vec![Span::styled("◀ ", theme.muted()), Span::raw(text), Span::styled(" ▶", theme.muted())])), slot);
            }
            Field::TransferTo => {
                let text = form.selected_transfer_account(data).map_or("(none)".to_string(), |a| format!("{} ({})", a.name, a.currency));
                frame.render_widget(Paragraph::new(Line::from(vec![Span::styled("◀ ", theme.muted()), Span::styled(text, Style::new().add_modifier(Modifier::BOLD)), Span::styled(" ▶", theme.muted())])), slot);
            }
            Field::Amount => {
                let code = form.selected_account(data).map_or(String::new(), |a| a.currency.to_string());
                text_input(&form.amount, Span::styled(code, theme.muted()));
            }
            Field::TransferFee => {
                let code = form.selected_account(data).map_or(String::new(), |a| a.currency.to_string());
                text_input(&form.transfer_fee, Span::styled(format!("{code} · optional"), theme.muted()));
            }
            Field::TransferFeeCategory => {
                let text = form.selected_transfer_fee_category(data).map_or("(no expense category)".to_string(), |c| c.name.clone());
                frame.render_widget(Paragraph::new(Line::from(vec![Span::styled("◀ ", theme.muted()), Span::styled(text, Style::new().add_modifier(Modifier::BOLD)), Span::styled(" ▶", theme.muted())])), slot);
            }
            Field::Date => {
                let hint = chrono::NaiveDate::parse_from_str(form.date.value(), "%Y-%m-%d").map(|d| d.format("%A").to_string()).unwrap_or_default();
                text_input(&form.date, Span::styled(hint, theme.muted()));
            }
            Field::Title => text_input(&form.title, Span::raw("")),
            Field::Note => text_input(&form.note, Span::raw("")),
            Field::Rate => {
                let base = data.settings.base_currency;
                text_input(&form.rate, Span::styled(format!("→ {base}"), theme.muted()));
            }
            Field::Category => {
                let mut spans = vec![Span::styled("◀ ", theme.muted())];
                spans.extend(category_spans(theme, form.selected_parent_category(data), data.settings.icon_style));
                spans.push(Span::styled(" ▶", theme.muted()));
                if form.category_auto {
                    spans.push(Span::styled("  auto", Style::new().fg(theme.good)));
                }
                frame.render_widget(Paragraph::new(Line::from(spans)), slot);
            }
            Field::Subcategory => {
                let has_subs = !form.available_subcategories(data).is_empty();
                let mut spans = if has_subs {
                    vec![Span::styled("◀ ", theme.muted())]
                } else {
                    vec![Span::raw("  ")]
                };
                if let Some(sub) = form.selected_subcategory(data) {
                    spans.extend(category_spans(theme, Some(sub), data.settings.icon_style));
                } else {
                    spans.push(Span::styled("(none)", theme.muted()));
                }
                if has_subs {
                    spans.push(Span::styled(" ▶", theme.muted()));
                }
                frame.render_widget(Paragraph::new(Line::from(spans)), slot);
            }
            Field::Recurrence => {
                let rec_label = form.recurrence.label();
                frame.render_widget(
                    Paragraph::new(Line::from(vec![
                        Span::styled("◀ ", theme.muted()),
                        Span::styled(rec_label, Style::new().add_modifier(Modifier::BOLD)),
                        Span::styled(" ▶", theme.muted()),
                    ])),
                    slot,
                );
            }
            Field::RecurrenceEnd => {
                let hint = if form.recurrence_end.value().trim().is_empty() {
                    "ongoing (or e.g. 24x, 2027-12-31)"
                } else {
                    ""
                };
                text_input(&form.recurrence_end, Span::styled(hint, theme.muted()));
            }
            Field::Goal => {
                let mut spans = vec![Span::styled("◀ ", theme.muted())];
                if let Some(goal) = form.selected_goal(data) {
                    let flow = if goal.income { "Income" } else { "Expense" };
                    spans.push(Span::styled(goal.name.clone(), Style::new().add_modifier(Modifier::BOLD)));
                    spans.push(Span::styled(format!(" [{flow}]"), theme.muted()));
                } else {
                    spans.push(Span::styled("(none)", theme.muted()));
                }
                spans.push(Span::styled(" ▶", theme.muted()));
                frame.render_widget(Paragraph::new(Line::from(spans)), slot);
            }
        }
        // error (red) or a hint (muted) under the field
        let under = Rect::new(value_x, y + 1, inner.width.saturating_sub(16), 1);
        if let Some(message) = errors.get(field.key()) {
            frame.render_widget(Paragraph::new(Span::styled(format!("✗ {message}"), Style::new().fg(theme.bad))), under);
        } else if focused {
            let hint = match field {
                Field::Kind => {
                    if form.is_transfer(data) {
                        "auto-filled (transfer)"
                    } else {
                        "auto-filled from category"
                    }
                }
                Field::Account | Field::TransferTo | Field::TransferFeeCategory | Field::Recurrence => "← → to change",
                Field::Goal => "← → or Space to link/unlink a goal (optional)",
                Field::Category => "← → to change (auto-fills Type)",
                Field::Subcategory => {
                    if form.available_subcategories(data).is_empty() {
                        "no subcategories for selected category"
                    } else {
                        "← → to change (auto-fills Type)"
                    }
                }
                Field::RecurrenceEnd => "optional end date (YYYY-MM-DD) or count (e.g. 24x); empty for ongoing",
                Field::Amount => "e.g. 12.50 (no sign needed)",
                Field::TransferFee => "optional positive fee, logged as an expense",
                Field::Date => "YYYY-MM-DD ([ / ] or + to step day, t for today)",
                Field::Title => "known titles pick a category & type for you",
                Field::Rate => "leave empty to use today's rate",
                Field::Note => "optional",
            };
            frame.render_widget(Paragraph::new(Span::styled(hint, theme.muted())), under);
        }
    }
    let help = split_line(
        vec![Span::styled(" Tab", Style::new().fg(theme.accent)), Span::styled(" next  ", theme.muted()), Span::styled("Enter", Style::new().fg(theme.accent)), Span::styled(" save  ", theme.muted()), Span::styled("Esc", Style::new().fg(theme.accent)), Span::styled(" cancel", theme.muted())],
        vec![],
        inner.width as usize,
    );
    frame.render_widget(Paragraph::new(help), Rect::new(inner.x, inner.bottom() - 1, inner.width, 1));
    if let Some(pos) = cursor {
        frame.set_cursor_position(pos);
    }
    let _ = Block::new();
}
// ANCHOR_END: form_draw

pub fn account_form(frame: &mut Frame, area: Rect, app: &App, form: &crate::form::AccountForm) {
    let theme = &app.theme;
    let fields = form.fields();
    let rect = centered(area, 64, (fields.len() as u16 * 2 + 5).min(area.height));
    frame.render_widget(Clear, rect);
    let title = if form.editing.is_some() { "Edit account" } else { "New account" };
    let block = panel(theme, title);
    let inner = block.inner(rect);
    frame.render_widget(block, rect);

    let value_x = inner.x + 18;
    let value_w = inner.width.saturating_sub(20).min(38);
    let mut cursor = None;

    for (i, field) in fields.iter().enumerate() {
        let y = inner.y + 1 + i as u16 * 2;
        let focused = *field == form.field;
        let label_style = if focused {
            Style::new().fg(theme.accent).add_modifier(Modifier::BOLD)
        } else {
            theme.muted()
        };
        frame.render_widget(Paragraph::new(Span::styled(field.label(), label_style)), Rect::new(inner.x + 1, y, 16, 1));
        let slot = Rect::new(value_x, y, value_w, 1);

        match field {
            crate::form::AccountField::Name => {
                let (shown, col) = form.name.view(value_w.saturating_sub(4) as usize);
                let bg = if focused { theme.selection_bg } else { theme.bg };
                let pad = " ".repeat((value_w as usize).saturating_sub(shown.chars().count() + 1));
                frame.render_widget(
                    Paragraph::new(Line::from(vec![Span::raw(format!(" {shown}{pad}"))])).style(Style::new().bg(bg)),
                    slot,
                );
                if focused {
                    cursor = Some((slot.x + 1 + col as u16, y));
                }
            }
            crate::form::AccountField::Kind => {
                let kind = form.selected_kind();
                let icon = crate::fmt::account_kind_icon(kind, app.data.settings.icon_style);
                frame.render_widget(
                    Paragraph::new(Line::from(vec![
                        Span::styled("◀ ", theme.muted()),
                        Span::styled(format!("{icon} {kind:?}"), Style::new().add_modifier(Modifier::BOLD)),
                        Span::styled(" ▶", theme.muted()),
                    ])),
                    slot,
                );
            }
            crate::form::AccountField::Currency => {
                let curr = form.selected_currency();
                frame.render_widget(
                    Paragraph::new(Line::from(vec![
                        Span::styled("◀ ", theme.muted()),
                        Span::styled(format!("{} · {}", curr.code(), curr.info().name), Style::new().add_modifier(Modifier::BOLD)),
                        Span::styled(" ▶", theme.muted()),
                    ])),
                    slot,
                );
            }
            crate::form::AccountField::Opening => {
                let (shown, col) = form.opening.view(value_w.saturating_sub(8) as usize);
                let bg = if focused { theme.selection_bg } else { theme.bg };
                let pad = " ".repeat((value_w as usize).saturating_sub(shown.chars().count() + 1));
                frame.render_widget(
                    Paragraph::new(Line::from(vec![Span::raw(format!(" {shown}{pad}"))])).style(Style::new().bg(bg)),
                    slot,
                );
                frame.render_widget(Paragraph::new(Span::styled(form.selected_currency().code(), theme.muted())), Rect::new(slot.right() + 1, y, 6, 1));
                if focused {
                    cursor = Some((slot.x + 1 + col as u16, y));
                }
            }
            crate::form::AccountField::Archived => {
                let (a, b) = if form.archived { ("(●)", "( )") } else { ("( )", "(●)") };
                let on = Style::new().add_modifier(Modifier::BOLD);
                let line = Line::from(vec![
                    Span::styled(format!("{b} Active"), if !form.archived { on } else { theme.muted() }),
                    Span::raw("    "),
                    Span::styled(format!("{a} Archived"), if form.archived { on } else { theme.muted() }),
                ]);
                frame.render_widget(Paragraph::new(line), slot);
            }
        }

        let under = Rect::new(value_x, y + 1, inner.width.saturating_sub(18), 1);
        if focused {
            let hint = match field {
                crate::form::AccountField::Name => "Account name (e.g. Main Checking)",
                crate::form::AccountField::Kind => "← → to cycle account type",
                crate::form::AccountField::Currency => "← → to cycle currency",
                crate::form::AccountField::Opening => "Initial starting balance",
                crate::form::AccountField::Archived => "← → or Space to toggle",
            };
            frame.render_widget(Paragraph::new(Span::styled(hint, theme.muted())), under);
        }
    }

    if let Some(err) = &form.error {
        let err_rect = Rect::new(inner.x + 1, inner.bottom() - 2, inner.width.saturating_sub(2), 1);
        frame.render_widget(Paragraph::new(Span::styled(format!("✗ {err}"), Style::new().fg(theme.bad))), err_rect);
    }

    let help = split_line(
        vec![
            Span::styled(" Tab", Style::new().fg(theme.accent)),
            Span::styled(" next  ", theme.muted()),
            Span::styled("Enter", Style::new().fg(theme.accent)),
            Span::styled(" save  ", theme.muted()),
            Span::styled("Esc", Style::new().fg(theme.accent)),
            Span::styled(" cancel", theme.muted()),
        ],
        vec![],
        inner.width as usize,
    );
    frame.render_widget(Paragraph::new(help), Rect::new(inner.x, inner.bottom() - 1, inner.width, 1));
    if let Some(pos) = cursor {
        frame.set_cursor_position(pos);
    }
}

pub fn category_form(frame: &mut Frame, area: Rect, app: &App, form: &crate::form::CategoryForm) {
    let (theme, data) = (&app.theme, &app.data);
    let fields = form.fields();
    let rect = centered(area, 64, (fields.len() as u16 * 2 + 5).min(area.height));
    frame.render_widget(Clear, rect);
    let title = if form.editing.is_some() { "Edit category" } else { "New category" };
    let block = panel(theme, title);
    let inner = block.inner(rect);
    frame.render_widget(block, rect);

    let value_x = inner.x + 18;
    let value_w = inner.width.saturating_sub(20).min(38);
    let mut cursor = None;

    for (i, field) in fields.iter().enumerate() {
        let y = inner.y + 1 + i as u16 * 2;
        let focused = *field == form.field;
        let label_style = if focused {
            Style::new().fg(theme.accent).add_modifier(Modifier::BOLD)
        } else {
            theme.muted()
        };
        frame.render_widget(Paragraph::new(Span::styled(field.label(), label_style)), Rect::new(inner.x + 1, y, 16, 1));
        let slot = Rect::new(value_x, y, value_w, 1);

        match field {
            crate::form::CategoryField::Name => {
                let (shown, col) = form.name.view(value_w.saturating_sub(4) as usize);
                let bg = if focused { theme.selection_bg } else { theme.bg };
                let pad = " ".repeat((value_w as usize).saturating_sub(shown.chars().count() + 1));
                frame.render_widget(
                    Paragraph::new(Line::from(vec![Span::raw(format!(" {shown}{pad}"))])).style(Style::new().bg(bg)),
                    slot,
                );
                if focused {
                    cursor = Some((slot.x + 1 + col as u16, y));
                }
            }
            crate::form::CategoryField::Flow => {
                let label = match form.flow {
                    walnut_core::model::Flow::Expense => "Expense",
                    walnut_core::model::Flow::Income => "Income",
                    walnut_core::model::Flow::Investment => "Investment (More)",
                    walnut_core::model::Flow::Transfer => "Transfer (More)",
                };
                let colour = match form.flow {
                    walnut_core::model::Flow::Expense => theme.warn,
                    walnut_core::model::Flow::Income => theme.good,
                    walnut_core::model::Flow::Investment => theme.accent,
                    walnut_core::model::Flow::Transfer => theme.text,
                };
                let line = Line::from(vec![
                    Span::styled("◀ ", theme.muted()),
                    Span::styled(label, Style::new().fg(colour).add_modifier(Modifier::BOLD)),
                    Span::styled(" ▶", theme.muted()),
                ]);
                frame.render_widget(Paragraph::new(line), slot);
            }
            crate::form::CategoryField::Icon => {
                let (shown, col) = form.icon.view(value_w.saturating_sub(4) as usize);
                let bg = if focused { theme.selection_bg } else { theme.bg };
                let pad = " ".repeat((value_w as usize).saturating_sub(shown.chars().count() + 1));
                frame.render_widget(
                    Paragraph::new(Line::from(vec![Span::raw(format!(" {shown}{pad}"))])).style(Style::new().bg(bg)),
                    slot,
                );
                if focused {
                    cursor = Some((slot.x + 1 + col as u16, y));
                }
            }
            crate::form::CategoryField::NerdIcon => {
                let (shown, _) = form.nerd_icon.view(4);
                let bg = if focused { theme.selection_bg } else { theme.bg };
                let preset_name = form.nerd_preset_label().unwrap_or("Custom");
                let mut spans = vec![
                    Span::styled(format!(" {shown} "), Style::new().bg(bg)),
                    Span::styled(format!("  ◀ {preset_name} ▶"), theme.muted()),
                ];
                if !form.nerd_query.value().is_empty() {
                    spans.push(Span::styled(format!("  [{}]", form.nerd_query.value()), Style::new().fg(theme.accent)));
                } else if form.nerd_auto {
                    spans.push(Span::styled("  auto", Style::new().fg(theme.good)));
                }
                frame.render_widget(Paragraph::new(Line::from(spans)), slot);
            }
            crate::form::CategoryField::Color => {
                let (shown, col) = form.color.view(value_w.saturating_sub(8) as usize);
                let bg = if focused { theme.selection_bg } else { theme.bg };
                let pad = " ".repeat((value_w as usize).saturating_sub(shown.chars().count() + 1));
                frame.render_widget(
                    Paragraph::new(Line::from(vec![Span::raw(format!(" {shown}{pad}"))])).style(Style::new().bg(bg)),
                    slot,
                );
                if let Some(rgb) = walnut_core::model::Rgb::from_hex(form.color.value()) {
                    let swatch = Span::styled(" ■■ ", Style::new().fg(ratatui::style::Color::Rgb(rgb.0, rgb.1, rgb.2)));
                    frame.render_widget(Paragraph::new(Line::from(swatch)), Rect::new(slot.right() + 1, y, 6, 1));
                }
                if focused {
                    cursor = Some((slot.x + 1 + col as u16, y));
                }
            }
            crate::form::CategoryField::Parent => {
                let parent_text = match form.selected_parent(data) {
                    Some(pid) => data.category(Some(pid)).map(|c| c.name.clone()).unwrap_or_else(|| "(none)".into()),
                    None => "(none - root category)".to_string(),
                };
                frame.render_widget(
                    Paragraph::new(Line::from(vec![
                        Span::styled("◀ ", theme.muted()),
                        Span::styled(parent_text, Style::new().add_modifier(Modifier::BOLD)),
                        Span::styled(" ▶", theme.muted()),
                    ])),
                    slot,
                );
            }
            crate::form::CategoryField::Archived => {
                render_archived_radio(frame, slot, theme, form.archived);
            }
        }

        let under = Rect::new(value_x, y + 1, inner.width.saturating_sub(18), 1);
        if focused {
            let hint: String = match field {
                crate::form::CategoryField::Name => {
                    if let Some((label, ch)) = crate::form::suggest_nerd_icon(form.name.value()) {
                        format!("Suggested Nerd Icon: {ch} {label}")
                    } else {
                        "Category name (e.g. Groceries)".into()
                    }
                }
                crate::form::CategoryField::Flow => "← → or Space to cycle Flow (Expense, Income, Investment, Transfer)".into(),
                crate::form::CategoryField::Icon => "Emoji icon character (e.g. 🛒)".into(),
                crate::form::CategoryField::NerdIcon => {
                    if form.nerd_query.value().trim().is_empty() {
                        "← → presets, or type keyword to filter (e.g. coffee)".into()
                    } else {
                        let matches = form.nerd_matches();
                        if matches.is_empty() {
                            format!("No glyph matches for '{}'", form.nerd_query.value())
                        } else {
                            let list: Vec<String> = matches.iter().take(4).map(|(l, ch)| format!("{ch} {l}")).collect();
                            format!("Matches: {}", list.join(" · "))
                        }
                    }
                }
                crate::form::CategoryField::Color => "Hex code (e.g. #3b82f6)".into(),
                crate::form::CategoryField::Parent => "← → to cycle parent category".into(),
                crate::form::CategoryField::Archived => "← → or Space to toggle".into(),
            };
            frame.render_widget(Paragraph::new(Span::styled(hint, theme.muted())), under);
        }
    }

    if let Some(err) = &form.error {
        let err_rect = Rect::new(inner.x + 1, inner.bottom() - 2, inner.width.saturating_sub(2), 1);
        frame.render_widget(Paragraph::new(Span::styled(format!("✗ {err}"), Style::new().fg(theme.bad))), err_rect);
    }

    let help = split_line(
        vec![
            Span::styled(" Tab", Style::new().fg(theme.accent)),
            Span::styled(" next  ", theme.muted()),
            Span::styled("Enter", Style::new().fg(theme.accent)),
            Span::styled(" save  ", theme.muted()),
            Span::styled("Esc", Style::new().fg(theme.accent)),
            Span::styled(" cancel", theme.muted()),
        ],
        vec![],
        inner.width as usize,
    );
    frame.render_widget(Paragraph::new(help), Rect::new(inner.x, inner.bottom() - 1, inner.width, 1));
    if let Some(pos) = cursor {
        frame.set_cursor_position(pos);
    }
}

pub fn budget_form(frame: &mut Frame, area: Rect, app: &App, form: &crate::form::BudgetForm) {
    let theme = &app.theme;
    let fields = form.fields();
    let rect = centered(area, 64, (fields.len() as u16 * 2 + 5).min(area.height));
    frame.render_widget(Clear, rect);
    let title = if form.editing.is_some() { "Edit budget" } else { "New budget" };
    let block = panel(theme, title);
    let inner = block.inner(rect);
    frame.render_widget(block, rect);

    let value_x = inner.x + 18;
    let value_w = inner.width.saturating_sub(20).min(38);
    let mut cursor = None;

    for (i, field) in fields.iter().enumerate() {
        let y = inner.y + 1 + i as u16 * 2;
        let focused = *field == form.field;
        let label_style = if focused {
            Style::new().fg(theme.accent).add_modifier(Modifier::BOLD)
        } else {
            theme.muted()
        };
        frame.render_widget(Paragraph::new(Span::styled(field.label(), label_style)), Rect::new(inner.x + 1, y, 16, 1));
        let slot = Rect::new(value_x, y, value_w, 1);

        match field {
            crate::form::BudgetField::Name => {
                let (shown, col) = form.name.view(value_w.saturating_sub(4) as usize);
                let bg = if focused { theme.selection_bg } else { theme.bg };
                let pad = " ".repeat((value_w as usize).saturating_sub(shown.chars().count() + 1));
                frame.render_widget(
                    Paragraph::new(Line::from(vec![Span::raw(format!(" {shown}{pad}"))])).style(Style::new().bg(bg)),
                    slot,
                );
                if focused {
                    cursor = Some((slot.x + 1 + col as u16, y));
                }
            }
            crate::form::BudgetField::Limit => {
                let (shown, col) = form.limit.view(value_w.saturating_sub(8) as usize);
                let bg = if focused { theme.selection_bg } else { theme.bg };
                let pad = " ".repeat((value_w as usize).saturating_sub(shown.chars().count() + 1));
                frame.render_widget(
                    Paragraph::new(Line::from(vec![Span::raw(format!(" {shown}{pad}"))])).style(Style::new().bg(bg)),
                    slot,
                );
                frame.render_widget(Paragraph::new(Span::styled(form.selected_currency().code(), theme.muted())), Rect::new(slot.right() + 1, y, 6, 1));
                if focused {
                    cursor = Some((slot.x + 1 + col as u16, y));
                }
            }
            crate::form::BudgetField::Currency => {
                let curr = form.selected_currency();
                frame.render_widget(
                    Paragraph::new(Line::from(vec![
                        Span::styled("◀ ", theme.muted()),
                        Span::styled(format!("{} · {}", curr.code(), curr.info().name), Style::new().add_modifier(Modifier::BOLD)),
                        Span::styled(" ▶", theme.muted()),
                    ])),
                    slot,
                );
            }
            crate::form::BudgetField::Period => {
                let period = form.selected_period();
                frame.render_widget(
                    Paragraph::new(Line::from(vec![
                        Span::styled("◀ ", theme.muted()),
                        Span::styled(format!("{period:?}"), Style::new().add_modifier(Modifier::BOLD)),
                        Span::styled(" ▶", theme.muted()),
                    ])),
                    slot,
                );
            }
            crate::form::BudgetField::Flow => {
                let flow_label = if form.income { "Income" } else { "Expense" };
                let flow_color = if form.income { theme.good } else { theme.bad };
                frame.render_widget(
                    Paragraph::new(Line::from(vec![
                        Span::styled("◀ ", theme.muted()),
                        Span::styled(flow_label, Style::new().fg(flow_color).add_modifier(Modifier::BOLD)),
                        Span::styled(" ▶", theme.muted()),
                    ])),
                    slot,
                );
            }
            crate::form::BudgetField::Scope => {
                let all_label = if form.income { "All income" } else { "All spending" };
                let scope_label = match &form.scope {
                    walnut_core::model::BudgetScope::AllSpending => all_label.to_string(),
                    walnut_core::model::BudgetScope::Categories(ids) => {
                        if form.scope_multi || ids.len() > 1 {
                            if form.scope_cursor == 0 {
                                format!("{all_label} (Space to reset; {} selected)", ids.len())
                            } else if let Some((id, name)) = form.scope_options.get(form.scope_cursor - 1) {
                                let mark = if ids.contains(id) { "✓" } else { " " };
                                format!("[{mark}] {name} ({} selected)", ids.len())
                            } else {
                                format!("{} categories", ids.len())
                            }
                        } else if ids.len() == 1 {
                            form.scope_options
                                .iter()
                                .find(|(id, _)| *id == ids[0])
                                .map(|(_, name)| name.clone())
                                .or_else(|| app.data.category(Some(ids[0])).map(|c| c.name.clone()))
                                .unwrap_or_else(|| "1 category".to_string())
                        } else {
                            all_label.to_string()
                        }
                    }
                    walnut_core::model::BudgetScope::Added(ids) => {
                        format!("{} transactions", ids.len())
                    }
                };
                frame.render_widget(
                    Paragraph::new(Line::from(vec![
                        Span::styled("◀ ", theme.muted()),
                        Span::styled(scope_label, Style::new().add_modifier(Modifier::BOLD)),
                        Span::styled(" ▶", theme.muted()),
                    ])),
                    slot,
                );
            }
            crate::form::BudgetField::Archived => {
                render_archived_radio(frame, slot, theme, form.archived);
            }
        }

        let under = Rect::new(value_x, y + 1, inner.width.saturating_sub(18), 1);
        if focused {
            let hint = match field {
                crate::form::BudgetField::Name => "Budget name (e.g. Groceries)",
                crate::form::BudgetField::Limit => "Budget limit amount",
                crate::form::BudgetField::Currency => "← → to cycle currency",
                crate::form::BudgetField::Period => "← → to cycle period (Monthly, Weekly, ...)",
                crate::form::BudgetField::Flow => "← → or Space to toggle Expense / Income",
                crate::form::BudgetField::Scope => "← → to browse, Space to toggle multiple categories",
                crate::form::BudgetField::Archived => "← → or Space to toggle",
            };
            frame.render_widget(Paragraph::new(Span::styled(hint, theme.muted())), under);
        }
    }

    if let Some(err) = &form.error {
        let err_rect = Rect::new(inner.x + 1, inner.bottom() - 2, inner.width.saturating_sub(2), 1);
        frame.render_widget(Paragraph::new(Span::styled(format!("✗ {err}"), Style::new().fg(theme.bad))), err_rect);
    }

    let help = split_line(
        vec![
            Span::styled(" Tab", Style::new().fg(theme.accent)),
            Span::styled(" next  ", theme.muted()),
            Span::styled("Enter", Style::new().fg(theme.accent)),
            Span::styled(" save  ", theme.muted()),
            Span::styled("Esc", Style::new().fg(theme.accent)),
            Span::styled(" cancel", theme.muted()),
        ],
        vec![],
        inner.width as usize,
    );
    frame.render_widget(Paragraph::new(help), Rect::new(inner.x, inner.bottom() - 1, inner.width, 1));
    if let Some(pos) = cursor {
        frame.set_cursor_position(pos);
    }
}

pub fn goal_form(frame: &mut Frame, area: Rect, app: &App, form: &crate::form::GoalForm) {
    let theme = &app.theme;
    let fields = form.fields();
    let rect = centered(area, 64, (fields.len() as u16 * 2 + 5).min(area.height));
    frame.render_widget(Clear, rect);
    let title = if form.editing.is_some() { "Edit goal" } else { "New goal" };
    let block = panel(theme, title);
    let inner = block.inner(rect);
    frame.render_widget(block, rect);

    let value_x = inner.x + 18;
    let value_w = inner.width.saturating_sub(20).min(38);
    let mut cursor = None;

    for (i, field) in fields.iter().enumerate() {
        let y = inner.y + 1 + i as u16 * 2;
        let focused = *field == form.field;
        let label_style = if focused {
            Style::new().fg(theme.accent).add_modifier(Modifier::BOLD)
        } else {
            theme.muted()
        };
        frame.render_widget(Paragraph::new(Span::styled(field.label(), label_style)), Rect::new(inner.x + 1, y, 16, 1));
        let slot = Rect::new(value_x, y, value_w, 1);

        match field {
            crate::form::GoalField::Name => {
                let (shown, col) = form.name.view(value_w.saturating_sub(4) as usize);
                let bg = if focused { theme.selection_bg } else { theme.bg };
                let pad = " ".repeat((value_w as usize).saturating_sub(shown.chars().count() + 1));
                frame.render_widget(
                    Paragraph::new(Line::from(vec![Span::raw(format!(" {shown}{pad}"))])).style(Style::new().bg(bg)),
                    slot,
                );
                if focused {
                    cursor = Some((slot.x + 1 + col as u16, y));
                }
            }
            crate::form::GoalField::Target => {
                let (shown, col) = form.target.view(value_w.saturating_sub(8) as usize);
                let bg = if focused { theme.selection_bg } else { theme.bg };
                let pad = " ".repeat((value_w as usize).saturating_sub(shown.chars().count() + 1));
                frame.render_widget(
                    Paragraph::new(Line::from(vec![Span::raw(format!(" {shown}{pad}"))])).style(Style::new().bg(bg)),
                    slot,
                );
                frame.render_widget(Paragraph::new(Span::styled(form.selected_currency().code(), theme.muted())), Rect::new(slot.right() + 1, y, 6, 1));
                if focused {
                    cursor = Some((slot.x + 1 + col as u16, y));
                }
            }
            crate::form::GoalField::Currency => {
                let curr = form.selected_currency();
                frame.render_widget(
                    Paragraph::new(Line::from(vec![
                        Span::styled("◀ ", theme.muted()),
                        Span::styled(format!("{} · {}", curr.code(), curr.info().name), Style::new().add_modifier(Modifier::BOLD)),
                        Span::styled(" ▶", theme.muted()),
                    ])),
                    slot,
                );
            }
            crate::form::GoalField::Kind => {
                let kind = form.selected_kind();
                frame.render_widget(
                    Paragraph::new(Line::from(vec![
                        Span::styled("◀ ", theme.muted()),
                        Span::styled(format!("{kind:?}"), Style::new().add_modifier(Modifier::BOLD)),
                        Span::styled(" ▶", theme.muted()),
                    ])),
                    slot,
                );
            }
            crate::form::GoalField::Flow => {
                let flow_label = if form.income { "Income" } else { "Expense" };
                let flow_color = if form.income { theme.good } else { theme.bad };
                frame.render_widget(
                    Paragraph::new(Line::from(vec![
                        Span::styled("◀ ", theme.muted()),
                        Span::styled(flow_label, Style::new().fg(flow_color).add_modifier(Modifier::BOLD)),
                        Span::styled(" ▶", theme.muted()),
                    ])),
                    slot,
                );
            }
            crate::form::GoalField::Deadline => {
                let (shown, col) = form.deadline.view(value_w.saturating_sub(4) as usize);
                let bg = if focused { theme.selection_bg } else { theme.bg };
                let pad = " ".repeat((value_w as usize).saturating_sub(shown.chars().count() + 1));
                frame.render_widget(
                    Paragraph::new(Line::from(vec![Span::raw(format!(" {shown}{pad}"))])).style(Style::new().bg(bg)),
                    slot,
                );
                if focused {
                    cursor = Some((slot.x + 1 + col as u16, y));
                }
            }
            crate::form::GoalField::Archived => {
                render_archived_radio(frame, slot, theme, form.archived);
            }
        }

        let under = Rect::new(value_x, y + 1, inner.width.saturating_sub(18), 1);
        if focused {
            let hint = match field {
                crate::form::GoalField::Name => "Goal name (e.g. Vacation)",
                crate::form::GoalField::Target => "Target saving/spending amount",
                crate::form::GoalField::Currency => "← → to cycle currency",
                crate::form::GoalField::Flow => "← → or Space to toggle Income / Expense",
                crate::form::GoalField::Kind => "← → to cycle kind (Saving, Spending, Loan)",
                crate::form::GoalField::Deadline => "Target completion date (YYYY-MM-DD or blank)",
                crate::form::GoalField::Archived => "← → or Space to toggle",
            };
            frame.render_widget(Paragraph::new(Span::styled(hint, theme.muted())), under);
        }
    }

    if let Some(err) = &form.error {
        let err_rect = Rect::new(inner.x + 1, inner.bottom() - 2, inner.width.saturating_sub(2), 1);
        frame.render_widget(Paragraph::new(Span::styled(format!("✗ {err}"), Style::new().fg(theme.bad))), err_rect);
    }

    let help = split_line(
        vec![
            Span::styled(" Tab", Style::new().fg(theme.accent)),
            Span::styled(" next  ", theme.muted()),
            Span::styled("Enter", Style::new().fg(theme.accent)),
            Span::styled(" save  ", theme.muted()),
            Span::styled("Esc", Style::new().fg(theme.accent)),
            Span::styled(" cancel", theme.muted()),
        ],
        vec![],
        inner.width as usize,
    );
    frame.render_widget(Paragraph::new(help), Rect::new(inner.x, inner.bottom() - 1, inner.width, 1));
    if let Some(pos) = cursor {
        frame.set_cursor_position(pos);
    }
}

fn render_archived_radio(frame: &mut Frame, slot: Rect, theme: &crate::theme::Theme, archived: bool) {
    let on = Style::new().add_modifier(Modifier::BOLD);
    let (a, b) = if archived { ("(●)", "( )") } else { ("( )", "(●)") };
    let line = Line::from(vec![
        Span::styled(format!("{b} Active"), if !archived { on } else { theme.muted() }),
        Span::raw("   "),
        Span::styled(format!("{a} Archived"), if archived { on } else { theme.muted() }),
    ]);
    frame.render_widget(Paragraph::new(line), slot);
}
