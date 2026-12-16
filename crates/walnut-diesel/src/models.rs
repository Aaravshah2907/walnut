use diesel::prelude::*;
use crate::schema::*;

#[derive(Debug, Clone, Queryable, Selectable, Identifiable)]
#[diesel(table_name = accounts)]
pub struct AccountRow {
    pub id: i64,
    pub name: String,
    pub kind: String,
    pub currency: String,
    pub opening_minor: i64,
    pub archived: bool,
}

#[derive(Debug, Clone, Insertable)]
#[diesel(table_name = accounts)]
pub struct NewAccountRow<'a> {
    pub name: &'a str,
    pub kind: &'a str,
    pub currency: &'a str,
    pub opening_minor: i64,
    pub archived: bool,
}

#[derive(Debug, Clone, AsChangeset)]
#[diesel(table_name = accounts)]
pub struct UpdateAccountRow<'a> {
    pub name: &'a str,
    pub kind: &'a str,
    pub currency: &'a str,
    pub opening_minor: i64,
    pub archived: bool,
}

#[derive(Debug, Clone, Queryable, Selectable, Identifiable)]
#[diesel(table_name = categories)]
pub struct CategoryRow {
    pub id: i64,
    pub name: String,
    pub parent_id: Option<i64>,
    pub flow: String,
    pub icon_emoji: String,
    pub icon_nerd: i64,
    pub icon_symbol: String,
    pub color: String,
    pub archived: bool,
}

#[derive(Debug, Clone, Insertable)]
#[diesel(table_name = categories)]
pub struct NewCategoryRow<'a> {
    pub name: &'a str,
    pub parent_id: Option<i64>,
    pub flow: &'a str,
    pub icon_emoji: &'a str,
    pub icon_nerd: i64,
    pub icon_symbol: &'a str,
    pub color: &'a str,
    pub archived: bool,
}

#[derive(Debug, Clone, AsChangeset)]
#[diesel(table_name = categories)]
pub struct UpdateCategoryRow<'a> {
    pub name: &'a str,
    pub parent_id: Option<i64>,
    pub flow: &'a str,
    pub icon_emoji: &'a str,
    pub icon_nerd: i64,
    pub icon_symbol: &'a str,
    pub color: &'a str,
    pub archived: bool,
}

#[derive(Debug, Clone, Queryable, Selectable, Identifiable)]
#[diesel(table_name = transactions)]
pub struct TransactionRow {
    pub id: i64,
    pub account_id: i64,
    pub category_id: Option<i64>,
    pub goal_id: Option<i64>,
    pub title: String,
    pub note: String,
    pub amount_minor: i64,
    pub currency: String,
    pub date: String,
    pub kind: String,
    pub status: String,
    pub rate_to_base: Option<String>,
    pub recurrence: Option<String>,
    pub tags: String,
}

#[derive(Debug, Clone, Insertable)]
#[diesel(table_name = transactions)]
pub struct NewTransactionRow<'a> {
    pub account_id: i64,
    pub category_id: Option<i64>,
    pub goal_id: Option<i64>,
    pub title: &'a str,
    pub note: &'a str,
    pub amount_minor: i64,
    pub currency: &'a str,
    pub date: &'a str,
    pub kind: &'a str,
    pub status: &'a str,
    pub rate_to_base: Option<&'a str>,
    pub recurrence: Option<&'a str>,
    pub tags: &'a str,
}

#[derive(Debug, Clone, AsChangeset)]
#[diesel(table_name = transactions)]
pub struct UpdateTransactionRow<'a> {
    pub account_id: i64,
    pub category_id: Option<i64>,
    pub goal_id: Option<i64>,
    pub title: &'a str,
    pub note: &'a str,
    pub amount_minor: i64,
    pub currency: &'a str,
    pub date: &'a str,
    pub kind: &'a str,
    pub status: &'a str,
    pub rate_to_base: Option<&'a str>,
    pub recurrence: Option<&'a str>,
    pub tags: &'a str,
}

#[derive(Debug, Clone, Queryable, Selectable, Identifiable)]
#[diesel(table_name = budgets)]
pub struct BudgetRow {
    pub id: i64,
    pub name: String,
    pub limit_minor: i64,
    pub currency: String,
    pub period: String,
    pub scope: String,
    pub income: bool,
    pub archived: bool,
}

#[derive(Debug, Clone, Insertable)]
#[diesel(table_name = budgets)]
pub struct NewBudgetRow<'a> {
    pub name: &'a str,
    pub limit_minor: i64,
    pub currency: &'a str,
    pub period: &'a str,
    pub scope: &'a str,
    pub income: bool,
    pub archived: bool,
}

#[derive(Debug, Clone, AsChangeset)]
#[diesel(table_name = budgets)]
pub struct UpdateBudgetRow<'a> {
    pub name: &'a str,
    pub limit_minor: i64,
    pub currency: &'a str,
    pub period: &'a str,
    pub scope: &'a str,
    pub income: bool,
    pub archived: bool,
}

#[derive(Debug, Clone, Queryable, Selectable, Identifiable)]
#[diesel(table_name = goals)]
pub struct GoalRow {
    pub id: i64,
    pub name: String,
    pub kind: String,
    pub target_minor: i64,
    pub currency: String,
    pub deadline: Option<String>,
    pub income: bool,
    pub archived: bool,
}

#[derive(Debug, Clone, Insertable)]
#[diesel(table_name = goals)]
pub struct NewGoalRow<'a> {
    pub name: &'a str,
    pub kind: &'a str,
    pub target_minor: i64,
    pub currency: &'a str,
    pub deadline: Option<&'a str>,
    pub income: bool,
    pub archived: bool,
}

#[derive(Debug, Clone, AsChangeset)]
#[diesel(table_name = goals)]
pub struct UpdateGoalRow<'a> {
    pub name: &'a str,
    pub kind: &'a str,
    pub target_minor: i64,
    pub currency: &'a str,
    pub deadline: Option<&'a str>,
    pub income: bool,
    pub archived: bool,
}

#[derive(Debug, Clone, Queryable, Selectable, Insertable, AsChangeset)]
#[diesel(table_name = settings)]
pub struct SettingRow {
    pub key: String,
    pub value: String,
}

#[derive(Debug, Clone, Queryable, Selectable, Insertable)]
#[diesel(table_name = rates)]
pub struct RateRow {
    pub currency: String,
    pub per_base: String,
}

#[derive(Debug, Clone, Queryable, Selectable, Insertable, AsChangeset)]
#[diesel(table_name = rate_meta)]
pub struct RateMetaRow {
    pub id: i64,
    pub base: String,
    pub fetched_at: Option<String>,
    pub next_update: Option<String>,
}
