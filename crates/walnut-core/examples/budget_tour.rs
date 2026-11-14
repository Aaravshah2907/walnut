use walnut_core::budget::BudgetStatus;
use walnut_core::repo::{MemoryRepo, Repository, TxFilter};
use walnut_core::report::{self, Converter};
use walnut_core::sample::{demo_today, populate};
use walnut_core::validate::{validate_transaction, Context, TransactionInput};

fn main() {
    let today = demo_today();
    let mut repo = MemoryRepo::new();
    populate(&mut repo, today, 7).unwrap();
    let (accounts, cats) = (repo.accounts().unwrap(), repo.categories().unwrap());
    let txs = repo.transactions(&TxFilter::default()).unwrap();
    let rates = repo.rates().unwrap().unwrap();
    let base = repo.settings().unwrap().base_currency;
    let conv = Converter { base, rates: &rates };

    println!("{} accounts, {} categories, {} transactions", accounts.len(), cats.len(), txs.len());
    for a in &accounts {
        println!("  {:<11} {:>14}", a.name, report::account_balance(a, &txs));
    }
    println!("net worth: {}\n", report::net_worth(&accounts, &txs, &conv));

    println!("Budgets on {today}:");
    for b in repo.budgets().unwrap() {
        let p = b.progress(&txs, &cats, &conv, today);
        let flag = match p.status { BudgetStatus::OnTrack => "ok", BudgetStatus::Warning => "WARN", BudgetStatus::Over => "OVER" };
        println!("  {:<17} {:>10} of {:>10}  {:>3.0}%  {:>2}d left  {:>7}/day  {}",
            b.name, p.spent, p.limit, p.fraction * 100.0, p.days_left, p.daily_allowance, flag);
    }

    println!("\nTop categories, last 30 days (rolled up):");
    let range = (today - chrono::Days::new(30), today);
    for t in report::spending_by_category(&txs, &cats, range, &conv, true).iter().take(5) {
        let name = t.category.and_then(|id| cats.iter().find(|c| c.id == id)).map_or("?", |c| c.name.as_str());
        println!("  {:<10} {:>10}  ({} transactions)", name, t.total, t.count);
    }

    println!("\nValidation:");
    let ctx = Context { today, accounts: &accounts, categories: &cats };
    let bad = TransactionInput { title: "".into(), amount: "12.345".into(), date: "yesterday".into(), expense: true, account: Some(accounts[0].id), ..Default::default() };
    match validate_transaction(&bad, &ctx) {
        Ok(_) => println!("  accepted"),
        Err(e) => for f in &e.0 { println!("  {:<7} {:?}: {}", f.field, f.code, f.message) },
    }
}
