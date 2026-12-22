//! Theme definitions and theme file loading.
//!
//! Themes are read and parsed directly from TOML files (from `~/.config/walnut/themes/`,
//! `./themes/`, or explicit file paths). Colors are loaded from theme files rather than
//! hard-coded in Rust.

use std::fs;
use std::path::{Path, PathBuf};

use ratatui::style::{Color, Modifier, Style};
use serde::{Deserialize, Serialize};
use walnut_core::budget::BudgetStatus;
use walnut_core::model::Rgb;

// Embedded theme file definitions ensuring that themes can always be installed to disk
// and loaded even if the disk directory is freshly created.
const DEFAULT_THEME_FILES: &[(&str, &str)] = &[
    ("acotar", include_str!("../../../themes/acotar.toml")),
    ("acotar-light", include_str!("../../../themes/acotar-light.toml")),
    ("ayu-dark", include_str!("../../../themes/ayu-dark.toml")),
    ("ayu-mirage", include_str!("../../../themes/ayu-mirage.toml")),
    ("catppuccin-frappe", include_str!("../../../themes/catppuccin-frappe.toml")),
    ("catppuccin-latte", include_str!("../../../themes/catppuccin-latte.toml")),
    ("catppuccin-macchiato", include_str!("../../../themes/catppuccin-macchiato.toml")),
    ("catppuccin-mocha", include_str!("../../../themes/catppuccin-mocha.toml")),
    ("contrast", include_str!("../../../themes/contrast.toml")),
    ("cosmere-novellas", include_str!("../../../themes/cosmere-novellas.toml")),
    ("cosmere-novellas-light", include_str!("../../../themes/cosmere-novellas-light.toml")),
    ("cyberdream", include_str!("../../../themes/cyberdream.toml")),
    ("dark", include_str!("../../../themes/dark.toml")),
    ("dracula", include_str!("../../../themes/dracula.toml")),
    ("dune", include_str!("../../../themes/dune.toml")),
    ("dune-light", include_str!("../../../themes/dune-light.toml")),
    ("everforest-dark", include_str!("../../../themes/everforest-dark.toml")),
    ("everforest-light", include_str!("../../../themes/everforest-light.toml")),
    ("fourth-wing", include_str!("../../../themes/fourth-wing.toml")),
    ("fourth-wing-light", include_str!("../../../themes/fourth-wing-light.toml")),
    ("game-of-thrones", include_str!("../../../themes/game-of-thrones.toml")),
    ("game-of-thrones-light", include_str!("../../../themes/game-of-thrones-light.toml")),
    ("github-dark", include_str!("../../../themes/github-dark.toml")),
    ("github-light", include_str!("../../../themes/github-light.toml")),
    ("gruvbox-dark", include_str!("../../../themes/gruvbox-dark.toml")),
    ("gruvbox-light", include_str!("../../../themes/gruvbox-light.toml")),
    ("harry-potter", include_str!("../../../themes/harry-potter.toml")),
    ("harry-potter-light", include_str!("../../../themes/harry-potter-light.toml")),
    ("horizon-dark", include_str!("../../../themes/horizon-dark.toml")),
    ("hunger-games", include_str!("../../../themes/hunger-games.toml")),
    ("hunger-games-light", include_str!("../../../themes/hunger-games-light.toml")),
    ("kaladin-sylphrena", include_str!("../../../themes/kaladin-sylphrena.toml")),
    ("kaladin-sylphrena-light", include_str!("../../../themes/kaladin-sylphrena-light.toml")),
    ("kanagawa-dragon", include_str!("../../../themes/kanagawa-dragon.toml")),
    ("kanagawa-lotus", include_str!("../../../themes/kanagawa-lotus.toml")),
    ("kanagawa-wave", include_str!("../../../themes/kanagawa-wave.toml")),
    ("light", include_str!("../../../themes/light.toml")),
    ("lord-of-the-rings", include_str!("../../../themes/lord-of-the-rings.toml")),
    ("lord-of-the-rings-light", include_str!("../../../themes/lord-of-the-rings-light.toml")),
    ("material-ocean", include_str!("../../../themes/material-ocean.toml")),
    ("mistborn", include_str!("../../../themes/mistborn.toml")),
    ("mistborn-light", include_str!("../../../themes/mistborn-light.toml")),
    ("mono", include_str!("../../../themes/mono.toml")),
    ("monokai-classic", include_str!("../../../themes/monokai-classic.toml")),
    ("monokai-pro", include_str!("../../../themes/monokai-pro.toml")),
    ("night-owl", include_str!("../../../themes/night-owl.toml")),
    ("nord", include_str!("../../../themes/nord.toml")),
    ("nord-light", include_str!("../../../themes/nord-light.toml")),
    ("one-dark", include_str!("../../../themes/one-dark.toml")),
    ("oxocarbon-dark", include_str!("../../../themes/oxocarbon-dark.toml")),
    ("palenight", include_str!("../../../themes/palenight.toml")),
    ("percy-jackson", include_str!("../../../themes/percy-jackson.toml")),
    ("percy-jackson-light", include_str!("../../../themes/percy-jackson-light.toml")),
    ("poimandres", include_str!("../../../themes/poimandres.toml")),
    ("rose-pine", include_str!("../../../themes/rose-pine.toml")),
    ("rose-pine-dawn", include_str!("../../../themes/rose-pine-dawn.toml")),
    ("rose-pine-moon", include_str!("../../../themes/rose-pine-moon.toml")),
    ("solarized-dark", include_str!("../../../themes/solarized-dark.toml")),
    ("solarized-light", include_str!("../../../themes/solarized-light.toml")),
    ("stormlight-archive", include_str!("../../../themes/stormlight-archive.toml")),
    ("stormlight-archive-light", include_str!("../../../themes/stormlight-archive-light.toml")),
    ("sylphrena-kaladin", include_str!("../../../themes/sylphrena-kaladin.toml")),
    ("throne-of-glass", include_str!("../../../themes/throne-of-glass.toml")),
    ("throne-of-glass-light", include_str!("../../../themes/throne-of-glass-light.toml")),
    ("tokyo-night", include_str!("../../../themes/tokyo-night.toml")),
    ("tokyo-night-day", include_str!("../../../themes/tokyo-night-day.toml")),
    ("tokyo-night-storm", include_str!("../../../themes/tokyo-night-storm.toml")),
    ("vesper", include_str!("../../../themes/vesper.toml")),
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomThemeDef {
    pub name: String,
    #[serde(default)]
    pub bg: String,
    #[serde(default)]
    pub surface: String,
    #[serde(default)]
    pub border: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub muted: String,
    #[serde(default)]
    pub accent: String,
    #[serde(default)]
    pub good: String,
    #[serde(default)]
    pub warn: String,
    #[serde(default)]
    pub bad: String,
    #[serde(default)]
    pub income: String,
    #[serde(default)]
    pub expense: String,
    #[serde(default)]
    pub selection_bg: String,
    #[serde(default = "default_true")]
    pub colour: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Deserialize)]
