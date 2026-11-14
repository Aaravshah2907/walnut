//! Theme definitions and custom theme parsing from hex codes.

use ratatui::style::{Color, Modifier, Style};
use serde::{Deserialize, Serialize};
use walnut_core::budget::BudgetStatus;
use walnut_core::model::Rgb;

// ANCHOR: theme
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomThemeDef {
    pub name: String,
    pub bg: String,
    pub surface: String,
    pub border: String,
    pub text: String,
    pub muted: String,
    pub accent: String,
    pub good: String,
    pub warn: String,
    pub bad: String,
    pub income: String,
    pub expense: String,
    pub selection_bg: String,
}

#[derive(Debug, Clone)]
pub struct Theme {
    pub name: String,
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

fn parse_hex_color(hex: &str) -> Color {
    if let Some(rgb) = Rgb::from_hex(hex) {
        Color::Rgb(rgb.0, rgb.1, rgb.2)
    } else {
        Color::Reset
    }
}

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::Rgb(r, g, b)
}

impl Theme {
    pub fn from_def(def: &CustomThemeDef) -> Theme {
        Theme {
            name: def.name.clone(),
            bg: parse_hex_color(&def.bg),
            surface: parse_hex_color(&def.surface),
            border: parse_hex_color(&def.border),
            text: parse_hex_color(&def.text),
            muted: parse_hex_color(&def.muted),
            accent: parse_hex_color(&def.accent),
            good: parse_hex_color(&def.good),
            warn: parse_hex_color(&def.warn),
            bad: parse_hex_color(&def.bad),
            income: parse_hex_color(&def.income),
            expense: parse_hex_color(&def.expense),
            selection_bg: parse_hex_color(&def.selection_bg),
            colour: true,
        }
    }

    pub fn dark() -> Theme {
        Theme {
            name: "dark".into(), bg: rgb(22, 24, 29), surface: rgb(30, 33, 40), border: rgb(70, 76, 92),
            text: rgb(222, 226, 234), muted: rgb(133, 140, 156), accent: rgb(232, 163, 61),
            good: rgb(90, 193, 142), warn: rgb(240, 192, 80), bad: rgb(232, 98, 98),
            income: rgb(90, 193, 142), expense: rgb(232, 120, 120), selection_bg: rgb(52, 58, 76), colour: true,
        }
    }

    pub fn light() -> Theme {
        Theme {
            name: "light".into(), bg: rgb(250, 248, 244), surface: rgb(240, 236, 228), border: rgb(190, 183, 170),
            text: rgb(38, 40, 46), muted: rgb(116, 112, 104), accent: rgb(190, 110, 20),
            good: rgb(30, 140, 90), warn: rgb(180, 120, 10), bad: rgb(200, 60, 60),
            income: rgb(30, 140, 90), expense: rgb(196, 70, 70), selection_bg: rgb(224, 216, 200), colour: true,
        }
    }

    pub fn high_contrast() -> Theme {
        Theme {
            name: "contrast".into(), bg: Color::Black, surface: Color::Black, border: Color::White,
            text: Color::White, muted: Color::Gray, accent: Color::Yellow, good: Color::Green,
            warn: Color::Yellow, bad: Color::Red, income: Color::Green, expense: Color::Red,
            selection_bg: Color::Blue, colour: true,
        }
    }

    pub fn mono() -> Theme {
        Theme {
            name: "mono".into(), bg: Color::Reset, surface: Color::Reset, border: Color::Reset, text: Color::Reset,
            muted: Color::Reset, accent: Color::Reset, good: Color::Reset, warn: Color::Reset, bad: Color::Reset,
            income: Color::Reset, expense: Color::Reset, selection_bg: Color::Reset, colour: false,
        }
    }

