//! A donut chart drawn with braille dots (2x4 dots per terminal cell) on a `Canvas`.

use std::f64::consts::{FRAC_PI_2, TAU};

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Color;
use ratatui::symbols::Marker;
use ratatui::widgets::Widget;
use ratatui::widgets::canvas::{Canvas, Points};

// ANCHOR: donut
pub struct Donut {
    /// (value, colour); values are relative, they need not sum to 1
    pub slices: Vec<(f64, Color)>,
    /// inner radius as a fraction of the outer radius (0.0 = a pie, 0.6 = a thin ring)
    pub hole: f64,
    /// background colour of the canvas, so it blends into the surrounding panel
    pub background: Color,
}

impl Widget for Donut {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let total: f64 = self.slices.iter().map(|(v, _)| v.max(0.0)).sum();
        if total <= 0.0 || area.width < 2 || area.height < 2 {
            return;
        }
        // One braille dot is the unit: the canvas is (2w x 4h) dots, and a terminal cell is
        // about twice as tall as wide, so a dot is roughly square and circles look round.
        let (half_w, half_h) = (f64::from(area.width), f64::from(area.height) * 2.0);
        let outer = half_w.min(half_h) - 0.5;
        let inner = outer * self.hole.clamp(0.0, 0.95);
        let gap = if self.slices.len() > 1 { 0.045 } else { 0.0 }; // radians between slices

        Canvas::default()
            .background_color(self.background)
            .marker(Marker::Braille)
            .x_bounds([-half_w, half_w])
            .y_bounds([-half_h, half_h])
            .paint(|ctx| {
                let mut start = FRAC_PI_2; // 12 o'clock, then clockwise
                for (value, colour) in &self.slices {
                    let sweep = value.max(0.0) / total * TAU;
                    let (a0, a1) = (start - gap / 2.0, start - sweep + gap / 2.0);
                    let mut points = Vec::new();
                    let steps = ((sweep * outer).ceil() as usize).max(2) * 2;
                    for s in 0..=steps {
                        let angle = a0 + (a1 - a0) * s as f64 / steps as f64;
                        let (sin, cos) = angle.sin_cos();
                        let mut r = inner;
                        while r <= outer {
                            points.push((r * cos, r * sin));
                            r += 0.6;
                        }
                    }
                    ctx.draw(&Points { coords: &points, color: *colour });
                    start -= sweep;
                }
            })
            .render(area, buf);
    }
}
// ANCHOR_END: donut