struct ThemeFileWrapper {
    theme: Option<CustomThemeDef>,
    custom_theme: Option<CustomThemeDef>,
    #[serde(flatten)]
    direct: Option<CustomThemeDef>,
}

impl CustomThemeDef {
    pub fn from_toml_str(content: &str) -> Result<Self, toml::de::Error> {
        let wrapper: ThemeFileWrapper = toml::from_str(content)?;
        if let Some(mut def) = wrapper.theme {
            if def.name.is_empty() {
                def.name = "custom".into();
            }
            Ok(def)
        } else if let Some(mut def) = wrapper.custom_theme {
            if def.name.is_empty() {
                def.name = "custom".into();
            }
            Ok(def)
        } else if let Some(mut def) = wrapper.direct {
            if def.name.is_empty() {
                def.name = "custom".into();
            }
            Ok(def)
        } else {
            Err(serde::de::Error::custom("missing theme definition in file"))
        }
    }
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
    let trimmed = hex.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("reset") {
        Color::Reset
    } else if let Some(rgb) = Rgb::from_hex(trimmed) {
        Color::Rgb(rgb.0, rgb.1, rgb.2)
    } else {
        Color::Reset
    }
}

/// Standard directories searched for theme files.
pub fn theme_directories() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(home) = std::env::var("HOME") {
        dirs.push(PathBuf::from(home).join(".config").join("walnut").join("themes"));
    }
    dirs.push(PathBuf::from("themes"));
    dirs
}

/// Install default theme files into `~/.config/walnut/themes/` so the user has editable theme files.
pub fn install_default_themes() {
    if let Ok(home) = std::env::var("HOME") {
        let user_themes_dir = PathBuf::from(home).join(".config").join("walnut").join("themes");
        install_default_themes_at(&user_themes_dir);
    }
}

