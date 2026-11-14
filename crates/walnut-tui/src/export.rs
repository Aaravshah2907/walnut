//! Turn a ratatui `Buffer` (what the terminal would show) into JSON so the book's PDF builder
//! can paint a true-colour "screenshot". Also a helper to render any widget off-screen.

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::style::{Color, Modifier};
use serde_json::{Value, json};

fn hex(c: Color) -> Value {
    let rgb = |r: u8, g: u8, b: u8| json!(format!("#{r:02x}{g:02x}{b:02x}"));
    match c {
        Color::Reset => Value::Null,
        Color::Rgb(r, g, b) => rgb(r, g, b),
        Color::Black => rgb(0, 0, 0),
        Color::Red => rgb(205, 49, 49),
        Color::Green => rgb(13, 188, 121),
        Color::Yellow => rgb(229, 229, 16),
        Color::Blue => rgb(36, 114, 200),
        Color::Magenta => rgb(188, 63, 188),
        Color::Cyan => rgb(17, 168, 205),
        Color::Gray => rgb(229, 229, 229),
        Color::DarkGray => rgb(102, 102, 102),
        Color::LightRed => rgb(241, 76, 76),
        Color::LightGreen => rgb(35, 209, 139),
        Color::LightYellow => rgb(245, 245, 67),
        Color::LightBlue => rgb(59, 142, 234),
        Color::LightMagenta => rgb(214, 112, 214),
        Color::LightCyan => rgb(41, 184, 219),
        Color::White => rgb(255, 255, 255),
        Color::Indexed(i) => {
            let level = |v: u8| if v == 0 { 0 } else { 55 + v * 40 };
            match i {
                16..=231 => rgb(level((i - 16) / 36), level((i - 16) / 6 % 6), level((i - 16) % 6)),
                232..=255 => rgb(8 + (i - 232) * 10, 8 + (i - 232) * 10, 8 + (i - 232) * 10),
                _ => Value::Null,
            }
        }
    }
}

// ANCHOR: export
/// One screen as JSON: size, default colours, and for each cell its text, colours and modifiers.
pub fn buffer_to_json(buf: &Buffer, title: &str, default_fg: Color, default_bg: Color) -> Value {
    let area = buf.area;
    let mut rows = Vec::new();
    for y in 0..area.height {
        let mut row = Vec::new();
        for x in 0..area.width {
            let cell = &buf[(x, y)];
            let m = cell.modifier;
            let mut mods = Vec::new();
            for (flag, name) in [
                (Modifier::BOLD, "bold"), (Modifier::DIM, "dim"), (Modifier::ITALIC, "italic"),
                (Modifier::UNDERLINED, "underline"), (Modifier::REVERSED, "reversed"),
            ] {
                if m.contains(flag) {
                    mods.push(name);
                }
            }
            row.push(json!({ "s": cell.symbol(), "fg": hex(cell.fg), "bg": hex(cell.bg), "m": mods }));
        }
        rows.push(Value::Array(row));
    }
    json!({
        "title": title, "width": area.width, "height": area.height,
        "default_fg": hex(default_fg), "default_bg": hex(default_bg), "cells": rows,
    })
}

/// Render with `draw` into an off-screen terminal of the given size and return the buffer.
pub fn render_to_buffer(width: u16, height: u16, draw: impl FnOnce(&mut ratatui::Frame)) -> Buffer {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).expect("test backend never fails");
    terminal.draw(draw).expect("drawing into a test backend never fails");
    terminal.backend().buffer().clone()
}

/// Plain-text view of a buffer (no colours): handy for assertions and for showing in the book.
pub fn buffer_to_text(buf: &Buffer) -> String {
    let area = buf.area;
    (0..area.height)
        .map(|y| (0..area.width).map(|x| buf[(x, y)].symbol()).collect::<String>().trim_end().to_string())
        .collect::<Vec<_>>()
        .join("\n")
}
// ANCHOR_END: export
