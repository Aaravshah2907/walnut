//! The "add / edit transaction" form: its fields, focus handling and conversion to the
//! `TransactionInput` that core validates.

use walnut_core::model::{Account, CategoryId, Transaction};
use walnut_core::validate::{TransactionInput, ValidationErrors};

use crate::data::Dataset;
use crate::widgets::input::InputState;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormKind {
    Expense,
    Income,
    Transfer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Kind,
    Account,
    TransferTo,
    TransferFee,
    TransferFeeCategory,
    Amount,
    Date,
    Title,
    Category,
    Subcategory,
    Recurrence,
    RecurrenceEnd,
    Goal,
    Note,
    Rate,
}

impl Field {
    pub fn label(self) -> &'static str {
        match self {
            Field::Kind => "Type",
            Field::Account => "Account",
            Field::TransferTo => "Transfer to",
            Field::TransferFee => "Transfer fee",
            Field::TransferFeeCategory => "Fee category",
            Field::Amount => "Amount",
            Field::Date => "Date",
            Field::Title => "Title",
            Field::Category => "Category",
            Field::Subcategory => "Subcategory",
            Field::Recurrence => "Repeat",
            Field::RecurrenceEnd => "Until / Count",
            Field::Goal => "Goal",
            Field::Note => "Note",
            Field::Rate => "Rate to base",
        }
    }

    /// The name core's validator uses for this field in its errors.
    pub fn key(self) -> &'static str {
        match self {
            Field::Kind => "kind",
            Field::Account => "account",
            Field::TransferTo => "transfer_to",
            Field::TransferFee => "transfer_fee",
            Field::TransferFeeCategory => "fee_category",
            Field::Amount => "amount",
            Field::Date => "date",
            Field::Title => "title",
            Field::Category => "category",
            Field::Subcategory => "category",
            Field::Recurrence => "recurrence",
            Field::RecurrenceEnd => "recurrence_end",
            Field::Goal => "goal",
            Field::Note => "note",
            Field::Rate => "rate",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RecurrenceFreq {
    #[default]
    None,
    Monthly,
    BiWeekly,
    Weekly,
    Quarterly,
    Yearly,
    Daily,
}

impl RecurrenceFreq {
    pub const ALL: [RecurrenceFreq; 7] = [
        RecurrenceFreq::None,
        RecurrenceFreq::Monthly,
        RecurrenceFreq::BiWeekly,
        RecurrenceFreq::Weekly,
        RecurrenceFreq::Quarterly,
        RecurrenceFreq::Yearly,
        RecurrenceFreq::Daily,
    ];

    pub fn label(self) -> &'static str {
        match self {
            RecurrenceFreq::None => "One-off",
            RecurrenceFreq::Monthly => "Monthly",
            RecurrenceFreq::BiWeekly => "Bi-weekly",
            RecurrenceFreq::Weekly => "Weekly",
            RecurrenceFreq::Quarterly => "Quarterly",
            RecurrenceFreq::Yearly => "Yearly",
            RecurrenceFreq::Daily => "Daily",
        }
    }

    pub fn to_recurrence(self, start: chrono::NaiveDate) -> Option<walnut_core::recurrence::Recurrence> {
        use walnut_core::recurrence::{Recurrence, Unit};
        match self {
            RecurrenceFreq::None => None,
            RecurrenceFreq::Monthly => Some(Recurrence { every: 1, unit: Unit::Month, start, end: None }),
            RecurrenceFreq::BiWeekly => Some(Recurrence { every: 2, unit: Unit::Week, start, end: None }),
            RecurrenceFreq::Weekly => Some(Recurrence { every: 1, unit: Unit::Week, start, end: None }),
            RecurrenceFreq::Quarterly => Some(Recurrence { every: 3, unit: Unit::Month, start, end: None }),
            RecurrenceFreq::Yearly => Some(Recurrence { every: 1, unit: Unit::Year, start, end: None }),
            RecurrenceFreq::Daily => Some(Recurrence { every: 1, unit: Unit::Day, start, end: None }),
        }
    }

    pub fn to_recurrence_with_end(self, start: chrono::NaiveDate, end: Option<chrono::NaiveDate>) -> Option<walnut_core::recurrence::Recurrence> {
        self.to_recurrence(start).map(|mut r| {
            r.end = end;
            r
        })
    }

    pub fn from_recurrence(rec: Option<&walnut_core::recurrence::Recurrence>) -> Self {
        use walnut_core::recurrence::Unit;
        let Some(r) = rec else { return RecurrenceFreq::None };
        match (r.every, r.unit) {
            (1, Unit::Month) => RecurrenceFreq::Monthly,
            (2, Unit::Week) => RecurrenceFreq::BiWeekly,
            (1, Unit::Week) => RecurrenceFreq::Weekly,
            (3, Unit::Month) => RecurrenceFreq::Quarterly,
            (1, Unit::Year) => RecurrenceFreq::Yearly,
            (1, Unit::Day) => RecurrenceFreq::Daily,
            _ => RecurrenceFreq::Monthly,
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.to_lowercase().trim() {
            "one-off" | "oneoff" | "none" => Some(RecurrenceFreq::None),
            "monthly" | "month" => Some(RecurrenceFreq::Monthly),
            "bi-weekly" | "biweekly" | "2weeks" | "two-weeks" => Some(RecurrenceFreq::BiWeekly),
            "weekly" | "week" => Some(RecurrenceFreq::Weekly),
            "quarterly" | "quarter" => Some(RecurrenceFreq::Quarterly),
            "yearly" | "year" | "annual" | "annually" => Some(RecurrenceFreq::Yearly),
            "daily" | "day" => Some(RecurrenceFreq::Daily),
            _ => None,
        }
    }
}

// ANCHOR: form
#[derive(Debug, Clone)]
pub struct Form {
    pub editing: Option<Transaction>,
    pub field: Field,
    pub kind: FormKind,
    pub expense: bool,
    pub account: usize,
    /// true once the user (or explicit settings) chose an account so category changes won't override it
    pub account_touched: bool,
    pub transfer_account: usize,
    pub transfer_fee: InputState,
    pub transfer_fee_category: usize,
    pub category: Option<CategoryId>,
    /// true while the category was filled in by the title rules (shown as "auto")
    pub category_auto: bool,
    pub recurrence: RecurrenceFreq,
    pub recurrence_end: InputState,
    pub goal: Option<walnut_core::model::GoalId>,
    pub amount: InputState,
    pub date: InputState,
    pub title: InputState,
    pub note: InputState,
    pub rate: InputState,
    pub errors: ValidationErrors,
}

pub fn open_accounts(data: &Dataset) -> Vec<&Account> {
    data.accounts.iter().filter(|a| !a.archived).collect()
}

/// Find the most recently used open account for `category` (or overall if `category` is None / unused).
pub fn smart_default_account_idx(data: &Dataset, category: Option<CategoryId>) -> Option<usize> {
    let accounts = open_accounts(data);
    if accounts.is_empty() {
        return None;
    }
    let idx_for_id = |aid| accounts.iter().position(|a| a.id == aid);

    if let Some(cid) = category {
        if let Some(idx) = data
            .transactions
            .iter()
            .filter(|t| t.category == Some(cid))
            .find_map(|t| idx_for_id(t.account))
        {
            return Some(idx);
        }
        // If `cid` is a subcategory with no history, fall back to its parent category's history.
        if let Some(parent_id) = data.category(Some(cid)).and_then(|c| c.parent)
            && let Some(idx) = data
                .transactions
                .iter()
                .filter(|t| {
                    t.category == Some(parent_id)
                        || data.category(t.category).is_some_and(|c| c.parent == Some(parent_id))
                })
                .find_map(|t| idx_for_id(t.account))
        {
            return Some(idx);
        }
    }

    data.transactions.iter().find_map(|t| idx_for_id(t.account))
}

impl Form {
    pub fn new(data: &Dataset) -> Form {
        Form::with_defaults(data, None, None, None)
    }

    pub fn new_transfer(data: &Dataset) -> Form {
        let mut form = Form::with_defaults(data, None, None, Some("transfer"));
        form.field = Field::Amount;
        form
    }

    pub fn with_defaults(
        data: &Dataset,
        default_account: Option<&str>,
        default_category: Option<&str>,
        default_flow: Option<&str>,
    ) -> Form {
        let accounts = open_accounts(data);
        let explicit_account = default_account.and_then(|name| {
            accounts.iter().position(|a| a.name.eq_ignore_ascii_case(name) || a.id.0.to_string() == name)
        });

        let kind = match default_flow {
            Some(f) if f.eq_ignore_ascii_case("income") => FormKind::Income,
            Some(f) if f.eq_ignore_ascii_case("transfer") => FormKind::Transfer,
            _ => FormKind::Expense,
        };

        let cat_id = default_category.and_then(|name| {
            data.categories.iter().find(|c| c.name.eq_ignore_ascii_case(name) || c.id.0.to_string() == name).map(|c| c.id)
        }).or_else(|| {
            if kind == FormKind::Transfer {
                data.categories.iter().find(|c| c.flow == walnut_core::model::Flow::Transfer).map(|c| c.id)
            } else {
                None
            }
        });

        let account_idx = explicit_account
            .or_else(|| smart_default_account_idx(data, cat_id))
            .unwrap_or(0);

        let transfer_idx = if accounts.len() > 1 { if account_idx == 0 { 1 } else { 0 } } else { 0 };
        let title_text = if kind == FormKind::Transfer && !accounts.is_empty() {
            format!("Transfer to {}", accounts[transfer_idx].name)
        } else {
            String::new()
        };

        let mut form = Form {
            editing: None,
            field: Field::Amount,
            kind,
            expense: kind != FormKind::Income,
            account: account_idx,
            account_touched: explicit_account.is_some(),
            transfer_account: transfer_idx,
            transfer_fee: InputState::default(),
            transfer_fee_category: data.categories.iter().position(|c| c.flow == walnut_core::model::Flow::Expense).unwrap_or(0),
            category: cat_id,
            category_auto: false,
            recurrence: RecurrenceFreq::None,
            recurrence_end: InputState::default(),
            goal: None,
            amount: InputState::default(),
            date: InputState::new(&data.today.format("%Y-%m-%d").to_string()),
            title: InputState::new(&title_text),
            note: InputState::default(),
            rate: InputState::default(),
            errors: ValidationErrors::default(),
        };
        if cat_id.is_some() {
            form.sync_kind_from_category(data);
        }
        form
    }

    pub fn from_tx(tx: &Transaction, data: &Dataset) -> Form {
        let accounts = open_accounts(data);
        let places = tx.amount.currency().minor_units() as usize;
        let amount = format!("{:.*}", places, tx.amount.abs().to_decimal());
        let is_transfer = tx.kind == walnut_core::model::TxKind::Transfer
            || tx.category.and_then(|cid| data.category(Some(cid))).is_some_and(|c| c.flow == walnut_core::model::Flow::Transfer);
        let kind = if is_transfer {
            FormKind::Transfer
        } else if tx.amount.is_negative() {
            FormKind::Expense
        } else {
            FormKind::Income
        };
        let acc_idx = accounts.iter().position(|a| a.id == tx.account).unwrap_or(0);
        let transfer_idx = if accounts.len() > 1 {
            if acc_idx == 0 { 1 } else { 0 }
        } else {
            0
        };
        let rec_end = tx.recurrence.as_ref().and_then(|r| r.end).map(|d| d.format("%Y-%m-%d").to_string()).unwrap_or_default();
        Form {
            editing: Some(tx.clone()),
            field: Field::Title,
            kind,
            expense: tx.amount.is_negative(),
            account: acc_idx,
            account_touched: true,
            transfer_account: transfer_idx,
            transfer_fee: InputState::default(),
            transfer_fee_category: data.categories.iter().position(|c| c.flow == walnut_core::model::Flow::Expense).unwrap_or(0),
            category: tx.category,
            category_auto: false,
            recurrence: RecurrenceFreq::from_recurrence(tx.recurrence.as_ref()),
            recurrence_end: InputState::new(&rec_end),
            goal: tx.goal,
            amount: InputState::new(&amount),
            date: InputState::new(&tx.date.format("%Y-%m-%d").to_string()),
            title: InputState::new(&tx.title),
            note: InputState::new(&tx.note),
            rate: InputState::new(&tx.rate_to_base.map(|r| r.to_string()).unwrap_or_default()),
            errors: ValidationErrors::default(),
        }
    }

    pub fn selected_account<'a>(&self, data: &'a Dataset) -> Option<&'a Account> {
        open_accounts(data).get(self.account).copied()
    }

    pub fn is_transfer(&self, data: &Dataset) -> bool {
        self.kind == FormKind::Transfer
            || self.category.and_then(|cid| data.category(Some(cid))).is_some_and(|c| c.flow == walnut_core::model::Flow::Transfer)
    }

    pub fn cycle_kind(&mut self, data: &Dataset, delta: i32) {
        self.kind = match (self.kind, delta >= 0) {
            (FormKind::Expense, true) => FormKind::Income,
            (FormKind::Expense, false) => FormKind::Transfer,
            (FormKind::Income, true) => FormKind::Transfer,
            (FormKind::Income, false) => FormKind::Expense,
            (FormKind::Transfer, true) => FormKind::Expense,
            (FormKind::Transfer, false) => FormKind::Income,
        };
        self.expense = self.kind != FormKind::Income;
        if self.kind == FormKind::Transfer {
            if self.category.is_none() || !data.category(self.category).is_some_and(|c| c.flow == walnut_core::model::Flow::Transfer) {
                self.category = data.categories.iter().find(|c| c.flow == walnut_core::model::Flow::Transfer).map(|c| c.id);
            }
            if (self.title.value().is_empty() || self.title.value().starts_with("Transfer to "))
                && let Some(dest) = self.selected_transfer_account(data) {
                    self.title = InputState::new(&format!("Transfer to {}", dest.name));
                }
        } else {
            if data.category(self.category).is_some_and(|c| c.flow == walnut_core::model::Flow::Transfer) {
                self.category = None;
            }
            if self.title.value().starts_with("Transfer to ") {
                self.title = InputState::default();
            }
        }
        if self.is_transfer(data) {
            self.recurrence = RecurrenceFreq::None;
            self.recurrence_end = InputState::default();
        }
        if !self.fields(data).contains(&self.field) {
            self.field = Field::Kind;
        }
    }

    pub fn cycle_recurrence(&mut self, delta: i32) {
        let all = RecurrenceFreq::ALL;
        let at = all.iter().position(|r| *r == self.recurrence).unwrap_or(0) as i32;
        self.recurrence = all[(at + delta).rem_euclid(all.len() as i32) as usize];
        if self.recurrence == RecurrenceFreq::None {
            self.recurrence_end = InputState::default();
        }
    }

    pub fn selected_transfer_account<'a>(&self, data: &'a Dataset) -> Option<&'a Account> {
        let open = open_accounts(data);
        if open.is_empty() {
            return None;
        }
        let target_idx = self.transfer_account % open.len();
        open.get(target_idx).copied()
    }

    pub fn cycle_transfer_account(&mut self, data: &Dataset, delta: i32) {
        let n = open_accounts(data).len() as i32;
        if n > 1 {
            self.transfer_account = (self.transfer_account as i32 + delta).rem_euclid(n) as usize;
            if self.transfer_account == self.account {
                self.transfer_account = (self.transfer_account as i32 + delta).rem_euclid(n) as usize;
            }
        }
        if self.is_transfer(data) && (self.title.value().is_empty() || self.title.value().starts_with("Transfer to "))
            && let Some(dest) = self.selected_transfer_account(data) {
                self.title = InputState::new(&format!("Transfer to {}", dest.name));
            }
    }

    pub fn cycle_account(&mut self, data: &Dataset, delta: i32) {
        let n = open_accounts(data).len() as i32;
        if n > 0 {
            self.account = (self.account as i32 + delta).rem_euclid(n) as usize;
            self.account_touched = true;
            if self.is_transfer(data) && n > 1 && self.transfer_account == self.account {
                self.transfer_account = (self.transfer_account + 1) % n as usize;
            }
        }
        if self.is_transfer(data) && (self.title.value().is_empty() || self.title.value().starts_with("Transfer to "))
            && let Some(dest) = self.selected_transfer_account(data) {
                self.title = InputState::new(&format!("Transfer to {}", dest.name));
            }
    }

    /// The rate field only appears when the account's currency differs from the base currency.
    pub fn needs_rate(&self, data: &Dataset) -> bool {
        self.selected_account(data).is_some_and(|a| a.currency != data.settings.base_currency)
    }

    pub fn fields(&self, data: &Dataset) -> Vec<Field> {
        if self.is_transfer(data) {
            vec![
                Field::Kind,
                Field::Account,
                Field::TransferTo,
                Field::Amount,
                Field::TransferFee,
                Field::TransferFeeCategory,
                Field::Date,
                Field::Title,
                Field::Note,
            ]
        } else {
            let mut f = vec![
                Field::Kind,
                Field::Account,
                Field::Amount,
                Field::Date,
                Field::Title,
                Field::Category,
                Field::Subcategory,
                Field::Recurrence,
            ];
            if self.recurrence != RecurrenceFreq::None {
                f.push(Field::RecurrenceEnd);
            }
            if !self.active_goals(data).is_empty() || self.goal.is_some() {
                f.push(Field::Goal);
            }
            f.push(Field::Note);
            if self.needs_rate(data) {
                f.push(Field::Rate);
            }
            f
        }
    }

    pub fn move_focus(&mut self, data: &Dataset, delta: i32) {
        let fields = self.fields(data);
        let at = fields.iter().position(|f| *f == self.field).unwrap_or(0) as i32;
        self.field = fields[(at + delta).rem_euclid(fields.len() as i32) as usize];
    }

    /// The text input behind the focused field, if it is a text field.
    pub fn input_mut(&mut self) -> Option<&mut InputState> {
        match self.field {
            Field::Amount => Some(&mut self.amount),
            Field::TransferFee => Some(&mut self.transfer_fee),
            Field::Date => Some(&mut self.date),
            Field::Title => Some(&mut self.title),
            Field::RecurrenceEnd => Some(&mut self.recurrence_end),
            Field::Note => Some(&mut self.note),
            Field::Rate => Some(&mut self.rate),
            _ => None,
        }
    }

    pub fn cycle_transfer_fee_category(&mut self, data: &Dataset, delta: i32) {
        let categories: Vec<_> = data
            .categories
            .iter()
            .filter(|c| !c.archived && c.flow == walnut_core::model::Flow::Expense)
            .collect();
        if !categories.is_empty() {
            self.transfer_fee_category = (self.transfer_fee_category as i32 + delta).rem_euclid(categories.len() as i32) as usize;
        }
    }

    pub fn selected_transfer_fee_category<'a>(&self, data: &'a Dataset) -> Option<&'a walnut_core::model::Category> {
        data.categories
            .iter()
            .filter(|c| !c.archived && c.flow == walnut_core::model::Flow::Expense)
            .nth(self.transfer_fee_category)
    }

    /// Step the transaction date by `days` (falling back to `today` if the current text is not a valid date).
    pub fn step_date(&mut self, days: i64, today: chrono::NaiveDate) {
        let base = chrono::NaiveDate::parse_from_str(self.date.value().trim(), "%Y-%m-%d").unwrap_or(today);
        let next = base.checked_add_signed(chrono::Duration::days(days)).unwrap_or(base);
        self.date = InputState::new(&next.format("%Y-%m-%d").to_string());
    }

    /// Set the transaction date to `today`.
    pub fn set_date_today(&mut self, today: chrono::NaiveDate) {
        self.date = InputState::new(&today.format("%Y-%m-%d").to_string());
    }

    /// Characters a field accepts: amounts and dates are filtered while typing.
    pub fn accepts(&self, c: char) -> bool {
        match self.field {
            Field::Amount | Field::TransferFee => c.is_ascii_digit() || matches!(c, '.' | ',' | '-' | '+'),
            Field::Date => c.is_ascii_digit() || c == '-',
            Field::RecurrenceEnd => c.is_ascii_alphanumeric() || matches!(c, '-' | ' '),
            Field::Rate => c.is_ascii_digit() || c == '.',
            _ => !c.is_control(),
        }
    }

    /// Parse the end date or installment count.
    /// Returns Ok(None) for ongoing recurrence,
    /// Ok(Some(end_date)) if parsed, or Err(message) on invalid input.
    pub fn parse_recurrence_end(&self, start: chrono::NaiveDate) -> Result<Option<chrono::NaiveDate>, String> {
        let text = self.recurrence_end.value().trim();
        if text.is_empty() {
            return Ok(None);
        }
        // 1. Try installment count, e.g. "24", "24x", "24 installments"
        let count_str = text.to_lowercase();
        let cleaned = count_str
            .trim_end_matches("installments")
            .trim_end_matches("installment")
            .trim_end_matches('x')
            .trim();
        if let Ok(count) = cleaned.parse::<u32>() {
            if count == 0 {
                return Err("Installment count must be at least 1".into());
            }
            if let Some(rec) = self.recurrence.to_recurrence(start) {
                return Ok(rec.with_count(count).end);
            }
            return Ok(None);
        }
        // 2. Try explicit date YYYY-MM-DD
        if let Ok(end_date) = chrono::NaiveDate::parse_from_str(text, "%Y-%m-%d") {
            if end_date < start {
                return Err("End date cannot be earlier than start date".into());
            }
            return Ok(Some(end_date));
        }
        Err("End must be YYYY-MM-DD or count (e.g. 24x)".into())
    }

    /// Auto-fill `kind` and `expense` from the currently selected category/subcategory.
    pub fn sync_kind_from_category(&mut self, data: &Dataset) {
        if let Some(cat) = data.category(self.category) {
            self.kind = match cat.flow {
                walnut_core::model::Flow::Income => FormKind::Income,
                walnut_core::model::Flow::Transfer => FormKind::Transfer,
                walnut_core::model::Flow::Expense | walnut_core::model::Flow::Investment => FormKind::Expense,
            };
            self.expense = self.kind != FormKind::Income;
        }
    }

    /// Top-level category for the current selection (if a subcategory is selected, returns its parent).
    pub fn selected_parent_category<'a>(&self, data: &'a Dataset) -> Option<&'a walnut_core::model::Category> {
        let cat = data.category(self.category)?;
        if let Some(pid) = cat.parent {
            data.category(Some(pid))
        } else {
            Some(cat)
        }
    }

    /// Subcategory for the current selection, if any.
    pub fn selected_subcategory<'a>(&self, data: &'a Dataset) -> Option<&'a walnut_core::model::Category> {
        let cat = data.category(self.category)?;
        cat.parent.map(|_| cat)
    }

    /// Subcategories belonging to the currently selected parent category.
    pub fn available_subcategories<'a>(&self, data: &'a Dataset) -> Vec<&'a walnut_core::model::Category> {
        let Some(parent) = self.selected_parent_category(data) else {
            return Vec::new();
        };
        data.categories
            .iter()
            .filter(|c| !c.archived && c.parent == Some(parent.id))
            .collect()
    }

    /// Step through top-level non-transfer categories (None, then each root) with ←/→ and auto-fill kind.
    pub fn cycle_category(&mut self, data: &Dataset, delta: i32) {
        let ids: Vec<Option<CategoryId>> = std::iter::once(None)
            .chain(
                data.categories
                    .iter()
                    .filter(|c| !c.archived && c.parent.is_none() && c.flow != walnut_core::model::Flow::Transfer)
                    .map(|c| Some(c.id)),
            )
            .collect();
        let current_parent = self.selected_parent_category(data).map(|c| c.id);
        let at = ids.iter().position(|c| *c == current_parent).unwrap_or(0) as i32;
        self.category = ids[(at + delta).rem_euclid(ids.len() as i32) as usize];
        self.category_auto = false;
        self.sync_kind_from_category(data);
        self.apply_smart_account(data);
    }

    /// Update `account` to the last-used account for the current category if not manually overridden.
    pub fn apply_smart_account(&mut self, data: &Dataset) {
        if !self.account_touched
            && let Some(idx) = smart_default_account_idx(data, self.category)
        {
            self.account = idx;
        }
    }

    /// Step through subcategories of the selected parent category (parent-only, then each child) with ←/→.
    pub fn cycle_subcategory(&mut self, data: &Dataset, delta: i32) {
        let Some(parent) = self.selected_parent_category(data) else {
            return;
        };
        let subs = self.available_subcategories(data);
        if subs.is_empty() {
            return;
        }
        let ids: Vec<CategoryId> = std::iter::once(parent.id).chain(subs.into_iter().map(|c| c.id)).collect();
        let at = ids.iter().position(|id| Some(*id) == self.category).unwrap_or(0) as i32;
        self.category = Some(ids[(at + delta).rem_euclid(ids.len() as i32) as usize]);
        self.category_auto = false;
        self.sync_kind_from_category(data);
        self.apply_smart_account(data);
    }

    pub fn active_goals<'a>(&self, data: &'a Dataset) -> Vec<&'a walnut_core::model::Goal> {
        data.goals
            .iter()
            .filter(|g| !g.archived || self.goal == Some(g.id))
            .collect()
    }

    pub fn selected_goal<'a>(&self, data: &'a Dataset) -> Option<&'a walnut_core::model::Goal> {
        let gid = self.goal?;
        data.goals.iter().find(|g| g.id == gid)
    }

    pub fn cycle_goal(&mut self, data: &Dataset, delta: i32) {
        let goals = self.active_goals(data);
        if goals.is_empty() {
            self.goal = None;
            return;
        }
        // Index 0 = (none); 1..=goals.len() = goals[i - 1]
        let cur = match self.goal {
            None => 0,
            Some(gid) => goals.iter().position(|g| g.id == gid).map_or(0, |p| p + 1),
        };
        let total = (goals.len() + 1) as i32;
        let next = (cur as i32 + delta).rem_euclid(total) as usize;
        self.goal = if next == 0 { None } else { Some(goals[next - 1].id) };
    }

    pub fn to_input(&self, data: &Dataset) -> TransactionInput {
        TransactionInput {
            account: self.selected_account(data).map(|a| a.id),
            category: self.category,
            title: self.title.value().to_string(),
            amount: self.amount.value().to_string(),
            date: self.date.value().to_string(),
            note: self.note.value().to_string(),
            expense: self.expense,
            rate: self.rate.value().to_string(),
        }
    }

    /// Build a pre-filled transaction form from a 1-line quick-add string (e.g. `250 coffee @Cash #Food`).
    pub fn from_quick_add(
        input: &str,
        data: &Dataset,
        default_account: Option<&str>,
        default_category: Option<&str>,
        default_flow: Option<&str>,
    ) -> Form {
        let draft = parse_quick_add(input);
        let mut form = Form::with_defaults(data, default_account, default_category, default_flow);

        if let Some(amt) = &draft.amount {
            form.amount = InputState::new(amt);
            if draft.positive {
                form.kind = FormKind::Income;
                form.expense = false;
            }
        }
        if !draft.title.is_empty() {
            form.title = InputState::new(&draft.title);
        }
        if let Some(cat_query) = &draft.category {
            let q = cat_query.to_lowercase();
            let matched = data
                .categories
                .iter()
                .find(|c| c.name.eq_ignore_ascii_case(cat_query))
                .or_else(|| data.categories.iter().find(|c| c.name.to_lowercase().starts_with(&q)))
                .or_else(|| data.categories.iter().find(|c| c.name.to_lowercase().contains(&q)));
            if let Some(cat) = matched {
                form.category = Some(cat.id);
                form.category_auto = false;
                form.sync_kind_from_category(data);
                form.apply_smart_account(data);
            }
        }
        if let Some(acc_query) = &draft.account {
            let q = acc_query.to_lowercase();
            let accounts = open_accounts(data);
            let matched = accounts
                .iter()
                .position(|a| a.name.eq_ignore_ascii_case(acc_query))
                .or_else(|| accounts.iter().position(|a| a.name.to_lowercase().starts_with(&q)))
                .or_else(|| accounts.iter().position(|a| a.name.to_lowercase().contains(&q)));
            if let Some(idx) = matched {
                form.account = idx;
                form.account_touched = true;
            }
        }

        if form.amount.value().is_empty() {
            form.field = Field::Amount;
        } else if form.title.value().is_empty() {
            form.field = Field::Title;
        } else {
            form.field = Field::Amount;
        }
        form
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuickAddDraft {
    pub amount: Option<String>,
    pub positive: bool,
    pub title: String,
    pub account: Option<String>,
    pub category: Option<String>,
}

fn is_amount_token(tok: &str) -> bool {
    let s = tok.strip_prefix(['+', '-']).unwrap_or(tok);
    !s.is_empty()
        && s.chars().any(|c| c.is_ascii_digit())
        && s.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | ','))
}

