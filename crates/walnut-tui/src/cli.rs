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

    /// Import transactions from CSV/JSON or core data from a Cashew SQLite backup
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

    /// Manage financial accounts (list, add, edit)
    Account(AccountArgs),

    /// Manage expense and income categories (list, add, edit)
    Category(CategoryArgs),

    /// Predictive cashflow forecasting, runway clock, subscription audit, and anomaly detection
    Analytics(AnalyticsArgs),

    /// Manage spending budgets and limits (list, add, edit, delete)
    Budget(BudgetArgs),

    /// Manage savings and financial goals (list, add, edit, delete)
    Goal(GoalArgs),

    /// Transfer funds between two accounts
    Transfer(TransferArgs),

    /// Manage visual themes (list available themes, install theme files, or activate a theme)
    Theme(ThemeArgs),

    /// Interactive settings manager (pop up an interactive UI to edit and view all settings)
    Settings(SettingsArgs),

    /// Manage recurring transaction schedules and subscriptions (list, add, edit, materialize)
    Recurring(RecurringArgs),

    /// Run the browser application and its local API server
    Web(WebArgs),
}

#[derive(Debug, Args)]
pub struct WebArgs {
    /// Port for the browser development server
    #[arg(long, default_value_t = 8087)]
    pub port: u16,

    /// Port for the local Walnut API server
    #[arg(long, default_value_t = 3000)]
    pub api_port: u16,
}

#[cfg(test)]
mod web_cli_tests {
    use super::{Cli, Commands};
    use clap::Parser;

    #[test]
    fn web_command_has_loopback_dev_ports_and_allows_overrides() {
        let defaults = Cli::try_parse_from(["walnut", "web"]).unwrap();
        let Some(Commands::Web(defaults)) = defaults.command else {
            panic!("web should parse as the web command");
        };
        assert_eq!((defaults.port, defaults.api_port), (8087, 3000));

        let configured = Cli::try_parse_from([
            "walnut", "web", "--port", "9090", "--api-port", "3100",
        ])
        .unwrap();
        let Some(Commands::Web(configured)) = configured.command else {
            panic!("web should parse as the web command");
        };
        assert_eq!((configured.port, configured.api_port), (9090, 3100));
    }
}

#[derive(Debug, Args)]
pub struct BudgetArgs {
    #[command(subcommand)]
    pub command: BudgetCommands,
}

#[derive(Debug, Subcommand)]
pub enum BudgetCommands {
    /// List all budgets with their current progress, spend, and limits
    List,
    /// Add a new spending budget
    Add(BudgetAddArgs),
    /// Edit an existing budget by ID or name
    Edit(BudgetEditArgs),
    /// Delete a budget by ID or name
    Delete(BudgetDeleteArgs),
}

#[derive(Debug, Args)]
pub struct BudgetAddArgs {
    /// Budget name
    #[arg(short, long)]
    pub name: Option<String>,

    /// Limit amount (e.g. 500.00)
    #[arg(short, long)]
    pub limit: Option<String>,

    /// Currency code (defaults to base currency)
    #[arg(short, long)]
    pub currency: Option<String>,

    /// Period: daily, weekly, monthly, yearly
    #[arg(short, long, value_enum)]
    pub period: Option<CliPeriod>,

