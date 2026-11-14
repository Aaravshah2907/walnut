//! Colours and styles. Every widget asks the `Theme` for colours instead of hard-coding
//! them, so switching theme (or honouring `NO_COLOR`) changes the whole app at once.

use ratatui::style::{Color, Modifier, Style};
use walnut_core::budget::BudgetStatus;
use walnut_core::model::Rgb;

// ANCHOR: theme
#[derive(Debug, Clone)]
pub struct Theme {
    pub name: &'static str,
    pub bg: Color,
    pub surface: Color,
    pub border: Color,
    pub text: Color,
    pub muted: Color,
    pub accent: Color,
    pub good: Color,
    pub warn: Color,
    pub bad: Color,
    pub income: Color,
    pub expense: Color,
    pub selection_bg: Color,
    /// `false` for the monochrome theme: widgets then rely on bold/reverse/dim instead.
    pub colour: bool,
}

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::Rgb(r, g, b)
}

impl Theme {
    pub fn dark() -> Theme {
        Theme {
            name: "dark", bg: rgb(22, 24, 29), surface: rgb(30, 33, 40), border: rgb(70, 76, 92),
            text: rgb(222, 226, 234), muted: rgb(133, 140, 156), accent: rgb(232, 163, 61),
            good: rgb(90, 193, 142), warn: rgb(240, 192, 80), bad: rgb(232, 98, 98),
            income: rgb(90, 193, 142), expense: rgb(232, 120, 120), selection_bg: rgb(52, 58, 76), colour: true,
        }
    }

    pub fn light() -> Theme {
        Theme {
            name: "light", bg: rgb(250, 248, 244), surface: rgb(240, 236, 228), border: rgb(190, 183, 170),
            text: rgb(38, 40, 46), muted: rgb(116, 112, 104), accent: rgb(190, 110, 20),
            good: rgb(30, 140, 90), warn: rgb(180, 120, 10), bad: rgb(200, 60, 60),
            income: rgb(30, 140, 90), expense: rgb(196, 70, 70), selection_bg: rgb(224, 216, 200), colour: true,
        }
    }

    pub fn high_contrast() -> Theme {
        Theme {
            name: "contrast", bg: Color::Black, surface: Color::Black, border: Color::White,
            text: Color::White, muted: Color::Gray, accent: Color::Yellow, good: Color::Green,
            warn: Color::Yellow, bad: Color::Red, income: Color::Green, expense: Color::Red,
            selection_bg: Color::Blue, colour: true,
        }
    }

    /// For `NO_COLOR` or terminals without colour: everything is the default colour.
    pub fn mono() -> Theme {
        Theme {
            name: "mono", bg: Color::Reset, surface: Color::Reset, border: Color::Reset, text: Color::Reset,
            muted: Color::Reset, accent: Color::Reset, good: Color::Reset, warn: Color::Reset, bad: Color::Reset,
            income: Color::Reset, expense: Color::Reset, selection_bg: Color::Reset, colour: false,
        }
    }

    pub fn by_name(name: &str) -> Theme {
        match name {
            "light" => Theme::light(),
            "contrast" => Theme::high_contrast(),
            "mono" => Theme::mono(),
            _ => Theme::dark(),
        }
    }

    /// Honour the `NO_COLOR` convention (https://no-color.org): any non-empty value disables colour.
    pub fn from_env_or(name: &str) -> Theme {
        match std::env::var_os("NO_COLOR") {
            Some(v) if !v.is_empty() => Theme::mono(),
            _ => Theme::by_name(name),
        }
    }

    pub fn base(&self) -> Style {
        Style::new().fg(self.text).bg(self.bg)
    }

    pub fn panel(&self) -> Style {
        Style::new().fg(self.text).bg(self.surface)
    }

    pub fn muted(&self) -> Style {
        if self.colour { Style::new().fg(self.muted) } else { Style::new().add_modifier(Modifier::DIM) }
    }

    pub fn title(&self) -> Style {
        Style::new().fg(self.accent).add_modifier(Modifier::BOLD)
    }

    pub fn selected(&self) -> Style {
        if self.colour {
            Style::new().bg(self.selection_bg).add_modifier(Modifier::BOLD)
        } else {
            Style::new().add_modifier(Modifier::REVERSED)
        }
    }

    pub fn status_color(&self, status: BudgetStatus) -> Color {
        match status {
            BudgetStatus::OnTrack => self.good,
            BudgetStatus::Warning => self.warn,
            BudgetStatus::Over => self.bad,
        }
    }

    /// Amount colour: money in green, money out red, zero muted.
    pub fn amount(&self, minor: i64) -> Style {
        match minor.cmp(&0) {
            std::cmp::Ordering::Greater => Style::new().fg(self.income),
            std::cmp::Ordering::Less => Style::new().fg(self.expense),
            std::cmp::Ordering::Equal => self.muted(),
        }
    }

    /// A category's own colour, or the accent in monochrome.
    pub fn category(&self, c: Rgb) -> Color {
        if self.colour { Color::Rgb(c.0, c.1, c.2) } else { Color::Reset }
    }
}
// ANCHOR_END: theme
