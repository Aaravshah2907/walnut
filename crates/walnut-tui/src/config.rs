//! User configuration loading from TOML (e.g. `~/.config/walnut/config.toml`).

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use serde::{Deserialize, Serialize};
use walnut_core::currency::Currency;
use walnut_core::model::IconStyle;
use crate::keymap::Keymap;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default)]
    pub general: GeneralConfig,
    #[serde(default)]
    pub keys: HashMap<String, Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneralConfig {
    pub theme: Option<String>,
    pub icon_style: Option<String>,
    pub base_currency: Option<String>,
    pub database_path: Option<String>,
}

impl Default for GeneralConfig {
    fn default() -> Self {
        GeneralConfig {
            theme: None,
            icon_style: None,
            base_currency: None,
            database_path: None,
        }
    }
}

impl AppConfig {
    /// Standard config location: `$XDG_CONFIG_HOME/walnut/config.toml` or `~/.config/walnut/config.toml`.
    pub fn default_path() -> Option<PathBuf> {
        let home = std::env::var("HOME").ok()?;
        Some(PathBuf::from(home).join(".config").join("walnut").join("config.toml"))
    }

    /// Load configuration from file if present, else fallback to defaults.
    pub fn load_or_default(path: Option<&Path>) -> AppConfig {
        let path = match path {
            Some(p) => Some(p.to_path_buf()),
            None => Self::default_path(),
        };

        if let Some(p) = path {
            if p.exists() {
                if let Ok(content) = fs::read_to_string(&p) {
                    if let Ok(cfg) = toml::from_str::<AppConfig>(&content) {
                        return cfg;
                    }
                }
            }
        }
        AppConfig::default()
    }

    /// Apply custom key bindings to a `Keymap`.
    pub fn apply_to_keymap(&self, keymap: &mut Keymap) {
        if !self.keys.is_empty() {
            keymap.apply_overrides(self.keys.iter().map(|(k, v)| (k, v)));
        }
    }

    pub fn parsed_icon_style(&self) -> Option<IconStyle> {
        match self.general.icon_style.as_deref()? {
            "emoji" | "Emoji" => Some(IconStyle::Emoji),
            "nerd" | "Nerd" => Some(IconStyle::Nerd),
            "symbol" | "Symbol" => Some(IconStyle::Symbol),
            _ => None,
        }
    }

    pub fn parsed_base_currency(&self) -> Option<Currency> {
        self.general.base_currency.as_deref().and_then(|c| Currency::from_code(c).ok())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_config_toml() {
        let toml_str = r#"
[general]
theme = "nord"
icon_style = "nerd"
base_currency = "EUR"

[keys]
quit = ["ctrl-x"]
"#;
        let cfg: AppConfig = toml::from_str(toml_str).unwrap();
        assert_eq!(cfg.general.theme.as_deref(), Some("nord"));
        assert_eq!(cfg.parsed_icon_style(), Some(IconStyle::Nerd));
        assert_eq!(cfg.parsed_base_currency(), Some(Currency::EUR));

        let mut km = Keymap::default();
        cfg.apply_to_keymap(&mut km);
        assert!(km.keys_for(crate::keymap::Action::Quit).contains(&"Ctrl-x".to_string()));
    }
}