/// Parse a 1-line quick-add string like `250 coffee @Cash #Food` into structured fields.
pub fn parse_quick_add(input: &str) -> QuickAddDraft {
    let mut amount: Option<String> = None;
    let mut positive = false;
    let mut account: Option<String> = None;
    let mut category: Option<String> = None;
    let mut title_parts: Vec<&str> = Vec::new();

    for tok in input.split_whitespace() {
        if let Some(rest) = tok.strip_prefix('@').filter(|r| !r.is_empty()) {
            account = Some(rest.to_string());
        } else if let Some(rest) = tok.strip_prefix('#').filter(|r| !r.is_empty()) {
            category = Some(rest.to_string());
        } else if amount.is_none() && is_amount_token(tok) {
            positive = tok.starts_with('+');
            let cleaned = tok.strip_prefix(['+', '-']).unwrap_or(tok);
            amount = Some(cleaned.to_string());
        } else {
            title_parts.push(tok);
        }
    }

    QuickAddDraft {
        amount,
        positive,
        title: title_parts.join(" "),
        account,
        category,
    }
}
// ANCHOR_END: form

// -------------------------------------------------------------------------------------------------
// Account Form
// -------------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountField {
    Name,
    Kind,
    Currency,
    Opening,
    Archived,
}

impl AccountField {
    pub fn label(self) -> &'static str {
        match self {
            AccountField::Name => "Name",
            AccountField::Kind => "Kind",
            AccountField::Currency => "Currency",
            AccountField::Opening => "Opening balance",
            AccountField::Archived => "Archived",
        }
    }
}

