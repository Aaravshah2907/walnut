//! Application state and the `update` logic: every key press, mouse event and background
//! result becomes a `Msg`, and `App::on_msg` is the only place that changes state.

use std::collections::HashSet;
use std::sync::Arc;
use std::sync::mpsc::Sender;

use chrono::NaiveDate;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::Rect;
use ratatui::widgets::TableState;
use walnut_core::{Currency, Money};
use walnut_core::model::*;
use walnut_core::rates::{RateProvider, RateTable};
use walnut_core::repo::{RepoError, Repository};
use walnut_core::rules::TitleRules;
use walnut_core::validate::{Context, validate_transaction};

use crate::data::Dataset;
use crate::form::{Field, Form};
use crate::fuzzy;
use crate::keymap::{Action, Keymap};
use crate::theme::Theme;
use crate::widgets::input::InputState;

// ANCHOR: msg
/// Everything that can happen to the app. Background threads send `Msg`s through a channel,
/// so the event loop has exactly one input type to handle.
#[derive(Debug)]
pub enum Msg {
    Key(KeyEvent),
    Mouse(MouseEvent),
    Resize,
    Tick,
    RatesFetched(Result<RateTable, String>),
}
// ANCHOR_END: msg

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Dashboard,
    Transactions,
    Accounts,
    Categories,
    Budgets,
    Goals,
    Reports,
    Settings,
}

