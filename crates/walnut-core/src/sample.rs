//! Deterministic demo data: a year of plausible transactions, budgets and goals.
//! The same `seed` always produces the same data, so screenshots and tests are repeatable.

use std::collections::HashMap;

use chrono::{Datelike, Days, NaiveDate, Weekday};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;

use crate::budget::Period;
use crate::currency::Currency;
use crate::model::*;
use crate::money::Money;
use crate::rates::RateTable;
use crate::recurrence::{Recurrence, Unit};
use crate::repo::{RepoResult, Repository};

// ANCHOR: rng
/// SplitMix64: a tiny, fast, well-behaved pseudo-random generator. We write our own so the
/// demo data never changes when a crate updates.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A number in `lo..=hi`.
    pub fn range(&mut self, lo: i64, hi: i64) -> i64 {
        lo + (self.next_u64() % (hi - lo + 1) as u64) as i64
    }

    /// True `percent` times out of 100.
    pub fn chance(&mut self, percent: u64) -> bool {
        self.next_u64() % 100 < percent
    }
}
// ANCHOR_END: rng

/// Rates for the demo (USD base). Real rates come from the exchange-rate service.
pub fn demo_rates() -> RateTable {
    RateTable::new(Currency::USD)
        .with_rate(Currency::EUR, dec!(0.92))
        .with_rate(Currency::GBP, dec!(0.79))
        .with_rate(Currency::JPY, dec!(149.5))
        .with_rate(Currency::INR, dec!(83.1))
        .with_rate(Currency::KWD, dec!(0.307))
}

struct Seeder<'a, R: Repository> {
    repo: &'a mut R,
    rng: Rng,
    today: NaiveDate,
    cat: HashMap<&'static str, CategoryId>,
}

struct Spec<'a> {
    account: AccountId,
    category: &'a str,
    title: &'a str,
    date: NaiveDate,
    minor: i64,
    currency: Currency,
    kind: TxKind,
    rate: Option<Decimal>,
}

impl<R: Repository> Seeder<'_, R> {
    fn add(&mut self, s: Spec) -> RepoResult<Transaction> {
        let status = if s.date > self.today { TxStatus::Upcoming } else { TxStatus::Paid };
        self.repo.add_transaction(NewTransaction {
            account: s.account,
            category: self.cat.get(s.category).copied(),
            title: s.title.to_string(),
            note: String::new(),
            amount: Money::from_minor(s.minor, s.currency),
            date: s.date,
            kind: s.kind,
            status,
            rate_to_base: s.rate,
            recurrence: None,
            tags: vec![],
            goal: None,
        })
    }

    /// A normal USD transaction with a random amount between `lo` and `hi` minor units.
    /// (The random draw happens here so we never borrow `self.rng` while borrowing `self`.)
    #[allow(clippy::too_many_arguments)]
    fn draw(&mut self, account: AccountId, category: &str, title: &str, date: NaiveDate, lo: i64, hi: i64, sign: i64) -> RepoResult<Transaction> {
        let minor = sign * self.rng.range(lo, hi);
        self.add(Spec { account, category, title, date, minor, currency: Currency::USD, kind: TxKind::Normal, rate: None })
    }

    /// A recurring entry: one paid row per past occurrence, plus the next one as "upcoming".
    fn recurring(&mut self, account: AccountId, category: &str, title: &str, minor: i64, kind: TxKind, rec: Recurrence) -> RepoResult<()> {
        let mut dates = rec.between(rec.start, self.today);
        dates.extend(rec.next_after(self.today));
        for date in dates {
            let mut tx = self.add(Spec { account, category, title, date, minor, currency: Currency::USD, kind, rate: None })?;
            tx.recurrence = Some(rec);
            self.repo.update_transaction(&tx)?;
        }
        Ok(())
    }
}

fn cat(repo: &mut impl Repository, name: &str, parent: Option<CategoryId>, flow: Flow, icon: Icon, rgb: Rgb) -> RepoResult<CategoryId> {
    Ok(repo.add_category(NewCategory { name: name.into(), parent, flow, icon, color: rgb, archived: false })?.id)
}

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