pub struct AccountForm {
    pub editing: Option<Account>,
    pub field: AccountField,
    pub name: InputState,
    pub kind_idx: usize,
    pub currency_idx: usize,
    pub opening: InputState,
    pub archived: bool,
    pub error: Option<String>,
}

impl AccountForm {
    pub const KINDS: [walnut_core::model::AccountKind; 11] = [
        walnut_core::model::AccountKind::Checking,
        walnut_core::model::AccountKind::Current,
        walnut_core::model::AccountKind::Salaried,
        walnut_core::model::AccountKind::Expense,
        walnut_core::model::AccountKind::Savings,
        walnut_core::model::AccountKind::Cash,
        walnut_core::model::AccountKind::CreditCard,
        walnut_core::model::AccountKind::Investment,
        walnut_core::model::AccountKind::Loan,
        walnut_core::model::AccountKind::Mortgage,
        walnut_core::model::AccountKind::Other,
    ];

    pub fn new_create(base_currency: walnut_core::Currency) -> Self {
        let currencies: Vec<walnut_core::Currency> = walnut_core::Currency::all().collect();
        let curr_idx = currencies.iter().position(|c| *c == base_currency).unwrap_or(0);
        AccountForm {
            editing: None,
            field: AccountField::Name,
            name: InputState::new(""),
            kind_idx: 0,
            currency_idx: curr_idx,
            opening: InputState::new("0.00"),
            archived: false,
            error: None,
        }
    }

