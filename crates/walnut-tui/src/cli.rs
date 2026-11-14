//! Command-line argument definitions using Clap.

use std::path::PathBuf;
use clap::{Args, Parser, Subcommand, ValueEnum};

#[derive(Debug, Parser)]
#[command(
    name = "walnut",
    author = "Walnut Contributors",
    version,
    about = "A multi-currency expense tracker with a terminal UI, built in Rust",
    long_about = "Walnut tracks expenses, incomes, recurring subscriptions, budgets, and goals across multiple currencies. Runs in terminal UI mode by default, or performs direct CLI actions via subcommands."
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Commands>,

    /// Path to a SQLite database file (defaults to walnut.db if persistent)
    #[arg(long, global = true, value_name = "FILE")]
    pub db: Option<PathBuf>,

    /// Use the Diesel ORM backend instead of the default rusqlite backend
    #[arg(long, global = true, value_name = "FILE")]
    pub diesel: Option<Option<PathBuf>>,

    /// Path to configuration TOML file (default: ~/.config/walnut/config.toml)
    #[arg(long, global = true, value_name = "FILE")]
    pub config: Option<PathBuf>,

    /// Start a clean personal database (seeds standard categories without demo transactions)
    #[arg(long, global = true)]
    pub clean: bool,
}

#[derive(Debug, Subcommand)]
pub enum Commands {
    /// Quickly record a new transaction without launching the full TUI
    Add(AddArgs),

    /// Export transactions matching optional filters to CSV or JSON
    Export(ExportArgs),

    /// Import transactions from a CSV or JSON file
    Import(ImportArgs),

    /// Create an atomic live backup of the SQLite database
    Backup(BackupArgs),

    /// Search transactions using full-text search (SQLite FTS5)
    Search(SearchArgs),

    /// Print financial summary: net worth, account balances, and recent cashflow
    Summary,

    /// Manage user configuration and customizations (get, set, list)
    Config(ConfigArgs),

    /// Generate shell autocompletion script for zsh, bash, fish, or powershell
    Completions(CompletionsArgs),

    /// Run the interactive onboarding and setup wizard
    Setup,

    /// Check SQLite database health, foreign-key constraints, and rebuild FTS5 search index
    Doctor(DoctorArgs),

    /// Optimize SQLite storage, shrink file size, and defragment database
    Vacuum,
}

#[derive(Debug, Args)]
pub struct DoctorArgs {
    /// Automatically rebuild the SQLite FTS5 search index
    #[arg(long)]
    pub rebuild_fts: bool,
}

#[derive(Debug, Args)]
pub struct ConfigArgs {
    #[command(subcommand)]
    pub action: ConfigSubcommand,
}

#[derive(Debug, Subcommand)]
pub enum ConfigSubcommand {
    /// Get the current value of a configuration key
    Get {
        /// Configuration key (e.g. theme, number_format, privacy_mode, page_step)
        key: String,
    },
    /// Set a configuration key to a new value
    Set {
        /// Configuration key to change
        key: String,
        /// New value
        value: String,
    },
    /// List all configured preferences and customization values
    List,
}

#[derive(Debug, Args)]
pub struct AddArgs {
    /// Transaction title / description (leave empty to launch interactive wizard)
    #[arg(value_name = "TITLE")]
    pub title: Option<String>,

    /// Amount (e.g. -4.50 or 4.50 for expense, +1200 for income). Negative is expense.
    #[arg(value_name = "AMOUNT", allow_hyphen_values = true)]
    pub amount: Option<String>,

    /// Account name or ID to charge/credit (defaults to first active account)
    #[arg(short, long, value_name = "ACCOUNT")]
    pub account: Option<String>,

    /// Category name or ID (defaults to auto-detection from title)
    #[arg(short, long, value_name = "CATEGORY")]
    pub category: Option<String>,

    /// Currency code (USD, EUR, GBP, JPY, etc. Defaults to account currency)
    #[arg(long, value_name = "CODE")]
    pub currency: Option<String>,

    /// Date of the transaction in YYYY-MM-DD format (defaults to today)
    #[arg(short, long, value_name = "YYYY-MM-DD")]
    pub date: Option<String>,

    /// Optional note or description
    #[arg(short, long)]
    pub note: Option<String>,

    /// Tags separated by commas (e.g., "trip,vacation")
    #[arg(short, long)]
    pub tags: Option<String>,
}

#[derive(Debug, Args)]
pub struct ExportArgs {
    /// Destination file (.csv or .json). Prints to stdout if omitted.
    #[arg(value_name = "OUTPUT_FILE")]
    pub file: Option<PathBuf>,

    /// Export format: csv or json (inferred from file extension if file given)
    #[arg(long, value_enum, default_value = "csv")]
    pub format: ExportFormat,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum ExportFormat {
    Csv,
    Json,
}

#[derive(Debug, Args)]
pub struct ImportArgs {
    /// Source file path (.csv or .json)
    #[arg(value_name = "INPUT_FILE")]
    pub file: PathBuf,
}

#[derive(Debug, Args)]
pub struct BackupArgs {
    /// Destination backup file path (must not exist already)
    #[arg(value_name = "BACKUP_PATH")]
    pub dest: PathBuf,
}

#[derive(Debug, Args)]
pub struct SearchArgs {
    /// Search keywords or phrases
    #[arg(value_name = "QUERY")]
    pub query: String,

    /// Maximum number of matching transactions to return
    #[arg(short, long, default_value_t = 10)]
    pub limit: usize,
}

#[derive(Debug, Args)]
pub struct CompletionsArgs {
    /// Shell to generate completions for
    #[arg(value_enum)]
    pub shell: clap_complete::Shell,
}