// ANCHOR: populate
/// Seed standard initial categories, starter accounts, budget/goal templates, settings, and base exchange rates into a clean database.
pub fn seed_starter_template<R: Repository>(repo: &mut R, base_currency: Currency, today: NaiveDate) -> RepoResult<()> {
    let c = |hex: &str| Rgb::from_hex(hex).unwrap();
    let ic = |e: &str, n: u32, s: char| Icon::new(e, char::from_u32(n).unwrap(), s);
    let (e, i) = (Flow::Expense, Flow::Income);

    let food = cat(repo, "Food", None, e, ic("🍕", 0xF0F5, '●'), c("#e8a33d"))?;
    let _groceries = cat(repo, "Groceries", Some(food), e, ic("🛒", 0xF07A, '●'), c("#f0b95a"))?;
    let _restaurants = cat(repo, "Restaurants", Some(food), e, ic("🍜", 0xF0F5, '●'), c("#d9822b"))?;
    let _coffee = cat(repo, "Coffee", Some(food), e, ic("☕", 0xF0F4, '●'), c("#b5651d"))?;

    let transport = cat(repo, "Transport", None, e, ic("🚌", 0xF207, '▲'), c("#4f9fd8"))?;
    let _fuel = cat(repo, "Fuel", Some(transport), e, ic("⛽", 0xF1B9, '▲'), c("#3b82c4"))?;
    let _transit = cat(repo, "Transit", Some(transport), e, ic("🚇", 0xF207, '▲'), c("#6bb3e8"))?;

    let home = cat(repo, "Home", None, e, ic("🏠", 0xF015, '■'), c("#8e6bd8"))?;
    let rent = cat(repo, "Rent", Some(home), e, ic("🔑", 0xF015, '■'), c("#7b57c9"))?;
    let _utilities = cat(repo, "Utilities", Some(home), e, ic("💡", 0xF0E7, '■'), c("#a58be3"))?;
    let internet = cat(repo, "Internet", Some(home), e, ic("🌐", 0xF10B, '■'), c("#b9a5ec"))?;

    let fun = cat(repo, "Fun", None, e, ic("🎬", 0xF008, '◆'), c("#e0568a"))?;
    let streaming = cat(repo, "Streaming", Some(fun), e, ic("📺", 0xF008, '◆'), c("#e97aa3"))?;

    let _health = cat(repo, "Health", None, e, ic("🩺", 0xF21E, '✚'), c("#4cb782"))?;
    let _shopping = cat(repo, "Shopping", None, e, ic("👕", 0xF07A, '◼'), c("#d86b6b"))?;
    let _travel = cat(repo, "Travel", None, e, ic("🧳", 0xF072, '✈'), c("#2fb5b5"))?;

    let income = cat(repo, "Income", None, i, ic("💰", 0xF0D6, '$'), c("#5ac18e"))?;
    let _salary = cat(repo, "Salary", Some(income), i, ic("💼", 0xF0B1, '$'), c("#48b07d"))?;
    let _freelance = cat(repo, "Freelance", Some(income), i, ic("💻", 0xF0B1, '$'), c("#7ad3a4"))?;

    let _transfers = cat(repo, "Transfer", None, Flow::Transfer, ic("⇄", 0xF0EC, '⇄'), c("#7a889b"))?;
    let _investments = cat(repo, "Investment", None, Flow::Investment, ic("📈", 0xF201, '📈'), c("#3b82f6"))?;

    // Default starter accounts in the chosen base currency
    let zero = Money::zero(base_currency);
    let checking = repo.add_account(NewAccount {
        name: "Checking".into(),
        kind: AccountKind::Checking,
        currency: base_currency,
        opening_balance: zero,
        archived: false,
    })?.id;
    let _savings = repo.add_account(NewAccount {
        name: "Savings".into(),
        kind: AccountKind::Savings,
        currency: base_currency,
        opening_balance: zero,
        archived: false,
    })?.id;
    let credit_card = repo.add_account(NewAccount {
        name: "Credit Card".into(),
        kind: AccountKind::CreditCard,
        currency: base_currency,
        opening_balance: zero,
        archived: false,
    })?.id;
    let _cash = repo.add_account(NewAccount {
        name: "Cash".into(),
        kind: AccountKind::Cash,
        currency: base_currency,
        opening_balance: zero,
        archived: false,
    })?.id;
    let _investments = repo.add_account(NewAccount {
        name: "Investments".into(),
        kind: AccountKind::Investment,
        currency: base_currency,
        opening_balance: zero,
        archived: false,
    })?.id;

    // Starter budget allocations: overall cap + category-scoped allocations
    let budget_amount = Money::from_minor(100_000, base_currency);
    repo.add_budget(NewBudget {
        name: "Monthly Spending".into(),
        limit: budget_amount,
        period: Period::Monthly,
        scope: BudgetScope::AllSpending,
        income: false,
        archived: false,
    })?;

    let food_budget = Money::from_minor(40_000, base_currency);
    repo.add_budget(NewBudget {
        name: "Groceries & Dining".into(),
        limit: food_budget,
        period: Period::Monthly,
        scope: BudgetScope::Categories(vec![food]),
        income: false,
        archived: false,
    })?;

    let fun_budget = Money::from_minor(15_000, base_currency);
    repo.add_budget(NewBudget {
        name: "Fun & Entertainment".into(),
        limit: fun_budget,
        period: Period::Monthly,
        scope: BudgetScope::Categories(vec![fun]),
        income: false,
        archived: false,
    })?;

    // Starter goal templates: savings goal + debt paydown goal
    let goal_target = Money::from_minor(500_000, base_currency);
    repo.add_goal(NewGoal {
        name: "Emergency Fund".into(),
        kind: GoalKind::Saving,
        target: goal_target,
        deadline: Some(today + chrono::Duration::days(365)),
        income: true,
        archived: false,
    })?;

    let debt_target = Money::from_minor(200_000, base_currency);
    repo.add_goal(NewGoal {
        name: "Credit Card Paydown".into(),
        kind: GoalKind::Loan,
        target: debt_target,
        deadline: Some(today + chrono::Duration::days(180)),
        income: false,
        archived: false,
    })?;

    // Paused recurring templates / subscriptions with future start dates (activate with 1 key: 'p' to mark paid)
    let rent_date = today + chrono::Duration::days(15);
    repo.add_transaction(NewTransaction {
        account: checking,
        category: Some(rent),
        title: "Rent / Mortgage (Template)".into(),
        note: "Monthly rent placeholder — press 'p' when paid #household".into(),
        amount: Money::from_minor(-120_000, base_currency),
        date: rent_date,
        kind: TxKind::Normal,
        status: TxStatus::Upcoming,
        rate_to_base: None,
        recurrence: Some(Recurrence::monthly(rent_date)),
        tags: vec!["household".into(), "fixed".into()],
        goal: None,
    })?;

    let internet_date = today + chrono::Duration::days(18);
    repo.add_transaction(NewTransaction {
        account: checking,
        category: Some(internet),
        title: "Internet Bill (Template)".into(),
        note: "Internet subscription placeholder — press 'p' when paid #household #utility".into(),
        amount: Money::from_minor(-6_000, base_currency),
        date: internet_date,
        kind: TxKind::Normal,
        status: TxStatus::Upcoming,
        rate_to_base: None,
        recurrence: Some(Recurrence::monthly(internet_date)),
        tags: vec!["household".into(), "utility".into()],
        goal: None,
    })?;

    let stream_date = today + chrono::Duration::days(20);
    repo.add_transaction(NewTransaction {
        account: credit_card,
        category: Some(streaming),
        title: "Cloud / Streaming (Template)".into(),
        note: "Streaming subscription placeholder (Netflix, Spotify, iCloud) #subscription".into(),
        amount: Money::from_minor(-1_500, base_currency),
        date: stream_date,
        kind: TxKind::Normal,
        status: TxStatus::Upcoming,
        rate_to_base: None,
        recurrence: Some(Recurrence::monthly(stream_date)),
        tags: vec!["subscription".into()],
        goal: None,
    })?;

    let tax_date = today + chrono::Duration::days(60);
    repo.add_transaction(NewTransaction {
        account: checking,
        category: None,
        title: "Tax Advisory & Filing (Template)".into(),
        note: "Annual tax filing placeholder #tax-deductible".into(),
        amount: Money::from_minor(-15_000, base_currency),
        date: tax_date,
        kind: TxKind::Normal,
        status: TxStatus::Upcoming,
        rate_to_base: None,
        recurrence: Some(Recurrence {
            every: 1,
            unit: crate::recurrence::Unit::Year,
            start: tax_date,
            end: None,
        }),
        tags: vec!["tax-deductible".into()],
        goal: None,
    })?;

    let settings = Settings {
        base_currency,
        ..Default::default()
    };
    repo.save_settings(&settings)?;
    repo.save_rates(&demo_rates())?;
    Ok(())
}

