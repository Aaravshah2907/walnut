//! Terminal graphic & icon renderer: renders high-density half-block / ANSI graphics
//! and ASCII banners cleanly across all terminal emulators without broken pixel escape sequences.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use ratatui::widgets::Widget;

/// A high-density terminal image / banner widget using half-block Unicode elements (`▀` and `▄`)
/// allowing 2 vertical pixels per text row with 24-bit true colour.
pub struct TerminalGraphic {
    pub width: u16,
    pub height: u16,
    pub pixels: Vec<Color>,
}

impl TerminalGraphic {
    /// Creates a pixel graphic from RGB data.
    pub fn new(width: u16, height: u16, pixels: Vec<Color>) -> Self {
        TerminalGraphic { width, height, pixels }
    }

    /// Generates a distinctive Walnut chestnut graphic in true color.
    pub fn chestnut(theme_accent: Color) -> Self {
        let w = 18;
        let h = 10;
        let mut pixels = vec![Color::Reset; (w * h) as usize];

        // Brown shell colors
        let dark_brown = Color::Rgb(101, 67, 33);
        let mid_brown = Color::Rgb(139, 69, 19);
        let light_cap = Color::Rgb(205, 133, 63);

        for y in 0..h {
            for x in 0..w {
                let dx = (x as i32 - 9).abs();
                let dy = (y as i32 - 5).abs();
                if dx * dx + dy * dy * 3 < 50 {
                    let idx = (y * w + x) as usize;
                    if y < 3 {
                        pixels[idx] = light_cap;
                    } else if y == 3 || x == 9 {
                        pixels[idx] = theme_accent;
                    } else if (x + y) % 2 == 0 {
                        pixels[idx] = mid_brown;
                    } else {
                        pixels[idx] = dark_brown;
                    }
                }
            }
        }

        TerminalGraphic::new(w, h, pixels)
    }
}

impl Widget for TerminalGraphic {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let render_w = self.width.min(area.width);
        let render_rows = (self.height / 2).min(area.height);

        for row in 0..render_rows {
            let top_y = row * 2;
            let bot_y = top_y + 1;
            for x in 0..render_w {
                let top_col = self.pixels[(top_y * self.width + x) as usize];
                let bot_col = if bot_y < self.height {
                    self.pixels[(bot_y * self.width + x) as usize]
                } else {
                    Color::Reset
                };

                let cell_x = area.x + x;
                let cell_y = area.y + row;

                if let Some(cell) = buf.cell_mut((cell_x, cell_y)) {
                    cell.set_char('▀');
                    cell.set_style(Style::default().fg(top_col).bg(bot_col));
                }
            }
        }
    }
}