    pub fn new_edit(account: Account) -> Self {
        let currencies: Vec<walnut_core::Currency> = walnut_core::Currency::all().collect();
        let curr_idx = currencies.iter().position(|c| *c == account.currency).unwrap_or(0);
        let kind_idx = Self::KINDS.iter().position(|k| *k == account.kind).unwrap_or(0);
        AccountForm {
            editing: Some(account.clone()),
            field: AccountField::Name,
            name: InputState::new(&account.name),
            kind_idx,
            currency_idx: curr_idx,
            opening: InputState::new(&account.opening_balance.to_string()),
            archived: account.archived,
            error: None,
        }
    }

    pub fn fields(&self) -> Vec<AccountField> {
        if self.editing.is_some() {
            vec![AccountField::Name, AccountField::Kind, AccountField::Archived]
        } else {
            vec![AccountField::Name, AccountField::Kind, AccountField::Currency, AccountField::Opening]
        }
    }

    pub fn move_focus(&mut self, delta: i32) {
        let fields = self.fields();
        let at = fields.iter().position(|f| *f == self.field).unwrap_or(0) as i32;
        self.field = fields[(at + delta).rem_euclid(fields.len() as i32) as usize];
    }

    pub fn selected_kind(&self) -> walnut_core::model::AccountKind {
        Self::KINDS[self.kind_idx]
    }

    pub fn selected_currency(&self) -> walnut_core::Currency {
        walnut_core::Currency::all().nth(self.currency_idx).unwrap_or(walnut_core::Currency::USD)
    }

    pub fn cycle_kind(&mut self, delta: i32) {
        let n = Self::KINDS.len() as i32;
        self.kind_idx = (self.kind_idx as i32 + delta).rem_euclid(n) as usize;
    }

    pub fn cycle_currency(&mut self, delta: i32) {
        let n = walnut_core::Currency::all().count() as i32;
        self.currency_idx = (self.currency_idx as i32 + delta).rem_euclid(n) as usize;
    }
}

// -------------------------------------------------------------------------------------------------
// Category Form
// -------------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CategoryField {
    Name,
    Flow,
    Icon,
    NerdIcon,
    Color,
    Parent,
    Archived,
}

impl CategoryField {
    pub fn label(self) -> &'static str {
        match self {
            CategoryField::Name => "Name",
            CategoryField::Flow => "Flow",
            CategoryField::Icon => "Emoji Icon",
            CategoryField::NerdIcon => "Nerd Icon",
            CategoryField::Color => "Hex Color",
            CategoryField::Parent => "Parent Category",
            CategoryField::Archived => "Archived",
        }
    }
}