    /// Sylphrena & Kaladin theme: Stormlight Archive Windrunner / Honorspren aesthetic.
    pub fn sylphrena_kaladin() -> Theme {
        Theme {
            name: "sylphrena-kaladin".into(),
            bg: parse_hex_color("#0F172A"),          // Kholinar Navy
            surface: parse_hex_color("#1E293B"),     // Stormblessed Charcoal
            border: parse_hex_color("#334155"),      // Highstorm Thunder Gray
            text: parse_hex_color("#F0F8FF"),        // Stormlight Core / Highstorm White
            muted: parse_hex_color("#94A3B8"),       // Spearhead Steel
            accent: parse_hex_color("#00E5FF"),      // Honorspren Luminous Cyan
            good: parse_hex_color("#38BDF8"),        // Radiant Syl Blue
            warn: parse_hex_color("#FACC15"),        // Gloryspren Shimmer
            bad: parse_hex_color("#991B1B"),         // Shash Brand Crimson
            income: parse_hex_color("#00E5FF"),      // Luminous Cyan
            expense: parse_hex_color("#991B1B"),     // Shash Crimson
            selection_bg: parse_hex_color("#1D4ED8"),// Bridge Four Cobalt
            colour: true,
        }
    }

    /// Catppuccin Mocha (Dark)
    pub fn catppuccin_mocha() -> Theme {
        Theme {
            name: "catppuccin-mocha".into(),
            bg: parse_hex_color("#1E1E2E"),
            surface: parse_hex_color("#313244"),
            border: parse_hex_color("#45475A"),
            text: parse_hex_color("#CDD6F4"),
            muted: parse_hex_color("#A6ADC8"),
            accent: parse_hex_color("#CBA6F7"),
            good: parse_hex_color("#A6E3A1"),
            warn: parse_hex_color("#F9E2AF"),
            bad: parse_hex_color("#F38BA8"),
            income: parse_hex_color("#A6E3A1"),
            expense: parse_hex_color("#F38BA8"),
            selection_bg: parse_hex_color("#585B70"),
            colour: true,
        }
    }

    /// Catppuccin Latte (Light)
    pub fn catppuccin_latte() -> Theme {
        Theme {
            name: "catppuccin-latte".into(),
            bg: parse_hex_color("#EFF1F5"),
            surface: parse_hex_color("#E6E9EF"),
            border: parse_hex_color("#CCD0DA"),
            text: parse_hex_color("#4C4F69"),
            muted: parse_hex_color("#8C8FA1"),
            accent: parse_hex_color("#8839EF"),
            good: parse_hex_color("#40A02B"),
            warn: parse_hex_color("#DF8E1D"),
            bad: parse_hex_color("#D20F39"),
            income: parse_hex_color("#40A02B"),
            expense: parse_hex_color("#D20F39"),
            selection_bg: parse_hex_color("#BCC0CC"),
            colour: true,
        }
    }

    /// Nord (Dark)
    pub fn nord() -> Theme {
        Theme {
            name: "nord".into(),
            bg: parse_hex_color("#2E3440"),
            surface: parse_hex_color("#3B4252"),
            border: parse_hex_color("#4C566A"),
            text: parse_hex_color("#ECEFF4"),
            muted: parse_hex_color("#D8DEE9"),
            accent: parse_hex_color("#88C0D0"),
            good: parse_hex_color("#A3BE8C"),
            warn: parse_hex_color("#EBCB8B"),
            bad: parse_hex_color("#BF616A"),
            income: parse_hex_color("#A3BE8C"),
            expense: parse_hex_color("#BF616A"),
            selection_bg: parse_hex_color("#434C5E"),
            colour: true,
        }
    }

    /// Nord Light (Snow Storm)
    pub fn nord_light() -> Theme {
        Theme {
            name: "nord-light".into(),
            bg: parse_hex_color("#ECEFF4"),
            surface: parse_hex_color("#E5E9F0"),
            border: parse_hex_color("#D8DEE9"),
            text: parse_hex_color("#2E3440"),
            muted: parse_hex_color("#4C566A"),
            accent: parse_hex_color("#5E81AC"),
            good: parse_hex_color("#A3BE8C"),
            warn: parse_hex_color("#D08770"),
            bad: parse_hex_color("#BF616A"),
            income: parse_hex_color("#8FA876"),
            expense: parse_hex_color("#BF616A"),
            selection_bg: parse_hex_color("#D8DEE9"),
            colour: true,
        }
    }

