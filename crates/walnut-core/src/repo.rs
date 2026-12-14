//! The storage boundary. Front-ends talk to a `Repository`; SQLite, Diesel, an HTTP client
//! or this in-memory version all implement it. `testing::run_all` checks any implementation.

use chrono::NaiveDate;

use crate::model::*;
use crate::rates::RateTable;

#[derive(Debug, thiserror::Error)]
pub enum RepoError {
    #[error("{0} not found")]
    NotFound(&'static str),
    #[error("invalid data: {0}")]
    Invalid(String),
    #[error("storage error: {0}")]
    Storage(String),
}

pub type RepoResult<T> = Result<T, RepoError>;

// ANCHOR: filter
/// Which transactions to load. Every field narrows the result; `None` means "any".
#[derive(Debug, Clone, Default)]
pub struct TxFilter {
    pub from: Option<NaiveDate>,
    pub to: Option<NaiveDate>,
    pub account: Option<AccountId>,
    pub category: Option<CategoryId>,
    /// Case-insensitive match against title, note and tags.
    pub text: Option<String>,
    pub kind: Option<TxKind>,
    pub status: Option<TxStatus>,
}

impl TxFilter {
    pub fn matches(&self, tx: &Transaction) -> bool {
        self.from.is_none_or(|d| tx.date >= d)
            && self.to.is_none_or(|d| tx.date <= d)
            && self.account.is_none_or(|a| tx.account == a)
            && self.category.is_none_or(|c| tx.category == Some(c))
            && self.kind.is_none_or(|k| tx.kind == k)
            && self.status.is_none_or(|s| tx.status == s)
            && self.text.as_deref().is_none_or(|needle| {
                let n = needle.to_lowercase();
                tx.title.to_lowercase().contains(&n)
                    || tx.note.to_lowercase().contains(&n)
                    || tx.tags.iter().any(|t| t.to_lowercase().contains(&n))
            })
    }
}
// ANCHOR_END: filter

// ANCHOR: trait
pub trait Repository {
    fn as_any(&self) -> Option<&dyn std::any::Any> {
        None
    }

    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        None
    }

    fn accounts(&self) -> RepoResult<Vec<Account>>;
    fn add_account(&mut self, new: NewAccount) -> RepoResult<Account>;
    fn update_account(&mut self, account: &Account) -> RepoResult<()>;
    fn delete_account(&mut self, id: AccountId) -> RepoResult<()>;

    fn categories(&self) -> RepoResult<Vec<Category>>;
    fn add_category(&mut self, new: NewCategory) -> RepoResult<Category>;
    fn update_category(&mut self, category: &Category) -> RepoResult<()>;
    fn delete_category(&mut self, id: CategoryId) -> RepoResult<()>;

    /// Newest first (by date, then id).
    fn transactions(&self, filter: &TxFilter) -> RepoResult<Vec<Transaction>>;
    fn transaction(&self, id: TransactionId) -> RepoResult<Transaction>;
    fn add_transaction(&mut self, new: NewTransaction) -> RepoResult<Transaction>;
    /// Insert related transaction rows atomically; an error must leave the repository unchanged.
    fn add_transactions_atomic(&mut self, batch: Vec<NewTransaction>) -> RepoResult<Vec<Transaction>>;
    fn update_transaction(&mut self, tx: &Transaction) -> RepoResult<()>;
    fn delete_transaction(&mut self, id: TransactionId) -> RepoResult<()>;

    fn budgets(&self) -> RepoResult<Vec<Budget>>;
    fn add_budget(&mut self, new: NewBudget) -> RepoResult<Budget>;
    fn update_budget(&mut self, budget: &Budget) -> RepoResult<()>;
    fn delete_budget(&mut self, id: BudgetId) -> RepoResult<()>;

    fn goals(&self) -> RepoResult<Vec<Goal>>;
    fn add_goal(&mut self, new: NewGoal) -> RepoResult<Goal>;
    fn update_goal(&mut self, goal: &Goal) -> RepoResult<()>;
    fn delete_goal(&mut self, id: GoalId) -> RepoResult<()>;

    fn settings(&self) -> RepoResult<Settings>;
    fn save_settings(&mut self, settings: &Settings) -> RepoResult<()>;

    fn rates(&self) -> RepoResult<Option<RateTable>>;
    fn save_rates(&mut self, table: &RateTable) -> RepoResult<()>;

    /// Optional full-text search: by default falls back to matching text against title/note/tags.
    fn search(&self, query: &str, limit: usize) -> RepoResult<Vec<TransactionId>> {
        let fts: Vec<String> = query.split_whitespace().map(|s| s.to_lowercase()).collect();
        if fts.is_empty() {
            return Ok(Vec::new());
        }
        let all = self.transactions(&TxFilter::default())?;
        let matches = all.into_iter().filter(|t| {
            let title = t.title.to_lowercase();
            let note = t.note.to_lowercase();
            let tags = t.tags.join(" ").to_lowercase();
            fts.iter().all(|w| title.contains(w) || note.contains(w) || tags.contains(w))
        }).take(limit).map(|t| t.id).collect();
        Ok(matches)
    }
}
// ANCHOR_END: trait