pub struct CategoryForm {
    pub editing: Option<walnut_core::model::Category>,
    pub field: CategoryField,
    pub name: InputState,
    pub flow: walnut_core::model::Flow,
    pub icon: InputState,
    pub nerd_icon: InputState,
    pub nerd_query: InputState,
    pub nerd_preset_idx: usize,
    pub nerd_suggestion_idx: usize,
    pub nerd_touched: bool,
    pub nerd_auto: bool,
    pub color: InputState,
    pub parent_idx: usize, // 0 is (None), 1.. are data.categories
    pub archived: bool,
    pub error: Option<String>,
}

/// Curated Nerd Font glyph index: `(display_label, space_separated_keywords, glyph)`.
pub const NERD_ICON_INDEX: &[(&str, &str, char)] = &[
    ("Tag", "tag label category general misc other", '\u{f02b}'),
    ("Groceries", "groceries grocery supermarket cart market shop", '\u{f07a}'),
    ("Food", "food meal restaurant eat lunch dinner", '\u{f2e7}'),
    ("Coffee", "coffee cafe espresso tea latte breakfast", '\u{f0f4}'),
    ("Dining", "dining restaurant takeout pizza burger", '\u{f0f5}'),
    ("Home", "home house mortgage apartment rent", '\u{f015}'),
    ("Rent", "rent building lease housing", '\u{f1ad}'),
    ("Utilities", "utilities electric electricity power bulb light", '\u{f0eb}'),
    ("Water", "water droplet utility plumbing", '\u{f043}'),
    ("Internet", "internet wifi broadband fiber network", '\u{f1eb}'),
    ("Phone", "phone mobile cell telecom", '\u{f10b}'),
    ("Transport", "transport car auto uber taxi ride drive", '\u{f1b9}'),
    ("Fuel", "fuel gas petrol diesel ev charge", '\u{f52f}'),
    ("Train/Transit", "train transit metro subway rail bus", '\u{f238}'),
    ("Travel", "travel flight plane airline trip vacation hotel", '\u{f072}'),
    ("Shopping", "shopping retail bag store mall amazon", '\u{f290}'),
    ("Clothing", "clothing clothes shirt fashion apparel shoes", '\u{f553}'),
    ("Bills", "bills invoice bolt electric fee", '\u{f0e7}'),
    ("Subscriptions", "subscriptions recurring membership saas", '\u{f01e}'),
    ("Health", "health medical doctor clinic pharmacy hospital", '\u{f21e}'),
    ("Fitness", "fitness gym workout sport running", '\u{f44b}'),
    ("Entertainment", "entertainment music concert spotify audio", '\u{f001}'),
    ("Movies", "movies cinema film netflix streaming", '\u{f008}'),
    ("Gaming", "gaming games steam console playstation xbox", '\u{f11b}'),
    ("Tech", "tech laptop computer software dev code", '\u{f109}'),
    ("Cloud", "cloud hosting server storage backup", '\u{f0c2}'),
    ("Education", "education school college tuition course", '\u{f02d}'),
    ("Books", "books reading kindle library stationery", '\u{f02e}'),
    ("Pets", "pets dog cat vet paw animal", '\u{f1b0}'),
    ("Salary", "salary paycheck payroll wages income", '\u{f0d6}'),
    ("Work/Freelance", "work freelance consulting business office", '\u{f0b1}'),
    ("Bonus", "bonus reward star prize", '\u{f005}'),
    ("Bank", "bank checking savings account", '\u{f19c}'),
    ("Wallet", "wallet cash pocket", '\u{f555}'),
    ("Credit Card", "credit card visa mastercard amex", '\u{f09d}'),
    ("Investment", "investment stocks etf portfolio trading", '\u{f201}'),
    ("Dividend", "dividend interest yield pie", '\u{f200}'),
    ("Crypto", "crypto bitcoin btc eth", '\u{f15a}'),
    ("Taxes", "taxes tax irs accounting", '\u{f1ec}'),
    ("Insurance", "insurance shield protection policy", '\u{f132}'),
    ("Gift", "gift present birthday", '\u{f06b}'),
    ("Charity", "charity donation heart non-profit", '\u{f004}'),
    ("Transfer", "transfer exchange swap", '\u{f0ec}'),
    ("Camera", "camera photo photography", '\u{f030}'),
    ("Tools", "tools repair maintenance hardware", '\u{f0ad}'),
    ("Receipt", "receipt invoice expense", '\u{f543}'),
    ("Childcare", "childcare kids baby family", '\u{f1ae}'),
    ("Beauty", "beauty salon haircut personal care", '\u{f0c4}'),
];

/// Search `NERD_ICON_INDEX` by label and keywords, returning up to `limit` matches.
pub fn search_nerd_icons(query: &str, limit: usize) -> Vec<(&'static str, char)> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return NERD_ICON_INDEX.iter().take(limit).map(|(l, _, ch)| (*l, *ch)).collect();
    }
    let mut scored: Vec<(u8, &'static str, char)> = NERD_ICON_INDEX
        .iter()
        .filter_map(|(label, keywords, ch)| {
            let l = label.to_lowercase();
            let score = if l == q {
                0
            } else if l.starts_with(&q) {
                1
            } else if keywords.split_whitespace().any(|kw| kw.starts_with(&q)) {
                2
            } else if l.contains(&q) || keywords.contains(&q) {
                3
            } else {
                return None;
            };
            Some((score, *label, *ch))
        })
        .collect();
    scored.sort_by_key(|(s, label, _)| (*s, *label));
    scored.into_iter().take(limit).map(|(_, l, ch)| (l, ch)).collect()
}

/// Suggest a Nerd Font icon from a category name (matches full name or any word >= 2 chars).
pub fn suggest_nerd_icon(name: &str) -> Option<(&'static str, char)> {
    let trimmed = name.trim();
    if trimmed.chars().count() < 2 {
        return None;
    }
    if let Some(hit) = search_nerd_icons(trimmed, 1).into_iter().next() {
        return Some(hit);
    }
    for word in trimmed.split(|c: char| !c.is_alphanumeric()) {
        if word.chars().count() >= 3
            && let Some(hit) = search_nerd_icons(word, 1).into_iter().next()
        {
            return Some(hit);
        }
    }
    None
}

