//! User preferences and system customizations, safely managed and persisted in TOML.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use serde::{Deserialize, Serialize};
use walnut_core::currency::Currency;
use walnut_core::model::IconStyle;
use crate::keymap::Keymap;
use crate::theme::{CustomThemeDef, Theme};

/// Top-level user configuration & managed preferences.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default)]
    pub general: GeneralConfig,

    #[serde(default)]
    pub formatting: FormattingConfig,

    #[serde(default)]
    pub ui: UiConfig,

    #[serde(default)]
    pub maintenance: MaintenanceConfig,

    #[serde(default)]
    pub custom_theme: Option<CustomThemeDef>,

    #[serde(default)]
    pub keys: HashMap<String, Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneralConfig {
    pub theme: Option<String>,
    pub icon_style: Option<String>,
    pub base_currency: Option<String>,
    pub secondary_currency: Option<String>,
    pub displayed_currencies: Option<Vec<String>>,
    pub database_path: Option<String>,
    pub default_account: Option<String>,
    pub default_category: Option<String>,
    pub default_flow: Option<String>,
    pub fiscal_year_start: Option<u8>,
    pub account_sort: Option<String>,
    pub default_tags: Option<Vec<String>>,
}

impl Default for GeneralConfig {
    fn default() -> Self {
        GeneralConfig {
            theme: Some("dark".into()),
            icon_style: Some("emoji".into()),
            base_currency: Some("INR".into()),
            secondary_currency: Some("USD".into()),
            displayed_currencies: Some(vec![
                "USD".into(), "EUR".into(), "GBP".into(), "JPY".into(), "INR".into(), "AED".into()
            ]),
            database_path: None,
            default_account: None,
            default_category: None,
            default_flow: None,
            fiscal_year_start: Some(1),
            account_sort: Some("default".into()),
            default_tags: Some(vec![
                "tax-deductible".into(),
                "vacation".into(),
                "work-reimbursable".into(),
                "household".into(),
            ]),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FormattingConfig {
    /// Number formatting style: "period_comma" (1,234.56), "comma_period" (1.234,56), "space_comma" (1 234,56), "indian" (1,23,456.78)
    pub number_format: String,
    /// Date formatting: "YYYY-MM-DD", "DD/MM/YYYY", "MM/DD/YYYY"
    pub date_format: String,
    /// Whether to display fractional minor units/cents in summary overviews
    pub show_cents: bool,
    /// Currency symbol placement: "prefix" ($100) or "suffix" (100 $)
    pub currency_placement: String,
}

impl Default for FormattingConfig {
    fn default() -> Self {
        FormattingConfig {
            number_format: "period_comma".into(),
            date_format: "YYYY-MM-DD".into(),
            show_cents: true,
            currency_placement: "prefix".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiConfig {
    /// Privacy mode: conceals amounts with asterisks in public settings
    pub privacy_mode: bool,
    /// Require confirmation popup before deleting transactions
    pub confirm_delete: bool,
    /// Table paging jump step
    pub page_step: usize,
    /// First day of the week: "monday" or "sunday"
    pub week_starts_on: String,
    /// Whether to display archived accounts in the accounts list and dashboard
    pub show_archived_accounts: bool,
}

impl Default for UiConfig {
    fn default() -> Self {
        UiConfig {
            privacy_mode: false,
            confirm_delete: true,
            page_step: 10,
            week_starts_on: "monday".into(),
            show_archived_accounts: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MaintenanceConfig {
    /// Automatically backup database on exit
    pub auto_backup: bool,
    /// Automatically materialize due recurring occurrences on startup
    pub auto_scheduler: bool,
    /// Maximum undo actions kept in memory
    pub undo_limit: usize,
}

impl Default for MaintenanceConfig {
    fn default() -> Self {
        MaintenanceConfig {
            auto_backup: false,
            auto_scheduler: true,
            undo_limit: 50,
        }
    }
}

impl AppConfig {
    /// Standard config location: `~/.config/walnut/config.toml`
    pub fn default_path() -> Option<PathBuf> {
        let home = std::env::var("HOME").ok()?;
        Some(PathBuf::from(home).join(".config").join("walnut").join("config.toml"))
    }

    /// Load configuration from file if present, else fallback to defaults.
    pub fn load_or_default(path: Option<&Path>) -> AppConfig {
        crate::theme::install_default_themes();
        let p = match path {
            Some(p) => p.to_path_buf(),
            None => match Self::default_path() {
                Some(p) => p,
                None => return AppConfig::default(),
            },
        };

        if p.exists()
            && let Ok(content) = fs::read_to_string(&p)
                && let Ok(cfg) = toml::from_str::<AppConfig>(&content) {
                    return cfg;
                }
        AppConfig::default()
    }

    /// Save configuration atomically (write to temp file then rename).
    pub fn save(&self, path: Option<&Path>) -> Result<(), String> {
        let p = match path {
            Some(p) => p.to_path_buf(),
            None => Self::default_path().ok_or_else(|| "Could not determine config path".to_string())?,
        };

        if let Some(parent) = p.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }

        let serialized = toml::to_string_pretty(self).map_err(|e| e.to_string())?;
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let temp_path = p.with_extension(format!("tmp.{}.{nonce}", std::process::id()));
        fs::write(&temp_path, serialized).map_err(|e| e.to_string())?;
        fs::rename(&temp_path, &p).map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Apply custom key bindings to a `Keymap`.
    pub fn apply_to_keymap(&self, keymap: &mut Keymap) {
        if !self.keys.is_empty() {
            keymap.apply_overrides(self.keys.iter());
        }
    }

    pub fn resolve_theme(&self) -> Theme {
        if let Some(ref custom) = self.custom_theme {
            Theme::from_def(custom)
        } else if let Some(ref name) = self.general.theme {
            Theme::from_env_or(name)
        } else {
            Theme::dark()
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

    /// Set an individual configuration property by key string.
    pub fn set_property(&mut self, key: &str, value: &str) -> Result<(), String> {
        match key {
            "theme" => self.general.theme = Some(value.to_string()),
            "icon_style" => self.general.icon_style = Some(value.to_string()),
            "base_currency" => self.general.base_currency = Some(value.to_string()),
            "secondary_currency" => self.general.secondary_currency = Some(value.to_string()),
            "displayed_currencies" => {
                let list: Vec<String> = value
                    .split(',')
                    .map(|s| s.trim().to_uppercase())
                    .filter(|s| !s.is_empty())
                    .collect();
                self.general.displayed_currencies = Some(list);
            }
            "database_path" => self.general.database_path = Some(value.to_string()),
            "default_account" => self.general.default_account = Some(value.to_string()),
            "default_category" => self.general.default_category = Some(value.to_string()),
            "default_flow" => self.general.default_flow = Some(value.to_string()),
            "fiscal_year_start" => self.general.fiscal_year_start = Some(value.parse().map_err(|_| "Expected month (1-12)")?),
            "account_sort" => self.general.account_sort = Some(value.to_string()),
            "default_tags" => {
                let list: Vec<String> = value
                    .split(',')
                    .map(|s| s.trim().to_lowercase())
                    .filter(|s| !s.is_empty())
                    .collect();
                self.general.default_tags = Some(list);
            }
            "show_archived_accounts" => self.ui.show_archived_accounts = value.parse().map_err(|_| "Expected boolean (true/false)")?,
            "number_format" => self.formatting.number_format = value.to_string(),
            "date_format" => self.formatting.date_format = value.to_string(),
            "show_cents" => self.formatting.show_cents = value.parse().map_err(|_| "Expected boolean (true/false)")?,
            "currency_placement" => self.formatting.currency_placement = value.to_string(),
            "privacy_mode" => self.ui.privacy_mode = value.parse().map_err(|_| "Expected boolean (true/false)")?,
            "confirm_delete" => self.ui.confirm_delete = value.parse().map_err(|_| "Expected boolean (true/false)")?,
            "page_step" => self.ui.page_step = value.parse().map_err(|_| "Expected integer")?,
            "week_starts_on" => self.ui.week_starts_on = value.to_string(),
            "auto_backup" => self.maintenance.auto_backup = value.parse().map_err(|_| "Expected boolean (true/false)")?,
            "auto_scheduler" => self.maintenance.auto_scheduler = value.parse().map_err(|_| "Expected boolean (true/false)")?,
            "undo_limit" => self.maintenance.undo_limit = value.parse().map_err(|_| "Expected integer")?,
            _ => return Err(format!("Unknown configuration key: '{key}'")),
        }
        Ok(())
    }

    /// Get an individual configuration property by key string.
    pub fn get_property(&self, key: &str) -> Option<String> {
        match key {
            "theme" => self.general.theme.clone(),
            "icon_style" => self.general.icon_style.clone(),
            "base_currency" => self.general.base_currency.clone(),
            "secondary_currency" => self.general.secondary_currency.clone(),
            "displayed_currencies" => self.general.displayed_currencies.as_ref().map(|list| list.join(", ")),
            "database_path" => self.general.database_path.clone(),
            "default_account" => self.general.default_account.clone(),
            "default_category" => self.general.default_category.clone(),
            "default_flow" => self.general.default_flow.clone(),
            "fiscal_year_start" => self.general.fiscal_year_start.map(|m| m.to_string()),
            "account_sort" => self.general.account_sort.clone(),
            "default_tags" => self.general.default_tags.as_ref().map(|list| list.join(", ")),
            "show_archived_accounts" => Some(self.ui.show_archived_accounts.to_string()),
            "number_format" => Some(self.formatting.number_format.clone()),
            "date_format" => Some(self.formatting.date_format.clone()),
            "show_cents" => Some(self.formatting.show_cents.to_string()),
            "currency_placement" => Some(self.formatting.currency_placement.clone()),
            "privacy_mode" => Some(self.ui.privacy_mode.to_string()),
            "confirm_delete" => Some(self.ui.confirm_delete.to_string()),
            "page_step" => Some(self.ui.page_step.to_string()),
            "week_starts_on" => Some(self.ui.week_starts_on.clone()),
            "auto_backup" => Some(self.maintenance.auto_backup.to_string()),
            "auto_scheduler" => Some(self.maintenance.auto_scheduler.to_string()),
            "undo_limit" => Some(self.maintenance.undo_limit.to_string()),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_mutates_config() {
        let mut cfg = AppConfig::default();
        cfg.set_property("theme", "sylphrena-kaladin").unwrap();
        cfg.set_property("privacy_mode", "true").unwrap();
        cfg.set_property("page_step", "15").unwrap();
        cfg.set_property("number_format", "comma_period").unwrap();

        assert_eq!(cfg.get_property("theme").as_deref(), Some("sylphrena-kaladin"));
        assert_eq!(cfg.get_property("privacy_mode").as_deref(), Some("true"));
        assert_eq!(cfg.get_property("page_step").as_deref(), Some("15"));
        assert_eq!(cfg.get_property("number_format").as_deref(), Some("comma_period"));
    }
}