    /// Flow: income or expense (defaults to expense)
    #[arg(long, value_enum)]
    pub flow: Option<CliBudgetFlow>,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum CliBudgetFlow {
    Expense,
    Income,
}

impl CliBudgetFlow {
    pub fn is_income(self) -> bool {
        matches!(self, CliBudgetFlow::Income)
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum CliPeriod {
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

impl From<CliPeriod> for walnut_core::budget::Period {
    fn from(p: CliPeriod) -> Self {
        match p {
            CliPeriod::Daily => walnut_core::budget::Period::Daily,
            CliPeriod::Weekly => walnut_core::budget::Period::Weekly,
            CliPeriod::Monthly => walnut_core::budget::Period::Monthly,
            CliPeriod::Yearly => walnut_core::budget::Period::Yearly,
        }
    }
}

#[derive(Debug, Args)]
pub struct BudgetEditArgs {
    /// Budget ID or Name to edit
    #[arg(value_name = "ID_OR_NAME")]
    pub id_or_name: String,

    /// New budget name
    #[arg(short, long)]
    pub name: Option<String>,

    /// New limit amount
    #[arg(short, long)]
    pub limit: Option<String>,

    /// New period
    #[arg(short, long, value_enum)]
    pub period: Option<CliPeriod>,

    /// Change flow: income or expense
    #[arg(long, value_enum)]
    pub flow: Option<CliBudgetFlow>,
}

#[derive(Debug, Args)]
pub struct BudgetDeleteArgs {
    /// Budget ID or Name to delete
    #[arg(value_name = "ID_OR_NAME")]
    pub id_or_name: String,
}

#[derive(Debug, Args)]
pub struct GoalArgs {
    #[command(subcommand)]
    pub command: GoalCommands,
}

#[derive(Debug, Subcommand)]
pub enum GoalCommands {
    /// List all savings, spending, or loan goals
    List,
    /// Add a new goal
    Add(GoalAddArgs),
    /// Edit an existing goal by ID or name
    Edit(GoalEditArgs),
    /// Delete a goal by ID or name
    Delete(GoalDeleteArgs),
}

#[derive(Debug, Args)]
pub struct GoalAddArgs {
    /// Goal name
    #[arg(short, long)]
    pub name: Option<String>,

    /// Target amount (e.g. 5000.00)
    #[arg(short, long)]
    pub target: Option<String>,

    /// Currency code (defaults to base currency)
    #[arg(short, long)]
    pub currency: Option<String>,

    /// Goal kind: saving, spending, loan
    #[arg(short, long, value_enum)]
    pub kind: Option<CliGoalKind>,

    /// Optional deadline date (YYYY-MM-DD)
    #[arg(short, long)]
    pub deadline: Option<String>,

    /// Flow: income or expense (defaults to income for saving, expense otherwise)
    #[arg(long, value_enum)]
    pub flow: Option<CliBudgetFlow>,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum CliGoalKind {
    Saving,
    Spending,
    Loan,
}

impl From<CliGoalKind> for walnut_core::model::GoalKind {
    fn from(k: CliGoalKind) -> Self {
        match k {
            CliGoalKind::Saving => walnut_core::model::GoalKind::Saving,
            CliGoalKind::Spending => walnut_core::model::GoalKind::Spending,
            CliGoalKind::Loan => walnut_core::model::GoalKind::Loan,
        }
    }
}

#[derive(Debug, Args)]
pub struct GoalEditArgs {
    /// Goal ID or Name to edit
    #[arg(value_name = "ID_OR_NAME")]
    pub id_or_name: String,

    /// New goal name
    #[arg(short, long)]
    pub name: Option<String>,

    /// New target amount
    #[arg(short, long)]
    pub target: Option<String>,

    /// Change goal kind
    #[arg(short, long, value_enum)]
    pub kind: Option<CliGoalKind>,

    /// Change deadline (YYYY-MM-DD, or "none" to clear)
    #[arg(short, long)]
    pub deadline: Option<String>,

    /// Change flow: income or expense
    #[arg(long, value_enum)]
    pub flow: Option<CliBudgetFlow>,
}

#[derive(Debug, Args)]
pub struct GoalDeleteArgs {
    /// Goal ID or Name to delete
    #[arg(value_name = "ID_OR_NAME")]
    pub id_or_name: String,
}

#[derive(Debug, Args)]
pub struct AnalyticsArgs {
    #[command(subcommand)]
    pub command: AnalyticsCommands,
}

#[derive(Debug, Subcommand)]
pub enum AnalyticsCommands {
    /// Project daily cash balances across 30, 60, or 90-day time horizons
    Forecast(ForecastArgs),
    /// Calculate net operational burn rate and runway days until cash depletion
    Runway(RunwayArgs),
    /// Audit repeating subscriptions, annualized burdens, and creeping price hikes
    Subscriptions,
    /// Detect statistical spending outliers and category transaction spikes
    Anomalies(AnomaliesArgs),
}

#[derive(Debug, Args)]
pub struct ForecastArgs {
    /// Forecast horizon in days (default: 90)
    #[arg(short = 'd', long, default_value_t = 90)]
    pub horizon: u32,

    /// Filter forecast to a specific account name or ID
    #[arg(short, long)]
    pub account: Option<String>,
}

#[derive(Debug, Args)]
pub struct RunwayArgs {
    /// Historical lookback window in days to measure burn velocity (default: 60)
    #[arg(short, long, default_value_t = 60)]
    pub lookback: u32,

    /// Optional cash safety buffer (e.g. 1000.00) to keep as reserve
    #[arg(short, long)]
    pub buffer: Option<String>,
}

#[derive(Debug, Args)]
pub struct AnomaliesArgs {
    /// Sensitivity threshold in standard deviations (Z-score, default: 2.5)
    #[arg(short, long, default_value_t = 2.5)]
    pub threshold: f64,
}

#[derive(Debug, Args)]
pub struct AccountArgs {
    #[command(subcommand)]
    pub command: AccountCommands,
}

#[derive(Debug, Subcommand)]
pub enum AccountCommands {
    /// List all financial accounts with their balances and details
    List,
    /// Add a new account (interactive prompt if flags omitted)
    Add(AccountAddArgs),
    /// Edit an existing account by ID or name
    Edit(AccountEditArgs),
    /// Delete an account by ID or name
    Delete(AccountDeleteArgs),
}

#[derive(Debug, Args)]
pub struct AccountDeleteArgs {
    /// Account ID or Name to delete
    #[arg(value_name = "ID_OR_NAME")]
    pub id_or_name: String,

    /// Force deletion without confirmation prompt
    #[arg(short, long)]
    pub force: bool,
}

#[derive(Debug, Args)]
pub struct AccountAddArgs {
    /// Account name
    #[arg(short, long)]
    pub name: Option<String>,

    /// Account kind: cash, checking, savings, credit_card, investment
    #[arg(short, long, value_enum)]
    pub kind: Option<CliAccountKind>,

    /// 3-letter currency code (e.g. USD, EUR, INR)
    #[arg(short, long)]
    pub currency: Option<String>,

    /// Opening balance (e.g. 1000.00)
    #[arg(short, long)]
    pub opening: Option<String>,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum CliAccountKind {
    Cash,
    Checking,
    Current,
    Salaried,
    Expense,
    Savings,
    CreditCard,
    Investment,
    Loan,
    Mortgage,
    Other,
}

impl From<CliAccountKind> for walnut_core::model::AccountKind {
    fn from(k: CliAccountKind) -> Self {
        match k {
            CliAccountKind::Cash => walnut_core::model::AccountKind::Cash,
            CliAccountKind::Checking => walnut_core::model::AccountKind::Checking,
            CliAccountKind::Current => walnut_core::model::AccountKind::Current,
            CliAccountKind::Salaried => walnut_core::model::AccountKind::Salaried,
            CliAccountKind::Expense => walnut_core::model::AccountKind::Expense,
            CliAccountKind::Savings => walnut_core::model::AccountKind::Savings,
            CliAccountKind::CreditCard => walnut_core::model::AccountKind::CreditCard,
            CliAccountKind::Investment => walnut_core::model::AccountKind::Investment,
            CliAccountKind::Loan => walnut_core::model::AccountKind::Loan,
            CliAccountKind::Mortgage => walnut_core::model::AccountKind::Mortgage,
            CliAccountKind::Other => walnut_core::model::AccountKind::Other,
        }
    }
}

#[derive(Debug, Args)]
pub struct AccountEditArgs {
    /// Account ID or Name to edit
    #[arg(value_name = "ID_OR_NAME")]
    pub id_or_name: String,

    /// New name for the account
    #[arg(short, long)]
    pub name: Option<String>,

    /// Change account kind
    #[arg(short, long, value_enum)]
    pub kind: Option<CliAccountKind>,

    /// Set archived status (true or false)
    #[arg(short, long)]
    pub archived: Option<bool>,
}

#[derive(Debug, Args)]
pub struct CategoryArgs {
    #[command(subcommand)]
    pub command: CategoryCommands,
}

#[derive(Debug, Subcommand)]
pub enum CategoryCommands {
    /// List all categories with their flow, icon, and hierarchy
    List,
    /// Add a new category (interactive prompt if flags omitted)
    Add(CategoryAddArgs),
    /// Edit an existing category by ID or name
    Edit(CategoryEditArgs),
    /// Delete a category by ID or name
    Delete(CategoryDeleteArgs),
    /// Train auto-categorization associations from historical transactions
    Learn(CategoryLearnArgs),
}

#[derive(Debug, Args)]
pub struct CategoryLearnArgs {
    /// Limit the number of top associations displayed
    #[arg(short, long, default_value_t = 15)]
    pub limit: usize,
}

#[derive(Debug, Args)]
pub struct CategoryDeleteArgs {
    /// Category ID or Name to delete
    #[arg(value_name = "ID_OR_NAME")]
    pub id_or_name: String,

    /// Force deletion without confirmation prompt
    #[arg(short, long)]
    pub force: bool,
}

#[derive(Debug, Args)]
pub struct CategoryAddArgs {
    /// Category name
    #[arg(short, long)]
    pub name: Option<String>,

    /// Flow: expense or income
    #[arg(short, long, value_enum)]
    pub flow: Option<CliFlow>,

    /// Icon emoji (e.g. 🍔, 🏠, 💼)
    #[arg(short, long)]
    pub icon: Option<String>,

    /// Hex color code (e.g. #3b82f6)
    #[arg(short, long)]
    pub color: Option<String>,

    /// Parent category ID or name (optional)
    #[arg(short, long)]
    pub parent: Option<String>,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum CliFlow {
    Expense,
    Income,
    Investment,
    Transfer,
}

impl From<CliFlow> for walnut_core::model::Flow {
    fn from(f: CliFlow) -> Self {
        match f {
            CliFlow::Expense => walnut_core::model::Flow::Expense,
            CliFlow::Income => walnut_core::model::Flow::Income,
            CliFlow::Investment => walnut_core::model::Flow::Investment,
            CliFlow::Transfer => walnut_core::model::Flow::Transfer,
        }
    }
}

#[derive(Debug, Args)]
pub struct CategoryEditArgs {
    /// Category ID or Name to edit
    #[arg(value_name = "ID_OR_NAME")]
    pub id_or_name: String,

    /// New name for the category
    #[arg(short, long)]
    pub name: Option<String>,

    /// New icon emoji
    #[arg(short, long)]
    pub icon: Option<String>,

    /// New hex color code
    #[arg(short, long)]
    pub color: Option<String>,

    /// Change parent category ID or name ("none" to clear)
    #[arg(short, long)]
    pub parent: Option<String>,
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

    /// Repeating schedule frequency: monthly, bi-weekly, weekly, quarterly, yearly, daily
    #[arg(short, long, value_name = "FREQ")]
    pub repeat: Option<String>,

    /// Optional end date for recurring transactions (YYYY-MM-DD)
    #[arg(long, value_name = "YYYY-MM-DD")]
    pub end: Option<String>,

    /// Optional fixed installment count for recurring transactions (e.g. 24)
    #[arg(long, value_name = "COUNT")]
    pub count: Option<u32>,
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
    /// Source file path (.csv, .json, or Cashew SQLite database)
    #[arg(value_name = "INPUT_FILE")]
    pub file: PathBuf,

    /// Preview Cashew counts and conversion warnings without importing; only applies to SQLite backups
    #[arg(long)]
    pub dry_run: bool,

    /// Update existing accounts, categories, budgets, and goals from a Cashew SQLite backup (auto-backs up first)
    #[arg(long)]
    pub update: bool,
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

    /// Filter by flow: expense, income, investment, transfer
    #[arg(short, long, value_enum)]
    pub flow: Option<CliFlow>,

    /// Filter by account name or ID
    #[arg(short, long, value_name = "ACCOUNT")]
    pub account: Option<String>,

    /// Show only recurring transaction schedules
    #[arg(long)]
    pub recurring: bool,
}

#[derive(Debug, Args)]
pub struct TransferArgs {
    /// Source account (name or ID)
    #[arg(short, long, value_name = "FROM_ACCOUNT")]
    pub from: String,

    /// Destination account (name or ID)
    #[arg(short, long, value_name = "TO_ACCOUNT")]
    pub to: String,

    /// Amount to transfer (e.g. 250.00)
    #[arg(short, long, value_name = "AMOUNT")]
    pub amount: String,

    /// Date in YYYY-MM-DD format (defaults to today)
    #[arg(short, long, value_name = "YYYY-MM-DD")]
    pub date: Option<String>,

    /// Custom title for the transfer (default: "Transfer to <TO_ACCOUNT>")
    #[arg(long, value_name = "TITLE")]
    pub title: Option<String>,

    /// Optional note or description
    #[arg(short, long)]
    pub note: Option<String>,

    /// Optional transfer fee charged to the source account (e.g. 15.00)
    #[arg(long, value_name = "AMOUNT")]
    pub fee: Option<String>,

    /// Expense category for the fee (defaults to the first expense category)
    #[arg(long, value_name = "CATEGORY")]
    pub fee_category: Option<String>,
}

#[derive(Debug, Args)]
pub struct ThemeArgs {
    #[command(subcommand)]
    pub command: Option<ThemeCommands>,
}

#[derive(Debug, Subcommand)]
pub enum ThemeCommands {
    /// List all discovered themes and theme file paths
    List,
    /// Install all default theme TOML files to ~/.config/walnut/themes/
    Install,
    /// Set the active theme in configuration
    Set(ThemeSetArgs),
}

#[derive(Debug, Args)]
pub struct ThemeSetArgs {
    /// Name or path of the theme to activate
    pub name: String,
}

#[derive(Debug, Args, Default)]
pub struct SettingsArgs {
    /// Non-interactive dump of all current settings to terminal
    #[arg(short, long)]
    pub print: bool,

    /// Set a setting property directly (e.g. --set theme=catppuccin-mocha)
    #[arg(short, long, value_name = "KEY=VALUE")]
    pub set: Option<String>,

    /// Get a setting property (e.g. --get theme)
    #[arg(short, long, value_name = "KEY")]
    pub get: Option<String>,
}

#[derive(Debug, Args)]
pub struct CompletionsArgs {
    /// Shell to generate completions for
    #[arg(value_enum)]
    pub shell: clap_complete::Shell,
}

#[derive(Debug, Args)]
pub struct RecurringArgs {
    #[command(subcommand)]
    pub command: RecurringCommands,
}

#[derive(Debug, Subcommand)]
pub enum RecurringCommands {
    /// List all recurring schedules and active subscriptions
    List,
    /// Add a new recurring transaction schedule
    Add(RecurringAddArgs),
    /// Edit an existing recurring schedule (preserves previous occurrences)
    Edit(RecurringEditArgs),
    /// Materialize due recurring transactions up to a given date
    Materialize(RecurringMaterializeArgs),
    /// Skip one scheduled date without shifting the recurrence anchor
    Skip(RecurringOccurrenceArgs),
    /// Postpone one scheduled date while keeping the recurrence anchor unchanged
    Postpone(RecurringPostponeArgs),
}

#[derive(Debug, Args)]
pub struct RecurringOccurrenceArgs {
    /// Recurring transaction ID or title
    #[arg(value_name = "ID_OR_TITLE")]
    pub id_or_title: String,
    /// Scheduled date to skip (YYYY-MM-DD)
    #[arg(short, long, value_name = "YYYY-MM-DD")]
    pub date: String,
}

#[derive(Debug, Args)]
pub struct RecurringPostponeArgs {
    /// Recurring transaction ID or title
    #[arg(value_name = "ID_OR_TITLE")]
    pub id_or_title: String,
    /// Scheduled date to move (YYYY-MM-DD)
    #[arg(short, long, value_name = "YYYY-MM-DD")]
    pub date: String,
    /// New date for this occurrence (YYYY-MM-DD)
    #[arg(long, value_name = "YYYY-MM-DD")]
    pub to: String,
}

#[derive(Debug, Args)]
pub struct RecurringAddArgs {
    /// Title / description of the recurring item
    #[arg(value_name = "TITLE")]
    pub title: String,

    /// Amount (e.g. -1200.00 for rent expense, 3500 for salary income)
    #[arg(value_name = "AMOUNT", allow_hyphen_values = true)]
    pub amount: String,

    /// Account name or ID
    #[arg(short, long, value_name = "ACCOUNT")]
    pub account: Option<String>,

    /// Category name or ID
    #[arg(short, long, value_name = "CATEGORY")]
    pub category: Option<String>,

    /// Start date in YYYY-MM-DD format (defaults to today)
    #[arg(short, long, value_name = "YYYY-MM-DD")]
    pub date: Option<String>,

    /// Repeat frequency: monthly, bi-weekly, weekly, quarterly, yearly, daily (default: monthly)
    #[arg(short, long, default_value = "monthly")]
    pub repeat: String,

    /// Optional note or description
    #[arg(short, long)]
    pub note: Option<String>,

    /// Optional end date in YYYY-MM-DD format
    #[arg(long, value_name = "YYYY-MM-DD")]
    pub end: Option<String>,

    /// Optional fixed installment count (e.g. 24 for 24 payments)
    #[arg(long, value_name = "COUNT")]
    pub count: Option<u32>,
}

#[derive(Debug, Args)]
pub struct RecurringEditArgs {
    /// Transaction ID or Title of the recurring schedule to edit
    #[arg(value_name = "ID_OR_TITLE")]
    pub id_or_title: String,

    /// New amount (e.g. -1250.00)
    #[arg(short, long, value_name = "AMOUNT", allow_hyphen_values = true)]
    pub amount: Option<String>,

    /// Effective date from which this change applies (YYYY-MM-DD). Prior occurrences are preserved.
    #[arg(short, long, value_name = "YYYY-MM-DD")]
    pub date: Option<String>,

    /// New repeat frequency: monthly, bi-weekly, weekly, quarterly, yearly, daily, one-off
    #[arg(short, long, value_name = "FREQ")]
    pub repeat: Option<String>,

    /// New title
    #[arg(short, long)]
    pub title: Option<String>,

    /// New note
    #[arg(short, long)]
    pub note: Option<String>,

    /// New end date in YYYY-MM-DD format
    #[arg(long, value_name = "YYYY-MM-DD")]
    pub end: Option<String>,

    /// Set fixed installment count (e.g. 24)
    #[arg(long, value_name = "COUNT")]
    pub count: Option<u32>,

    /// Clear the end date, making schedule ongoing indefinitely
    #[arg(long)]
    pub clear_end: bool,
}

#[derive(Debug, Args)]
pub struct RecurringMaterializeArgs {
    /// Materialize due occurrences up to this date (YYYY-MM-DD, defaults to today)
    #[arg(short, long, value_name = "YYYY-MM-DD")]
    pub until: Option<String>,
}