/// Install bundled themes into a caller-selected directory, such as an isolated config root.
pub fn install_default_themes_at(user_themes_dir: &Path) {
    if fs::create_dir_all(user_themes_dir).is_ok() {
        for (name, content) in DEFAULT_THEME_FILES {
            let path = user_themes_dir.join(format!("{name}.toml"));
            if !path.exists() {
                let _ = fs::write(&path, content);
            }
        }
    }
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
            colour: def.colour,
        }
    }

    /// Read and parse a theme from a specific file path on disk.
    pub fn from_file<P: AsRef<Path>>(path: P) -> Result<Theme, String> {
        let content = fs::read_to_string(path.as_ref())
            .map_err(|e| format!("Could not read theme file '{}': {e}", path.as_ref().display()))?;
        let def = CustomThemeDef::from_toml_str(&content)
            .map_err(|e| format!("Could not parse theme TOML '{}': {e}", path.as_ref().display()))?;
        Ok(Theme::from_def(&def))
    }

    /// Load a theme by name or direct file path.
    ///
    /// Resolution order:
    /// 1. Direct file path if it exists on disk.
    /// 2. User themes directory: `~/.config/walnut/themes/<name>.toml`
    /// 3. Workspace themes directory: `./themes/<name>.toml`
    /// 4. Embedded default theme TOML content fallback.
    pub fn load(name_or_path: &str) -> Theme {
        let p = Path::new(name_or_path);
        if p.is_file()
            && let Ok(theme) = Theme::from_file(p) {
                return theme;
            }

        let clean_name = name_or_path.strip_suffix(".toml").unwrap_or(name_or_path);
        let filename = format!("{clean_name}.toml");

        for dir in theme_directories() {
            let candidate = dir.join(&filename);
            if candidate.is_file()
                && let Ok(theme) = Theme::from_file(&candidate) {
                    return theme;
                }
        }

        let target_name = match clean_name {
            "kaladin" | "syl" | "sylphrena" => "kaladin-sylphrena",
            "catppuccin" | "mocha" => "catppuccin-mocha",
            "latte" => "catppuccin-latte",
            "tokyo" => "tokyo-night",
            "tokyo-day" => "tokyo-night-day",
            "gruvbox" => "gruvbox-dark",
            other => other,
        };

        if let Some(&(_, content)) = DEFAULT_THEME_FILES.iter().find(|(name, _)| *name == target_name)
            && let Ok(def) = CustomThemeDef::from_toml_str(content) {
                return Theme::from_def(&def);
            }

        if let Some(&(_, content)) = DEFAULT_THEME_FILES.iter().find(|(name, _)| *name == "dark")
            && let Ok(def) = CustomThemeDef::from_toml_str(content) {
                return Theme::from_def(&def);
            }

        Theme::from_def(&CustomThemeDef {
            name: "dark".into(),
            bg: "#16181D".into(),
            surface: "#1E2128".into(),
            border: "#464C5C".into(),
            text: "#DEE2EA".into(),
            muted: "#858C9C".into(),
            accent: "#E8A33D".into(),
            good: "#5AC18E".into(),
            warn: "#F0C050".into(),
            bad: "#E86262".into(),
            income: "#5AC18E".into(),
            expense: "#E87878".into(),
            selection_bg: "#343A4C".into(),
            colour: true,
        })
    }

    pub fn by_name(name: &str) -> Theme {
        Theme::load(name)
    }

    pub fn dark() -> Theme {
        Theme::load("dark")
    }

    pub fn light() -> Theme {
        Theme::load("light")
    }

    pub fn high_contrast() -> Theme {
        Theme::load("contrast")
    }

    pub fn mono() -> Theme {
        Theme::load("mono")
    }

    pub fn kaladin_sylphrena() -> Theme {
        Theme::load("kaladin-sylphrena")
    }

    pub fn sylphrena_kaladin() -> Theme {
        Theme::load("sylphrena-kaladin")
    }

    pub fn catppuccin_mocha() -> Theme {
        Theme::load("catppuccin-mocha")
    }

    pub fn catppuccin_latte() -> Theme {
        Theme::load("catppuccin-latte")
    }

    pub fn nord() -> Theme {
        Theme::load("nord")
    }

    pub fn nord_light() -> Theme {
        Theme::load("nord-light")
    }

    pub fn dracula() -> Theme {
        Theme::load("dracula")
    }

    pub fn solarized_dark() -> Theme {
        Theme::load("solarized-dark")
    }

    pub fn solarized_light() -> Theme {
        Theme::load("solarized-light")
    }

    pub fn tokyo_night() -> Theme {
        Theme::load("tokyo-night")
    }

    pub fn tokyo_night_day() -> Theme {
        Theme::load("tokyo-night-day")
    }

    pub fn gruvbox_dark() -> Theme {
        Theme::load("gruvbox-dark")
    }

    pub fn gruvbox_light() -> Theme {
        Theme::load("gruvbox-light")
    }

    /// List all discovered themes on disk plus default themes.
    pub fn all_theme_names() -> Vec<String> {
        let mut names = Vec::new();

        for dir in theme_directories() {
            if let Ok(entries) = fs::read_dir(dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.is_file() && path.extension().and_then(|s| s.to_str()) == Some("toml")
                        && let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                            let name = stem.to_string();
                            if !names.contains(&name) {
                                names.push(name);
                            }
                        }
                }
            }
        }

        for &(name, _) in DEFAULT_THEME_FILES {
            let s = name.to_string();
            if !names.contains(&s) {
                names.push(s);
            }
        }

        names
    }

    pub fn all_names() -> Vec<String> {
        Self::all_theme_names()
    }

    /// Cycle to the next available theme.
    pub fn next(&self) -> Theme {
        let names = Self::all_theme_names();
        let cur_idx = names.iter().position(|n| n == &self.name).unwrap_or(0);
        let next_idx = (cur_idx + 1) % names.len();
        Theme::load(&names[next_idx])
    }

    /// Honour the `NO_COLOR` convention (https://no-color.org): any non-empty value disables colour.
    pub fn from_env_or(name: &str) -> Theme {
        match std::env::var_os("NO_COLOR") {
            Some(v) if !v.is_empty() => Theme::mono(),
            _ => Theme::load(name),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_plain_and_wrapped_theme_toml() {
        let plain = r##"
name = "plain-theme"
bg = "#112233"
surface = "#223344"
border = "#334455"
text = "#445566"
muted = "#556677"
accent = "#667788"
good = "#778899"
warn = "#8899AA"
bad = "#99AABB"
income = "#AABBCC"
expense = "#BBDDEE"
selection_bg = "#CCDDEE"
colour = true
"##;
        let def = CustomThemeDef::from_toml_str(plain).expect("parse plain");
        assert_eq!(def.name, "plain-theme");
        assert_eq!(def.bg, "#112233");

        let wrapped = r##"
[custom_theme]
name = "wrapped-theme"
bg = "#001122"
surface = "#112233"
border = "#223344"
text = "#334455"
muted = "#445566"
accent = "#556677"
good = "#667788"
warn = "#778899"
bad = "#8899AA"
income = "#99AABB"
expense = "#AABBCC"
selection_bg = "#BBDDFF"
"##;
        let def_wrapped = CustomThemeDef::from_toml_str(wrapped).expect("parse wrapped");
        assert_eq!(def_wrapped.name, "wrapped-theme");
        assert_eq!(def_wrapped.bg, "#001122");
    }

    #[test]
    fn theme_load_resolves_all_defaults() {
        for &(name, _) in DEFAULT_THEME_FILES {
            let theme = Theme::load(name);
            assert_eq!(theme.name, name);
        }
    }

    #[test]
    fn theme_load_supports_aliases() {
        let kaladin = Theme::load("kaladin");
        assert_eq!(kaladin.name, "kaladin-sylphrena");

        let syl = Theme::load("syl");
        assert_eq!(syl.name, "kaladin-sylphrena");

        let mocha = Theme::load("mocha");
        assert_eq!(mocha.name, "catppuccin-mocha");

        let latte = Theme::load("latte");
        assert_eq!(latte.name, "catppuccin-latte");
    }

    #[test]
    fn theme_next_cycles_through_all_themes() {
        let first = Theme::dark();
        let second = first.next();
        assert_ne!(first.name, second.name);
    }

    #[test]
    fn theme_mono_disables_colour() {
        let mono = Theme::mono();
        assert_eq!(mono.name, "mono");
        assert!(!mono.colour);
    }

    #[test]
    fn all_workspace_theme_tomls_are_embedded() {
        let themes_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../themes");
        if !themes_dir.exists() {
            return;
        }
        for entry in std::fs::read_dir(&themes_dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().and_then(|e| e.to_str()) == Some("toml") {
                let stem = path.file_stem().and_then(|s| s.to_str()).unwrap();
                assert!(
                    DEFAULT_THEME_FILES.iter().any(|(name, _)| *name == stem),
                    "Theme '{}' in themes/ is not embedded in DEFAULT_THEME_FILES",
                    stem
                );
            }
        }
    }
}