impl CategoryForm {
    pub const NERD_PRESETS: &'static [(&'static str, char)] = &[
        ("Tag", '\u{f02b}'),
        ("Groceries", '\u{f07a}'),
        ("Food", '\u{f2e7}'),
        ("Coffee", '\u{f0f4}'),
        ("Dining", '\u{f0f5}'),
        ("Home", '\u{f015}'),
        ("Rent", '\u{f1ad}'),
        ("Utilities", '\u{f0eb}'),
        ("Internet", '\u{f1eb}'),
        ("Phone", '\u{f10b}'),
        ("Transport", '\u{f1b9}'),
        ("Fuel", '\u{f52f}'),
        ("Train/Transit", '\u{f238}'),
        ("Travel", '\u{f072}'),
        ("Shopping", '\u{f290}'),
        ("Clothing", '\u{f553}'),
        ("Bills", '\u{f0e7}'),
        ("Subscriptions", '\u{f01e}'),
        ("Health", '\u{f21e}'),
        ("Fitness", '\u{f44b}'),
        ("Entertainment", '\u{f001}'),
        ("Movies", '\u{f008}'),
        ("Gaming", '\u{f11b}'),
        ("Tech", '\u{f109}'),
        ("Education", '\u{f02d}'),
        ("Books", '\u{f02e}'),
        ("Pets", '\u{f1b0}'),
        ("Salary", '\u{f0d6}'),
        ("Work/Freelance", '\u{f0b1}'),
        ("Bonus", '\u{f005}'),
        ("Bank", '\u{f19c}'),
        ("Investment", '\u{f201}'),
        ("Dividend", '\u{f200}'),
        ("Taxes", '\u{f1ec}'),
        ("Insurance", '\u{f132}'),
        ("Gift", '\u{f06b}'),
        ("Charity", '\u{f004}'),
        ("Transfer", '\u{f0ec}'),
    ];

    pub const FLOWS: [walnut_core::model::Flow; 4] = [
        walnut_core::model::Flow::Expense,
        walnut_core::model::Flow::Income,
        walnut_core::model::Flow::Investment,
        walnut_core::model::Flow::Transfer,
    ];

    pub fn new_create() -> Self {
        CategoryForm {
            editing: None,
            field: CategoryField::Name,
            name: InputState::new(""),
            flow: walnut_core::model::Flow::Expense,
            icon: InputState::new("🏷️"),
            nerd_icon: InputState::new(&Self::NERD_PRESETS[0].1.to_string()),
            nerd_query: InputState::new(""),
            nerd_preset_idx: 0,
            nerd_suggestion_idx: 0,
            nerd_touched: false,
            nerd_auto: false,
            color: InputState::new("#64748b"),
            parent_idx: 0,
            archived: false,
            error: None,
        }
    }

    pub fn new_edit(category: walnut_core::model::Category, data: &Dataset) -> Self {
        let parent_idx = match category.parent {
            Some(p) => data.categories.iter().position(|c| c.id == p).map(|i| i + 1).unwrap_or(0),
            None => 0,
        };
        let nerd_preset_idx = Self::NERD_PRESETS
            .iter()
            .position(|(_, ch)| *ch == category.icon.nerd)
            .unwrap_or(0);
        CategoryForm {
            editing: Some(category.clone()),
            field: CategoryField::Name,
            name: InputState::new(&category.name),
            flow: category.flow,
            icon: InputState::new(&category.icon.emoji),
            nerd_icon: InputState::new(&category.icon.nerd.to_string()),
            nerd_query: InputState::new(""),
            nerd_preset_idx,
            nerd_suggestion_idx: 0,
            nerd_touched: true,
            nerd_auto: false,
            color: InputState::new(&category.color.to_hex()),
            parent_idx,
            archived: category.archived,
            error: None,
        }
    }

    pub fn fields(&self) -> Vec<CategoryField> {
        let mut f = vec![
            CategoryField::Name,
            CategoryField::Flow,
            CategoryField::Icon,
            CategoryField::NerdIcon,
            CategoryField::Color,
            CategoryField::Parent,
        ];
        if self.editing.is_some() {
            f.push(CategoryField::Archived);
        }
        f
    }

    /// Live matches for the Nerd Icon search query (or all presets when empty).
    pub fn nerd_matches(&self) -> Vec<(&'static str, char)> {
        let q = self.nerd_query.value().trim();
        if q.is_empty() {
            Self::NERD_PRESETS.to_vec()
        } else {
            search_nerd_icons(q, 8)
        }
    }

    /// Auto-suggest a matching Nerd Font glyph from `self.name` unless manually overridden.
    pub fn auto_suggest_nerd_from_name(&mut self) {
        if self.nerd_touched {
            return;
        }
        if let Some((_, ch)) = suggest_nerd_icon(self.name.value()) {
            self.nerd_icon = InputState::new(&ch.to_string());
            self.nerd_auto = true;
            if let Some(idx) = Self::NERD_PRESETS.iter().position(|(_, p)| *p == ch) {
                self.nerd_preset_idx = idx;
            }
        } else if self.nerd_auto {
            self.nerd_preset_idx = 0;
            self.nerd_icon = InputState::new(&Self::NERD_PRESETS[0].1.to_string());
            self.nerd_auto = false;
        }
    }

    /// Apply the current `nerd_query` filter and select the top matching glyph.
    pub fn apply_nerd_query(&mut self) {
        let matches = self.nerd_matches();
        self.nerd_suggestion_idx = 0;
        if let Some((_, ch)) = matches.first() {
            self.nerd_icon = InputState::new(&ch.to_string());
            self.nerd_touched = true;
            self.nerd_auto = false;
        }
    }

    pub fn cycle_nerd_preset(&mut self, delta: i32) {
        self.nerd_touched = true;
        self.nerd_auto = false;
        if !self.nerd_query.value().trim().is_empty() {
            let matches = self.nerd_matches();
            if !matches.is_empty() {
                let n = matches.len() as i32;
                self.nerd_suggestion_idx = (self.nerd_suggestion_idx as i32 + delta).rem_euclid(n) as usize;
                self.nerd_icon = InputState::new(&matches[self.nerd_suggestion_idx].1.to_string());
            }
            return;
        }
        let n = Self::NERD_PRESETS.len() as i32;
        self.nerd_preset_idx = (self.nerd_preset_idx as i32 + delta).rem_euclid(n) as usize;
        self.nerd_icon = InputState::new(&Self::NERD_PRESETS[self.nerd_preset_idx].1.to_string());
    }

    pub fn nerd_preset_label(&self) -> Option<&'static str> {
        let ch = self.nerd_icon.value().trim().chars().next()?;
        NERD_ICON_INDEX
            .iter()
            .find(|(_, _, preset)| *preset == ch)
            .map(|(label, _, _)| *label)
    }

    pub fn move_focus(&mut self, delta: i32) {
        let fields = self.fields();
        let at = fields.iter().position(|f| *f == self.field).unwrap_or(0) as i32;
        self.field = fields[(at + delta).rem_euclid(fields.len() as i32) as usize];
    }

    pub fn cycle_flow(&mut self, delta: i32) {
        let n = Self::FLOWS.len() as i32;
        let at = Self::FLOWS.iter().position(|f| *f == self.flow).unwrap_or(0) as i32;
        self.flow = Self::FLOWS[(at + delta).rem_euclid(n) as usize];
    }

    pub fn cycle_parent(&mut self, data: &Dataset, delta: i32) {
        let total = data.categories.len() + 1; // 0 is None
        self.parent_idx = (self.parent_idx as i32 + delta).rem_euclid(total as i32) as usize;
    }

    pub fn selected_parent(&self, data: &Dataset) -> Option<walnut_core::model::CategoryId> {
        if self.parent_idx == 0 {
            None
        } else {
            data.categories.get(self.parent_idx - 1).map(|c| c.id)
        }
    }
}

// -------------------------------------------------------------------------------------------------
// Budget Form
// -------------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BudgetField {
    Name,
    Limit,
    Currency,
    Period,
    Flow,
    Scope,
    Archived,
}

impl BudgetField {
    pub fn label(self) -> &'static str {
        match self {
            BudgetField::Name => "Name",
            BudgetField::Limit => "Limit",
            BudgetField::Currency => "Currency",
            BudgetField::Period => "Period",
            BudgetField::Flow => "Flow",
            BudgetField::Scope => "Scope",
            BudgetField::Archived => "Archived",
        }
    }
}

pub struct BudgetForm {
    pub editing: Option<walnut_core::model::Budget>,
    pub field: BudgetField,
    pub name: InputState,
    pub limit: InputState,
    pub currency_idx: usize,
    pub period_idx: usize,
    pub income: bool,
    pub scope: walnut_core::model::BudgetScope,
    pub scope_options: Vec<(CategoryId, String)>,
    /// 0 = All spending/income; 1..=scope_options.len() = single category
    pub scope_cursor: usize,
    pub scope_multi: bool,
    pub archived: bool,
    pub error: Option<String>,
}

impl BudgetForm {
    pub const PERIODS: [walnut_core::budget::Period; 4] = [
        walnut_core::budget::Period::Monthly,
        walnut_core::budget::Period::Weekly,
        walnut_core::budget::Period::Daily,
        walnut_core::budget::Period::Yearly,
    ];

    pub fn new_create(base_currency: walnut_core::Currency) -> Self {
        let currencies: Vec<walnut_core::Currency> = walnut_core::Currency::all().collect();
        let curr_idx = currencies.iter().position(|c| *c == base_currency).unwrap_or(0);
        BudgetForm {
            editing: None,
            field: BudgetField::Name,
            name: InputState::new(""),
            limit: InputState::new(""),
            currency_idx: curr_idx,
            period_idx: 0,
            income: false,
            scope: walnut_core::model::BudgetScope::AllSpending,
            scope_options: Vec::new(),
            scope_cursor: 0,
            scope_multi: false,
            archived: false,
            error: None,
        }
    }

    pub fn new_edit(b: walnut_core::model::Budget) -> Self {
        let currencies: Vec<walnut_core::Currency> = walnut_core::Currency::all().collect();
        let curr_idx = currencies.iter().position(|c| *c == b.limit.currency()).unwrap_or(0);
        let period_idx = Self::PERIODS.iter().position(|p| *p == b.period).unwrap_or(0);
        let places = b.limit.currency().minor_units() as usize;
        let limit = format!("{:.*}", places, b.limit.abs().to_decimal());
        BudgetForm {
            editing: Some(b.clone()),
            field: BudgetField::Name,
            name: InputState::new(&b.name),
            limit: InputState::new(&limit),
            currency_idx: curr_idx,
            period_idx,
            income: b.income,
            scope_multi: matches!(&b.scope, walnut_core::model::BudgetScope::Categories(ids) if ids.len() > 1),
            scope: b.scope,
            scope_options: Vec::new(),
            scope_cursor: 0,
            archived: b.archived,
            error: None,
        }
    }

    /// Populate selectable categories for `BudgetField::Scope` and align the cursor with `self.scope`.
    pub fn with_categories(mut self, categories: &[walnut_core::model::Category]) -> Self {
        self.scope_options = categories
            .iter()
            .filter(|c| !c.archived)
            .map(|c| {
                let label = match c.parent.and_then(|pid| categories.iter().find(|p| p.id == pid)) {
                    Some(parent) => format!("{} › {}", parent.name, c.name),
                    None => c.name.clone(),
                };
                (c.id, label)
            })
            .collect();
        if let walnut_core::model::BudgetScope::Categories(ids) = &self.scope
            && ids.len() == 1
            && let Some(pos) = self.scope_options.iter().position(|(id, _)| *id == ids[0])
        {
            self.scope_cursor = pos + 1;
        }
        self
    }