pub fn seed_starter_categories<R: Repository>(repo: &mut R) -> RepoResult<()> {
    seed_starter_template(repo, Currency::USD, demo_today())
}

/// Fill an (empty) repository with demo data ending at `today`.
pub fn populate<R: Repository>(repo: &mut R, today: NaiveDate, seed: u64) -> RepoResult<()> {
    let usd = Currency::USD;
    let acct = |name: &str, kind, cur: Currency, minor| NewAccount {
        name: name.into(), kind, currency: cur, opening_balance: Money::from_minor(minor, cur), archived: false,
    };
    let checking = repo.add_account(acct("Checking", AccountKind::Checking, usd, 320_000))?.id;
    let cash = repo.add_account(acct("Cash", AccountKind::Cash, usd, 150_000))?.id;
    let savings = repo.add_account(acct("Savings", AccountKind::Savings, usd, 1_200_000))?.id;
    let euro = repo.add_account(acct("Euro Card", AccountKind::CreditCard, Currency::EUR, 80_000))?.id;
    let yen = repo.add_account(acct("Yen Wallet", AccountKind::Cash, Currency::JPY, 0))?.id;

    let c = |hex: &str| Rgb::from_hex(hex).unwrap();
    let ic = |e: &str, n: u32, s: char| Icon::new(e, char::from_u32(n).unwrap(), s);
    let (e, i) = (Flow::Expense, Flow::Income);
    let food = cat(repo, "Food", None, e, ic("🍕", 0xF0F5, '●'), c("#e8a33d"))?;
    let groceries = cat(repo, "Groceries", Some(food), e, ic("🛒", 0xF07A, '●'), c("#f0b95a"))?;
    let restaurants = cat(repo, "Restaurants", Some(food), e, ic("🍜", 0xF0F5, '●'), c("#d9822b"))?;
    let coffee = cat(repo, "Coffee", Some(food), e, ic("☕", 0xF0F4, '●'), c("#b5651d"))?;
    let transport = cat(repo, "Transport", None, e, ic("🚌", 0xF207, '▲'), c("#4f9fd8"))?;
    let fuel = cat(repo, "Fuel", Some(transport), e, ic("⛽", 0xF1B9, '▲'), c("#3b82c4"))?;
    let transit = cat(repo, "Transit", Some(transport), e, ic("🚇", 0xF207, '▲'), c("#6bb3e8"))?;
    let home = cat(repo, "Home", None, e, ic("🏠", 0xF015, '■'), c("#8e6bd8"))?;
    let rent = cat(repo, "Rent", Some(home), e, ic("🔑", 0xF015, '■'), c("#7b57c9"))?;
    let utilities = cat(repo, "Utilities", Some(home), e, ic("💡", 0xF0E7, '■'), c("#a58be3"))?;
    let internet = cat(repo, "Internet", Some(home), e, ic("🌐", 0xF10B, '■'), c("#b9a5ec"))?;
    let fun = cat(repo, "Fun", None, e, ic("🎬", 0xF008, '◆'), c("#e0568a"))?;
    let streaming = cat(repo, "Streaming", Some(fun), e, ic("📺", 0xF008, '◆'), c("#e97aa3"))?;
    let health = cat(repo, "Health", None, e, ic("🩺", 0xF21E, '✚'), c("#4cb782"))?;
    let shopping = cat(repo, "Shopping", None, e, ic("👕", 0xF07A, '◼'), c("#d86b6b"))?;
    let travel = cat(repo, "Travel", None, e, ic("🧳", 0xF072, '✈'), c("#2fb5b5"))?;
    let income = cat(repo, "Income", None, i, ic("💰", 0xF0D6, '$'), c("#5ac18e"))?;
    let salary = cat(repo, "Salary", Some(income), i, ic("💼", 0xF0B1, '$'), c("#48b07d"))?;
    let freelance = cat(repo, "Freelance", Some(income), i, ic("💻", 0xF0B1, '$'), c("#7ad3a4"))?;
    let interest = cat(repo, "Interest", Some(income), i, ic("📈", 0xF201, '$'), c("#9ae0bb"))?;
    let transfer = cat(repo, "Transfer", None, Flow::Transfer, ic("⇄", 0xF0EC, '⇄'), c("#7a889b"))?;
    let _ = (restaurants, coffee, fuel, transit, utilities, internet, streaming, health, shopping, travel, groceries, rent);
    let names: [(&'static str, CategoryId); 21] = [
        ("Food", food), ("Groceries", groceries), ("Restaurants", restaurants), ("Coffee", coffee),
        ("Transport", transport), ("Fuel", fuel), ("Transit", transit), ("Home", home), ("Rent", rent),
        ("Utilities", utilities), ("Internet", internet), ("Fun", fun), ("Streaming", streaming),
        ("Health", health), ("Shopping", shopping), ("Travel", travel), ("Income", income),
        ("Salary", salary), ("Freelance", freelance), ("Interest", interest), ("Transfer", transfer),
    ];
    let mut s = Seeder { repo, rng: Rng::new(seed), today, cat: names.into_iter().collect() };

    // Everyday spending, day by day for a year.
    let start = today - Days::new(365);
    let mut day = start;
    while day <= today {
        let weekday = !matches!(day.weekday(), Weekday::Sat | Weekday::Sun);
        if weekday && s.rng.chance(70) {
            let m = -s.rng.range(350, 650);
            s.add(Spec { account: cash, category: "Coffee", title: "Coffee", date: day, minor: m, currency: usd, kind: TxKind::Normal, rate: None })?;
        }
        if weekday && s.rng.chance(35) {
            s.draw(checking, "Transit", "Metro pass top-up", day, 500, 1500, -1)?;
        }
        if s.rng.chance(28) {
            let shop = ["Whole Foods", "Trader Joe's", "Farmers market"][s.rng.range(0, 2) as usize];
            s.draw(checking, "Groceries", shop, day, 1800, 9500, -1)?;
        }
        if !weekday && s.rng.chance(45) {
            let place = ["Ramen House", "Pizza Corner", "Thai Garden", "Burger Lab"][s.rng.range(0, 3) as usize];
            s.draw(checking, "Restaurants", place, day, 1200, 7000, -1)?;
        }
        if s.rng.chance(8) {
            s.draw(checking, "Fuel", "Shell", day, 3000, 5500, -1)?;
        }
        if s.rng.chance(4) {
            s.draw(checking, "Shopping", "Online order", day, 2000, 18_000, -1)?;
        }
        if s.rng.chance(2) {
            s.draw(checking, "Health", "Pharmacy", day, 800, 4500, -1)?;
        }
        day = day + Days::new(1);
    }

    // Fixed monthly items, as recurring templates.
    let first = |dom: u32| {
        let mut date = start.with_day(dom).unwrap();
        if date < start { date = date.checked_add_months(chrono::Months::new(1)).unwrap(); }
        date
    };
    let monthly = |dom: u32| Recurrence { every: 1, unit: Unit::Month, start: first(dom), end: None };
    s.recurring(checking, "Rent", "Rent", -145_000, TxKind::Repeating, monthly(1))?;
    s.recurring(checking, "Salary", "Salary", 480_000, TxKind::Repeating, monthly(28))?;
    s.recurring(checking, "Internet", "Fibre internet", -5999, TxKind::Subscription, monthly(5))?;
    s.recurring(checking, "Streaming", "Netflix", -1549, TxKind::Subscription, monthly(8))?;
    s.recurring(checking, "Streaming", "Spotify", -1099, TxKind::Subscription, monthly(14))?;
    s.recurring(checking, "Utilities", "Phone plan", -4500, TxKind::Subscription, monthly(20))?;
    s.recurring(checking, "Streaming", "iCloud", -299, TxKind::Subscription, monthly(22))?;
    s.recurring(savings, "Interest", "Savings interest", 1800, TxKind::Repeating, monthly(30))?;

    // Utilities vary a little each month; freelance income is irregular.
    for k in 0..12u32 {
        let date = first(12).checked_add_months(chrono::Months::new(k)).unwrap();
        if date <= today {
            s.draw(checking, "Utilities", "Electricity", date, 7500, 14_500, -1)?;
        }
        if s.rng.chance(45) {
            let date = first(18).checked_add_months(chrono::Months::new(k)).unwrap();
            if date <= today {
                s.draw(checking, "Freelance", "Freelance invoice", date, 30_000, 90_000, 1)?;
            }
        }
    }

    // A trip abroad: euro card spending in June, yen cash in October (rates stored per transaction).
    let eur_rate = Some(dec!(1.085));
    for (offset, title, category, minor) in [
        (0u64, "Hotel Lisbon", "Travel", -42_000), (1, "Pastéis de nata", "Restaurants", -650),
        (1, "Tram pass", "Transit", -1180), (2, "Dinner Alfama", "Restaurants", -5400), (3, "Museum", "Fun", -1800),
    ] {
        let date = today - Days::new(150 - offset);
        s.add(Spec { account: euro, category, title, date, minor, currency: Currency::EUR, kind: TxKind::Normal, rate: eur_rate })?;
    }
    let jpy_rate = Some(dec!(0.00669));
    let topup = today - Days::new(40);
    s.add(Spec { account: checking, category: "Transfer", title: "Top up Yen Wallet", date: topup, minor: -60_000, currency: usd, kind: TxKind::Transfer, rate: None })?;
    s.add(Spec { account: yen, category: "Transfer", title: "Top up Yen Wallet", date: topup, minor: 89_700, currency: Currency::JPY, kind: TxKind::Transfer, rate: jpy_rate })?;
    let mut trip = Vec::new();
    for (offset, title, category, minor) in [
        (0u64, "Ramen Ichiran", "Restaurants", -1280), (0, "Suica card", "Transit", -3000), (1, "Temple entry", "Fun", -600),
        (2, "Shinkansen", "Transit", -14_500), (3, "Capsule hotel", "Travel", -42_000), (4, "Convenience store", "Groceries", -820),
    ] {
        let date = topup + Days::new(offset + 1);
        trip.push(s.add(Spec { account: yen, category, title, date, minor, currency: Currency::JPY, kind: TxKind::Normal, rate: jpy_rate })?.id);
    }
    let flights = s.add(Spec { account: checking, category: "Travel", title: "Flights to Tokyo", date: topup - Days::new(20), minor: -124_000, currency: usd, kind: TxKind::Normal, rate: None })?.id;
    trip.push(flights);

    // Savings transfers (linked to the emergency-fund goal below) and a loan to a friend.
    let emergency = s.repo.add_goal(NewGoal { name: "Emergency fund".into(), kind: GoalKind::Saving, target: Money::from_minor(1_500_000, usd), deadline: None, income: true, archived: false })?.id;
    let laptop = s.repo.add_goal(NewGoal { name: "New laptop".into(), kind: GoalKind::Saving, target: Money::from_minor(200_000, usd), deadline: Some(today + Days::new(100)), income: true, archived: false })?.id;
    let loan = s.repo.add_goal(NewGoal { name: "Sam repays $200".into(), kind: GoalKind::Loan, target: Money::from_minor(20_000, usd), deadline: None, income: true, archived: false })?.id;
    for k in 0..6u64 {
        let date = today - Days::new(27 * k + 3);
        let mut tx = s.add(Spec { account: savings, category: "Transfer", title: "Transfer to savings", date, minor: 50_000, currency: usd, kind: TxKind::Transfer, rate: None })?;
        tx.goal = Some(if k < 4 { emergency } else { laptop });
        s.repo.update_transaction(&tx)?;
        s.add(Spec { account: checking, category: "Transfer", title: "Transfer to savings", date, minor: -50_000, currency: usd, kind: TxKind::Transfer, rate: None })?;
    }
    s.add(Spec { account: cash, category: "Income", title: "Lent to Sam", date: today - Days::new(60), minor: -20_000, currency: usd, kind: TxKind::Lent, rate: None })?;
    let mut back = s.add(Spec { account: cash, category: "Income", title: "Sam paid back", date: today - Days::new(25), minor: 7_500, currency: usd, kind: TxKind::Lent, rate: None })?;
    back.goal = Some(loan);
    s.repo.update_transaction(&back)?;
    s.add(Spec { account: checking, category: "Health", title: "Car insurance", date: today + Days::new(9), minor: -48_000, currency: usd, kind: TxKind::Normal, rate: None })?;

    // Budgets: a monthly overall cap, a category budget, a weekly one and a hand-picked trip budget.
    let repo = s.repo;
    repo.add_budget(NewBudget { name: "Monthly spending".into(), limit: Money::from_minor(260_000, usd), period: Period::Monthly, scope: BudgetScope::AllSpending, income: false, archived: false })?;
    repo.add_budget(NewBudget { name: "Food".into(), limit: Money::from_minor(65_000, usd), period: Period::Monthly, scope: BudgetScope::Categories(vec![food]), income: false, archived: false })?;
    repo.add_budget(NewBudget { name: "Coffee habit".into(), limit: Money::from_minor(2500, usd), period: Period::Weekly, scope: BudgetScope::Categories(vec![coffee]), income: false, archived: false })?;
    repo.add_budget(NewBudget { name: "Japan trip".into(), limit: Money::from_minor(250_000, usd), period: Period::Custom { start: d(today.year(), 1, 1), end: today + Days::new(30) }, scope: BudgetScope::Added(trip), income: false, archived: false })?;

    repo.save_settings(&Settings::default())?;
    repo.save_rates(&demo_rates())?;
    Ok(())
}
// ANCHOR_END: populate

/// The date all demo screenshots in the book use as "today".
pub fn demo_today() -> NaiveDate {
    d(2026, 11, 5)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::repo::{MemoryRepo, TxFilter};

    #[test]
    fn demo_data_is_deterministic_and_rich() {
        let mut a = MemoryRepo::new();
        let mut b = MemoryRepo::new();
        populate(&mut a, demo_today(), 7).unwrap();
        populate(&mut b, demo_today(), 7).unwrap();
        let ta = a.transactions(&TxFilter::default()).unwrap();
        let tb = b.transactions(&TxFilter::default()).unwrap();
        assert_eq!(ta, tb);
        assert!(ta.len() > 500, "expected a year of data, got {}", ta.len());
        assert_eq!(a.accounts().unwrap().len(), 5);
        assert_eq!(a.budgets().unwrap().len(), 4);
        assert!(ta.iter().any(|t| t.status == TxStatus::Upcoming));
        assert!(ta.iter().any(|t| t.amount.currency() == Currency::JPY));
    }

    #[test]
    fn rng_is_stable() {
        let mut r = Rng::new(1);
        assert_eq!(r.next_u64(), 0x910a_2dec_8902_5cc1);
    }
}