impl Tab {
    pub const ALL: [Tab; 8] = [
        Tab::Dashboard,
        Tab::Transactions,
        Tab::Accounts,
        Tab::Categories,
        Tab::Budgets,
        Tab::Goals,
        Tab::Reports,
        Tab::Settings,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Tab::Dashboard => "Dashboard",
            Tab::Transactions => "Transactions",
            Tab::Accounts => "Accounts",
            Tab::Categories => "Categories",
            Tab::Budgets => "Budgets",
            Tab::Goals => "Goals",
            Tab::Reports => "Reports",
            Tab::Settings => "Settings",
        }
    }

    pub fn short_title(self) -> &'static str {
        match self {
            Tab::Dashboard => "Dashboard",
            Tab::Transactions => "Txs",
            Tab::Accounts => "Acc",
            Tab::Categories => "Cat",
            Tab::Budgets => "Bud",
            Tab::Goals => "Goal",
            Tab::Reports => "Rep",
            Tab::Settings => "Set",
        }
    }

    pub fn index(self) -> usize {
        Tab::ALL.iter().position(|t| *t == self).unwrap_or(0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlowFilter {
    All,
    Expense,
    Income,
    Upcoming,
    Recurring,
    Uncategorized,
    ThisMonth,
    Transfers,
}

impl FlowFilter {
    pub fn next(self) -> FlowFilter {
        match self {
            FlowFilter::All => FlowFilter::Expense,
            FlowFilter::Expense => FlowFilter::Income,
            FlowFilter::Income => FlowFilter::Upcoming,
            FlowFilter::Upcoming => FlowFilter::Recurring,
            FlowFilter::Recurring => FlowFilter::Uncategorized,
            FlowFilter::Uncategorized => FlowFilter::ThisMonth,
            FlowFilter::ThisMonth => FlowFilter::Transfers,
            FlowFilter::Transfers => FlowFilter::All,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            FlowFilter::All => "all",
            FlowFilter::Expense => "expenses",
            FlowFilter::Income => "income",
            FlowFilter::Upcoming => "upcoming",
            FlowFilter::Recurring => "recurring",
            FlowFilter::Uncategorized => "uncategorized",
            FlowFilter::ThisMonth => "this month",
            FlowFilter::Transfers => "transfers",
        }
    }

    fn matches(self, tx: &Transaction, today: NaiveDate) -> bool {
        use chrono::Datelike;
        match self {
            FlowFilter::All => true,
            FlowFilter::Expense => tx.amount.is_negative() && tx.status == TxStatus::Paid,
            FlowFilter::Income => !tx.amount.is_negative() && tx.status == TxStatus::Paid,
            FlowFilter::Upcoming => tx.status == TxStatus::Upcoming,
            FlowFilter::Recurring => tx.recurrence.is_some(),
            FlowFilter::Uncategorized => tx.category.is_none() && tx.kind != TxKind::Transfer,
            FlowFilter::ThisMonth => tx.date.year() == today.year() && tx.date.month() == today.month(),
            FlowFilter::Transfers => tx.kind == TxKind::Transfer,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TxSort {
    #[default]
    DateDesc,
    DateAsc,
    AmountDesc,
    AmountAsc,
    TitleAsc,
    TitleDesc,
}

impl TxSort {
    pub fn next(self) -> TxSort {
        match self {
            TxSort::DateDesc => TxSort::DateAsc,
            TxSort::DateAsc => TxSort::AmountDesc,
            TxSort::AmountDesc => TxSort::AmountAsc,
            TxSort::AmountAsc => TxSort::TitleAsc,
            TxSort::TitleAsc => TxSort::TitleDesc,
            TxSort::TitleDesc => TxSort::DateDesc,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            TxSort::DateDesc => "date ↓",
            TxSort::DateAsc => "date ↑",
            TxSort::AmountDesc => "amount ↓",
            TxSort::AmountAsc => "amount ↑",
            TxSort::TitleAsc => "title A-Z",
            TxSort::TitleDesc => "title Z-A",
        }
    }
}

pub struct TxView {
    pub table: TableState,
    pub search: InputState,
    pub searching: bool,
    pub filter: FlowFilter,
    pub sort: TxSort,
    pub account_filter: Option<AccountId>,
    pub category_filter: Vec<CategoryId>,
    pub goal_filter: Option<GoalId>,
    pub date_range: Option<(NaiveDate, NaiveDate)>,
    pub tx_id_filter: Option<Vec<TransactionId>>,
    pub marked: HashSet<TransactionId>,
}

impl TxView {
    pub fn has_scoped_filters(&self) -> bool {
        self.account_filter.is_some()
            || !self.category_filter.is_empty()
            || self.goal_filter.is_some()
            || self.date_range.is_some()
            || self.tx_id_filter.is_some()
    }

    pub fn clear_all_filters(&mut self) {
        self.search.clear();
        self.filter = FlowFilter::All;
        self.account_filter = None;
        self.category_filter.clear();
        self.goal_filter = None;
        self.date_range = None;
        self.tx_id_filter = None;
    }

    fn matches_scoped(&self, tx: &Transaction) -> bool {
        if let Some(aid) = self.account_filter
            && tx.account != aid
        {
            return false;
        }
        if !self.category_filter.is_empty()
            && !tx.category.is_some_and(|cid| self.category_filter.contains(&cid))
        {
            return false;
        }
        if let Some(gid) = self.goal_filter
            && tx.goal != Some(gid)
        {
            return false;
        }
        if let Some((start, end)) = self.date_range
            && (tx.date < start || tx.date > end)
        {
            return false;
        }
        if let Some(ids) = &self.tx_id_filter
            && !ids.contains(&tx.id)
        {
            return false;
        }
        true
    }
}

// ANCHOR: overlay
/// What is drawn on top of the current tab. Only one overlay is open at a time, and while it
/// is open it receives all keys: that is how "modal" behaviour works in a terminal app.
pub enum Overlay {
    None,
    Help,
    Palette(PaletteState),
    Confirm(Confirm),
    Form(Box<Form>),
    AccountForm(Box<crate::form::AccountForm>),
    CategoryForm(Box<crate::form::CategoryForm>),
    BudgetForm(Box<crate::form::BudgetForm>),
    GoalForm(Box<crate::form::GoalForm>),
    CategoryPicker(CategoryPicker),
    FilePicker(crate::widgets::file_picker::FilePickerState, FilePickerAction),
    QuickAdd(InputState),
    ThemePicker(ThemePickerState),
}

pub struct ThemePickerState {
    pub themes: Vec<String>,
    pub selected: usize,
    pub original_theme: Theme,
    pub original_name: String,
    pub original_config_theme: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilePickerAction {
    ImportCsv,
    ImportJson,
    ExportCsv,
    ExportJson,
    ImportCashew,
    RestoreBackup,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaletteGroup {
    GoTo,
    Filter,
    Add,
    EditAccount,
    EditCategory,
    EditBudget,
    EditGoal,
    ImportExport,
}

impl PaletteGroup {
    pub fn title(self) -> &'static str {
        match self {
            PaletteGroup::GoTo => "Go to",
            PaletteGroup::Filter => "Filter",
            PaletteGroup::Add => "Add",
            PaletteGroup::EditAccount => "Edit account",
            PaletteGroup::EditCategory => "Edit category",
            PaletteGroup::EditBudget => "Edit budget",
            PaletteGroup::EditGoal => "Edit goal",
            PaletteGroup::ImportExport => "Import / Export",
        }
    }
}

pub struct PaletteState {
    pub query: InputState,
    pub selected: usize,
    pub scope: Option<PaletteGroup>,
}

pub struct Confirm {
    pub message: String,
    pub ids: Vec<TransactionId>,
    pub budget: Option<BudgetId>,
    pub goal: Option<GoalId>,
    pub account: Option<AccountId>,
    pub category: Option<CategoryId>,
}

impl Confirm {
    pub fn txs(message: String, ids: Vec<TransactionId>) -> Self {
        Self { message, ids, budget: None, goal: None, account: None, category: None }
    }
    pub fn budget(message: String, id: BudgetId) -> Self {
        Self { message, ids: Vec::new(), budget: Some(id), goal: None, account: None, category: None }
    }
    pub fn goal(message: String, id: GoalId) -> Self {
        Self { message, ids: Vec::new(), budget: None, goal: Some(id), account: None, category: None }
    }
    pub fn account(message: String, id: AccountId) -> Self {
        Self { message, ids: Vec::new(), budget: None, goal: None, account: Some(id), category: None }
    }
    pub fn category(message: String, id: CategoryId) -> Self {
        Self { message, ids: Vec::new(), budget: None, goal: None, account: None, category: Some(id) }
    }
}

pub struct CategoryPicker {
    pub ids: Vec<TransactionId>,
    pub selected: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Group(PaletteGroup),
    Do(Action),
    Filter(FlowFilter),
    FilterAccount(AccountId),
    FilterCategory(CategoryId),
    FilterGoal(GoalId),
    BulkCategory,
    BrowseImportCsv,
    BrowseImportJson,
    BrowseExportCsv,
    BrowseExportJson,
    QuickExportCsv,
    QuickExportJson,
    BrowseImportCashew,
    BrowseRestoreBackup,
    BackupDb,
    CheckIntegrity,
    CheckUpdates,
    SwitchTheme,
    AddAccount,
    EditAccount(AccountId),
    AddCategory,
    EditCategory(CategoryId),
    AddBudget,
    EditBudget(BudgetId),
    AddGoal,
    EditGoal(GoalId),
}
// ANCHOR_END: overlay

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DueAlert {
    pub count: usize,
    pub total: Money,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BudgetAlert {
    pub budget_id: BudgetId,
    pub name: String,
    pub fraction: f64,
    pub over: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct StatusAlerts {
    pub due_recurring: Option<DueAlert>,
    pub budgets: Vec<BudgetAlert>,
}

impl StatusAlerts {
    pub fn is_empty(&self) -> bool {
        self.due_recurring.is_none() && self.budgets.is_empty()
    }
}

pub enum Undo {
    Added(Vec<TransactionId>),
    Deleted(Vec<Transaction>),
    Edited(Transaction),
    EditedBatch(Vec<Transaction>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Error,
}

pub struct Toast {
    pub text: String,
    pub kind: ToastKind,
    pub ttl: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TxChipKind {
    Flow,
    Account,
    Category,
    Goal,
    DateRange,
    TxIds,
    Sort,
}

/// Where things were drawn last frame, so mouse clicks can be mapped back to them.
#[derive(Default)]
pub struct Hits {
    pub tabs: Vec<(Rect, Tab)>,
    pub tx_rows: Option<Rect>,
    pub tx_chips: Vec<(Rect, TxChipKind)>,
}

// ANCHOR: app
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountSort {
    Default,
    BalanceDesc,
    Kind,
    Name,
}

impl AccountSort {
    pub fn label(self) -> &'static str {
        match self {
            AccountSort::Default => "Default",
            AccountSort::BalanceDesc => "Balance (High-Low)",
            AccountSort::Kind => "Account Type",
            AccountSort::Name => "Name (A-Z)",
        }
    }
}

pub struct App {
    pub repo: Box<dyn Repository>,
    pub db_path: Option<std::path::PathBuf>,
    pub data: Dataset,
    pub config: crate::config::AppConfig,
    pub rules: TitleRules,
    pub theme: Theme,
    pub keymap: Keymap,
    pub tab: Tab,
    pub tx: TxView,
    pub account_sel: usize,
    pub account_scroll: usize,
    pub accounts_focus_tx: bool,
    pub account_tx_sel: usize,
    pub account_tx_scroll: usize,
    pub account_sort: AccountSort,
    pub category_sel: usize,
    pub category_scroll: usize,
    pub categories_focus_tx: bool,
    pub category_tx_sel: usize,
    pub category_tx_scroll: usize,
    pub collapsed_categories: HashSet<CategoryId>,
    pub budget_sel: usize,
    pub budget_scroll: usize,
    pub goal_sel: usize,
    pub goal_scroll: usize,
    pub settings_sel: usize,
    pub settings_scroll: usize,
    pub report_days: i64,
    pub forecast_mode: bool,
    pub overlay: Overlay,
    pub toast: Option<Toast>,
    pub undo: Vec<Undo>,
    pub hits: Hits,
    pub should_quit: bool,
    pub refreshing: bool,
    pub tick: u64,
    pub sender: Option<Sender<Msg>>,
    pub provider: Option<Arc<dyn RateProvider + Send + Sync>>,
}
// ANCHOR_END: app

impl App {
    pub fn new(repo: Box<dyn Repository>, today: NaiveDate, keymap: Keymap) -> Result<App, RepoError> {
        let config = crate::config::AppConfig::load_or_default(None);
        Self::new_with_config(repo, today, keymap, config)
    }

    /// Construct an app with an explicit configuration, useful for isolated tests and embedders.
    pub fn new_with_config(
        repo: Box<dyn Repository>,
        today: NaiveDate,
        keymap: Keymap,
        config: crate::config::AppConfig,
    ) -> Result<App, RepoError> {
        let data = Dataset::load(repo.as_ref(), today)?;
        let theme = Theme::from_env_or(&data.settings.theme);
        let mut app = App {
            repo,
            db_path: None,
            rules: TitleRules::default(),
            theme,
            keymap,
            tab: Tab::Dashboard,
            tx: TxView {
                table: TableState::default().with_selected(Some(0)),
                search: InputState::default(),
                searching: false,
                filter: FlowFilter::All,
                sort: TxSort::DateDesc,
                account_filter: None,
                category_filter: Vec::new(),
                goal_filter: None,
                date_range: None,
                tx_id_filter: None,
                marked: HashSet::new(),
            },
            account_sel: 0,
            account_scroll: 0,
            accounts_focus_tx: false,
            account_tx_sel: 0,
            account_tx_scroll: 0,
            account_sort: AccountSort::Default,
            category_sel: 0,
            category_scroll: 0,
            categories_focus_tx: false,
            category_tx_sel: 0,
            category_tx_scroll: 0,
            collapsed_categories: HashSet::new(),
            budget_sel: 0,
            budget_scroll: 0,
            goal_sel: 0,
            goal_scroll: 0,
            settings_sel: 0,
            settings_scroll: 0,
            report_days: 90,
            forecast_mode: false,
            overlay: Overlay::None,
            toast: None,
            undo: Vec::new(),
            hits: Hits::default(),
            should_quit: false,
            refreshing: false,
            tick: 0,
            sender: None,
            provider: None,
            data,
            config,
        };
        app.rebuild_rules();
        Ok(app)
    }

    fn rebuild_rules(&mut self) {
        let mut rules = TitleRules::default();
        for tx in self.data.transactions.iter().rev() {
            if let Some(c) = tx.category {
                rules.learn(&tx.title, c);
            }
        }
        self.rules = rules;
    }

    /// Re-read everything from the repository (after any change) and keep selections valid.
    pub fn reload(&mut self) {
        match Dataset::load(self.repo.as_ref(), self.data.today) {
            Ok(data) => self.data = data,
            Err(e) => return self.error(format!("reload failed: {e}")),
        }
        let alive: HashSet<TransactionId> = self.data.transactions.iter().map(|t| t.id).collect();
        self.tx.marked.retain(|id| alive.contains(id));
        let len = self.visible_txs().len();
        let sel = self.tx.table.selected().unwrap_or(0).min(len.saturating_sub(1));
        self.tx.table.select(if len == 0 { None } else { Some(sel) });
        self.account_sel = self.account_sel.min(self.visible_accounts().len().saturating_sub(1));
        let acc_tx_len = self.selected_account_txs().len();
        self.account_tx_sel = self.account_tx_sel.min(acc_tx_len.saturating_sub(1));
        if acc_tx_len == 0 {
            self.accounts_focus_tx = false;
            self.account_tx_scroll = 0;
        }
        self.category_sel = self.category_sel.min(self.visible_categories().len().saturating_sub(1));
        let cat_tx_len = self.selected_category_txs().len();
        self.category_tx_sel = self.category_tx_sel.min(cat_tx_len.saturating_sub(1));
        if cat_tx_len == 0 {
            self.categories_focus_tx = false;
            self.category_tx_scroll = 0;
        }
        self.budget_sel = self.budget_sel.min(self.visible_budgets().len().saturating_sub(1));
        self.goal_sel = self.goal_sel.min(self.visible_goals().len().saturating_sub(1));
        self.rebuild_rules();
    }

    /// Visible accounts list respecting archive visibility and active sort order.
    pub fn visible_accounts(&self) -> Vec<&walnut_core::model::Account> {
        let conv = self.data.converter();
        let show_archived = self.config.ui.show_archived_accounts;
        let mut visible: Vec<&walnut_core::model::Account> = self
            .data
            .accounts
            .iter()
            .filter(|a| show_archived || !a.archived)
            .collect();

        match self.account_sort {
            AccountSort::Default => {}
            AccountSort::BalanceDesc => {
                visible.sort_by_key(|a| {
                    let bal = walnut_core::report::account_balance(a, &self.data.transactions);
                    -conv.convert(bal).map(|m| m.minor()).unwrap_or(bal.minor())
                });
            }
            AccountSort::Kind => {
                visible.sort_by_key(|a| format!("{:?}", a.kind));
            }
            AccountSort::Name => {
                visible.sort_by_key(|a| a.name.to_lowercase());
            }
        }
        visible
    }

    pub fn selected_account(&self) -> Option<&walnut_core::model::Account> {
        self.visible_accounts().get(self.account_sel).copied()
    }

    /// Paid transactions belonging to the currently selected account.
    pub fn selected_account_txs(&self) -> Vec<&walnut_core::model::Transaction> {
        let Some(account) = self.selected_account() else {
            return Vec::new();
        };
        self.data
            .transactions
            .iter()
            .filter(|t| t.account == account.id && t.status == walnut_core::model::TxStatus::Paid)
            .collect()
    }

    /// Paid transactions belonging to the selected category (including collapsed subcategories).
    pub fn selected_category_txs(&self) -> Vec<&walnut_core::model::Transaction> {
        let Some(cat) = self.selected_category() else {
            return Vec::new();
        };
        let mut ids = HashSet::new();
        ids.insert(cat.id);
        if self.collapsed_categories.contains(&cat.id) {
            let mut changed = true;
            while changed {
                changed = false;
                for c in &self.data.categories {
                    if c.parent.is_some_and(|p| ids.contains(&p)) && ids.insert(c.id) {
                        changed = true;
                    }
                }
            }
        }
        self.data
            .transactions
            .iter()
            .filter(|t| t.category.is_some_and(|cid| ids.contains(&cid)) && t.status == walnut_core::model::TxStatus::Paid)
            .collect()
    }

    /// Visible categories hierarchy respecting collapsed nodes and `show_archived_accounts`.
    pub fn visible_categories(&self) -> Vec<(&walnut_core::model::Category, usize)> {
        let show_archived = self.config.ui.show_archived_accounts;
        let tree = self.data.category_tree();
        let mut visible = Vec::new();
        for (cat, depth) in &tree {
            if !show_archived && cat.archived {
                continue;
            }
            let mut cur = cat.parent;
            let mut hidden = false;
            while let Some(pid) = cur {
                let parent = self.data.categories.iter().find(|c| c.id == pid);
                if self.collapsed_categories.contains(&pid)
                    || (!show_archived && parent.is_some_and(|p| p.archived))
                {
                    hidden = true;
                    break;
                }
                cur = parent.and_then(|c| c.parent);
            }
            if !hidden {
                visible.push((*cat, *depth));
            }
        }
        visible
    }

    /// Visible budgets respecting `show_archived_accounts`.
    pub fn visible_budgets(&self) -> Vec<&walnut_core::model::Budget> {
        let show_archived = self.config.ui.show_archived_accounts;
        self.data.budgets.iter().filter(|b| show_archived || !b.archived).collect()
    }

    /// Visible goals respecting `show_archived_accounts`.
    pub fn visible_goals(&self) -> Vec<&walnut_core::model::Goal> {
        let show_archived = self.config.ui.show_archived_accounts;
        self.data.goals.iter().filter(|g| show_archived || !g.archived).collect()
    }

    /// Currently highlighted category in the categories hierarchy
    pub fn selected_category(&self) -> Option<&walnut_core::model::Category> {
        let visible = self.visible_categories();
        visible.get(self.category_sel).map(|(c, _)| *c)
    }

    // ANCHOR: visible
    /// The transactions the list shows: filter, scoped chips, search, and sort applied.
    pub fn visible_txs(&self) -> Vec<&Transaction> {
        let today = self.data.today;
        let query = self.tx.search.value().trim();
        let mut matched: Vec<&Transaction> = if query.is_empty() {
            self.data
                .transactions
                .iter()
                .filter(|t| self.tx.filter.matches(t, today) && self.tx.matches_scoped(t))
                .collect()
        } else if let Ok(matching_ids) = self.repo.search(query, 1000)
            && !matching_ids.is_empty()
        {
            let id_order: std::collections::HashMap<TransactionId, usize> = matching_ids
                .iter()
                .enumerate()
                .map(|(idx, &id)| (id, idx))
                .collect();

            let mut hits: Vec<&Transaction> = self
                .data
                .transactions
                .iter()
                .filter(|t| {
                    self.tx.filter.matches(t, today)
                        && self.tx.matches_scoped(t)
                        && id_order.contains_key(&t.id)
                })
                .collect();

            hits.sort_by_key(|t| id_order.get(&t.id).copied().unwrap_or(usize::MAX));
            hits
        } else {
            let needle = query.to_lowercase();
            self.data
                .transactions
                .iter()
                .filter(|t| self.tx.filter.matches(t, today) && self.tx.matches_scoped(t))
                .filter(|t| {
                    t.title.to_lowercase().contains(&needle)
                        || t.note.to_lowercase().contains(&needle)
                        || self.data.category(t.category).is_some_and(|c| c.name.to_lowercase().contains(&needle))
                })
                .collect()
        };

        match self.tx.sort {
            TxSort::DateDesc => {}
            TxSort::DateAsc => matched.sort_by(|a, b| a.date.cmp(&b.date).then_with(|| a.id.0.cmp(&b.id.0))),
            TxSort::AmountDesc => matched.sort_by(|a, b| {
                b.amount.abs().minor().cmp(&a.amount.abs().minor()).then_with(|| b.date.cmp(&a.date))
            }),
            TxSort::AmountAsc => matched.sort_by(|a, b| {
                a.amount.abs().minor().cmp(&b.amount.abs().minor()).then_with(|| b.date.cmp(&a.date))
            }),
            TxSort::TitleAsc => matched.sort_by(|a, b| {
                a.title.to_lowercase().cmp(&b.title.to_lowercase()).then_with(|| b.date.cmp(&a.date))
            }),
            TxSort::TitleDesc => matched.sort_by(|a, b| {
                b.title.to_lowercase().cmp(&a.title.to_lowercase()).then_with(|| b.date.cmp(&a.date))
            }),
        }
        matched
    }
    // ANCHOR_END: visible

    pub fn selected_tx(&self) -> Option<&Transaction> {
        let i = self.tx.table.selected()?;
        self.visible_txs().get(i).copied()
    }

    pub fn toast(&mut self, text: impl Into<String>) {
        self.toast = Some(Toast { text: text.into(), kind: ToastKind::Info, ttl: 16 });
    }

    pub fn error(&mut self, text: impl Into<String>) {
        self.toast = Some(Toast { text: text.into(), kind: ToastKind::Error, ttl: 24 });
    }

    // ANCHOR: on_msg
    pub fn on_msg(&mut self, msg: Msg) {
        match msg {
            Msg::Key(key) => self.on_key(key),
            Msg::Mouse(m) => self.on_mouse(m),
            Msg::Resize => {}
            Msg::Tick => {
                self.tick += 1;
                if let Some(t) = &mut self.toast {
                    t.ttl = t.ttl.saturating_sub(1);
                    if t.ttl == 0 {
                        self.toast = None;
                    }
                }
            }
            Msg::RatesFetched(result) => {
                self.refreshing = false;
                match result {
                    Ok(table) => match self.repo.save_rates(&table) {
                        Ok(()) => {
                            self.reload();
                            self.toast(format!("Exchange rates updated ({} currencies)", table.currencies().count()));
                        }
                        Err(e) => self.error(format!("could not save rates: {e}")),
                    },
                    Err(e) => self.error(format!("rates: {e}")),
                }
            }
        }
    }
    // ANCHOR_END: on_msg

    fn on_key(&mut self, key: KeyEvent) {
        match &self.overlay {
            Overlay::Form(_) => return self.form_key(key),
            Overlay::AccountForm(_) => return self.account_form_key(key),
            Overlay::CategoryForm(_) => return self.category_form_key(key),
            Overlay::BudgetForm(_) => return self.budget_form_key(key),
            Overlay::GoalForm(_) => return self.goal_form_key(key),
            Overlay::Palette(_) => return self.palette_key(key),
            Overlay::Confirm(_) => return self.confirm_key(key),
            Overlay::CategoryPicker(_) => return self.picker_key(key),
            Overlay::FilePicker(..) => return self.file_picker_key(key),
            Overlay::QuickAdd(_) => return self.quick_add_key(key),
            Overlay::ThemePicker(_) => return self.theme_picker_key(key),
            Overlay::Help => {
                self.overlay = Overlay::None;
                return;
            }
            Overlay::None => {}
        }
        if self.tx.searching {
            return self.search_key(key);
        }
        if let Some(action) = self.keymap.action(&key) {
            self.dispatch(action);
        }
    }

    // ANCHOR: dispatch
    pub fn dispatch(&mut self, action: Action) {
        match action {
            Action::Quit => self.should_quit = true,
            Action::NextTab => self.goto((self.tab.index() + 1) % Tab::ALL.len()),
            Action::PrevTab => self.goto((self.tab.index() + Tab::ALL.len() - 1) % Tab::ALL.len()),
            Action::GotoTab(i) => self.goto(i),
            Action::Up => self.move_selection(-1),
            Action::Down => self.move_selection(1),
            Action::PageUp => self.move_selection(-10),
            Action::PageDown => self.move_selection(10),
            Action::Top => self.move_selection(i64::MIN / 2),
            Action::Bottom => self.move_selection(i64::MAX / 2),
            Action::Left => self.change_value(-1),
            Action::Right => self.change_value(1),
            Action::Search => {
                self.tab = Tab::Transactions;
                self.tx.searching = true;
            }
            Action::Add => {
                match self.tab {
                    Tab::Accounts => {
                        let form = crate::form::AccountForm::new_create(self.data.settings.base_currency);
                        self.overlay = Overlay::AccountForm(Box::new(form));
                    }
                    Tab::Categories => {
                        let form = crate::form::CategoryForm::new_create();
                        self.overlay = Overlay::CategoryForm(Box::new(form));
                    }
                    Tab::Budgets => {
                        let form = crate::form::BudgetForm::new_create(self.data.settings.base_currency)
                            .with_categories(&self.data.categories);
                        self.overlay = Overlay::BudgetForm(Box::new(form));
                    }
                    Tab::Goals => {
                        let form = crate::form::GoalForm::new_create(self.data.settings.base_currency);
                        self.overlay = Overlay::GoalForm(Box::new(form));
                    }
                    _ => {
                        let def_acc = self.config.general.default_account.as_deref();
                        let def_cat = self.config.general.default_category.as_deref();
                        let def_flow = self.config.general.default_flow.as_deref();
                        self.overlay = Overlay::Form(Box::new(Form::with_defaults(&self.data, def_acc, def_cat, def_flow)));
                    }
                }
            }
            Action::NewTransfer => {
                self.overlay = Overlay::Form(Box::new(Form::new_transfer(&self.data)));
            }
            Action::QuickAdd => {
                self.overlay = Overlay::QuickAdd(InputState::default());
            }
            Action::Edit => self.activate(),
            Action::Confirm => self.confirm_selected(),
            Action::Delete => self.ask_delete(),
            Action::ToggleMark => self.toggle_mark(),
            Action::ClearMarks | Action::Cancel => {
                self.tx.marked.clear();
                self.tx.clear_all_filters();
            }
            Action::Help => self.overlay = Overlay::Help,
            Action::Palette => {
                self.overlay = Overlay::Palette(PaletteState { query: InputState::default(), selected: 0, scope: None });
            }
            Action::CycleFilter => {
                if self.tab == Tab::Transactions {
                    self.tx.filter = self.tx.filter.next();
                    self.tx.table.select(Some(0));
                } else if matches!(self.tab, Tab::Dashboard | Tab::Reports) {
                    self.forecast_mode = !self.forecast_mode;
                    let state = if self.forecast_mode { "forecast projection" } else { "historical net worth" };
                    self.toast(format!("Display mode: {state}"));
                }
            }
            Action::CycleTheme => self.change_setting(0, 1),
            Action::ToggleIcons => self.change_setting(2, 1),
            Action::RefreshRates => self.refresh_rates(),
            Action::MarkPaid => self.mark_paid(),
            Action::BulkCategory => {
                if self.tab == Tab::Transactions {
                    self.open_picker();
                }
            }
            Action::JumpDue => self.jump_to_due(),
            Action::MaterializeDue => self.materialize_due(),
            Action::Undo => self.undo_last(),
            Action::Yank => self.yank_selected(),
            Action::OpenEditor => self.open_editor_for_note(),
            Action::TogglePrivacy => {
                self.config.ui.privacy_mode = !self.config.ui.privacy_mode;
                let state = if self.config.ui.privacy_mode { "on" } else { "off" };
                self.toast(format!("Privacy mode: {state}"));
                let _ = self.config.save(None);
            }
            Action::ToggleArchived => {
                self.config.ui.show_archived_accounts = !self.config.ui.show_archived_accounts;
                let state = if self.config.ui.show_archived_accounts { "shown" } else { "hidden" };
                self.toast(format!("Archived items: {state}"));
                let _ = self.config.save(None);
            }
            Action::CycleSort => {
                if self.tab == Tab::Transactions {
                    self.tx.sort = self.tx.sort.next();
                    self.tx.table.select(Some(0));
                    self.toast(format!("Sort: {}", self.tx.sort.label()));
                } else if self.tab == Tab::Accounts {
                    self.account_sort = match self.account_sort {
                        AccountSort::Default => AccountSort::BalanceDesc,
                        AccountSort::BalanceDesc => AccountSort::Kind,
                        AccountSort::Kind => AccountSort::Name,
                        AccountSort::Name => AccountSort::Default,
                    };
                    self.config.general.account_sort = Some(format!("{:?}", self.account_sort).to_lowercase());
                    let _ = self.config.save(None);
                    self.toast(format!("Account sort: {}", self.account_sort.label()));
                }
            }
        }
    }
    // ANCHOR_END: dispatch

    fn goto(&mut self, i: usize) {
        self.tab = Tab::ALL[i.min(Tab::ALL.len() - 1)];
    }

    pub fn move_selection(&mut self, delta: i64) {
        let step = |current: usize, len: usize| -> usize {
            (current as i64).saturating_add(delta).clamp(0, len.saturating_sub(1) as i64) as usize
        };
        match self.tab {
            Tab::Transactions => {
                let len = self.visible_txs().len();
                if len > 0 {
                    let now = self.tx.table.selected().unwrap_or(0);
                    self.tx.table.select(Some(step(now, len)));
                }
            }
            Tab::Accounts => {
                if self.accounts_focus_tx {
                    let len = self.selected_account_txs().len();
                    if len > 0 {
                        self.account_tx_sel = step(self.account_tx_sel, len);
                    }
                } else {
                    let len = self.visible_accounts().len();
                    if len > 0 {
                        let next = step(self.account_sel, len);
                        if next != self.account_sel {
                            self.account_sel = next;
                            self.account_tx_sel = 0;
                            self.account_tx_scroll = 0;
                        }
                    }
                }
            }
            Tab::Categories => {
                if self.categories_focus_tx {
                    let len = self.selected_category_txs().len();
                    if len > 0 {
                        self.category_tx_sel = step(self.category_tx_sel, len);
                    }
                } else {
                    let len = self.visible_categories().len();
                    if len > 0 {
                        let next = step(self.category_sel, len);
                        if next != self.category_sel {
                            self.category_sel = next;
                            self.category_tx_sel = 0;
                            self.category_tx_scroll = 0;
                        }
                    }
                }
            }
            Tab::Budgets => self.budget_sel = step(self.budget_sel, self.visible_budgets().len()),
            Tab::Goals => self.goal_sel = step(self.goal_sel, self.visible_goals().len()),
            Tab::Settings => self.settings_sel = step(self.settings_sel, 11),
            Tab::Dashboard => {
                let count = self.data.accounts.iter().filter(|a| !a.archived).count();
                if count > 0 {
                    self.account_sel = step(self.account_sel, count);
                }
            }
            Tab::Reports => {}
        }
    }

    /// ←/→ change the value of the focused setting, or the report range.
    pub fn change_value(&mut self, delta: i32) {
        match self.tab {
            Tab::Accounts => {
                if delta > 0 && !self.selected_account_txs().is_empty() {
                    self.accounts_focus_tx = true;
                } else if delta < 0 {
                    self.accounts_focus_tx = false;
                }
            }
            Tab::Dashboard => {
                let count = self.data.accounts.iter().filter(|a| !a.archived).count();
                if count > 0 {
                    self.account_sel = (self.account_sel as i32 + delta).rem_euclid(count as i32) as usize;
                }
            }
            Tab::Settings => self.change_setting(self.settings_sel, delta),
            Tab::Reports => {
                let ranges = [30, 90, 180, 365];
                let at = ranges.iter().position(|d| *d == self.report_days).unwrap_or(1) as i32;
                self.report_days = ranges[(at + delta).rem_euclid(4) as usize];
            }
            Tab::Categories => {
                if self.categories_focus_tx {
                    if delta < 0 {
                        self.categories_focus_tx = false;
                    }
                } else if let Some(cat) = self.selected_category() {
                    let cat_id = cat.id;
                    let has_children = self.data.categories.iter().any(|c| c.parent == Some(cat_id));
                    let is_collapsed = self.collapsed_categories.contains(&cat_id);
                    if delta < 0 && has_children && !is_collapsed {
                        self.collapsed_categories.insert(cat_id);
                        let len = self.visible_categories().len();
                        self.category_sel = self.category_sel.min(len.saturating_sub(1));
                    } else if delta > 0 && has_children && is_collapsed {
                        self.collapsed_categories.remove(&cat_id);
                        let len = self.visible_categories().len();
                        self.category_sel = self.category_sel.min(len.saturating_sub(1));
                    } else if delta > 0 && !self.selected_category_txs().is_empty() {
                        self.categories_focus_tx = true;
                    }
                }
            }
            _ => {}
        }
    }

    fn confirm_selected(&mut self) {
        match self.tab {
            Tab::Budgets => self.drill_down_budget(),
            Tab::Goals => self.drill_down_goal(),
            _ => self.activate(),
        }
    }

    fn drill_down_budget(&mut self) {
        let Some(budget) = self.visible_budgets().get(self.budget_sel).copied().cloned() else {
            return;
        };
        self.tx.clear_all_filters();
        let (start, end) = budget
            .period
            .window_with_fiscal_year(self.data.today, self.config.general.fiscal_year_start.unwrap_or(1));
        self.tx.date_range = Some((start, end));
        self.tx.filter = if budget.income { FlowFilter::Income } else { FlowFilter::Expense };
        match budget.scope {
            walnut_core::model::BudgetScope::AllSpending => {}
            walnut_core::model::BudgetScope::Categories(ids) => {
                self.tx.category_filter = ids;
            }
            walnut_core::model::BudgetScope::Added(ids) => {
                self.tx.filter = FlowFilter::All;
                self.tx.tx_id_filter = Some(ids);
            }
        }
        self.tab = Tab::Transactions;
        self.tx.table.select(Some(0));
        self.toast(format!("Budget: {} ({}..{})", budget.name, start, end));
    }

    fn drill_down_goal(&mut self) {
        let Some(goal) = self.visible_goals().get(self.goal_sel).copied().cloned() else {
            return;
        };
        self.tx.clear_all_filters();
        self.tx.goal_filter = Some(goal.id);
        self.tab = Tab::Transactions;
        self.tx.table.select(Some(0));
        self.toast(format!("Goal: {}", goal.name));
    }

    fn activate(&mut self) {
        match self.tab {
            Tab::Dashboard => {
                let open: Vec<_> = self.data.accounts.iter().filter(|a| !a.archived).collect();
                if let Some(acct) = open.get(self.account_sel) {
                    let form = crate::form::AccountForm::new_edit((*acct).clone());
                    self.overlay = Overlay::AccountForm(Box::new(form));
                }
            }
            Tab::Accounts => {
                if self.accounts_focus_tx {
                    if let Some(tx) = self.selected_account_txs().get(self.account_tx_sel).copied().cloned() {
                        self.overlay = Overlay::Form(Box::new(Form::from_tx(&tx, &self.data)));
                    }
                } else if let Some(acct) = self.selected_account().cloned() {
                    let form = crate::form::AccountForm::new_edit(acct);
                    self.overlay = Overlay::AccountForm(Box::new(form));
                }
            }
            Tab::Categories => {
                if self.categories_focus_tx {
                    if let Some(tx) = self.selected_category_txs().get(self.category_tx_sel).copied().cloned() {
                        self.overlay = Overlay::Form(Box::new(Form::from_tx(&tx, &self.data)));
                    }
                } else if let Some(cat) = self.selected_category().cloned() {
                    let form = crate::form::CategoryForm::new_edit(cat, &self.data);
                    self.overlay = Overlay::CategoryForm(Box::new(form));
                }
            }
            Tab::Transactions => {
                if let Some(tx) = self.selected_tx().cloned() {
                    self.overlay = Overlay::Form(Box::new(Form::from_tx(&tx, &self.data)));
                }
            }
            Tab::Budgets => {
                if let Some(b) = self.visible_budgets().get(self.budget_sel).copied().cloned() {
                    let form = crate::form::BudgetForm::new_edit(b)
                        .with_categories(&self.data.categories);
                    self.overlay = Overlay::BudgetForm(Box::new(form));
                }
            }
            Tab::Goals => {
                if let Some(g) = self.visible_goals().get(self.goal_sel).copied().cloned() {
                    let form = crate::form::GoalForm::new_edit(g);
                    self.overlay = Overlay::GoalForm(Box::new(form));
                }
            }
            Tab::Settings if self.settings_sel == 3 => self.refresh_rates(),
            _ => {}
        }
    }

    fn toggle_mark(&mut self) {
        if self.tab == Tab::Categories {
            if let Some(cat) = self.selected_category() {
                let cat_id = cat.id;
                let has_children = self.data.categories.iter().any(|c| c.parent == Some(cat_id));
                if has_children {
                    if self.collapsed_categories.contains(&cat_id) {
                        self.collapsed_categories.remove(&cat_id);
                    } else {
                        self.collapsed_categories.insert(cat_id);
                    }
                    let len = self.visible_categories().len();
                    self.category_sel = self.category_sel.min(len.saturating_sub(1));
                }
            }
            return;
        }
        if self.tab != Tab::Transactions {
            return;
        }
        if let Some(id) = self.selected_tx().map(|t| t.id) {
            if !self.tx.marked.remove(&id) {
                self.tx.marked.insert(id);
            }
            self.move_selection(1);
        }
    }

    // ---- settings --------------------------------------------------------------------------

    // ANCHOR: settings
    fn change_setting(&mut self, row: usize, delta: i32) {
        let mut s = self.data.settings.clone();
        let cycle = |len: usize, now: usize| (now as i32 + delta).rem_euclid(len as i32) as usize;
        match row {
            0 => {
                let themes = Theme::all_theme_names();
                let now = themes.iter().position(|t| t == &s.theme).unwrap_or(0);
                s.theme = themes[cycle(themes.len(), now)].clone();
            }
            1 => {
                let all: Vec<Currency> = Currency::all().collect();
                let now = all.iter().position(|c| *c == s.base_currency).unwrap_or(0);
                s.base_currency = all[cycle(all.len(), now)];
            }
            2 => {
                let all = [IconStyle::Emoji, IconStyle::Nerd, IconStyle::Symbol];
                let now = all.iter().position(|i| *i == s.icon_style).unwrap_or(0);
                s.icon_style = all[cycle(all.len(), now)];
            }
            4 => {
                let options: Vec<Option<String>> = std::iter::once(None)
                    .chain(self.data.accounts.iter().filter(|a| !a.archived).map(|a| Some(a.name.clone())))
                    .collect();
                let now = options.iter().position(|opt| opt.as_deref() == self.config.general.default_account.as_deref()).unwrap_or(0);
                let next = options[cycle(options.len(), now)].clone();
                self.config.general.default_account = next;
                let _ = self.config.save(None);
                return;
            }
            5 => {
                let options: Vec<Option<String>> = std::iter::once(None)
                    .chain(self.data.categories.iter().map(|c| Some(c.name.clone())))
                    .collect();
                let now = options.iter().position(|opt| opt.as_deref() == self.config.general.default_category.as_deref()).unwrap_or(0);
                let next = options[cycle(options.len(), now)].clone();
                self.config.general.default_category = next;
                let _ = self.config.save(None);
                return;
            }
            6 => {
                let flows = ["expense", "income", "investment", "transfer"];
                let now = flows.iter().position(|f| *f == self.config.general.default_flow.as_deref().unwrap_or("expense")).unwrap_or(0);
                self.config.general.default_flow = Some(flows[cycle(flows.len(), now)].to_string());
                let _ = self.config.save(None);
                return;
            }
            7 => {
                let formats = ["YYYY-MM-DD", "DD/MM/YYYY", "MM/DD/YYYY"];
                let now = formats.iter().position(|f| *f == self.config.formatting.date_format).unwrap_or(0);
                self.config.formatting.date_format = formats[cycle(formats.len(), now)].to_string();
                let _ = self.config.save(None);
                return;
            }
            8 => {
                self.config.ui.privacy_mode = !self.config.ui.privacy_mode;
                let _ = self.config.save(None);
                return;
            }
            9 => {
                self.config.ui.show_archived_accounts = !self.config.ui.show_archived_accounts;
                let _ = self.config.save(None);
                return;
            }
            10 => {
                let cur = self.config.general.fiscal_year_start.unwrap_or(1);
                let next = ((cur as i32 - 1 + delta).rem_euclid(12) + 1) as u8;
                self.config.general.fiscal_year_start = Some(next);
                let _ = self.config.save(None);
                return;
            }
            _ => return,
        }
        match self.repo.save_settings(&s) {
            Ok(()) => {
                self.theme = Theme::from_env_or(&s.theme);
                self.data.settings = s;
            }
            Err(e) => self.error(format!("could not save settings: {e}")),
        }
    }
    // ANCHOR_END: settings

    fn refresh_rates(&mut self) {
        let (Some(provider), Some(sender)) = (self.provider.clone(), self.sender.clone()) else {
            return self.error("No exchange-rate provider is configured");
        };
        if self.refreshing {
            return;
        }
        self.refreshing = true;
        self.toast("Fetching exchange rates...");
        let base = self.data.settings.base_currency;
        // A plain thread: the UI keeps running, and the result comes back as a `Msg`.
        std::thread::spawn(move || {
            let result = provider.latest(base).map_err(|e| e.to_string());
            let _ = sender.send(Msg::RatesFetched(result));
        });
    }

    // ---- editing transactions ----------------------------------------------------------------

    fn ask_delete(&mut self) {
        match self.tab {
            Tab::Transactions => {
                let ids: Vec<TransactionId> = if self.tx.marked.is_empty() {
                    self.selected_tx().map(|t| vec![t.id]).unwrap_or_default()
                } else {
                    let mut ids: Vec<_> = self.tx.marked.iter().copied().collect();
                    ids.sort();
                    ids
                };
                if !ids.is_empty() {
                    let message = format!("Delete {} transaction{}?", ids.len(), if ids.len() == 1 { "" } else { "s" });
                    self.overlay = Overlay::Confirm(Confirm::txs(message, ids));
                }
            }
            Tab::Accounts => {
                if self.accounts_focus_tx {
                    if let Some(tx) = self.selected_account_txs().get(self.account_tx_sel).copied() {
                        let message = format!("Delete '{}'?", tx.title);
                        self.overlay = Overlay::Confirm(Confirm::txs(message, vec![tx.id]));
                    }
                } else if let Some(acct) = self.selected_account() {
                    let message = format!("Delete account '{}' and all its transactions?", acct.name);
                    self.overlay = Overlay::Confirm(Confirm::account(message, acct.id));
                }
            }
            Tab::Categories => {
                if self.categories_focus_tx {
                    if let Some(tx) = self.selected_category_txs().get(self.category_tx_sel).copied() {
                        let message = format!("Delete '{}'?", tx.title);
                        self.overlay = Overlay::Confirm(Confirm::txs(message, vec![tx.id]));
                    }
                } else if let Some(cat) = self.selected_category() {
                    let message = format!("Delete category '{}'?", cat.name);
                    self.overlay = Overlay::Confirm(Confirm::category(message, cat.id));
                }
            }
            Tab::Budgets => {
                if let Some(budget) = self.visible_budgets().get(self.budget_sel).copied() {
                    let message = format!("Delete budget '{}'?", budget.name);
                    self.overlay = Overlay::Confirm(Confirm::budget(message, budget.id));
                }
            }
            Tab::Goals => {
                if let Some(goal) = self.visible_goals().get(self.goal_sel).copied() {
                    let message = format!("Delete goal '{}'?", goal.name);
                    self.overlay = Overlay::Confirm(Confirm::goal(message, goal.id));
                }
            }
            _ => {}
        }
    }

    fn confirm_key(&mut self, key: KeyEvent) {
        let yes = matches!(key.code, KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter);
        let Overlay::Confirm(confirm) = std::mem::replace(&mut self.overlay, Overlay::None) else { return };
        if !yes {
            return;
        }
        if let Some(aid) = confirm.account {
            match self.repo.delete_account(aid) {
                Ok(()) => {
                    self.reload();
                    self.toast("Account deleted");
                }
                Err(e) => self.error(e.to_string()),
            }
            return;
        }
        if let Some(cid) = confirm.category {
            match self.repo.delete_category(cid) {
                Ok(()) => {
                    self.reload();
                    self.toast("Category deleted");
                }
                Err(e) => self.error(e.to_string()),
            }
            return;
        }
        if let Some(bid) = confirm.budget {
            match self.repo.delete_budget(bid) {
                Ok(()) => {
                    self.reload();
                    self.toast("Budget deleted");
                }
                Err(e) => self.error(e.to_string()),
            }
            return;
        }
        if let Some(gid) = confirm.goal {
            match self.repo.delete_goal(gid) {
                Ok(()) => {
                    self.reload();
                    self.toast("Goal deleted");
                }
                Err(e) => self.error(e.to_string()),
            }
            return;
        }
        let mut removed = Vec::new();
        for id in &confirm.ids {
            if let Ok(tx) = self.repo.transaction(*id)
                && self.repo.delete_transaction(*id).is_ok() {
                    removed.push(tx);
                }
        }
        let n = removed.len();
        self.undo.push(Undo::Deleted(removed));
        self.tx.marked.clear();
        self.reload();
        self.toast(format!("Deleted {n} (press u to undo)"));
    }

    fn mark_paid(&mut self) {
        if self.tx.marked.is_empty() {
            let Some(old) = self.selected_tx().filter(|t| t.status == TxStatus::Upcoming).cloned() else {
                return self.toast("Select an upcoming item to mark it paid");
            };
            let mut paid = old.clone();
            paid.status = TxStatus::Paid;
            match self.repo.update_transaction(&paid) {
                Ok(()) => {
                    self.undo.push(Undo::Edited(old));
                    self.reload();
                    self.toast("Marked as paid");
                }
                Err(e) => self.error(e.to_string()),
            }
            return;
        }
        let mut ids: Vec<_> = self.tx.marked.iter().copied().collect();
        ids.sort();
        let mut olds = Vec::new();
        for id in ids {
            if let Ok(mut tx) = self.repo.transaction(id)
                && tx.status == TxStatus::Upcoming
            {
                let old = tx.clone();
                tx.status = TxStatus::Paid;
                if self.repo.update_transaction(&tx).is_ok() {
                    olds.push(old);
                }
            }
        }
        if olds.is_empty() {
            return self.toast("No upcoming items among marked");
        }
        let n = olds.len();
        self.undo.push(Undo::EditedBatch(olds));
        self.tx.marked.clear();
        self.reload();
        self.toast(format!("Marked {n} as paid (press u to undo)"));
    }

    /// Compute count and base-currency total of due/overdue upcoming items (`date <= today`).
    pub fn due_recurring_alert(&self) -> Option<DueAlert> {
        let conv = self.data.converter();
        let mut count = 0usize;
        let mut total_minor = 0i64;
        for tx in &self.data.transactions {
            if tx.status == TxStatus::Upcoming && tx.date <= self.data.today {
                count += 1;
                total_minor += conv.to_base(tx).map(|m| m.minor()).unwrap_or_else(|_| tx.amount.minor());
            }
        }
        if count == 0 {
            None
        } else {
            Some(DueAlert { count, total: Money::from_minor(total_minor, conv.base) })
        }
    }

    /// Flag active (non-archived) budgets at >= 80% spent (or over limit), sorted worst-first.
    pub fn budget_alerts(&self) -> Vec<BudgetAlert> {
        let conv = self.data.converter();
        let fiscal = self.config.general.fiscal_year_start.unwrap_or(1);
        let mut out: Vec<BudgetAlert> = self
            .data
            .budgets
            .iter()
            .filter(|b| !b.archived && !b.income)
            .filter_map(|b| {
                let p = b.progress_with_fiscal_year(&self.data.transactions, &self.data.categories, &conv, self.data.today, fiscal);
                let over = p.spent.minor() > p.limit.minor() && p.limit.minor() > 0;
                if p.limit.minor() > 0 && (p.fraction >= 0.80 || over) {
                    Some(BudgetAlert {
                        budget_id: b.id,
                        name: b.name.clone(),
                        fraction: p.fraction,
                        over,
                    })
                } else {
                    None
                }
            })
            .collect();
        out.sort_by(|a, b| b.fraction.total_cmp(&a.fraction));
        out
    }

    pub fn status_alerts(&self) -> StatusAlerts {
        StatusAlerts {
            due_recurring: self.due_recurring_alert(),
            budgets: self.budget_alerts(),
        }
    }

    fn jump_to_due(&mut self) {
        self.tab = Tab::Transactions;
        self.tx.filter = FlowFilter::Upcoming;
        self.tx.search.clear();
        let idx = self
            .visible_txs()
            .iter()
            .position(|t| t.date <= self.data.today)
            .unwrap_or(0);
        self.tx.table.select(Some(idx));
        let due_n = self.due_recurring_alert().map_or(0, |d| d.count);
        if due_n > 0 {
            self.toast(format!("{due_n} due/overdue item(s) shown"));
        } else {
            self.toast("Showing upcoming items");
        }
    }

    fn materialize_due(&mut self) {
        match walnut_core::scheduler::materialize_recurring(&mut *self.repo, self.data.today) {
            Ok(0) => self.toast("No due recurring items to materialize"),
            Ok(n) => {
                self.reload();
                self.toast(format!("Materialized {n} due recurring item(s)"));
            }
            Err(e) => self.error(e.to_string()),
        }
    }

    fn undo_last(&mut self) {
        let Some(op) = self.undo.pop() else { return self.toast("Nothing to undo") };
        let result = match op {
            Undo::Added(ids) => ids.into_iter().try_for_each(|id| self.repo.delete_transaction(id)),
            Undo::Edited(old) => self.repo.update_transaction(&old),
            Undo::EditedBatch(olds) => olds.into_iter().try_for_each(|old| self.repo.update_transaction(&old)),
            Undo::Deleted(txs) => txs.into_iter().try_for_each(|t| self.repo.add_transaction(t.into_new()).map(|_| ())),
        };
        match result {
            Ok(()) => {
                self.reload();
                self.toast("Undone");
            }
            Err(e) => self.error(e.to_string()),
        }
    }

    fn yank_selected(&mut self) {
        let Some(tx) = self.selected_tx() else {
            return self.toast("Select a transaction to yank");
        };
        let acc_name = self.data.account(tx.account).map(|a| a.name.as_str()).unwrap_or("unknown");
        let cat_name = self.data.category(tx.category).map(|c| c.name.as_str()).unwrap_or("none");
        let text = format!(
            "Date: {}\nTitle: {}\nAmount: {}\nAccount: {}\nCategory: {}\nNote: {}\nStatus: {:?}",
            tx.date, tx.title, tx.amount, acc_name, cat_name, tx.note, tx.status
        );
        match crate::clipboard::copy_to_clipboard(&text) {
            Ok(()) => {
                crate::logging::log("INFO", &format!("Yanked transaction {} to clipboard", tx.id));
                self.toast("Yanked transaction details to clipboard");
            }
            Err(e) => self.error(format!("Yank failed: {e}")),
        }
    }

    fn open_editor_for_note(&mut self) {
        match &mut self.overlay {
            Overlay::Form(form) => {
                let current_note = form.note.value().to_string();
                let _ = ratatui::crossterm::terminal::disable_raw_mode();
                let _ = ratatui::crossterm::execute!(std::io::stdout(), ratatui::crossterm::terminal::LeaveAlternateScreen);
                let result = crate::clipboard::spawn_editor(&current_note);
                let _ = ratatui::crossterm::execute!(std::io::stdout(), ratatui::crossterm::terminal::EnterAlternateScreen);
                let _ = ratatui::crossterm::terminal::enable_raw_mode();
                match result {
                    Ok(new_note) => {
                        form.note = InputState::new(&new_note);
                        form.field = Field::Note;
                        crate::logging::log("INFO", "Updated note from external editor");
                        self.toast("Updated note from editor");
                    }
                    Err(e) => self.error(format!("Editor error: {e}")),
                }
            }
            _ => {
                if let Some(tx) = self.selected_tx().cloned() {
                    let _ = ratatui::crossterm::terminal::disable_raw_mode();
                    let _ = ratatui::crossterm::execute!(std::io::stdout(), ratatui::crossterm::terminal::LeaveAlternateScreen);
                    let result = crate::clipboard::spawn_editor(&tx.note);
                    let _ = ratatui::crossterm::execute!(std::io::stdout(), ratatui::crossterm::terminal::EnterAlternateScreen);
                    let _ = ratatui::crossterm::terminal::enable_raw_mode();
                    match result {
                        Ok(new_note) => {
                            if new_note != tx.note {
                                let mut updated = tx.clone();
                                updated.note = new_note;
                                if let Ok(()) = self.repo.update_transaction(&updated) {
                                    self.undo.push(Undo::Edited(tx));
                                    self.reload();
                                    crate::logging::log("INFO", &format!("Updated note for tx {}", updated.id));
                                    self.toast("Updated note via editor");
                                }
                            }
                        }
                        Err(e) => self.error(format!("Editor error: {e}")),
                    }
                } else {
                    self.toast("Select a transaction or open a form to edit note");
                }
            }
        }
    }

    fn search_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc => {
                self.tx.search.clear();
                self.tx.searching = false;
            }
            KeyCode::Enter => self.tx.searching = false,
            KeyCode::Backspace => self.tx.search.backspace(),
            KeyCode::Left => self.tx.search.left(),
            KeyCode::Right => self.tx.search.right(),
            KeyCode::Char('w') if key.modifiers.contains(KeyModifiers::CONTROL) => self.tx.search.delete_word_back(),
            KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => self.tx.search.insert(c),
            _ => {}
        }
        self.tx.table.select(Some(0));
    }

    // ---- the form ----------------------------------------------------------------------------

    // ANCHOR: form_key
    fn form_key(&mut self, key: KeyEvent) {
        // Take the form out of the overlay so we can use `self.data` and `self.rules` freely.
        let Overlay::Form(mut form) = std::mem::replace(&mut self.overlay, Overlay::None) else { return };
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let field = form.field;
        match key.code {
            KeyCode::Esc => return,
            KeyCode::Enter => {
                if let Some(form) = self.submit_form(form) {
                    self.overlay = Overlay::Form(form);
                }
                return;
            }
            KeyCode::Tab | KeyCode::Down => form.move_focus(&self.data, 1),
            KeyCode::BackTab | KeyCode::Up => form.move_focus(&self.data, -1),
            KeyCode::Left | KeyCode::Right => {
                let delta = if key.code == KeyCode::Left { -1 } else { 1 };
                match field {
                    Field::Kind => {}
                    Field::Account => form.cycle_account(&self.data, delta),
                    Field::TransferTo => form.cycle_transfer_account(&self.data, delta),
                    Field::TransferFeeCategory => form.cycle_transfer_fee_category(&self.data, delta),
                    Field::Category => form.cycle_category(&self.data, delta),
                    Field::Subcategory => form.cycle_subcategory(&self.data, delta),
                    Field::Recurrence => form.cycle_recurrence(delta),
                    Field::Goal => form.cycle_goal(&self.data, delta),
                    _ => {
                        if let Some(input) = form.input_mut() {
                            if delta < 0 { input.left() } else { input.right() }
                        }
                    }
                }
            }
            KeyCode::Char(' ') if field == Field::Recurrence => form.cycle_recurrence(1),
            KeyCode::Char(' ') if field == Field::Goal => form.cycle_goal(&self.data, 1),
            KeyCode::Char('+' | ']') if !ctrl && field == Field::Date => form.step_date(1, self.data.today),
            KeyCode::Char('[') if !ctrl && field == Field::Date => form.step_date(-1, self.data.today),
            KeyCode::Char('t') if !ctrl && field == Field::Date => form.set_date_today(self.data.today),
            KeyCode::Char('e') if ctrl => {
                self.overlay = Overlay::Form(form);
                self.open_editor_for_note();
                return;
            }
            KeyCode::Char('w') if ctrl => {
                if let Some(input) = form.input_mut() {
                    input.delete_word_back();
                }
            }
            KeyCode::Backspace => {
                if let Some(input) = form.input_mut() {
                    input.backspace();
                }
            }
            KeyCode::Delete => {
                if let Some(input) = form.input_mut() {
                    input.delete();
                }
            }
            KeyCode::Home => {
                if let Some(input) = form.input_mut() {
                    input.home();
                }
            }
            KeyCode::End => {
                if let Some(input) = form.input_mut() {
                    input.end();
                }
            }
            KeyCode::Char(c) if !ctrl && form.accepts(c) => {
                if let Some(input) = form.input_mut() {
                    input.insert(c);
                }
            }
            _ => {}
        }
        // The title drives the category suggestion; any edit clears that field's old error.
        if field == Field::Title && (form.category_auto || form.category.is_none()) {
            form.category = self.rules.suggest(form.title.value());
            form.category_auto = form.category.is_some();
            if form.category_auto {
                form.sync_kind_from_category(&self.data);
                form.apply_smart_account(&self.data);
            }
        }
        form.errors.0.retain(|e| e.field != field.key());
        self.overlay = Overlay::Form(form);
    }

    /// Validate and save. Returns the form back (with errors) when it cannot be saved yet.
    fn submit_form(&mut self, mut form: Box<Form>) -> Option<Box<Form>> {
        let ctx = Context { today: self.data.today, accounts: &self.data.accounts, categories: &self.data.categories };
        let mut new = match validate_transaction(&form.to_input(&self.data), &ctx) {
            Ok(new) => new,
            Err(errors) => {
                let all = form.fields(&self.data);
                if let Some(first) = all.into_iter().find(|f| errors.0.iter().any(|e| e.field == f.key())) {
                    form.field = first;
                }
                form.errors = errors;
                return Some(form);
            }
        };
        if !form.needs_rate(&self.data) {
            new.rate_to_base = None;
        }
        new.goal = form.goal;
        let is_transfer = form.is_transfer(&self.data);
        let source_account = form.selected_account(&self.data).cloned();
        let dest_account = form.selected_transfer_account(&self.data).cloned();
        let transfer_fee = if is_transfer && !form.transfer_fee.value().trim().is_empty() {
            let Some(source) = source_account.as_ref() else { return Some(form) };
            match Money::parse(form.transfer_fee.value(), source.currency) {
                Ok(fee) if fee.minor() > 0 => Some(fee),
                Ok(_) => {
                    form.field = Field::TransferFee;
                    form.errors.0.push(walnut_core::validate::FieldError {
                        field: "transfer_fee", code: walnut_core::validate::Code::InvalidAmount,
                        message: "Transfer fee must be positive".into(),
                    });
                    return Some(form);
                }
                Err(e) => {
                    form.field = Field::TransferFee;
                    form.errors.0.push(walnut_core::validate::FieldError {
                        field: "transfer_fee", code: walnut_core::validate::Code::InvalidAmount,
                        message: e.to_string(),
                    });
                    return Some(form);
                }
            }
        } else { None };
        if transfer_fee.is_some() && form.selected_transfer_fee_category(&self.data).is_none() {
            form.field = Field::TransferFeeCategory;
            form.errors.0.push(walnut_core::validate::FieldError {
                field: "fee_category", code: walnut_core::validate::Code::Required,
                message: "Create an expense category to record the transfer fee".into(),
            });
            return Some(form);
        }
        if is_transfer {
            let same_account = match (&source_account, &dest_account) {
                (Some(s), Some(d)) => s.id == d.id,
                _ => true,
            };
            if same_account {
                form.field = Field::TransferTo;
                form.errors.0.push(walnut_core::validate::FieldError {
                    field: "transfer_to",
                    code: walnut_core::validate::Code::Required,
                    message: "Destination account must be different from source account".into(),
                });
                return Some(form);
            }
            new.kind = walnut_core::model::TxKind::Transfer;
            new.recurrence = None;
            if !new.tags.iter().any(|t| t == "transfer") {
                new.tags.push("transfer".into());
            }
            if new.category.is_none() {
                new.category = self.data.categories.iter().find(|c| c.flow == walnut_core::model::Flow::Transfer).map(|c| c.id);
            }
        } else {
            match form.parse_recurrence_end(new.date) {
                Ok(end) => {
                    new.recurrence = form.recurrence.to_recurrence_with_end(new.date, end);
                }
                Err(err) => {
                    form.field = Field::RecurrenceEnd;
                    form.errors.0.push(walnut_core::validate::FieldError {
                        field: "recurrence_end",
                        code: walnut_core::validate::Code::InvalidDate,
                        message: err,
                    });
                    return Some(form);
                }
            }
        }
        let title = new.title.clone();
        let category = new.category;
        let result = match &form.editing {
            Some(old) => {
                new.kind = if is_transfer { walnut_core::model::TxKind::Transfer } else { old.kind };
                new.tags = old.tags.clone();

                // When editing a recurring transaction, preserve/materialize prior occurrences
                // up to `new.date - 1` as frozen one-offs with the old amount so past history is unaffected.
                if let Some(old_rec) = old.recurrence {
                    let end_prev = new.date.pred_opt().unwrap_or(new.date);
                    if end_prev >= old_rec.start {
                        let prev_dates = old_rec.between(old_rec.start, end_prev);
                        let existing = self.repo.transactions(&walnut_core::repo::TxFilter {
                            account: Some(old.account),
                            ..Default::default()
                        }).unwrap_or_default();

                        for occ_date in prev_dates {
                            let other_exists = existing.iter().find(|e| e.id != old.id && e.date == occ_date && e.title == old.title);
                            if let Some(other) = other_exists {
                                if other.recurrence.is_some() {
                                    let mut frozen = other.clone();
                                    frozen.recurrence = None;
                                    let _ = self.repo.update_transaction(&frozen);
                                }
                            } else {
                                let status = if occ_date <= self.data.today {
                                    TxStatus::Paid
                                } else {
                                    TxStatus::Upcoming
                                };
                                let hist = NewTransaction {
                                    account: old.account,
                                    category: old.category,
                                    title: old.title.clone(),
                                    note: old.note.clone(),
                                    amount: old.amount,
                                    date: occ_date,
                                    kind: old.kind,
                                    status,
                                    rate_to_base: old.rate_to_base,
                                    recurrence: None,
                                    tags: old.tags.clone(),
                                    goal: old.goal,
                                };
                                let _ = self.repo.add_transaction(hist);
                            }
                        }
                    }
                }

                let updated = new.clone().with_id(old.id);
                let id = updated.id;
                self.repo.update_transaction(&updated).map(|()| {
                    self.undo.push(Undo::Edited(old.clone()));
                    id
                })
            }
            None if is_transfer => {
                let (Some(source), Some(dest)) = (source_account.as_ref(), dest_account.as_ref()) else {
                    return Some(form);
                };
                let dep_amount = if dest.currency == source.currency {
                    Money::from_minor(new.amount.minor().abs(), dest.currency)
                } else {
                    self.data.converter().convert(new.amount.abs())
                        .unwrap_or(Money::from_minor(new.amount.minor().abs(), dest.currency))
                };
                let mut batch = vec![new.clone(), NewTransaction {
                    date: new.date, amount: dep_amount, title: format!("Transfer from {}", source.name),
                    account: dest.id, category: new.category, status: TxStatus::Paid,
                    kind: walnut_core::model::TxKind::Transfer, note: new.note.clone(), rate_to_base: None,
                    recurrence: None, tags: vec!["transfer".into()], goal: None,
                }];
                if let Some(fee) = transfer_fee {
                    let fee_category = form.selected_transfer_fee_category(&self.data).expect("validated fee category").id;
                    batch.push(NewTransaction {
                        account: source.id, category: Some(fee_category),
                        title: format!("Transfer fee: {}", dest.name),
                        note: format!("Fee for transfer to {}", dest.name), amount: fee.neg(), date: new.date,
                        kind: walnut_core::model::TxKind::Normal, status: TxStatus::Paid,
                        rate_to_base: None, recurrence: None, tags: vec!["transfer-fee".into()], goal: None,
                    });
                }
                self.repo.add_transactions_atomic(batch).map(|txs| {
                    let ids = txs.iter().map(|tx| tx.id).collect();
                    let id = txs[0].id;
                    self.undo.push(Undo::Added(ids));
                    id
                })
            }
            None => self.repo.add_transaction(new.clone()).map(|tx| {
                self.undo.push(Undo::Added(vec![tx.id]));
                tx.id
            }),
        };
        match result {
            Ok(id) => {
                if let Some(c) = category {
                    self.rules.learn(&title, c);
                }
                self.tx.filter = FlowFilter::All;
                self.tx.search.clear();
                self.reload();
                if let Some(i) = self.visible_txs().iter().position(|t| t.id == id) {
                    self.tx.table.select(Some(i));
                }
                self.toast(if form.editing.is_some() { "Transaction updated" } else { "Transaction added" });
                None
            }
            Err(e) => {
                self.error(e.to_string());
                Some(form)
            }
        }
    }
    // ANCHOR_END: form_key

    fn account_form_key(&mut self, key: KeyEvent) {
        let Overlay::AccountForm(mut form) = std::mem::replace(&mut self.overlay, Overlay::None) else { return };
        let field = form.field;
        match key.code {
            KeyCode::Esc => return,
            KeyCode::Enter => {
                let name = form.name.value().trim().to_string();
                if name.is_empty() {
                    form.error = Some("Account name cannot be empty".into());
                    self.overlay = Overlay::AccountForm(form);
                    return;
                }
                match &form.editing {
                    Some(old) => {
                        let mut updated = old.clone();
                        updated.name = name;
                        updated.kind = form.selected_kind();
                        updated.archived = form.archived;
                        match self.repo.update_account(&updated) {
                            Ok(()) => {
                                self.reload();
                                self.toast(format!("Account '{}' updated", updated.name));
                            }
                            Err(e) => {
                                form.error = Some(e.to_string());
                                self.overlay = Overlay::AccountForm(form);
                            }
                        }
                    }
                    None => {
                        let currency = form.selected_currency();
                        let opening = match walnut_core::Money::parse(form.opening.value(), currency) {
                            Ok(m) => m,
                            Err(e) => {
                                form.error = Some(format!("Invalid opening balance: {e}"));
                                self.overlay = Overlay::AccountForm(form);
                                return;
                            }
                        };
                        let new_acc = NewAccount {
                            name: name.clone(),
                            kind: form.selected_kind(),
                            currency,
                            opening_balance: opening,
                            archived: false,
                        };
                        match self.repo.add_account(new_acc) {
                            Ok(_) => {
                                self.reload();
                                self.toast(format!("Account '{name}' added"));
                            }
                            Err(e) => {
                                form.error = Some(e.to_string());
                                self.overlay = Overlay::AccountForm(form);
                            }
                        }
                    }
                }
                return;
            }
            KeyCode::Tab | KeyCode::Down => form.move_focus(1),
            KeyCode::BackTab | KeyCode::Up => form.move_focus(-1),
            KeyCode::Left | KeyCode::Right => {
                let delta = if key.code == KeyCode::Left { -1 } else { 1 };
                match field {
                    crate::form::AccountField::Kind => form.cycle_kind(delta),
                    crate::form::AccountField::Currency => form.cycle_currency(delta),
                    crate::form::AccountField::Archived => form.archived = !form.archived,
                    crate::form::AccountField::Name => {
                        if delta < 0 { form.name.left(); } else { form.name.right(); }
                    }
                    crate::form::AccountField::Opening => {
                        if delta < 0 { form.opening.left(); } else { form.opening.right(); }
                    }
                }
            }
            KeyCode::Char(' ') if field == crate::form::AccountField::Archived => {
                form.archived = !form.archived;
            }
            KeyCode::Backspace => {
                match field {
                    crate::form::AccountField::Name => form.name.backspace(),
                    crate::form::AccountField::Opening => form.opening.backspace(),
                    _ => {}
                }
            }
            KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                match field {
                    crate::form::AccountField::Name => form.name.insert(c),
                    crate::form::AccountField::Opening if c.is_ascii_digit() || matches!(c, '.' | ',' | '-' | '+') => {
                        form.opening.insert(c);
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        self.overlay = Overlay::AccountForm(form);
    }

    fn category_form_key(&mut self, key: KeyEvent) {
        let Overlay::CategoryForm(mut form) = std::mem::replace(&mut self.overlay, Overlay::None) else { return };
        let field = form.field;
        match key.code {
            KeyCode::Esc => return,
            KeyCode::Enter => {
                let name = form.name.value().trim().to_string();
                if name.is_empty() {
                    form.error = Some("Category name cannot be empty".into());
                    self.overlay = Overlay::CategoryForm(form);
                    return;
                }
                let color = match walnut_core::model::Rgb::from_hex(form.color.value()) {
                    Some(c) => c,
                    None => {
                        form.error = Some("Invalid hex color code (e.g. #3b82f6)".into());
                        self.overlay = Overlay::CategoryForm(form);
                        return;
                    }
                };
                let icon_str = form.icon.value().trim();
                let icon_char = icon_str.chars().next().unwrap_or('•');
                let nerd_char = form.nerd_icon.value().trim().chars().next().unwrap_or(icon_char);
                let icon = Icon::new(if icon_str.is_empty() { "🏷️" } else { icon_str }, nerd_char, icon_char);
                let parent = form.selected_parent(&self.data);

                match &form.editing {
                    Some(old) => {
                        if parent == Some(old.id) {
                            form.error = Some("Category cannot be its own parent".into());
                            self.overlay = Overlay::CategoryForm(form);
                            return;
                        }
                        let mut updated = old.clone();
                        updated.name = name;
                        updated.flow = form.flow;
                        updated.icon = icon;
                        updated.color = color;
                        updated.parent = parent;
                        updated.archived = form.archived;
                        match self.repo.update_category(&updated) {
                            Ok(()) => {
                                self.reload();
                                self.toast(format!("Category '{}' updated", updated.name));
                            }
                            Err(e) => {
                                form.error = Some(e.to_string());
                                self.overlay = Overlay::CategoryForm(form);
                            }
                        }
                    }
                    None => {
                        let new_cat = NewCategory {
                            name: name.clone(),
                            parent,
                            flow: form.flow,
                            icon,
                            color,
                            archived: false,
                        };
                        match self.repo.add_category(new_cat) {
                            Ok(_) => {
                                self.reload();
                                self.toast(format!("Category '{name}' added"));
                            }
                            Err(e) => {
                                form.error = Some(e.to_string());
                                self.overlay = Overlay::CategoryForm(form);
                            }
                        }
                    }
                }
                return;
            }
            KeyCode::Tab | KeyCode::Down => form.move_focus(1),
            KeyCode::BackTab | KeyCode::Up => form.move_focus(-1),
            KeyCode::Left | KeyCode::Right => {
                let delta = if key.code == KeyCode::Left { -1 } else { 1 };
                match field {
                    crate::form::CategoryField::Flow => form.cycle_flow(delta),
                    crate::form::CategoryField::Parent => form.cycle_parent(&self.data, delta),
                    crate::form::CategoryField::Name => {
                        if delta < 0 { form.name.left(); } else { form.name.right(); }
                    }
                    crate::form::CategoryField::Icon => {
                        if delta < 0 { form.icon.left(); } else { form.icon.right(); }
                    }
                    crate::form::CategoryField::NerdIcon => form.cycle_nerd_preset(delta),
                    crate::form::CategoryField::Color => {
                        if delta < 0 { form.color.left(); } else { form.color.right(); }
                    }
                    crate::form::CategoryField::Archived => form.archived = !form.archived,
                }
            }
            KeyCode::Char(' ') if field == crate::form::CategoryField::Flow => {
                form.cycle_flow(1);
            }
            KeyCode::Char(' ') if field == crate::form::CategoryField::Archived => {
                form.archived = !form.archived;
            }
            KeyCode::Char(' ') if field == crate::form::CategoryField::NerdIcon && form.nerd_query.value().is_empty() => {
                form.cycle_nerd_preset(1);
            }
            KeyCode::Backspace => {
                match field {
                    crate::form::CategoryField::Name => {
                        form.name.backspace();
                        form.auto_suggest_nerd_from_name();
                    }
                    crate::form::CategoryField::Icon => form.icon.backspace(),
                    crate::form::CategoryField::NerdIcon => {
                        if !form.nerd_query.value().is_empty() {
                            form.nerd_query.backspace();
                            form.apply_nerd_query();
                        } else {
                            form.nerd_icon.backspace();
                            form.nerd_touched = true;
                            form.nerd_auto = false;
                        }
                    }
                    crate::form::CategoryField::Color => form.color.backspace(),
                    _ => {}
                }
            }
            KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                match field {
                    crate::form::CategoryField::Name => {
                        form.name.insert(c);
                        form.auto_suggest_nerd_from_name();
                    }
                    crate::form::CategoryField::Icon => form.icon.insert(c),
                    crate::form::CategoryField::NerdIcon => {
                        if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | ' ') {
                            form.nerd_query.insert(c);
                            form.apply_nerd_query();
                        } else if !c.is_control() {
                            form.nerd_query = InputState::new("");
                            form.nerd_icon = InputState::new(&c.to_string());
                            form.nerd_touched = true;
                            form.nerd_auto = false;
                        }
                    }
                    crate::form::CategoryField::Color => form.color.insert(c),
                    _ => {}
                }
            }
            _ => {}
        }
        self.overlay = Overlay::CategoryForm(form);
    }

    fn budget_form_key(&mut self, key: KeyEvent) {
        let Overlay::BudgetForm(mut form) = std::mem::replace(&mut self.overlay, Overlay::None) else { return };
        let field = form.field;
        match key.code {
            KeyCode::Esc => return,
            KeyCode::Enter => {
                let name = form.name.value().trim().to_string();
                if name.is_empty() {
                    form.error = Some("Budget name cannot be empty".into());
                    self.overlay = Overlay::BudgetForm(form);
                    return;
                }
                let currency = form.selected_currency();
                let clean_limit = form.limit.value().trim().trim_start_matches(|c: char| !c.is_ascii_digit() && c != '-' && c != '+');
                let limit = match walnut_core::Money::parse(clean_limit, currency) {
                    Ok(m) => m,
                    Err(e) => {
                        form.error = Some(format!("Invalid limit amount: {e}"));
                        self.overlay = Overlay::BudgetForm(form);
                        return;
                    }
                };
                let period = form.selected_period();

                match &form.editing {
                    Some(old) => {
                        let mut updated = old.clone();
                        updated.name = name;
                        updated.limit = limit;
                        updated.period = period;
                        updated.income = form.income;
                        updated.scope = form.scope.clone();
                        updated.archived = form.archived;
                        match self.repo.update_budget(&updated) {
                            Ok(()) => {
                                self.reload();
                                self.toast(format!("Budget '{}' updated", updated.name));
                            }
                            Err(e) => {
                                form.error = Some(e.to_string());
                                self.overlay = Overlay::BudgetForm(form);
                            }
                        }
                    }
                    None => {
                        let new_b = NewBudget {
                            name: name.clone(),
                            limit,
                            period,
                            scope: form.scope.clone(),
                            income: form.income,
                            archived: false,
                        };
                        match self.repo.add_budget(new_b) {
                            Ok(_) => {
                                self.reload();
                                self.toast(format!("Budget '{name}' added"));
                            }
                            Err(e) => {
                                form.error = Some(e.to_string());
                                self.overlay = Overlay::BudgetForm(form);
                            }
                        }
                    }
                }
                return;
            }
            KeyCode::Tab | KeyCode::Down => form.move_focus(1),
            KeyCode::BackTab | KeyCode::Up => form.move_focus(-1),
            KeyCode::Left | KeyCode::Right => {
                let delta = if key.code == KeyCode::Left { -1 } else { 1 };
                match field {
                    crate::form::BudgetField::Period => form.cycle_period(delta),
                    crate::form::BudgetField::Currency => form.cycle_currency(delta),
                    crate::form::BudgetField::Name => {
                        if delta < 0 { form.name.left(); } else { form.name.right(); }
                    }
                    crate::form::BudgetField::Limit => {
                        if delta < 0 { form.limit.left(); } else { form.limit.right(); }
                    }
                    crate::form::BudgetField::Flow => form.income = !form.income,
                    crate::form::BudgetField::Scope => form.cycle_scope(delta),
                    crate::form::BudgetField::Archived => form.archived = !form.archived,
                }
            }
            KeyCode::Char(' ')
                if matches!(
                    field,
                    crate::form::BudgetField::Archived
                        | crate::form::BudgetField::Flow
                        | crate::form::BudgetField::Scope
                ) =>
            {
                match field {
                    crate::form::BudgetField::Flow => form.income = !form.income,
                    crate::form::BudgetField::Scope => form.toggle_scope(),
                    crate::form::BudgetField::Archived => form.archived = !form.archived,
                    _ => {}
                }
            }
            KeyCode::Backspace => {
                match field {
                    crate::form::BudgetField::Name => form.name.backspace(),
                    crate::form::BudgetField::Limit => form.limit.backspace(),
                    _ => {}
                }
            }
            KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                match field {
                    crate::form::BudgetField::Name => form.name.insert(c),
                    crate::form::BudgetField::Limit if c.is_ascii_digit() || matches!(c, '.' | ',' | '-' | '+') => {
                        form.limit.insert(c);
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        self.overlay = Overlay::BudgetForm(form);
    }

    fn goal_form_key(&mut self, key: KeyEvent) {
        let Overlay::GoalForm(mut form) = std::mem::replace(&mut self.overlay, Overlay::None) else { return };
        let field = form.field;
        match key.code {
            KeyCode::Esc => return,
            KeyCode::Enter => {
                let name = form.name.value().trim().to_string();
                if name.is_empty() {
                    form.error = Some("Goal name cannot be empty".into());
                    self.overlay = Overlay::GoalForm(form);
                    return;
                }
                let currency = form.selected_currency();
                let clean_target = form.target.value().trim().trim_start_matches(|c: char| !c.is_ascii_digit() && c != '-' && c != '+');
                let target = match walnut_core::Money::parse(clean_target, currency) {
                    Ok(m) => m,
                    Err(e) => {
                        form.error = Some(format!("Invalid target amount: {e}"));
                        self.overlay = Overlay::GoalForm(form);
                        return;
                    }
                };
                let kind = form.selected_kind();
                let deadline = {
                    let d_str = form.deadline.value().trim();
                    if d_str.is_empty() {
                        None
                    } else {
                        match chrono::NaiveDate::parse_from_str(d_str, "%Y-%m-%d") {
                            Ok(d) => Some(d),
                            Err(e) => {
                                form.error = Some(format!("Invalid deadline date (YYYY-MM-DD): {e}"));
                                self.overlay = Overlay::GoalForm(form);
                                return;
                            }
                        }
                    }
                };

                match &form.editing {
                    Some(old) => {
                        let mut updated = old.clone();
                        updated.name = name;
                        updated.target = target;
                        updated.kind = kind;
                        updated.income = form.income;
                        updated.deadline = deadline;
                        updated.archived = form.archived;
                        match self.repo.update_goal(&updated) {
                            Ok(()) => {
                                self.reload();
                                self.toast(format!("Goal '{}' updated", updated.name));
                            }
                            Err(e) => {
                                form.error = Some(e.to_string());
                                self.overlay = Overlay::GoalForm(form);
                            }
                        }
                    }
                    None => {
                        let new_g = NewGoal {
                            name: name.clone(),
                            kind,
                            target,
                            deadline,
                            income: form.income,
                            archived: false,
                        };
                        match self.repo.add_goal(new_g) {
                            Ok(_) => {
                                self.reload();
                                self.toast(format!("Goal '{name}' added"));
                            }
                            Err(e) => {
                                form.error = Some(e.to_string());
                                self.overlay = Overlay::GoalForm(form);
                            }
                        }
                    }
                }
                return;
            }
            KeyCode::Tab | KeyCode::Down => form.move_focus(1),
            KeyCode::BackTab | KeyCode::Up => form.move_focus(-1),
            KeyCode::Left | KeyCode::Right => {
                let delta = if key.code == KeyCode::Left { -1 } else { 1 };
                match field {
                    crate::form::GoalField::Kind => form.cycle_kind(delta),
                    crate::form::GoalField::Flow => form.income = !form.income,
                    crate::form::GoalField::Currency => form.cycle_currency(delta),
                    crate::form::GoalField::Name => {
                        if delta < 0 { form.name.left(); } else { form.name.right(); }
                    }
                    crate::form::GoalField::Target => {
                        if delta < 0 { form.target.left(); } else { form.target.right(); }
                    }
                    crate::form::GoalField::Deadline => {
                        if delta < 0 { form.deadline.left(); } else { form.deadline.right(); }
                    }
                    crate::form::GoalField::Archived => form.archived = !form.archived,
                }
            }
            KeyCode::Char(' ') if matches!(field, crate::form::GoalField::Archived | crate::form::GoalField::Flow) => {
                if field == crate::form::GoalField::Flow {
                    form.income = !form.income;
                } else {
                    form.archived = !form.archived;
                }
            }
            KeyCode::Backspace => {
                match field {
                    crate::form::GoalField::Name => form.name.backspace(),
                    crate::form::GoalField::Target => form.target.backspace(),
                    crate::form::GoalField::Deadline => form.deadline.backspace(),
                    _ => {}
                }
            }
            KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                match field {
                    crate::form::GoalField::Name => form.name.insert(c),
                    crate::form::GoalField::Target if c.is_ascii_digit() || matches!(c, '.' | ',' | '-' | '+') => {
                        form.target.insert(c);
                    }
                    crate::form::GoalField::Deadline if c.is_ascii_digit() || c == '-' => {
                        form.deadline.insert(c);
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        self.overlay = Overlay::GoalForm(form);
    }

    // ---- palette and picker ---------------------------------------------------------------------

    /// All commands, ranked against the query by the fuzzy matcher.
    pub fn palette_matches(&self, query: &str) -> Vec<(String, Command)> {
        self.palette_matches_in(None, query)
    }

    fn palette_group_items(&self, group: PaletteGroup) -> Vec<(String, Command)> {
        match group {
            PaletteGroup::GoTo => Tab::ALL
                .iter()
                .enumerate()
                .map(|(i, t)| (t.title().to_string(), Command::Do(Action::GotoTab(i))))
                .collect(),
            PaletteGroup::Filter => {
                let mut items = vec![
                    ("All transactions".into(), Command::Filter(FlowFilter::All)),
                    ("Expenses".into(), Command::Filter(FlowFilter::Expense)),
                    ("Income".into(), Command::Filter(FlowFilter::Income)),
                    ("Upcoming items".into(), Command::Filter(FlowFilter::Upcoming)),
                    ("Recurring schedules".into(), Command::Filter(FlowFilter::Recurring)),
                    ("Uncategorized".into(), Command::Filter(FlowFilter::Uncategorized)),
                    ("This month".into(), Command::Filter(FlowFilter::ThisMonth)),
                    ("Transfers".into(), Command::Filter(FlowFilter::Transfers)),
                    ("Clear all filters".into(), Command::Do(Action::ClearMarks)),
                ];
                for a in self.data.accounts.iter().filter(|a| !a.archived) {
                    items.push((format!("Account: {}", a.name), Command::FilterAccount(a.id)));
                }
                for c in self.data.categories.iter().filter(|c| !c.archived) {
                    items.push((format!("Category: {}", c.name), Command::FilterCategory(c.id)));
                }
                for g in self.data.goals.iter().filter(|g| !g.archived) {
                    items.push((format!("Goal: {}", g.name), Command::FilterGoal(g.id)));
                }
                items
            }
            PaletteGroup::Add => vec![
                ("Transaction".into(), Command::Do(Action::Add)),
                ("Quick add transaction".into(), Command::Do(Action::QuickAdd)),
                ("Transfer between accounts".into(), Command::Do(Action::NewTransfer)),
                ("Account".into(), Command::AddAccount),
                ("Category".into(), Command::AddCategory),
                ("Budget".into(), Command::AddBudget),
                ("Goal".into(), Command::AddGoal),
            ],
            PaletteGroup::EditAccount => self
                .data
                .accounts
                .iter()
                .map(|a| {
                    let tag = if a.archived { " [archived]" } else { "" };
                    (format!("{} ({}){tag}", a.name, a.currency), Command::EditAccount(a.id))
                })
                .collect(),
            PaletteGroup::EditCategory => self
                .data
                .categories
                .iter()
                .map(|c| {
                    let tag = if c.archived { " [archived]" } else { "" };
                    (format!("{}{tag}", c.name), Command::EditCategory(c.id))
                })
                .collect(),
            PaletteGroup::EditBudget => self
                .data
                .budgets
                .iter()
                .map(|b| {
                    let tag = if b.archived { " [archived]" } else { "" };
                    (format!("{}{tag}", b.name), Command::EditBudget(b.id))
                })
                .collect(),
            PaletteGroup::EditGoal => self
                .data
                .goals
                .iter()
                .map(|g| {
                    let tag = if g.archived { " [archived]" } else { "" };
                    (format!("{}{tag}", g.name), Command::EditGoal(g.id))
                })
                .collect(),
            PaletteGroup::ImportExport => vec![
                ("Import CSV (browse files...)".into(), Command::BrowseImportCsv),
                ("Import JSON (browse files...)".into(), Command::BrowseImportJson),
                ("Import Cashew backup (.db)...".into(), Command::BrowseImportCashew),
                ("Export CSV (quick save)".into(), Command::QuickExportCsv),
                ("Export JSON (quick save)".into(), Command::QuickExportJson),
                ("Export CSV (quick save)".into(), Command::QuickExportCsv),
                ("Export JSON (quick save)".into(), Command::QuickExportJson),
                ("Export CSV (browse folder...)".into(), Command::BrowseExportCsv),
                ("Export JSON (browse folder...)".into(), Command::BrowseExportJson),
            ],
        }
    }

    pub fn palette_matches_in(&self, scope: Option<PaletteGroup>, query: &str) -> Vec<(String, Command)> {
        if let Some(group) = scope {
            let items = self.palette_group_items(group);
            return fuzzy::rank(query, &items, |(name, _)| name.clone())
                .into_iter()
                .cloned()
                .collect();
        }

        let groups: [(&str, PaletteGroup); 8] = [
            ("Go to ›", PaletteGroup::GoTo),
            ("Filter ›", PaletteGroup::Filter),
            ("Add ›", PaletteGroup::Add),
            ("Edit account ›", PaletteGroup::EditAccount),
            ("Edit category ›", PaletteGroup::EditCategory),
            ("Edit budget ›", PaletteGroup::EditBudget),
            ("Edit goal ›", PaletteGroup::EditGoal),
            ("Import / Export ›", PaletteGroup::ImportExport),
        ];

        let direct: [(&str, Command); 21] = [
            ("Search transactions", Command::Do(Action::Search)),
            ("Set category for marked", Command::BulkCategory),
            ("Jump to due / upcoming", Command::Do(Action::JumpDue)),
            ("Materialize due recurring", Command::Do(Action::MaterializeDue)),
            ("Toggle cashflow forecast / net-worth curve", Command::Do(Action::CycleFilter)),
            ("Backup database now", Command::BackupDb),
            ("Restore database from backup...", Command::BrowseRestoreBackup),
            ("Check database integrity", Command::CheckIntegrity),
            ("Check for updates", Command::CheckUpdates),
            ("Switch theme (live preview)", Command::SwitchTheme),
            ("Cycle theme", Command::Do(Action::CycleTheme)),
            ("Cycle icon style", Command::Do(Action::ToggleIcons)),
            ("Toggle privacy mode (mask amounts)", Command::Do(Action::TogglePrivacy)),
            ("Toggle archived items", Command::Do(Action::ToggleArchived)),
            ("Cycle sort order", Command::Do(Action::CycleSort)),
            ("Mark upcoming item as paid", Command::Do(Action::MarkPaid)),
            ("Copy / yank transaction details", Command::Do(Action::Yank)),
            ("Open external $EDITOR for note", Command::Do(Action::OpenEditor)),
            ("Clear filters & marks", Command::Do(Action::ClearMarks)),
            ("Refresh exchange rates", Command::Do(Action::RefreshRates)),
            ("Undo last change", Command::Do(Action::Undo)),
        ];
        let tail: [(&str, Command); 2] = [
            ("Show help", Command::Do(Action::Help)),
            ("Quit Walnut", Command::Do(Action::Quit)),
        ];

        let mut all: Vec<(String, Command)> = groups
            .iter()
            .map(|(label, g)| ((*label).to_string(), Command::Group(*g)))
            .collect();
        all.extend(direct.into_iter().map(|(n, c)| (n.to_string(), c)));
        all.extend(tail.into_iter().map(|(n, c)| (n.to_string(), c)));

        // When typing at the top level, also include flattened sub-commands so direct fuzzy
        // shortcuts (e.g. "gobud", "add acc", "Recurring schedules") still match in one step.
        if !query.trim().is_empty() {
            for (i, t) in Tab::ALL.iter().enumerate() {
                all.push((format!("Go to {}", t.title()), Command::Do(Action::GotoTab(i))));
            }
            all.extend([
                ("Add transaction".into(), Command::Do(Action::Add)),
                ("Quick add transaction".into(), Command::Do(Action::QuickAdd)),
                ("Transfer between accounts".into(), Command::Do(Action::NewTransfer)),
                ("Filter: Recurring schedules".into(), Command::Filter(FlowFilter::Recurring)),
                ("Filter: All transactions".into(), Command::Filter(FlowFilter::All)),
                ("Filter: Upcoming items".into(), Command::Filter(FlowFilter::Upcoming)),
                ("Filter: Expenses".into(), Command::Filter(FlowFilter::Expense)),
                ("Filter: Income".into(), Command::Filter(FlowFilter::Income)),
                ("Filter: Uncategorized".into(), Command::Filter(FlowFilter::Uncategorized)),
                ("Filter: This month".into(), Command::Filter(FlowFilter::ThisMonth)),
                ("Filter: Transfers".into(), Command::Filter(FlowFilter::Transfers)),
                ("Add account".into(), Command::AddAccount),
                ("Add category".into(), Command::AddCategory),
                ("Add budget".into(), Command::AddBudget),
                ("Add goal".into(), Command::AddGoal),
                ("Import CSV (browse files...)".into(), Command::BrowseImportCsv),
                ("Import JSON (browse files...)".into(), Command::BrowseImportJson),
                ("Import Cashew backup (.db)...".into(), Command::BrowseImportCashew),
                ("Export CSV (quick save)".into(), Command::QuickExportCsv),
                ("Export JSON (quick save)".into(), Command::QuickExportJson),
                ("Export CSV (browse folder...)".into(), Command::BrowseExportCsv),
                ("Export JSON (browse folder...)".into(), Command::BrowseExportJson),
            ]);
            for a in self.data.accounts.iter().filter(|a| !a.archived) {
                all.push((format!("Account: {}", a.name), Command::FilterAccount(a.id)));
            }
            for c in self.data.categories.iter().filter(|c| !c.archived) {
                all.push((format!("Category: {}", c.name), Command::FilterCategory(c.id)));
            }
            for g in self.data.goals.iter().filter(|g| !g.archived) {
                all.push((format!("Goal: {}", g.name), Command::FilterGoal(g.id)));
            }
            for a in &self.data.accounts {
                all.push((format!("Edit account: {}", a.name), Command::EditAccount(a.id)));
            }
            for c in &self.data.categories {
                all.push((format!("Edit category: {}", c.name), Command::EditCategory(c.id)));
            }
            for b in &self.data.budgets {
                all.push((format!("Edit budget: {}", b.name), Command::EditBudget(b.id)));
            }
            for g in &self.data.goals {
                all.push((format!("Edit goal: {}", g.name), Command::EditGoal(g.id)));
            }
        }

        fuzzy::rank(query, &all, |(name, _)| name.clone()).into_iter().cloned().collect()
    }

    fn quick_add_key(&mut self, key: KeyEvent) {
        let Overlay::QuickAdd(mut input) = std::mem::replace(&mut self.overlay, Overlay::None) else { return };
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Esc => return,
            KeyCode::Enter => {
                let text = input.value().trim().to_string();
                let def_acc = self.config.general.default_account.as_deref();
                let def_cat = self.config.general.default_category.as_deref();
                let def_flow = self.config.general.default_flow.as_deref();
                let mut form = Form::from_quick_add(&text, &self.data, def_acc, def_cat, def_flow);
                if form.category.is_none() && !form.title.value().is_empty()
                    && let Some(cat) = self.rules.suggest(form.title.value())
                {
                    form.category = Some(cat);
                    form.category_auto = true;
                    form.sync_kind_from_category(&self.data);
                    form.apply_smart_account(&self.data);
                }
                self.overlay = Overlay::Form(Box::new(form));
                return;
            }
            KeyCode::Char('w') if ctrl => input.delete_word_back(),
            KeyCode::Backspace => input.backspace(),
            KeyCode::Delete => input.delete(),
            KeyCode::Left => input.left(),
            KeyCode::Right => input.right(),
            KeyCode::Home => input.home(),
            KeyCode::End => input.end(),
            KeyCode::Char(c) if !ctrl && !c.is_control() => input.insert(c),
            _ => {}
        }
        self.overlay = Overlay::QuickAdd(input);
    }

    fn palette_key(&mut self, key: KeyEvent) {
        let Overlay::Palette(mut p) = std::mem::replace(&mut self.overlay, Overlay::None) else { return };
        let matches = self.palette_matches_in(p.scope, p.query.value());
        match key.code {
            KeyCode::Esc => {
                if p.scope.is_some() {
                    p.scope = None;
                    p.query = InputState::default();
                    p.selected = 0;
                    self.overlay = Overlay::Palette(p);
                }
                return;
            }
            KeyCode::Left if p.scope.is_some() && p.query.value().is_empty() => {
                p.scope = None;
                p.selected = 0;
                self.overlay = Overlay::Palette(p);
                return;
            }
            KeyCode::Right if matches.get(p.selected).is_some_and(|(_, c)| matches!(c, Command::Group(_))) => {
                if let Some((_, Command::Group(group))) = matches.get(p.selected) {
                    p.scope = Some(*group);
                    p.query = InputState::default();
                    p.selected = 0;
                }
                self.overlay = Overlay::Palette(p);
                return;
            }
            KeyCode::Enter => {
                if let Some((_, command)) = matches.get(p.selected) {
                    match *command {
                        Command::Group(group) => {
                            p.scope = Some(group);
                            p.query = InputState::default();
                            p.selected = 0;
                            self.overlay = Overlay::Palette(p);
                            return;
                        }
                        Command::Do(action) => self.dispatch(action),
                        Command::Filter(f) => {
                            self.tab = Tab::Transactions;
                            self.tx.filter = f;
                            self.tx.table.select(Some(0));
                            self.toast(format!("Filter: {}", f.label()));
                        }
                        Command::FilterAccount(id) => {
                            self.tab = Tab::Transactions;
                            self.tx.account_filter = Some(id);
                            self.tx.table.select(Some(0));
                            let name = self.data.account(id).map_or("account", |a| a.name.as_str()).to_string();
                            self.toast(format!("Account filter: {name}"));
                        }
                        Command::FilterCategory(id) => {
                            self.tab = Tab::Transactions;
                            self.tx.category_filter = vec![id];
                            self.tx.table.select(Some(0));
                            let name = self.data.category(Some(id)).map_or("category", |c| c.name.as_str()).to_string();
                            self.toast(format!("Category filter: {name}"));
                        }
                        Command::FilterGoal(id) => {
                            self.tab = Tab::Transactions;
                            self.tx.goal_filter = Some(id);
                            self.tx.table.select(Some(0));
                            let name = self.data.goals.iter().find(|g| g.id == id).map_or("goal", |g| g.name.as_str()).to_string();
                            self.toast(format!("Goal filter: {name}"));
                        }
                        Command::QuickExportCsv => self.quick_export("csv"),
                        Command::QuickExportJson => self.quick_export("json"),
                        Command::BulkCategory => self.open_picker(),
                        Command::BrowseImportCsv => {
                            let fp = crate::widgets::file_picker::FilePickerState::new(
                                None,
                                vec!["csv".into()],
                                crate::widgets::file_picker::FilePickerMode::Open,
                            );
                            self.overlay = Overlay::FilePicker(fp, FilePickerAction::ImportCsv);
                        }
                        Command::BrowseImportJson => {
                            let fp = crate::widgets::file_picker::FilePickerState::new(
                                None,
                                vec!["json".into()],
                                crate::widgets::file_picker::FilePickerMode::Open,
                            );
                            self.overlay = Overlay::FilePicker(fp, FilePickerAction::ImportJson);
                        }
                        Command::BrowseExportCsv => {
                            let fp = crate::widgets::file_picker::FilePickerState::new(
                                None,
                                vec!["csv".into()],
                                crate::widgets::file_picker::FilePickerMode::Save,
                            );
                            self.overlay = Overlay::FilePicker(fp, FilePickerAction::ExportCsv);
                        }
                        Command::BrowseExportJson => {
                            let fp = crate::widgets::file_picker::FilePickerState::new(
                                None,
                                vec!["json".into()],
                                crate::widgets::file_picker::FilePickerMode::Save,
                            );
                            self.overlay = Overlay::FilePicker(fp, FilePickerAction::ExportJson);
                        }
                        Command::BrowseImportCashew => {
                            let fp = crate::widgets::file_picker::FilePickerState::new(
                                None,
                                vec!["db".into(), "sqlite".into(), "sqlite3".into()],
                                crate::widgets::file_picker::FilePickerMode::Open,
                            );
                            self.overlay = Overlay::FilePicker(fp, FilePickerAction::ImportCashew);
                        }
                        Command::BrowseRestoreBackup => {
                            let fp = crate::widgets::file_picker::FilePickerState::new(
                                None,
                                vec!["db".into(), "sqlite".into(), "bak".into()],
                                crate::widgets::file_picker::FilePickerMode::Open,
                            );
                            self.overlay = Overlay::FilePicker(fp, FilePickerAction::RestoreBackup);
                        }
                        Command::BackupDb => self.backup_database(),
                        Command::CheckIntegrity => self.check_db_integrity(),
                        Command::CheckUpdates => self.check_for_updates(),
                        Command::SwitchTheme => self.open_theme_picker(),
                        Command::AddAccount => {
                            let form = crate::form::AccountForm::new_create(self.data.settings.base_currency);
                            self.overlay = Overlay::AccountForm(Box::new(form));
                        }
                        Command::EditAccount(id) => {
                            if let Some(acct) = self.data.account(id) {
                                let form = crate::form::AccountForm::new_edit(acct.clone());
                                self.overlay = Overlay::AccountForm(Box::new(form));
                            } else {
                                self.error("No account found to edit");
                            }
                        }
                        Command::AddCategory => {
                            let form = crate::form::CategoryForm::new_create();
                            self.overlay = Overlay::CategoryForm(Box::new(form));
                        }
                        Command::EditCategory(id) => {
                            if let Some(cat) = self.data.category(Some(id)) {
                                let form = crate::form::CategoryForm::new_edit(cat.clone(), &self.data);
                                self.overlay = Overlay::CategoryForm(Box::new(form));
                            } else {
                                self.error("No category found to edit");
                            }
                        }
                        Command::AddBudget => {
                            let form = crate::form::BudgetForm::new_create(self.data.settings.base_currency)
                                .with_categories(&self.data.categories);
                            self.overlay = Overlay::BudgetForm(Box::new(form));
                        }
                        Command::EditBudget(id) => {
                            if let Some(b) = self.data.budgets.iter().find(|b| b.id == id).cloned() {
                                let form = crate::form::BudgetForm::new_edit(b)
                                    .with_categories(&self.data.categories);
                                self.overlay = Overlay::BudgetForm(Box::new(form));
                            } else {
                                self.error("No budget found to edit");
                            }
                        }
                        Command::AddGoal => {
                            let form = crate::form::GoalForm::new_create(self.data.settings.base_currency);
                            self.overlay = Overlay::GoalForm(Box::new(form));
                        }
                        Command::EditGoal(id) => {
                            if let Some(g) = self.data.goals.iter().find(|g| g.id == id).cloned() {
                                let form = crate::form::GoalForm::new_edit(g);
                                self.overlay = Overlay::GoalForm(Box::new(form));
                            } else {
                                self.error("No goal found to edit");
                            }
                        }
                    }
                }
                return;
            }
            KeyCode::Down | KeyCode::Tab => p.selected = (p.selected + 1).min(matches.len().saturating_sub(1)),
            KeyCode::Up | KeyCode::BackTab => p.selected = p.selected.saturating_sub(1),
            KeyCode::PageDown => p.selected = (p.selected + 10).min(matches.len().saturating_sub(1)),
            KeyCode::PageUp => p.selected = p.selected.saturating_sub(10),
            KeyCode::Backspace => {
                if p.query.value().is_empty() && p.scope.is_some() {
                    p.scope = None;
                    p.selected = 0;
                } else {
                    p.query.backspace();
                    p.selected = 0;
                }
            }
            KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                p.query.insert(c);
                p.selected = 0;
            }
            _ => {}
        }
        self.overlay = Overlay::Palette(p);
    }

    fn open_picker(&mut self) {
        let ids: Vec<TransactionId> = if self.tx.marked.is_empty() {
            self.selected_tx().map(|t| vec![t.id]).unwrap_or_default()
        } else {
            self.tx.marked.iter().copied().collect()
        };
        if ids.is_empty() {
            return self.toast("Mark or select transactions first");
        }
        self.overlay = Overlay::CategoryPicker(CategoryPicker { ids, selected: 0 });
    }

    fn picker_key(&mut self, key: KeyEvent) {
        let Overlay::CategoryPicker(mut p) = std::mem::replace(&mut self.overlay, Overlay::None) else { return };
        let tree = self.data.active_category_tree();
        match key.code {
            KeyCode::Esc => return,
            KeyCode::Down | KeyCode::Char('j') => p.selected = (p.selected + 1).min(tree.len().saturating_sub(1)),
            KeyCode::Up | KeyCode::Char('k') => p.selected = p.selected.saturating_sub(1),
            KeyCode::Enter => {
                let Some(category) = tree.get(p.selected).map(|(c, _)| c.id) else { return };
                let mut olds = Vec::new();
                for id in &p.ids {
                    if let Ok(mut tx) = self.repo.transaction(*id) {
                        let old = tx.clone();
                        tx.category = Some(category);
                        if self.repo.update_transaction(&tx).is_ok() {
                            olds.push(old);
                        }
                    }
                }
                let changed = olds.len();
                if !olds.is_empty() {
                    self.undo.push(Undo::EditedBatch(olds));
                }
                self.tx.marked.clear();
                self.reload();
                self.toast(format!("Updated {changed} transaction(s) (press u to undo)"));
                return;
            }
            _ => {}
        }
        self.overlay = Overlay::CategoryPicker(p);
    }

    fn file_picker_key(&mut self, key: KeyEvent) {
        let Overlay::FilePicker(mut fp, action) = std::mem::replace(&mut self.overlay, Overlay::None) else { return };
        match key.code {
            KeyCode::Esc => return,
            KeyCode::Down | KeyCode::Char('j') => fp.select_next(),
            KeyCode::Up | KeyCode::Char('k') => fp.select_prev(),
            KeyCode::Char('.') => fp.toggle_hidden(),
            KeyCode::Backspace | KeyCode::Left | KeyCode::Char('h') => fp.ascend_parent(),
            KeyCode::Enter | KeyCode::Right | KeyCode::Char('l') => {
                if let Some(entry) = fp.selected_entry().cloned() {
                    if entry.kind == crate::widgets::file_picker::FileKind::Directory {
                        fp.descend(entry.path);
                        self.overlay = Overlay::FilePicker(fp, action);
                        return;
                    } else {
                        // File chosen
                        self.execute_file_picker_action(entry.path, action);
                        return;
                    }
                }
            }
            _ => {}
        }
        self.overlay = Overlay::FilePicker(fp, action);
    }

    fn execute_file_picker_action(&mut self, path: std::path::PathBuf, action: FilePickerAction) {
        match action {
            FilePickerAction::ImportCsv => {
                let content = match std::fs::read_to_string(&path) {
                    Ok(c) => c,
                    Err(e) => return self.error(format!("Read error: {e}")),
                };
                match walnut_core::impex::import_csv(self.repo.as_mut(), &content) {
                    Ok(count) => {
                        self.reload();
                        self.toast(format!("Imported {count} transactions from {}", path.file_name().unwrap_or_default().to_string_lossy()));
                    }
                    Err(e) => self.error(format!("CSV Import error: {e}")),
                }
            }
            FilePickerAction::ImportJson => {
                let content = match std::fs::read_to_string(&path) {
                    Ok(c) => c,
                    Err(e) => return self.error(format!("Read error: {e}")),
                };
                match walnut_core::impex::import_json(self.repo.as_mut(), &content) {
                    Ok(count) => {
                        self.reload();
                        self.toast(format!("Imported {count} transactions from {}", path.file_name().unwrap_or_default().to_string_lossy()));
                    }
                    Err(e) => self.error(format!("JSON Import error: {e}")),
                }
            }
            FilePickerAction::ExportCsv => {
                let filter = walnut_core::repo::TxFilter::default();
                match walnut_core::impex::export_csv(self.repo.as_ref(), &filter) {
                    Ok(content) => match std::fs::write(&path, content) {
                        Ok(()) => self.toast(format!("Exported CSV to {}", path.display())),
                        Err(e) => self.error(format!("Export write error: {e}")),
                    },
                    Err(e) => self.error(format!("Export error: {e}")),
                }
            }
            FilePickerAction::ExportJson => {
                let filter = walnut_core::repo::TxFilter::default();
                match walnut_core::impex::export_json(self.repo.as_ref(), &filter) {
                    Ok(content) => match std::fs::write(&path, content) {
                        Ok(()) => self.toast(format!("Exported JSON to {}", path.display())),
                        Err(e) => self.error(format!("Export write error: {e}")),
                    },
                    Err(e) => self.error(format!("Export error: {e}")),
                }
            }
            FilePickerAction::ImportCashew => {
                let Some(sqlite) = self
                    .repo
                    .as_any_mut()
                    .and_then(|a| a.downcast_mut::<walnut_sqlite::SqliteRepo>())
                else {
                    return self.error("Cashew import requires a SQLite-backed database");
                };
                match walnut_sqlite::cashew::import_cashew_atomic(sqlite, &path) {
                    Ok(s) => {
                        self.reload();
                        self.toast(format!(
                            "Cashew imported: {} acct(s), {} cat(s), {} tx(s)",
                            s.accounts_added, s.categories_added, s.transactions_added
                        ));
                    }
                    Err(e) => self.error(format!("Cashew import error: {e}")),
                }
            }
            FilePickerAction::RestoreBackup => {
                let Some(dest) = self.db_path.clone() else {
                    return self.error("Restore requires a file-backed SQLite database");
                };
                let safety_bak = dest.with_extension("db.pre-restore.bak");
                if dest.exists()
                    && let Err(e) = std::fs::copy(&dest, &safety_bak)
                {
                    return self.error(format!("Could not create safety backup: {e}"));
                }
                if let Err(e) = std::fs::copy(&path, &dest) {
                    return self.error(format!("Restore copy failed: {e}"));
                }
                match walnut_sqlite::SqliteRepo::open(&dest) {
                    Ok(new_repo) => {
                        self.repo = Box::new(new_repo);
                        self.reload();
                        self.toast(format!("Restored database from {}", path.display()));
                    }
                    Err(e) => self.error(format!("Re-open restored DB failed: {e}")),
                }
            }
        }
    }

    pub fn open_theme_picker(&mut self) {
        let themes = Theme::all_theme_names();
        let current = self.theme.name.clone();
        let selected = themes
            .iter()
            .position(|t| t.eq_ignore_ascii_case(&current))
            .unwrap_or(0);
        self.overlay = Overlay::ThemePicker(ThemePickerState {
            themes,
            selected,
            original_theme: self.theme.clone(),
            original_name: current,
            original_config_theme: self.config.general.theme.clone(),
        });
    }

    fn theme_picker_key(&mut self, key: KeyEvent) {
        let Overlay::ThemePicker(mut tp) = std::mem::replace(&mut self.overlay, Overlay::None) else { return };
        let len = tp.themes.len();
        match key.code {
            KeyCode::Esc => {
                self.theme = tp.original_theme;
                self.config.general.theme = tp.original_config_theme;
                return;
            }
            KeyCode::Enter => {
                if let Some(name) = tp.themes.get(tp.selected).cloned() {
                    self.theme = Theme::load(&name);
                    self.config.general.theme = Some(name.clone());
                    let _ = self.config.save(None);
                    self.toast(format!("Theme: {name}"));
                }
                return;
            }
            KeyCode::Down | KeyCode::Char('j') if len > 0 => {
                tp.selected = (tp.selected + 1) % len;
                self.theme = Theme::load(&tp.themes[tp.selected]);
            }
            KeyCode::Up | KeyCode::Char('k') if len > 0 => {
                tp.selected = (tp.selected + len - 1) % len;
                self.theme = Theme::load(&tp.themes[tp.selected]);
            }
            KeyCode::PageDown if len > 0 => {
                tp.selected = (tp.selected + 8).min(len - 1);
                self.theme = Theme::load(&tp.themes[tp.selected]);
            }
            KeyCode::PageUp if len > 0 => {
                tp.selected = tp.selected.saturating_sub(8);
                self.theme = Theme::load(&tp.themes[tp.selected]);
            }
            _ => {}
        }
        self.overlay = Overlay::ThemePicker(tp);
    }

    fn backup_database(&mut self) {
        let Some(sqlite) = self
            .repo
            .as_any()
            .and_then(|a| a.downcast_ref::<walnut_sqlite::SqliteRepo>())
        else {
            return self.error("Backup requires a SQLite-backed database");
        };
        let stamp = chrono::Local::now().format("%Y-%m-%d_%H-%M-%S");
        let dir = self
            .db_path
            .as_ref()
            .and_then(|p| p.parent())
            .map(|p| p.join("backups"))
            .unwrap_or_else(|| std::path::PathBuf::from("backups"));
        if let Err(e) = std::fs::create_dir_all(&dir) {
            return self.error(format!("Backup dir error: {e}"));
        }
        let dest = dir.join(format!("walnut-{stamp}.db"));
        match sqlite.backup_to(&dest) {
            Ok(()) => self.toast(format!("Backup saved: {}", dest.display())),
            Err(e) => self.error(format!("Backup failed: {e}")),
        }
    }

    fn quick_export(&mut self, fmt: &str) {
        let stamp = chrono::Local::now().format("%Y-%m-%d_%H-%M-%S");
        let dir = self
            .db_path
            .as_ref()
            .and_then(|p| p.parent())
            .map(|p| p.join("exports"))
            .unwrap_or_else(|| std::path::PathBuf::from("exports"));
        if let Err(e) = std::fs::create_dir_all(&dir) {
            return self.error(format!("Export dir error: {e}"));
        }
        let dest = dir.join(format!("walnut-{stamp}.{fmt}"));
        let filter = walnut_core::repo::TxFilter::default();
        let res = match fmt {
            "json" => walnut_core::impex::export_json(self.repo.as_ref(), &filter),
            _ => walnut_core::impex::export_csv(self.repo.as_ref(), &filter),
        };
        match res {
            Ok(content) => match std::fs::write(&dest, content) {
                Ok(()) => self.toast(format!("Exported: {}", dest.display())),
                Err(e) => self.error(format!("Export write error: {e}")),
            },
            Err(e) => self.error(format!("Export error: {e}")),
        }
    }

    fn check_db_integrity(&mut self) {
        let Some(sqlite) = self
            .repo
            .as_any()
            .and_then(|a| a.downcast_ref::<walnut_sqlite::SqliteRepo>())
        else {
            return self.error("Integrity check requires a SQLite-backed database");
        };
        match sqlite.integrity_ok() {
            Ok(true) => self.toast("Database integrity OK"),
            Ok(false) => self.error("Database integrity check reported issues"),
            Err(e) => self.error(format!("Integrity check failed: {e}")),
        }
    }

    fn check_for_updates(&mut self) {
        let current = env!("CARGO_PKG_VERSION");
        let out = std::process::Command::new("curl")
            .args([
                "-fsSL",
                "--max-time",
                "3",
                "https://api.github.com/repos/Aaravshah2907/walnut/releases/latest",
            ])
            .output();
        match out {
            Ok(res) if res.status.success() => {
                let body = String::from_utf8_lossy(&res.stdout);
                let latest = body
                    .split("\"tag_name\"")
                    .nth(1)
                    .and_then(|s| s.split('"').nth(1))
                    .map(|t| t.trim_start_matches('v'));
                match latest {
                    Some(tag) if tag == current => self.toast(format!("Walnut is up to date (v{current})")),
                    Some(tag) => self.toast(format!("Update available: v{tag} (current v{current}) — run: brew upgrade walnut")),
                    None => self.toast(format!("Walnut v{current} (could not parse latest release)")),
                }
            }
            _ => self.toast(format!("Walnut v{current} (offline or GitHub unreachable)")),
        }
    }

    // ---- mouse -------------------------------------------------------------------------------------

    fn on_mouse(&mut self, m: MouseEvent) {
        if let Overlay::Palette(p) = &self.overlay {
            let len = self.palette_matches_in(p.scope, p.query.value()).len();
            if let Overlay::Palette(p) = &mut self.overlay {
                match m.kind {
                    MouseEventKind::ScrollDown => p.selected = (p.selected + 1).min(len.saturating_sub(1)),
                    MouseEventKind::ScrollUp => p.selected = p.selected.saturating_sub(1),
                    _ => {}
                }
            }
            return;
        }
        match &mut self.overlay {
            Overlay::None => {}
            Overlay::ThemePicker(tp) => {
                let len = tp.themes.len();
                match m.kind {
                    MouseEventKind::ScrollDown if len > 0 => {
                        tp.selected = (tp.selected + 1) % len;
                        self.theme = Theme::load(&tp.themes[tp.selected]);
                    }
                    MouseEventKind::ScrollUp if len > 0 => {
                        tp.selected = (tp.selected + len - 1) % len;
                        self.theme = Theme::load(&tp.themes[tp.selected]);
                    }
                    _ => {}
                }
                return;
            }
            _ => return,
        }
        match m.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                let pos = ratatui::layout::Position::new(m.column, m.row);
                if let Some((_, tab)) = self.hits.tabs.iter().find(|(r, _)| r.contains(pos)) {
                    self.tab = *tab;
                } else if self.tab == Tab::Transactions
                    && let Some((_, kind)) = self.hits.tx_chips.iter().find(|(r, _)| r.contains(pos))
                {
                    match kind {
                        TxChipKind::Flow => self.tx.filter = FlowFilter::All,
                        TxChipKind::Account => self.tx.account_filter = None,
                        TxChipKind::Category => self.tx.category_filter.clear(),
                        TxChipKind::Goal => self.tx.goal_filter = None,
                        TxChipKind::DateRange => self.tx.date_range = None,
                        TxChipKind::TxIds => self.tx.tx_id_filter = None,
                        TxChipKind::Sort => {
                            self.tx.sort = self.tx.sort.next();
                            self.toast(format!("Sort: {}", self.tx.sort.label()));
                        }
                    }
                    self.tx.table.select(Some(0));
                } else if let (Tab::Transactions, Some(rows)) = (self.tab, self.hits.tx_rows)
                    && rows.contains(pos) {
                        let index = self.tx.table.offset() + (m.row - rows.y) as usize;
                        if index < self.visible_txs().len() {
                            self.tx.table.select(Some(index));
                        }
                    }
            }
            MouseEventKind::ScrollDown => self.move_selection(3),
            MouseEventKind::ScrollUp => self.move_selection(-3),
            _ => {}
        }
    }
}