    pub fn fields(&self) -> Vec<BudgetField> {
        if self.editing.is_some() {
            vec![BudgetField::Name, BudgetField::Limit, BudgetField::Period, BudgetField::Flow, BudgetField::Scope, BudgetField::Archived]
        } else {
            vec![BudgetField::Name, BudgetField::Limit, BudgetField::Currency, BudgetField::Period, BudgetField::Flow, BudgetField::Scope]
        }
    }

    pub fn move_focus(&mut self, delta: i32) {
        let fields = self.fields();
        let at = fields.iter().position(|f| *f == self.field).unwrap_or(0) as i32;
        self.field = fields[(at + delta).rem_euclid(fields.len() as i32) as usize];
    }

    pub fn selected_period(&self) -> walnut_core::budget::Period {
        Self::PERIODS[self.period_idx]
    }

    pub fn selected_currency(&self) -> walnut_core::Currency {
        walnut_core::Currency::all().nth(self.currency_idx).unwrap_or(walnut_core::Currency::USD)
    }

    pub fn cycle_period(&mut self, delta: i32) {
        let n = Self::PERIODS.len() as i32;
        self.period_idx = (self.period_idx as i32 + delta).rem_euclid(n) as usize;
    }

    pub fn cycle_currency(&mut self, delta: i32) {
        let n = walnut_core::Currency::all().count() as i32;
        self.currency_idx = (self.currency_idx as i32 + delta).rem_euclid(n) as usize;
    }

    pub fn cycle_scope(&mut self, delta: i32) {
        let total = (1 + self.scope_options.len()) as i32;
        self.scope_cursor = (self.scope_cursor as i32 + delta).rem_euclid(total) as usize;
        if self.scope_multi {
            return;
        }
        self.scope = if self.scope_cursor == 0 {
            walnut_core::model::BudgetScope::AllSpending
        } else {
            walnut_core::model::BudgetScope::Categories(vec![self.scope_options[self.scope_cursor - 1].0])
        };
    }

    pub fn toggle_scope(&mut self) {
        if self.scope_cursor == 0 {
            self.scope = walnut_core::model::BudgetScope::AllSpending;
            self.scope_multi = false;
            return;
        }
        let Some(&(cat_id, _)) = self.scope_options.get(self.scope_cursor - 1) else {
            return;
        };
        if !self.scope_multi {
            self.scope_multi = true;
            self.scope = walnut_core::model::BudgetScope::Categories(vec![cat_id]);
            return;
        }
        match &mut self.scope {
            walnut_core::model::BudgetScope::Categories(ids) => {
                if let Some(pos) = ids.iter().position(|id| *id == cat_id) {
                    ids.remove(pos);
                    if ids.is_empty() {
                        self.scope = walnut_core::model::BudgetScope::AllSpending;
                        self.scope_multi = false;
                    }
                } else {
                    ids.push(cat_id);
                }
            }
            _ => {
                self.scope = walnut_core::model::BudgetScope::Categories(vec![cat_id]);
            }
        }
    }
}

// -------------------------------------------------------------------------------------------------
// Goal Form
// -------------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GoalField {
    Name,
    Target,
    Currency,
    Kind,
    Flow,
    Deadline,
    Archived,
}

impl GoalField {
    pub fn label(self) -> &'static str {
        match self {
            GoalField::Name => "Name",
            GoalField::Target => "Target",
            GoalField::Currency => "Currency",
            GoalField::Kind => "Kind",
            GoalField::Flow => "Flow",
            GoalField::Deadline => "Deadline",
            GoalField::Archived => "Archived",
        }
    }
}

pub struct GoalForm {
    pub editing: Option<walnut_core::model::Goal>,
    pub field: GoalField,
    pub name: InputState,
    pub target: InputState,
    pub currency_idx: usize,
    pub kind_idx: usize,
    pub income: bool,
    pub deadline: InputState,
    pub archived: bool,
    pub error: Option<String>,
}

impl GoalForm {
    pub const KINDS: [walnut_core::model::GoalKind; 3] = [
        walnut_core::model::GoalKind::Saving,
        walnut_core::model::GoalKind::Spending,
        walnut_core::model::GoalKind::Loan,
    ];

    pub fn new_create(base_currency: walnut_core::Currency) -> Self {
        let currencies: Vec<walnut_core::Currency> = walnut_core::Currency::all().collect();
        let curr_idx = currencies.iter().position(|c| *c == base_currency).unwrap_or(0);
        GoalForm {
            editing: None,
            field: GoalField::Name,
            name: InputState::new(""),
            target: InputState::new(""),
            currency_idx: curr_idx,
            kind_idx: 0,
            income: true,
            deadline: InputState::new(""),
            archived: false,
            error: None,
        }
    }

    pub fn new_edit(g: walnut_core::model::Goal) -> Self {
        let currencies: Vec<walnut_core::Currency> = walnut_core::Currency::all().collect();
        let curr_idx = currencies.iter().position(|c| *c == g.target.currency()).unwrap_or(0);
        let kind_idx = Self::KINDS.iter().position(|k| *k == g.kind).unwrap_or(0);
        let dl = g.deadline.map(|d| d.to_string()).unwrap_or_default();
        let places = g.target.currency().minor_units() as usize;
        let target = format!("{:.*}", places, g.target.abs().to_decimal());
        GoalForm {
            editing: Some(g.clone()),
            field: GoalField::Name,
            name: InputState::new(&g.name),
            target: InputState::new(&target),
            currency_idx: curr_idx,
            kind_idx,
            income: g.income,
            deadline: InputState::new(&dl),
            archived: g.archived,
            error: None,
        }
    }

    pub fn fields(&self) -> Vec<GoalField> {
        if self.editing.is_some() {
            vec![GoalField::Name, GoalField::Target, GoalField::Kind, GoalField::Flow, GoalField::Deadline, GoalField::Archived]
        } else {
            vec![GoalField::Name, GoalField::Target, GoalField::Currency, GoalField::Kind, GoalField::Flow, GoalField::Deadline]
        }
    }

    pub fn move_focus(&mut self, delta: i32) {
        let fields = self.fields();
        let at = fields.iter().position(|f| *f == self.field).unwrap_or(0) as i32;
        self.field = fields[(at + delta).rem_euclid(fields.len() as i32) as usize];
    }

    pub fn selected_kind(&self) -> walnut_core::model::GoalKind {
        Self::KINDS[self.kind_idx]
    }

    pub fn selected_currency(&self) -> walnut_core::Currency {
        walnut_core::Currency::all().nth(self.currency_idx).unwrap_or(walnut_core::Currency::USD)
    }

    pub fn cycle_kind(&mut self, delta: i32) {
        let n = Self::KINDS.len() as i32;
        self.kind_idx = (self.kind_idx as i32 + delta).rem_euclid(n) as usize;
    }