    /// Dracula (Dark)
    pub fn dracula() -> Theme {
        Theme {
            name: "dracula".into(),
            bg: parse_hex_color("#282A36"),
            surface: parse_hex_color("#44475A"),
            border: parse_hex_color("#6272A4"),
            text: parse_hex_color("#F8F8F2"),
            muted: parse_hex_color("#6272A4"),
            accent: parse_hex_color("#BD93F9"),
            good: parse_hex_color("#50FA7B"),
            warn: parse_hex_color("#F1FA8C"),
            bad: parse_hex_color("#FF5555"),
            income: parse_hex_color("#50FA7B"),
            expense: parse_hex_color("#FF5555"),
            selection_bg: parse_hex_color("#44475A"),
            colour: true,
        }
    }

    /// Solarized Dark
    pub fn solarized_dark() -> Theme {
        Theme {
            name: "solarized-dark".into(),
            bg: parse_hex_color("#002B36"),
            surface: parse_hex_color("#073642"),
            border: parse_hex_color("#586E75"),
            text: parse_hex_color("#839496"),
            muted: parse_hex_color("#657B83"),
            accent: parse_hex_color("#268BD2"),
            good: parse_hex_color("#859900"),
            warn: parse_hex_color("#B58900"),
            bad: parse_hex_color("#DC322F"),
            income: parse_hex_color("#859900"),
            expense: parse_hex_color("#DC322F"),
            selection_bg: parse_hex_color("#073642"),
            colour: true,
        }
    }

    /// Solarized Light
    pub fn solarized_light() -> Theme {
        Theme {
            name: "solarized-light".into(),
            bg: parse_hex_color("#FDF6E3"),
            surface: parse_hex_color("#EEE8D5"),
            border: parse_hex_color("#93A1A1"),
            text: parse_hex_color("#657B83"),
            muted: parse_hex_color("#93A1A1"),
            accent: parse_hex_color("#268BD2"),
            good: parse_hex_color("#859900"),
            warn: parse_hex_color("#B58900"),
            bad: parse_hex_color("#DC322F"),
            income: parse_hex_color("#859900"),
            expense: parse_hex_color("#DC322F"),
            selection_bg: parse_hex_color("#E0D8C3"),
            colour: true,
        }
    }

    /// Tokyo Night (Dark)
    pub fn tokyo_night() -> Theme {
        Theme {
            name: "tokyo-night".into(),
            bg: parse_hex_color("#1A1B26"),
            surface: parse_hex_color("#24283B"),
            border: parse_hex_color("#414868"),
            text: parse_hex_color("#C0CAF5"),
            muted: parse_hex_color("#7AA2F7"),
            accent: parse_hex_color("#BB9AF7"),
            good: parse_hex_color("#9ECE6A"),
            warn: parse_hex_color("#E0AF68"),
            bad: parse_hex_color("#F7768E"),
            income: parse_hex_color("#9ECE6A"),
            expense: parse_hex_color("#F7768E"),
            selection_bg: parse_hex_color("#33467C"),
            colour: true,
        }
    }

    /// Tokyo Night Light (Day)
    pub fn tokyo_night_day() -> Theme {
        Theme {
            name: "tokyo-night-day".into(),
            bg: parse_hex_color("#E1E2E7"),
            surface: parse_hex_color("#D5D6DB"),
            border: parse_hex_color("#B4B5B9"),
            text: parse_hex_color("#3760BF"),
            muted: parse_hex_color("#848CB5"),
            accent: parse_hex_color("#9854F1"),
            good: parse_hex_color("#587539"),
            warn: parse_hex_color("#8C6C3E"),
            bad: parse_hex_color("#F52A65"),
            income: parse_hex_color("#587539"),
            expense: parse_hex_color("#F52A65"),
            selection_bg: parse_hex_color("#C4C8DA"),
            colour: true,
        }
    }