// ANCHOR: memory
/// Everything in `Vec`s. Used by tests, the demo data and the TUI's `--demo` mode.
#[derive(Debug, Default, Clone)]
pub struct MemoryRepo {
    accounts: Vec<Account>,
    categories: Vec<Category>,
    transactions: Vec<Transaction>,
    budgets: Vec<Budget>,
    goals: Vec<Goal>,
    settings: Settings,
    rates: Option<RateTable>,
    /// one id counter per table, like `INTEGER PRIMARY KEY` in SQL
    next_ids: [i64; 5],
}

impl MemoryRepo {
    pub fn new() -> MemoryRepo {
        MemoryRepo::default()
    }

    /// The next id for table number `table` (0 accounts, 1 categories, 2 transactions, ...).
    fn take_id(&mut self, table: usize) -> i64 {
        self.next_ids[table] += 1;
        self.next_ids[table]
    }
}

fn replace_by<T, I: PartialEq>(items: &mut [T], item: &T, id_of: impl Fn(&T) -> I, what: &'static str) -> RepoResult<()>
where
    T: Clone,
{
    let target = id_of(item);
    let slot = items.iter_mut().find(|x| id_of(x) == target).ok_or(RepoError::NotFound(what))?;
    *slot = item.clone();
    Ok(())
}

impl Repository for MemoryRepo {
    fn accounts(&self) -> RepoResult<Vec<Account>> {
        Ok(self.accounts.clone())
    }
    fn add_account(&mut self, new: NewAccount) -> RepoResult<Account> {
        let account = new.with_id(AccountId(self.take_id(0)));
        self.accounts.push(account.clone());
        Ok(account)
    }
    fn update_account(&mut self, account: &Account) -> RepoResult<()> {
        replace_by(&mut self.accounts, account, |a| a.id, "account")
    }
    fn delete_account(&mut self, id: AccountId) -> RepoResult<()> {
        self.transactions.retain(|t| t.account != id);
        let before = self.accounts.len();
        self.accounts.retain(|a| a.id != id);
        if self.accounts.len() == before { Err(RepoError::NotFound("account")) } else { Ok(()) }
    }

    fn categories(&self) -> RepoResult<Vec<Category>> {
        Ok(self.categories.clone())
    }
    fn add_category(&mut self, new: NewCategory) -> RepoResult<Category> {
        let category = new.with_id(CategoryId(self.take_id(1)));
        self.categories.push(category.clone());
        Ok(category)
    }
    fn update_category(&mut self, category: &Category) -> RepoResult<()> {
        replace_by(&mut self.categories, category, |c| c.id, "category")
    }
    fn delete_category(&mut self, id: CategoryId) -> RepoResult<()> {
        for c in &mut self.categories {
            if c.parent == Some(id) {
                c.parent = None;
            }
        }
        for t in &mut self.transactions {
            if t.category == Some(id) {
                t.category = None;
            }
        }
        let before = self.categories.len();
        self.categories.retain(|c| c.id != id);
        if self.categories.len() == before { Err(RepoError::NotFound("category")) } else { Ok(()) }
    }

    fn transactions(&self, filter: &TxFilter) -> RepoResult<Vec<Transaction>> {
        let mut out: Vec<Transaction> = self.transactions.iter().filter(|t| filter.matches(t)).cloned().collect();
        out.sort_by(|a, b| b.date.cmp(&a.date).then(b.id.cmp(&a.id)));
        Ok(out)
    }
    fn transaction(&self, id: TransactionId) -> RepoResult<Transaction> {
        self.transactions.iter().find(|t| t.id == id).cloned().ok_or(RepoError::NotFound("transaction"))
    }
    fn add_transaction(&mut self, new: NewTransaction) -> RepoResult<Transaction> {
        if !self.accounts.iter().any(|a| a.id == new.account) {
            return Err(RepoError::Invalid(format!("unknown account {}", new.account)));
        }
        let tx = new.with_id(TransactionId(self.take_id(2)));
        self.transactions.push(tx.clone());
        Ok(tx)
    }
    fn add_transactions_atomic(&mut self, batch: Vec<NewTransaction>) -> RepoResult<Vec<Transaction>> {
        let before = self.clone();
        let mut inserted = Vec::with_capacity(batch.len());
        for tx in batch {
            match self.add_transaction(tx) {
                Ok(tx) => inserted.push(tx),
                Err(err) => { *self = before; return Err(err); }
            }
        }
        Ok(inserted)
    }
    fn update_transaction(&mut self, tx: &Transaction) -> RepoResult<()> {
        replace_by(&mut self.transactions, tx, |t| t.id, "transaction")
    }
    fn delete_transaction(&mut self, id: TransactionId) -> RepoResult<()> {
        let before = self.transactions.len();
        self.transactions.retain(|t| t.id != id);
        if self.transactions.len() == before { Err(RepoError::NotFound("transaction")) } else { Ok(()) }
    }

    fn budgets(&self) -> RepoResult<Vec<Budget>> {
        Ok(self.budgets.clone())
    }
    fn add_budget(&mut self, new: NewBudget) -> RepoResult<Budget> {
        let budget = new.with_id(BudgetId(self.take_id(3)));
        self.budgets.push(budget.clone());
        Ok(budget)
    }
    fn update_budget(&mut self, budget: &Budget) -> RepoResult<()> {
        replace_by(&mut self.budgets, budget, |b| b.id, "budget")
    }
    fn delete_budget(&mut self, id: BudgetId) -> RepoResult<()> {
        let before = self.budgets.len();
        self.budgets.retain(|b| b.id != id);
        if self.budgets.len() == before { Err(RepoError::NotFound("budget")) } else { Ok(()) }
    }

    fn goals(&self) -> RepoResult<Vec<Goal>> {
        Ok(self.goals.clone())
    }
    fn add_goal(&mut self, new: NewGoal) -> RepoResult<Goal> {
        let goal = new.with_id(GoalId(self.take_id(4)));
        self.goals.push(goal.clone());
        Ok(goal)
    }
    fn update_goal(&mut self, goal: &Goal) -> RepoResult<()> {
        replace_by(&mut self.goals, goal, |g| g.id, "goal")
    }
    fn delete_goal(&mut self, id: GoalId) -> RepoResult<()> {
        let before = self.goals.len();
        self.goals.retain(|g| g.id != id);
        if self.goals.len() == before { Err(RepoError::NotFound("goal")) } else { Ok(()) }
    }

    fn settings(&self) -> RepoResult<Settings> {
        Ok(self.settings.clone())
    }
    fn save_settings(&mut self, settings: &Settings) -> RepoResult<()> {
        self.settings = settings.clone();
        Ok(())
    }

    fn rates(&self) -> RepoResult<Option<RateTable>> {
        Ok(self.rates.clone())
    }
    fn save_rates(&mut self, table: &RateTable) -> RepoResult<()> {
        self.rates = Some(table.clone());
        Ok(())
    }
}
// ANCHOR_END: memory

// ANCHOR: conformance
/// A reusable test suite: call `run_all` with a fresh, empty repository of any backend.
pub mod testing {
    use rust_decimal_macros::dec;

    use super::*;
    use crate::currency::Currency;
    use crate::money::Money;

    pub fn sample_account(name: &str, currency: Currency) -> NewAccount {
        NewAccount {
            name: name.into(),
            kind: AccountKind::Checking,
            currency,
            opening_balance: Money::from_minor(100_000, currency),
            archived: false,
        }
    }

    pub fn sample_tx(account: AccountId, title: &str, minor: i64, date: &str) -> NewTransaction {
        NewTransaction {
            account,
            category: None,
            title: title.into(),
            note: String::new(),
            amount: Money::from_minor(minor, Currency::USD),
            date: NaiveDate::parse_from_str(date, "%Y-%m-%d").unwrap(),
            kind: TxKind::Normal,
            status: TxStatus::Paid,
            rate_to_base: None,
            recurrence: None,
            tags: vec![],
            goal: None,
        }
    }

    pub fn run_all<R: Repository>(repo: &mut R) {
        accounts_round_trip(repo);
        categories_round_trip(repo);
        transactions_crud_and_filters(repo);
        rejects_unknown_account(repo);
        settings_and_rates_round_trip(repo);
    }

    fn rejects_unknown_account<R: Repository>(repo: &mut R) {
        let err = repo.add_transaction(sample_tx(AccountId(9999), "ghost", -1, "2026-01-01")).unwrap_err();
        assert!(matches!(err, RepoError::Invalid(_)), "expected Invalid, got {err:?}");
    }

    fn accounts_round_trip<R: Repository>(repo: &mut R) {
        let a = repo.add_account(sample_account("Checking", Currency::USD)).unwrap();
        let mut b = repo.add_account(sample_account("Yen", Currency::JPY)).unwrap();
        assert_ne!(a.id, b.id);
        b.archived = true;
        repo.update_account(&b).unwrap();
        let all = repo.accounts().unwrap();
        assert_eq!(all.len(), 2);
        assert!(all.iter().any(|x| x.name == "Yen" && x.archived && x.currency == Currency::JPY));

        repo.delete_account(b.id).unwrap();
        assert_eq!(repo.accounts().unwrap().len(), 1);
        assert!(matches!(repo.delete_account(b.id), Err(RepoError::NotFound(_))));
    }

    fn categories_round_trip<R: Repository>(repo: &mut R) {
        let cat = repo
            .add_category(NewCategory {
                name: "Groceries".into(),
                parent: None,
                flow: Flow::Expense,
                icon: Icon::new("🛒", '🛒', 'G'),
                color: Rgb(50, 150, 200),
                archived: false,
            })
            .unwrap();
        let mut updated = cat.clone();
        updated.name = "Supermarket".into();
        updated.color = Rgb(10, 20, 30);
        repo.update_category(&updated).unwrap();
        let all = repo.categories().unwrap();
        assert!(all.iter().any(|c| c.id == cat.id && c.name == "Supermarket" && c.color == Rgb(10, 20, 30)));

        repo.delete_category(cat.id).unwrap();
        assert!(!repo.categories().unwrap().iter().any(|c| c.id == cat.id));
        assert!(matches!(repo.delete_category(cat.id), Err(RepoError::NotFound(_))));
    }

    fn transactions_crud_and_filters<R: Repository>(repo: &mut R) {
        let acct = repo.accounts().unwrap()[0].id;
        let coffee = repo.add_transaction(sample_tx(acct, "Coffee", -450, "2026-11-01")).unwrap();
        let mut rent = sample_tx(acct, "Rent", -145_000, "2026-11-03");
        rent.tags = vec!["home".into()];
        rent.rate_to_base = Some(dec!(1.0850));
        let rent = repo.add_transaction(rent).unwrap();

        let newest_first = repo.transactions(&TxFilter::default()).unwrap();
        assert_eq!(newest_first.iter().map(|t| t.title.as_str()).collect::<Vec<_>>(), ["Rent", "Coffee"]);
        assert_eq!(repo.transaction(rent.id).unwrap().rate_to_base, Some(dec!(1.0850)));

        let by_text = TxFilter { text: Some("HOME".into()), ..Default::default() };
        assert_eq!(repo.transactions(&by_text).unwrap().len(), 1);
        let by_date = TxFilter { to: Some(coffee.date), ..Default::default() };
        assert_eq!(repo.transactions(&by_date).unwrap()[0].title, "Coffee");

        let mut edited = coffee.clone();
        edited.title = "Latte".into();
        edited.amount = Money::from_minor(-575, Currency::USD);
        repo.update_transaction(&edited).unwrap();
        assert_eq!(repo.transaction(coffee.id).unwrap().amount.minor(), -575);

        repo.delete_transaction(coffee.id).unwrap();
        assert!(matches!(repo.transaction(coffee.id), Err(RepoError::NotFound(_))));
        assert!(matches!(repo.delete_transaction(coffee.id), Err(RepoError::NotFound(_))));
    }

    fn settings_and_rates_round_trip<R: Repository>(repo: &mut R) {
        let mut s = repo.settings().unwrap();
        s.base_currency = Currency::EUR;
        s.icon_style = IconStyle::Nerd;
        repo.save_settings(&s).unwrap();
        assert_eq!(repo.settings().unwrap(), s);

        assert!(repo.rates().unwrap().is_none());
        let table = RateTable::new(Currency::USD).with_rate(Currency::EUR, dec!(0.92)).with_rate(Currency::JPY, dec!(149.5));
        repo.save_rates(&table).unwrap();
        let loaded = repo.rates().unwrap().unwrap();
        assert_eq!(loaded.rate(Currency::USD, Currency::JPY), Some(dec!(149.5)));
    }
}
// ANCHOR_END: conformance

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_repo_passes_the_conformance_suite() {
        testing::run_all(&mut MemoryRepo::new());
    }

    #[test]
    fn rejects_transactions_for_unknown_accounts() {
        let mut repo = MemoryRepo::new();
        let err = repo.add_transaction(testing::sample_tx(AccountId(42), "x", -1, "2026-01-01")).unwrap_err();
        assert!(matches!(err, RepoError::Invalid(_)));
    }

    #[test]
    fn atomic_transaction_batch_rolls_back_when_a_later_row_fails() {
        let mut repo = MemoryRepo::new();
        let account = repo.add_account(testing::sample_account("Checking", crate::currency::Currency::USD)).unwrap();
        let valid = testing::sample_tx(account.id, "Valid", -100, "2026-01-01");
        let invalid = testing::sample_tx(AccountId(999), "Invalid", -200, "2026-01-01");
        assert!(repo.add_transactions_atomic(vec![valid, invalid]).is_err());
        assert!(repo.transactions(&TxFilter::default()).unwrap().is_empty());
    }
}
