//! A GitHub-style calendar heat-map: one column per week, one row per weekday.

use std::collections::BTreeMap;

use chrono::{Datelike, Days, NaiveDate};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use ratatui::widgets::Widget;

// ANCHOR: heatmap
pub struct CalendarHeatmap<'a> {
    /// value per day (here: money spent, in minor units)
    pub values: &'a BTreeMap<NaiveDate, i64>,
    pub end: NaiveDate,
    /// colours from "nothing" to "most"; the first entry is the empty colour
    pub ramp: [Color; 5],
    pub label: Color,
    pub colour: bool,
}

impl CalendarHeatmap<'_> {
    /// How many weeks fit: each week column is 2 cells wide, plus a 4-cell weekday gutter.
    pub fn weeks_for(width: u16) -> u16 {
        width.saturating_sub(4) / 2
    }

    fn level(&self, value: i64, max: i64) -> usize {
        if value <= 0 || max <= 0 {
            0
        } else {
            (1 + (value * 4 / max) as usize).min(4)
        }
    }
}

impl Widget for CalendarHeatmap<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let weeks = Self::weeks_for(area.width).min(53);
        if weeks == 0 || area.height < 8 {
            return;
        }
        // Scale against the 90th percentile of the non-zero days, so one huge purchase (a flight)
        // does not turn every ordinary day into the faintest shade.
        let mut nonzero: Vec<i64> = self.values.values().copied().filter(|v| *v > 0).collect();
        nonzero.sort_unstable();
        let max = nonzero.get(nonzero.len() * 9 / 10).copied().unwrap_or(0).max(1);
        // The last column holds the week that contains `end`; weeks start on Monday.
        let this_monday = self.end - Days::new(u64::from(self.end.weekday().num_days_from_monday()));
        let first_monday = this_monday - Days::new(7 * u64::from(weeks - 1));

        for (row, name) in ["Mon", "", "Wed", "", "Fri", "", "Sun"].iter().enumerate() {
            buf.set_string(area.x, area.y + 1 + row as u16, name, Style::new().fg(self.label));
        }
        let mut last_month = 0;
        for week in 0..weeks {
            let x = area.x + 4 + week * 2;
            let monday = first_monday + Days::new(7 * u64::from(week));
            if monday.month() != last_month && monday.day() <= 7 && x + 3 <= area.right() {
                let name = monday.format("%b").to_string();
                buf.set_string(x, area.y, name, Style::new().fg(self.label));
                last_month = monday.month();
            }
            for day in 0..7u16 {
                let date = monday + Days::new(u64::from(day));
                if date > self.end {
                    continue;
                }
                let level = self.level(self.values.get(&date).copied().unwrap_or(0), max);
                // `▇` (seven eighths) leaves a thin gap between rows so days read as separate squares.
                let (symbol, style) = if self.colour {
                    ("▇▇", Style::new().fg(self.ramp[level]))
                } else {
                    (["· ", "░░", "▒▒", "▓▓", "██"][level], Style::new())
                };
                buf.set_string(x, area.y + 1 + day, symbol, style);
            }
        }
        // legend
        let y = area.y + 9.min(area.height - 1);
        buf.set_string(area.x + 4, y, "less", Style::new().fg(self.label));
        for (i, colour) in self.ramp.iter().enumerate() {
            let style = if self.colour { Style::new().fg(*colour) } else { Style::new() };
            buf.set_string(area.x + 9 + i as u16 * 2, y, if self.colour { "▇▇" } else { ["· ", "░░", "▒▒", "▓▓", "██"][i] }, style);
        }
        buf.set_string(area.x + 20, y, "more", Style::new().fg(self.label));
    }
}
// ANCHOR_END: heatmap