    /// Gruvbox Dark
    pub fn gruvbox_dark() -> Theme {
        Theme {
            name: "gruvbox-dark".into(),
            bg: parse_hex_color("#282828"),
            surface: parse_hex_color("#3C3836"),
            border: parse_hex_color("#504945"),
            text: parse_hex_color("#EBDBB2"),
            muted: parse_hex_color("#A89984"),
            accent: parse_hex_color("#FE8019"),
            good: parse_hex_color("#B8BB26"),
            warn: parse_hex_color("#FABD2F"),
            bad: parse_hex_color("#FB4934"),
            income: parse_hex_color("#B8BB26"),
            expense: parse_hex_color("#FB4934"),
            selection_bg: parse_hex_color("#504945"),
            colour: true,
        }
    }

    /// Gruvbox Light
    pub fn gruvbox_light() -> Theme {
        Theme {
            name: "gruvbox-light".into(),
            bg: parse_hex_color("#FBF1C7"),
            surface: parse_hex_color("#EBDBB2"),
            border: parse_hex_color("#BDAE93"),
            text: parse_hex_color("#3C3836"),
            muted: parse_hex_color("#7C6F64"),
            accent: parse_hex_color("#AF3A03"),
            good: parse_hex_color("#79740E"),
            warn: parse_hex_color("#B57614"),
            bad: parse_hex_color("#9D0006"),
            income: parse_hex_color("#79740E"),
            expense: parse_hex_color("#9D0006"),
            selection_bg: parse_hex_color("#D5C4A1"),
            colour: true,
        }
    }

    pub fn all_names() -> &'static [&'static str] {
        &[
            "dark",
            "light",
            "sylphrena-kaladin",
            "catppuccin-mocha",
            "catppuccin-latte",
            "nord",
            "nord-light",
            "dracula",
            "solarized-dark",
            "solarized-light",
            "tokyo-night",
            "tokyo-night-day",
            "gruvbox-dark",
            "gruvbox-light",
            "contrast",
            "mono",
        ]
    }

    pub fn by_name(name: &str) -> Theme {
        match name {
            "light" => Theme::light(),
            "contrast" => Theme::high_contrast(),
            "mono" => Theme::mono(),
            "sylphrena-kaladin" | "kaladin" | "syl" => Theme::sylphrena_kaladin(),
            "catppuccin-mocha" | "catppuccin" | "mocha" => Theme::catppuccin_mocha(),
            "catppuccin-latte" | "latte" => Theme::catppuccin_latte(),
            "nord" => Theme::nord(),
            "nord-light" => Theme::nord_light(),
            "dracula" => Theme::dracula(),
            "solarized-dark" => Theme::solarized_dark(),
            "solarized-light" => Theme::solarized_light(),
            "tokyo-night" | "tokyo" => Theme::tokyo_night(),
            "tokyo-night-day" | "tokyo-day" => Theme::tokyo_night_day(),
            "gruvbox-dark" | "gruvbox" => Theme::gruvbox_dark(),
            "gruvbox-light" => Theme::gruvbox_light(),
            _ => Theme::dark(),
        }
    }

    /// Cycle to the next standard theme.
    pub fn next(&self) -> Theme {
        let names = Self::all_names();
        let cur_idx = names.iter().position(|&n| n == self.name).unwrap_or(0);
        let next_idx = (cur_idx + 1) % names.len();
        Theme::by_name(names[next_idx])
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

    pub fn amount(&self, minor: i64) -> Style {
        match minor.cmp(&0) {
            std::cmp::Ordering::Greater => Style::new().fg(self.income),
            std::cmp::Ordering::Less => Style::new().fg(self.expense),
            std::cmp::Ordering::Equal => self.muted(),
        }
    }

    pub fn category(&self, c: Rgb) -> Color {
        if self.colour { Color::Rgb(c.0, c.1, c.2) } else { Color::Reset }
    }
}
// ANCHOR_END: theme