    pub fn cycle_currency(&mut self, delta: i32) {
        let n = walnut_core::Currency::all().count() as i32;
        self.currency_idx = (self.currency_idx as i32 + delta).rem_euclid(n) as usize;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;
    use walnut_core::repo::MemoryRepo;
    use walnut_core::sample::populate;

    fn sample_dataset() -> Dataset {
        let today = NaiveDate::from_ymd_opt(2026, 11, 15).unwrap();
        let mut repo = MemoryRepo::new();
        populate(&mut repo, today, 7).unwrap();
        Dataset::load(&repo, today).unwrap()
    }

    #[test]
    fn form_new_transfer_initialization() {
        let data = sample_dataset();
        let form = Form::new_transfer(&data);
        assert_eq!(form.kind, FormKind::Transfer);
        assert!(form.is_transfer(&data));
        assert!(form.category.is_some());
        let cat = data.category(form.category).unwrap();
        assert_eq!(cat.flow, walnut_core::model::Flow::Transfer);
        assert!(form.title.value().starts_with("Transfer to "));
        assert_ne!(form.account, form.transfer_account);
        assert!(form.fields(&data).contains(&Field::TransferTo));
    }

    #[test]
    fn form_cycle_kind_cycles_correctly() {
        let data = sample_dataset();
        let mut form = Form::new(&data);
        assert_eq!(form.kind, FormKind::Expense);

        form.cycle_kind(&data, 1);
        assert_eq!(form.kind, FormKind::Income);
        assert!(!form.expense);

        form.cycle_kind(&data, 1);
        assert_eq!(form.kind, FormKind::Transfer);
        assert!(form.expense);
        assert!(form.is_transfer(&data));
        assert!(form.category.is_some());
        assert!(form.title.value().starts_with("Transfer to "));

        form.cycle_kind(&data, 1);
        assert_eq!(form.kind, FormKind::Expense);
        assert!(!form.is_transfer(&data));
        assert_eq!(form.category, None);
        assert_eq!(form.title.value(), "");
    }

    #[test]
    fn transfer_fields_only_contain_accounts_amount_date_title_note() {
        let data = sample_dataset();
        let form = Form::new_transfer(&data);
        let fields = form.fields(&data);
        assert_eq!(
            fields,
            vec![
                Field::Kind,
                Field::Account,
                Field::TransferTo,
                Field::Amount,
                Field::TransferFee,
                Field::TransferFeeCategory,
                Field::Date,
                Field::Title,
                Field::Note
            ]
        );
        assert!(!fields.contains(&Field::Category));
        assert!(!fields.contains(&Field::Recurrence));
        assert!(!fields.contains(&Field::Rate));
    }

    #[test]
    fn standard_fields_include_category_and_recurrence() {
        let data = sample_dataset();
        let mut form = Form::new(&data);
        let fields = form.fields(&data);
        assert!(fields.contains(&Field::Category));
        assert!(fields.contains(&Field::Subcategory));
        assert!(fields.contains(&Field::Recurrence));
        assert!(!fields.contains(&Field::TransferTo));

        assert_eq!(form.recurrence, RecurrenceFreq::None);
        form.cycle_recurrence(1);
        assert_eq!(form.recurrence, RecurrenceFreq::Monthly);
        form.cycle_recurrence(1);
        assert_eq!(form.recurrence, RecurrenceFreq::BiWeekly);
        form.cycle_recurrence(-2);
        assert_eq!(form.recurrence, RecurrenceFreq::None);
    }

    #[test]
    fn category_and_subcategory_selection_syncs_kind() {
        let data = sample_dataset();
        let mut form = Form::new(&data);
        // Find a subcategory and an income category in the sample dataset
        let sub = data.categories.iter().find(|c| c.parent.is_some()).expect("sample subcategory");
        let parent = data.category(sub.parent).expect("parent category");
        let income_cat = data.categories.iter().find(|c| c.flow == walnut_core::model::Flow::Income && c.parent.is_none()).expect("income category");

        // Cycle to income category -> FormKind::Income
        for _ in 0..data.categories.len() + 2 {
            form.cycle_category(&data, 1);
            if form.category == Some(income_cat.id) {
                break;
            }
        }
        assert_eq!(form.kind, FormKind::Income);
        assert!(!form.expense);

        // Cycle to parent of subcategory -> FormKind matches parent
        for _ in 0..data.categories.len() + 2 {
            form.cycle_category(&data, 1);
            if form.category == Some(parent.id) {
                break;
            }
        }
        assert_eq!(form.selected_parent_category(&data).map(|c| c.id), Some(parent.id));
        assert_eq!(form.selected_subcategory(&data), None);

        // Cycle subcategory -> selects child and preserves parent
        form.cycle_subcategory(&data, 1);
        assert_eq!(form.selected_parent_category(&data).map(|c| c.id), Some(parent.id));
        assert!(form.selected_subcategory(&data).is_some());

        // Cycle subcategory backward -> returns to parent-only (no subcategory)
        form.cycle_subcategory(&data, -1);
        assert_eq!(form.category, Some(parent.id));
        assert_eq!(form.selected_subcategory(&data), None);

        // Selecting a category without subcategories makes cycle_subcategory a no-op
        for _ in 0..data.categories.len() + 2 {
            form.cycle_category(&data, 1);
            if form.category.is_some() && form.available_subcategories(&data).is_empty() {
                break;
            }
        }
        let leaf_id = form.category;
        form.cycle_subcategory(&data, 1);
        assert_eq!(form.category, leaf_id);
        assert_eq!(form.selected_subcategory(&data), None);
    }

    #[test]
    fn from_tx_preserves_subcategory_and_kind_on_edit() {
        let data = sample_dataset();
        let sub = data.categories.iter().find(|c| c.parent.is_some()).expect("sample subcategory");
        let parent = data.category(sub.parent).expect("parent category");
        let tx = data
            .transactions
            .iter()
            .find(|t| t.category == Some(sub.id))
            .cloned()
            .unwrap_or_else(|| {
                let mut base = data.transactions.first().expect("sample tx").clone();
                base.category = Some(sub.id);
                base
            });

        let form = Form::from_tx(&tx, &data);
        assert_eq!(form.selected_parent_category(&data).map(|c| c.id), Some(parent.id));
        assert_eq!(form.selected_subcategory(&data).map(|c| c.id), Some(sub.id));
        assert_eq!(
            form.kind,
            match sub.flow {
                walnut_core::model::Flow::Income => FormKind::Income,
                walnut_core::model::Flow::Transfer => FormKind::Transfer,
                _ => FormKind::Expense,
            }
        );
    }

    #[test]
    fn recurrence_freq_converts_round_trip() {
        let date = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
        let monthly = RecurrenceFreq::Monthly.to_recurrence(date).unwrap();
        assert_eq!(monthly.every, 1);
        assert_eq!(monthly.unit, walnut_core::recurrence::Unit::Month);
        assert_eq!(RecurrenceFreq::from_recurrence(Some(&monthly)), RecurrenceFreq::Monthly);

        let biweekly = RecurrenceFreq::BiWeekly.to_recurrence(date).unwrap();
        assert_eq!(biweekly.every, 2);
        assert_eq!(biweekly.unit, walnut_core::recurrence::Unit::Week);
        assert_eq!(RecurrenceFreq::from_recurrence(Some(&biweekly)), RecurrenceFreq::BiWeekly);

        assert_eq!(RecurrenceFreq::from_recurrence(None), RecurrenceFreq::None);
    }

    #[test]
    fn parse_quick_add_extracts_amount_title_account_and_category() {
        let draft = parse_quick_add("250 coffee @Cash #Food");
        assert_eq!(draft.amount.as_deref(), Some("250"));
        assert!(!draft.positive);
        assert_eq!(draft.title, "coffee");
        assert_eq!(draft.account.as_deref(), Some("Cash"));
        assert_eq!(draft.category.as_deref(), Some("Food"));

        let income = parse_quick_add("+1200.50 monthly salary @Bank #Income");
        assert_eq!(income.amount.as_deref(), Some("1200.50"));
        assert!(income.positive);
        assert_eq!(income.title, "monthly salary");
        assert_eq!(income.account.as_deref(), Some("Bank"));
        assert_eq!(income.category.as_deref(), Some("Income"));
    }

    #[test]
    fn smart_default_account_follows_category_history_unless_touched() {
        let mut data = sample_dataset();
        let open = open_accounts(&data);
        assert!(open.len() >= 2);
        let acc0 = open[0].id;
        let acc1 = open[1].id;
        let cat = data.categories.iter().find(|c| c.flow == walnut_core::model::Flow::Expense && c.parent.is_none()).unwrap().id;

        // Prepend a most-recent transaction on `acc1` for `cat`
        let mut latest = data.transactions.first().unwrap().clone();
        latest.account = acc1;
        latest.category = Some(cat);
        data.transactions.insert(0, latest);

        assert_eq!(smart_default_account_idx(&data, Some(cat)), Some(1));

        let mut form = Form::new(&data);
        assert_eq!(form.account, 1);
        // Manually cycling account locks it against subsequent category switches
        form.cycle_account(&data, -1);
        assert_eq!(form.account, 0);
        assert!(form.account_touched);
        form.category = Some(cat);
        form.apply_smart_account(&data);
        assert_eq!(form.account, 0);
        let _ = acc0;
    }

    #[test]
    fn nerd_icon_search_and_auto_suggest_match_keywords() {
        let coffee = search_nerd_icons("espresso", 5);
        assert_eq!(coffee.first().copied(), Some(("Coffee", '\u{f0f4}')));

        let suggested = suggest_nerd_icon("Morning Coffee");
        assert_eq!(suggested, Some(("Coffee", '\u{f0f4}')));

        let mut form = CategoryForm::new_create();
        form.name = InputState::new("Coffee");
        form.auto_suggest_nerd_from_name();
        assert!(form.nerd_auto);
        assert_eq!(form.nerd_icon.value(), "\u{f0f4}");

        // Manual query overrides and locks against name auto-suggest
        form.nerd_query = InputState::new("bitcoin");
        form.apply_nerd_query();
        assert!(form.nerd_touched);
        assert!(!form.nerd_auto);
        assert_eq!(form.nerd_icon.value(), "\u{f15a}");
    }
}
