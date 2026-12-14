//! Tour of Diesel aggregate queries and joins.

use diesel::dsl::count;
use diesel::prelude::*;
use walnut_diesel::models::*;
use walnut_diesel::schema::*;
use walnut_diesel::DieselRepo;

fn main() {
    let repo = DieselRepo::open_in_memory().unwrap();
    let mut conn = repo.connection();
    let c = &mut *conn;

    // Seed test account
    let acct: AccountRow = diesel::insert_into(accounts::table)
        .values(&NewAccountRow {
            name: "Checking",
            kind: "Checking",
            currency: "USD",
            opening_minor: 100_000,
            archived: false,
        })
        .returning(AccountRow::as_select())
        .get_result(c)
        .unwrap();

    // Seed category
    let cat: CategoryRow = diesel::insert_into(categories::table)
        .values(&NewCategoryRow {
            name: "Food",
            parent_id: None,
            flow: "Expense",
            icon_emoji: "🍔",
            icon_nerd: 32,
            icon_symbol: "F",
            color: "#FF5500",
            archived: false,
        })
        .returning(CategoryRow::as_select())
        .get_result(c)
        .unwrap();

    // Seed transactions
    diesel::insert_into(transactions::table)
        .values(&vec![
            NewTransactionRow {
                account_id: acct.id,
                category_id: Some(cat.id),
                goal_id: None,
                title: "Groceries",
                note: "",
                amount_minor: -4500,
                currency: "USD",
                date: "2026-11-01",
                kind: "Normal",
                status: "Paid",
                rate_to_base: None,
                recurrence: None,
                tags: "[]",
            },
            NewTransactionRow {
                account_id: acct.id,
                category_id: Some(cat.id),
                goal_id: None,
                title: "Coffee",
                note: "",
                amount_minor: -500,
                currency: "USD",
                date: "2026-11-02",
                kind: "Normal",
                status: "Paid",
                rate_to_base: None,
                recurrence: None,
                tags: "[]",
            },
        ])
        .execute(c)
        .unwrap();

    // Aggregate query: count transactions
    let tx_count: i64 = transactions::table
        .filter(transactions::account_id.eq(acct.id))
        .select(count(transactions::id))
        .first(c)
        .unwrap();

    println!("Transaction count in account {}: {}", acct.name, tx_count);

    // Join query: load transactions with category name
    let joined = transactions::table
        .inner_join(categories::table)
        .select((transactions::title, categories::name, transactions::amount_minor))
        .load::<(String, String, i64)>(c)
        .unwrap();

    for (t_title, c_name, minor) in joined {
        println!("Tx: {t_title} | Category: {c_name} | Minor: {minor}");
    }
}
