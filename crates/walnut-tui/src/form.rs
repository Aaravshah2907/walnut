//! The "add / edit transaction" form: its fields, focus handling and conversion to the
//! `TransactionInput` that core validates.

use walnut_core::model::{Account, CategoryId, Transaction};
use walnut_core::validate::{TransactionInput, ValidationErrors};

use crate::data::Dataset;
use crate::widgets::input::InputState;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Kind,
    Account,
    Amount,
    Date,
    Title,
    Category,
    Note,
    Rate,
}

impl Field {
    pub fn label(self) -> &'static str {
        match self {
            Field::Kind => "Type",
            Field::Account => "Account",
            Field::Amount => "Amount",
            Field::Date => "Date",
            Field::Title => "Title",
            Field::Category => "Category",
            Field::Note => "Note",
            Field::Rate => "Rate to base",
        }
    }

    /// The name core's validator uses for this field in its errors.
    pub fn key(self) -> &'static str {
        match self {
            Field::Kind => "kind",
            Field::Account => "account",
            Field::Amount => "amount",
            Field::Date => "date",
            Field::Title => "title",
            Field::Category => "category",
            Field::Note => "note",
            Field::Rate => "rate",
        }
    }
}

// ANCHOR: form
#[derive(Debug, Clone)]
pub struct Form {
    pub editing: Option<Transaction>,
    pub field: Field,
    pub expense: bool,
    pub account: usize,
    pub category: Option<CategoryId>,
    /// true while the category was filled in by the title rules (shown as "auto")
    pub category_auto: bool,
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

impl Form {
    pub fn new(data: &Dataset) -> Form {
        Form {
            editing: None,
            field: Field::Amount,
            expense: true,
            account: 0,
            category: None,
            category_auto: false,
            amount: InputState::default(),
            date: InputState::new(&data.today.format("%Y-%m-%d").to_string()),
            title: InputState::default(),
            note: InputState::default(),
            rate: InputState::default(),
            errors: ValidationErrors::default(),
        }
    }

    pub fn from_tx(tx: &Transaction, data: &Dataset) -> Form {
        let accounts = open_accounts(data);
        let places = tx.amount.currency().minor_units() as usize;
        let amount = format!("{:.*}", places, tx.amount.abs().to_decimal());
        Form {
            editing: Some(tx.clone()),
            field: Field::Title,
            expense: tx.amount.is_negative(),
            account: accounts.iter().position(|a| a.id == tx.account).unwrap_or(0),
            category: tx.category,
            category_auto: false,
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

    /// The rate field only appears when the account's currency differs from the base currency.
    pub fn needs_rate(&self, data: &Dataset) -> bool {
        self.selected_account(data).is_some_and(|a| a.currency != data.settings.base_currency)
    }

    pub fn fields(&self, data: &Dataset) -> Vec<Field> {
        let mut f = vec![Field::Kind, Field::Account, Field::Amount, Field::Date, Field::Title, Field::Category, Field::Note];
        if self.needs_rate(data) {
            f.push(Field::Rate);
        }
        f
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
            Field::Date => Some(&mut self.date),
            Field::Title => Some(&mut self.title),
            Field::Note => Some(&mut self.note),
            Field::Rate => Some(&mut self.rate),
            _ => None,
        }
    }

    /// Characters a field accepts: amounts and dates are filtered while typing.
    pub fn accepts(&self, c: char) -> bool {
        match self.field {
            Field::Amount => c.is_ascii_digit() || matches!(c, '.' | ',' | '-' | '+'),
            Field::Date => c.is_ascii_digit() || c == '-',
            Field::Rate => c.is_ascii_digit() || c == '.',
            _ => !c.is_control(),
        }
    }

    /// Step through the categories (None, then each in tree order) with ←/→.
    pub fn cycle_category(&mut self, data: &Dataset, delta: i32) {
        let ids: Vec<Option<CategoryId>> =
            std::iter::once(None).chain(data.category_tree().into_iter().map(|(c, _)| Some(c.id))).collect();
        let at = ids.iter().position(|c| *c == self.category).unwrap_or(0) as i32;
        self.category = ids[(at + delta).rem_euclid(ids.len() as i32) as usize];
        self.category_auto = false;
    }

    pub fn cycle_account(&mut self, data: &Dataset, delta: i32) {
        let n = open_accounts(data).len() as i32;
        if n > 0 {
            self.account = (self.account as i32 + delta).rem_euclid(n) as usize;
        }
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
    pub const KINDS: [walnut_core::model::AccountKind; 5] = [
        walnut_core::model::AccountKind::Checking,
        walnut_core::model::AccountKind::Savings,
        walnut_core::model::AccountKind::Cash,
        walnut_core::model::AccountKind::CreditCard,
        walnut_core::model::AccountKind::Investment,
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
    Color,
    Parent,
}

impl CategoryField {
    pub fn label(self) -> &'static str {
        match self {
            CategoryField::Name => "Name",
            CategoryField::Flow => "Flow",
            CategoryField::Icon => "Emoji Icon",
            CategoryField::Color => "Hex Color",
            CategoryField::Parent => "Parent Category",
        }
    }
}

pub struct CategoryForm {
    pub editing: Option<walnut_core::model::Category>,
    pub field: CategoryField,
    pub name: InputState,
    pub flow: walnut_core::model::Flow,
    pub icon: InputState,
    pub color: InputState,
    pub parent_idx: usize, // 0 is (None), 1.. are data.categories
    pub error: Option<String>,
}

impl CategoryForm {
    pub fn new_create() -> Self {
        CategoryForm {
            editing: None,
            field: CategoryField::Name,
            name: InputState::new(""),
            flow: walnut_core::model::Flow::Expense,
            icon: InputState::new("🏷️"),
            color: InputState::new("#64748b"),
            parent_idx: 0,
            error: None,
        }
    }

    pub fn new_edit(category: walnut_core::model::Category, data: &Dataset) -> Self {
        let parent_idx = match category.parent {
            Some(p) => data.categories.iter().position(|c| c.id == p).map(|i| i + 1).unwrap_or(0),
            None => 0,
        };
        CategoryForm {
            editing: Some(category.clone()),
            field: CategoryField::Name,
            name: InputState::new(&category.name),
            flow: category.flow,
            icon: InputState::new(&category.icon.emoji),
            color: InputState::new(&category.color.to_hex()),
            parent_idx,
            error: None,
        }
    }

    pub fn fields(&self) -> Vec<CategoryField> {
        vec![CategoryField::Name, CategoryField::Flow, CategoryField::Icon, CategoryField::Color, CategoryField::Parent]
    }

    pub fn move_focus(&mut self, delta: i32) {
        let fields = self.fields();
        let at = fields.iter().position(|f| *f == self.field).unwrap_or(0) as i32;
        self.field = fields[(at + delta).rem_euclid(fields.len() as i32) as usize];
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
