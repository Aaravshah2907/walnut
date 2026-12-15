//! The snapshot of everything the screens need, loaded from a `Repository` in one go.
//! Screens read from the `Dataset`; they never touch the database directly.

use chrono::NaiveDate;
use walnut_core::model::*;
use walnut_core::rates::RateTable;
use walnut_core::repo::{RepoResult, Repository, TxFilter};
use walnut_core::report::Converter;

// ANCHOR: dataset
pub struct Dataset {
    pub today: NaiveDate,
    pub settings: Settings,
    pub accounts: Vec<Account>,
    pub categories: Vec<Category>,
    /// newest first
    pub transactions: Vec<Transaction>,
    pub budgets: Vec<Budget>,
    pub goals: Vec<Goal>,
    pub rates: RateTable,
}

impl Dataset {
    pub fn load(repo: &dyn Repository, today: NaiveDate) -> RepoResult<Dataset> {
        let settings = repo.settings()?;
        let rates = repo.rates()?.unwrap_or_else(|| RateTable::new(settings.base_currency));
        Ok(Dataset {
            today,
            accounts: repo.accounts()?,
            categories: repo.categories()?,
            transactions: repo.transactions(&TxFilter::default())?,
            budgets: repo.budgets()?,
            goals: repo.goals()?,
            settings,
            rates,
        })
    }

    pub fn converter(&self) -> Converter<'_> {
        Converter { base: self.settings.base_currency, rates: &self.rates }
    }

    pub fn category(&self, id: Option<CategoryId>) -> Option<&Category> {
        id.and_then(|id| self.categories.iter().find(|c| c.id == id))
    }

    pub fn account(&self, id: AccountId) -> Option<&Account> {
        self.accounts.iter().find(|a| a.id == id)
    }

    /// Top-level categories first, each followed by its children (for pickers).
    pub fn category_tree(&self) -> Vec<(&Category, usize)> {
        let mut out = Vec::new();
        for root in self.categories.iter().filter(|c| c.parent.is_none()) {
            out.push((root, 0));
            out.extend(self.categories.iter().filter(|c| c.parent == Some(root.id)).map(|c| (c, 1)));
        }
        out
    }

    /// Non-archived categories and subcategories in tree order (for transaction assignment pickers).
    pub fn active_category_tree(&self) -> Vec<(&Category, usize)> {
        let mut out = Vec::new();
        for root in self.categories.iter().filter(|c| c.parent.is_none() && !c.archived) {
            out.push((root, 0));
            out.extend(
                self.categories
                    .iter()
                    .filter(|c| c.parent == Some(root.id) && !c.archived)
                    .map(|c| (c, 1)),
            );
        }
        out
    }
}
// ANCHOR_END: dataset
