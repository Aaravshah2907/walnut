//! A progress bar with eighth-block precision and a "where you should be" pace marker.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use ratatui::widgets::Widget;

// ANCHOR: bar
/// Eight steps per cell: `▏▎▍▌▋▊▉█` give a smooth bar even in a 10-column space.
const PARTIAL: [char; 8] = [' ', '▏', '▎', '▍', '▌', '▋', '▊', '▉'];

pub struct BudgetBar {
    /// spent / limit; may exceed 1.0 (over budget)
    pub fraction: f64,
    /// share of the period that has elapsed: draws a marker at the "on pace" position
    pub elapsed: Option<f64>,
    pub fill: Color,
    pub track: Color,
    pub marker: Color,
    /// without colour: use `█` and `░` instead of background shading
    pub colour: bool,
}

impl Widget for BudgetBar {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if area.width == 0 || area.height == 0 {
            return;
        }
        let width = f64::from(area.width);
        let filled = (self.fraction.clamp(0.0, 1.0) * width * 8.0).round() as u32; // in eighths
        for i in 0..area.width {
            let eighths = filled.saturating_sub(u32::from(i) * 8).min(8);
            let cell = &mut buf[(area.x + i, area.y)];
            if self.colour {
                let symbol = if eighths == 8 { '█' } else { PARTIAL[eighths as usize] };
                cell.set_char(symbol);
                cell.set_style(Style::new().fg(self.fill).bg(self.track));
            } else {
                cell.set_char(if eighths >= 4 { '█' } else { '░' });
            }
        }
        if let Some(elapsed) = self.elapsed {
            let at = (elapsed.clamp(0.0, 1.0) * (width - 1.0)).round() as u16;
            let cell = &mut buf[(area.x + at, area.y)];
            cell.set_char('┃');
            if self.colour {
                cell.set_fg(self.marker);
            }
        }
    }
}
// ANCHOR_END: bar

#[cfg(test)]
mod tests {
    use super::*;

    fn render(fraction: f64, elapsed: Option<f64>, width: u16) -> String {
        let area = Rect::new(0, 0, width, 1);
        let mut buf = Buffer::empty(area);
        BudgetBar { fraction, elapsed, fill: Color::Green, track: Color::Black, marker: Color::White, colour: false }
            .render(area, &mut buf);
        (0..width).map(|x| buf[(x, 0)].symbol().to_string()).collect()
    }

    #[test]
    fn fills_proportionally() {
        assert_eq!(render(0.5, None, 10), "█████░░░░░");
        assert_eq!(render(0.0, None, 4), "░░░░");
        assert_eq!(render(2.0, None, 4), "████");
    }

    #[test]
    fn marker_shows_the_pace() {
        assert_eq!(render(0.2, Some(0.5), 11), "██░░░┃░░░░░".replace('┃', "┃").chars().collect::<String>());
    }
}
