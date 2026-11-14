//! Renders each custom widget off-screen and writes frames for the book.
use std::collections::BTreeMap;

use chrono::{Datelike, Days};
use ratatui::layout::{Constraint, Layout};
use ratatui::style::Style;
use ratatui::text::Line;
use ratatui::widgets::{Block, Paragraph};
use walnut_core::sample::demo_today;
use walnut_tui::export::{buffer_to_json, buffer_to_text, render_to_buffer};
use walnut_tui::theme::Theme;
use walnut_tui::widgets::{budget_bar::BudgetBar, donut::Donut, heatmap::CalendarHeatmap};

fn main() {
    let out = std::env::args().nth(1).unwrap_or_else(|| "frames".into());
    std::fs::create_dir_all(&out).unwrap();
    let theme = Theme::dark();
    let today = demo_today();
    let mut values = BTreeMap::new();
    for i in 0..300u64 {
        let d = today - Days::new(i);
        let v = ((i * 37 + u64::from(d.day()) * 11) % 9) as i64 * 1000;
        if v > 2000 { values.insert(d, v); }
    }
    let buf = render_to_buffer(78, 20, |f| {
        f.render_widget(Block::new().style(theme.base()), f.area());
        let [top, bottom] = Layout::vertical([Constraint::Length(9), Constraint::Min(0)]).areas(f.area());
        let [left, right] = Layout::horizontal([Constraint::Length(30), Constraint::Min(0)]).areas(top);
        f.render_widget(Paragraph::new(Line::styled(" Budget bars", theme.title())), left);
        for (i, (frac, label)) in [(0.35, "Food"), (0.82, "Coffee"), (1.2, "Fun"), (0.0, "Gifts")].iter().enumerate() {
            let y = left.y + 2 + i as u16 * 2;
            let area = ratatui::layout::Rect::new(left.x + 1, y, 20, 1);
            f.render_widget(Paragraph::new(*label), ratatui::layout::Rect::new(left.x + 1, y - 1, 20, 1));
            let status = if *frac > 1.0 { theme.bad } else if *frac > 0.8 { theme.warn } else { theme.good };
            f.render_widget(BudgetBar { fraction: *frac, elapsed: Some(0.5), fill: status, track: theme.selection_bg, marker: theme.text, colour: true }, area);
        }
        let donut = ratatui::layout::Rect::new(right.x + 2, right.y, 28, 9);
        f.render_widget(Donut { slices: vec![(40.0, theme.accent), (25.0, theme.good), (20.0, theme.bad), (15.0, theme.border)], hole: 0.55, background: theme.bg }, donut);
        f.render_widget(Paragraph::new("Donut").style(Style::new().fg(theme.muted)), ratatui::layout::Rect::new(right.x + 32, right.y + 4, 8, 1));
        f.render_widget(CalendarHeatmap { values: &values, end: today, ramp: [theme.selection_bg, rgb(88, 70, 40), rgb(150, 105, 45), rgb(210, 150, 55), theme.accent], label: theme.muted, colour: true }, bottom);
    });
    std::fs::write(format!("{out}/widget_gallery.json"), buffer_to_json(&buf, "widget gallery", theme.text, theme.bg).to_string()).unwrap();
    println!("{}", buffer_to_text(&buf));
}

fn rgb(r: u8, g: u8, b: u8) -> ratatui::style::Color {
    ratatui::style::Color::Rgb(r, g, b)
}
