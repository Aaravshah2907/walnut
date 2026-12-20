//! Drives the real `App` with simulated key presses and checks what is on screen afterwards.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyEventState, KeyModifiers};
use walnut_core::repo::MemoryRepo;
use walnut_core::sample::{demo_today, populate};
use walnut_tui::app::{App, Msg, Overlay, Tab};
use walnut_tui::export::{buffer_to_text, render_to_buffer};
use walnut_tui::keymap::Keymap;

fn app() -> App {
    let mut repo = MemoryRepo::new();
    populate(&mut repo, demo_today(), 7).unwrap();
    App::new_with_config(
        Box::new(repo),
        demo_today(),
        Keymap::default(),
        walnut_tui::config::AppConfig::default(),
    )
    .unwrap()
}

fn isolated_config_path(label: &str) -> std::path::PathBuf {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let directory = std::env::temp_dir().join(format!(
        "walnut-app-flow-{label}-{}-{nonce}",
        std::process::id()
    ));
    std::fs::create_dir_all(&directory).unwrap();
    directory.join("config.toml")
}

fn press(code: KeyCode) -> Msg {
    Msg::Key(KeyEvent { code, modifiers: KeyModifiers::NONE, kind: KeyEventKind::Press, state: KeyEventState::NONE })
}

fn type_text(app: &mut App, text: &str) {
    for c in text.chars() {
        app.on_msg(press(KeyCode::Char(c)));
    }
}

fn screen(app: &mut App) -> String {
    buffer_to_text(&render_to_buffer(110, 36, |f| walnut_tui::ui::draw(f, app)))
}

#[test]
fn dashboard_shows_the_main_panels() {
    let text = screen(&mut app());
    for needle in ["Dashboard", "Checking", "Spending", "Cash flow", "Net worth", "Budgets", "Upcoming"] {
        assert!(text.contains(needle), "missing {needle:?} on the dashboard:\n{text}");
    }
}

#[test]
fn adding_a_transaction_with_the_form_and_undoing_it() {
    let mut app = app();
    let before = app.data.transactions.len();
    app.on_msg(press(KeyCode::Char('a')));
    assert!(matches!(app.overlay, Overlay::Form(_)));
    type_text(&mut app, "4.50");
    app.on_msg(press(KeyCode::Tab)); // date
    app.on_msg(press(KeyCode::Tab)); // title
    type_text(&mut app, "Coffee");
    app.on_msg(press(KeyCode::Enter));
    assert!(matches!(app.overlay, Overlay::None), "form should close after a valid save");
    assert_eq!(app.data.transactions.len(), before + 1);
    let added = app.selected_tx().unwrap();
    assert_eq!(added.title, "Coffee");
    assert_eq!(added.amount.minor(), -450);
    assert!(added.category.is_some(), "the title rules should have picked the Coffee category");

    app.on_msg(press(KeyCode::Char('u')));
    assert_eq!(app.data.transactions.len(), before);
}

#[test]
fn invalid_input_keeps_the_form_open_with_errors() {
    let mut app = app();
    app.on_msg(press(KeyCode::Char('a')));
    type_text(&mut app, "12.345");
    app.on_msg(press(KeyCode::Enter));
    let Overlay::Form(form) = &app.overlay else { panic!("form closed despite invalid input") };
    let fields: Vec<&str> = form.errors.0.iter().map(|e| e.field).collect();
    assert!(fields.contains(&"amount") && fields.contains(&"title"), "{fields:?}");
    assert!(screen(&mut app).contains("at most 2 decimal places"));
}

#[test]
fn delete_asks_for_confirmation_and_can_be_undone() {
    let mut app = app();
    app.on_msg(press(KeyCode::Char('2')));
    let before = app.data.transactions.len();
    app.on_msg(press(KeyCode::Char('d')));
    assert!(matches!(app.overlay, Overlay::Confirm(_)));
    app.on_msg(press(KeyCode::Char('n')));
    assert_eq!(app.data.transactions.len(), before, "answering no must not delete");
    app.on_msg(press(KeyCode::Char('d')));
    app.on_msg(press(KeyCode::Char('y')));
    assert_eq!(app.data.transactions.len(), before - 1);
    app.on_msg(press(KeyCode::Char('u')));
    assert_eq!(app.data.transactions.len(), before);
}

#[test]
fn search_filters_the_list() {
    let mut app = app();
    app.on_msg(press(KeyCode::Char('/')));
    type_text(&mut app, "netflix");
    app.on_msg(press(KeyCode::Enter));
    let rows = app.visible_txs();
    assert!(!rows.is_empty() && rows.iter().all(|t| t.title == "Netflix"));
    assert_eq!(app.tab, Tab::Transactions);
}

#[test]
fn changing_the_base_currency_changes_the_header() {
    let mut app = app();
    let usd = screen(&mut app);
    app.on_msg(press(KeyCode::Char('8')));
    app.on_msg(press(KeyCode::Down)); // base currency row
    app.on_msg(press(KeyCode::Right)); // USD -> EUR
    let eur = screen(&mut app);
    assert!(usd.contains("net worth $"), "{usd}");
    assert!(eur.contains("net worth €"), "{eur}");
}

#[test]
fn palette_runs_commands_by_fuzzy_name() {
    let mut app = app();
    app.on_msg(press(KeyCode::Char(':')));
    type_text(&mut app, "gobud");
    app.on_msg(press(KeyCode::Enter));
    assert_eq!(app.tab, Tab::Budgets);
}

#[test]
fn adding_account_and_category_via_forms() {
    let mut app = app();
    let initial_accounts = app.data.accounts.len();
    let initial_categories = app.data.categories.len();

    // 1. Open Add Account form from palette
    app.on_msg(press(KeyCode::Char(':')));
    type_text(&mut app, "add acc");
    app.on_msg(press(KeyCode::Enter));
    if let Overlay::AccountForm(ref f) = app.overlay {
        assert!(f.error.is_none());
    } else {
        panic!("expected AccountForm");
    }

    type_text(&mut app, "Emergency Fund");
    app.on_msg(press(KeyCode::Tab)); // Kind
    app.on_msg(press(KeyCode::Tab)); // Currency
    app.on_msg(press(KeyCode::Tab)); // Opening
    app.on_msg(press(KeyCode::Enter));
    if let Overlay::AccountForm(ref f) = app.overlay {
        panic!("form still open with error: {:?}", f.error);
    }
    assert!(matches!(app.overlay, Overlay::None));
    assert_eq!(app.data.accounts.len(), initial_accounts + 1);
    assert!(app.data.accounts.iter().any(|a| a.name == "Emergency Fund"));

    // 2. Open Add Category form from palette
    app.on_msg(press(KeyCode::Char(':')));
    type_text(&mut app, "add cat");
    app.on_msg(press(KeyCode::Enter));
    assert!(matches!(app.overlay, Overlay::CategoryForm(_)));

    type_text(&mut app, "Gaming");
    app.on_msg(press(KeyCode::Tab)); // Flow
    app.on_msg(press(KeyCode::Tab)); // Icon
    app.on_msg(press(KeyCode::Tab)); // Color
    app.on_msg(press(KeyCode::Enter));
    assert!(matches!(app.overlay, Overlay::None));
    assert_eq!(app.data.categories.len(), initial_categories + 1);
    assert!(app.data.categories.iter().any(|c| c.name == "Gaming"));
}

#[test]
fn budget_crud_in_tui() {
    let mut app = app();
    // Switch to Budgets tab
    app.on_msg(press(KeyCode::Char('5')));
    assert_eq!(app.tab, Tab::Budgets);
    let before = app.data.budgets.len();

    // 1. Add budget
    app.on_msg(press(KeyCode::Char('a')));
    assert!(matches!(app.overlay, Overlay::BudgetForm(_)));
    type_text(&mut app, "Dining Out");
    app.on_msg(press(KeyCode::Tab)); // Limit
    type_text(&mut app, "350.00");
    app.on_msg(press(KeyCode::Tab)); // Currency
    app.on_msg(press(KeyCode::Tab)); // Period
    app.on_msg(press(KeyCode::Enter));

    assert!(matches!(app.overlay, Overlay::None), "budget form should close on save");
    assert_eq!(app.data.budgets.len(), before + 1);
    assert!(app.data.budgets.iter().any(|b| b.name == "Dining Out"));

    // 2. Edit budget (select the last added budget)
    app.budget_sel = app.data.budgets.iter().position(|b| b.name == "Dining Out").unwrap();
    app.on_msg(press(KeyCode::Char('e')));
    assert!(matches!(app.overlay, Overlay::BudgetForm(_)));
    // Save edit
    app.on_msg(press(KeyCode::Enter));
    assert!(matches!(app.overlay, Overlay::None));

    // 3. Delete budget
    app.on_msg(press(KeyCode::Char('d')));
    assert!(matches!(app.overlay, Overlay::Confirm(_)));
    app.on_msg(press(KeyCode::Char('y')));
    assert!(matches!(app.overlay, Overlay::None));
    assert_eq!(app.data.budgets.len(), before);
}

#[test]
fn goal_crud_in_tui() {
    let mut app = app();
    // Switch to Goals tab
    app.on_msg(press(KeyCode::Char('6')));
    assert_eq!(app.tab, Tab::Goals);
    let before = app.data.goals.len();

    // 1. Add goal
    app.on_msg(press(KeyCode::Char('a')));
    assert!(matches!(app.overlay, Overlay::GoalForm(_)));
    type_text(&mut app, "New Laptop");
    app.on_msg(press(KeyCode::Tab)); // Target
    type_text(&mut app, "1500.00");
    app.on_msg(press(KeyCode::Tab)); // Currency
    app.on_msg(press(KeyCode::Tab)); // Kind
    app.on_msg(press(KeyCode::Tab)); // Deadline
    app.on_msg(press(KeyCode::Enter));

    assert!(matches!(app.overlay, Overlay::None), "goal form should close on save");
    assert_eq!(app.data.goals.len(), before + 1);
    assert!(app.data.goals.iter().any(|g| g.name == "New Laptop"));

    // 2. Edit goal
    app.goal_sel = app.data.goals.iter().position(|g| g.name == "New Laptop").unwrap();
    app.on_msg(press(KeyCode::Char('e')));
    assert!(matches!(app.overlay, Overlay::GoalForm(_)));
    app.on_msg(press(KeyCode::Enter));
    assert!(matches!(app.overlay, Overlay::None));

    // 3. Delete goal
    app.on_msg(press(KeyCode::Char('d')));
    assert!(matches!(app.overlay, Overlay::Confirm(_)));
    app.on_msg(press(KeyCode::Char('y')));
    assert!(matches!(app.overlay, Overlay::None));
    assert_eq!(app.data.goals.len(), before);
}

#[test]
fn dashboard_account_selection_and_edit() {
    let mut app = app();
    assert_eq!(app.tab, Tab::Dashboard);

    // Edit currently focused account card
    app.on_msg(press(KeyCode::Char('e')));
    assert!(matches!(app.overlay, Overlay::AccountForm(_)));
    app.on_msg(press(KeyCode::Esc));
    assert!(matches!(app.overlay, Overlay::None));
}

#[test]
fn accounts_page_crud_in_tui() {
    let mut app = app();
    // Switch to Accounts tab (tab 3)
    app.on_msg(press(KeyCode::Char('3')));
    assert_eq!(app.tab, Tab::Accounts);

    let text = screen(&mut app);
    assert!(text.contains("Accounts") && text.contains("Details"));
    let before = app.data.accounts.len();

    // 1. Add account via 'a'
    app.on_msg(press(KeyCode::Char('a')));
    assert!(matches!(app.overlay, Overlay::AccountForm(_)));
    type_text(&mut app, "Index Funds");
    app.on_msg(press(KeyCode::Tab)); // Kind
    app.on_msg(press(KeyCode::Char(' '))); // cycle kind
    app.on_msg(press(KeyCode::Tab)); // Currency
    app.on_msg(press(KeyCode::Tab)); // Opening
    app.on_msg(press(KeyCode::Enter));

    assert!(matches!(app.overlay, Overlay::None));
    assert_eq!(app.data.accounts.len(), before + 1);
    let added = app.data.accounts.iter().find(|a| a.name == "Index Funds").expect("account added");
    let added_id = added.id;

    // 2. Select and edit via 'e'
    app.account_sel = app.data.accounts.iter().position(|a| a.id == added_id).unwrap();
    app.on_msg(press(KeyCode::Char('e')));
    assert!(matches!(app.overlay, Overlay::AccountForm(_)));
    app.on_msg(press(KeyCode::Enter));
    assert!(matches!(app.overlay, Overlay::None));

    // 3. Delete via 'd'
    app.on_msg(press(KeyCode::Char('d')));
    assert!(matches!(app.overlay, Overlay::Confirm(_)));
    app.on_msg(press(KeyCode::Char('n'))); // cancel
    assert_eq!(app.data.accounts.len(), before + 1);

    app.on_msg(press(KeyCode::Char('d')));
    assert!(matches!(app.overlay, Overlay::Confirm(_)));
    app.on_msg(press(KeyCode::Char('y'))); // confirm
    assert_eq!(app.data.accounts.len(), before);
    assert!(!app.data.accounts.iter().any(|a| a.name == "Index Funds"));
}

#[test]
fn categories_page_crud_in_tui() {
    let mut app = app();
    // Switch to Categories tab (tab 4)
    app.on_msg(press(KeyCode::Char('4')));
    assert_eq!(app.tab, Tab::Categories);

    let text = screen(&mut app);
    assert!(text.contains("Categories") && text.contains("Details"));
    let before = app.data.categories.len();

    // 1. Add category via 'a'
    app.on_msg(press(KeyCode::Char('a')));
    assert!(matches!(app.overlay, Overlay::CategoryForm(_)));
    type_text(&mut app, "Crypto Trading");
    app.on_msg(press(KeyCode::Tab)); // Flow
    app.on_msg(press(KeyCode::Char(' '))); // cycle flow to Income
    app.on_msg(press(KeyCode::Char(' '))); // cycle flow to Investment
    app.on_msg(press(KeyCode::Tab)); // Icon
    app.on_msg(press(KeyCode::Tab)); // Color
    app.on_msg(press(KeyCode::Enter));

    assert!(matches!(app.overlay, Overlay::None));
    assert_eq!(app.data.categories.len(), before + 1);
    let added = app.data.categories.iter().find(|c| c.name == "Crypto Trading").expect("cat added");
    assert_eq!(added.flow, walnut_core::model::Flow::Investment);
    let added_id = added.id;

    // 2. Edit via 'e'
    app.category_sel = app.visible_categories().iter().position(|(c, _)| c.id == added_id).unwrap();
    app.on_msg(press(KeyCode::Char('e')));
    assert!(matches!(app.overlay, Overlay::CategoryForm(_)));
    app.on_msg(press(KeyCode::Enter));
    assert!(matches!(app.overlay, Overlay::None));

    // 3. Delete via 'd'
    app.on_msg(press(KeyCode::Char('d')));
    assert!(matches!(app.overlay, Overlay::Confirm(_)));
    app.on_msg(press(KeyCode::Char('y')));
    assert_eq!(app.data.categories.len(), before);
    assert!(!app.data.categories.iter().any(|c| c.name == "Crypto Trading"));
}

#[test]
fn category_tree_collapse_and_expand_toggles_children_and_maintains_sync() {
    let mut app = app();
    // Switch to Categories tab (Tab::Categories is '4')
    app.on_msg(press(KeyCode::Char('4')));
    assert_eq!(app.tab, Tab::Categories);

    let initial_visible_count = app.visible_categories().len();

    // Find "Food" which has 3 children (Groceries, Restaurants, Coffee)
    let food_idx = app
        .visible_categories()
        .iter()
        .position(|(c, _)| c.name == "Food")
        .expect("Food category must exist in demo data");
    let food_id = app.visible_categories()[food_idx].0.id;

    // Navigate to Food
    app.category_sel = food_idx;
    assert_eq!(app.selected_category().map(|c| c.name.as_str()), Some("Food"));

    // Press Left to collapse Food
    app.on_msg(press(KeyCode::Left));
    assert!(app.collapsed_categories.contains(&food_id));
    // Children (Groceries, Restaurants, Coffee) should now be hidden
    assert_eq!(app.visible_categories().len(), initial_visible_count - 3);
    assert!(!app.visible_categories().iter().any(|(c, _)| c.name == "Groceries"));
    assert_eq!(app.selected_category().map(|c| c.name.as_str()), Some("Food"));

    // Press Right to expand Food
    app.on_msg(press(KeyCode::Right));
    assert!(!app.collapsed_categories.contains(&food_id));
    assert_eq!(app.visible_categories().len(), initial_visible_count);
    assert!(app.visible_categories().iter().any(|(c, _)| c.name == "Groceries"));

    // Space also toggles collapse / expand
    app.on_msg(press(KeyCode::Char(' ')));
    assert!(app.collapsed_categories.contains(&food_id));
    assert_eq!(app.visible_categories().len(), initial_visible_count - 3);

    app.on_msg(press(KeyCode::Char(' ')));
    assert!(!app.collapsed_categories.contains(&food_id));
    assert_eq!(app.visible_categories().len(), initial_visible_count);
}

#[test]
fn settings_default_account_and_category_apply_to_new_forms() {
    let mut app = app();
    // Go to Settings (tab 8)
    app.on_msg(press(KeyCode::Char('8')));
    assert_eq!(app.tab, Tab::Settings);

    // Row 0: theme, Row 1: base cur, Row 2: icons, Row 3: runway, Row 4: default account, Row 5: default cat
    for _ in 0..4 {
        app.on_msg(press(KeyCode::Down));
    }
    // Now on default account: press Right to cycle from (none) to the first account
    app.on_msg(press(KeyCode::Right));
    assert!(app.config.general.default_account.is_some());

    // Move to default category: press Down, then Right
    app.on_msg(press(KeyCode::Down));
    app.on_msg(press(KeyCode::Right));
    assert!(app.config.general.default_category.is_some());

    // Switch to Transactions tab (tab 2) and press 'a' to open transaction form
    let chosen_account = app.config.general.default_account.as_deref().unwrap();
    let chosen_category = app.config.general.default_category.as_deref().unwrap();

    let open_accs = walnut_tui::form::open_accounts(&app.data);
    let expected_account_idx = open_accs.iter().position(|a| a.name.eq_ignore_ascii_case(chosen_account)).unwrap();
    let expected_cat_id = app.data.categories.iter().find(|c| c.name.eq_ignore_ascii_case(chosen_category)).map(|c| c.id);

    app.on_msg(press(KeyCode::Char('2')));
    app.on_msg(press(KeyCode::Char('a')));
    if let Overlay::Form(ref f) = app.overlay {
        assert_eq!(f.account, expected_account_idx);
        assert_eq!(f.category, expected_cat_id);
    } else {
        panic!("expected transaction Form overlay");
    }
}

#[test]
fn cli_delete_account_and_category_handlers() {
    use clap::Parser;
    use walnut_core::repo::Repository;
    use walnut_sqlite::SqliteRepo;
    use walnut_tui::cli::{Cli, Commands};
    use walnut_tui::cli_handler::handle_command;
    use walnut_tui::config::AppConfig;

    // Verify clap parsing
    let cli_acc = Cli::try_parse_from(["walnut", "account", "delete", "Cash"]).expect("parse account delete");
    assert!(matches!(cli_acc.command, Some(Commands::Account(_))));

    let cli_cat = Cli::try_parse_from(["walnut", "category", "delete", "Food"]).expect("parse category delete");
    assert!(matches!(cli_cat.command, Some(Commands::Category(_))));

    let cli_comp = Cli::try_parse_from(["walnut", "completions", "zsh"]).expect("parse completions");
    assert!(matches!(cli_comp.command, Some(Commands::Completions(_))));

    // Verify handle_command executes deletions in SQLite database
    let tmp = std::env::temp_dir().join(format!("walnut_test_cli_{}.db", chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)));
    {
        let mut repo = SqliteRepo::open(&tmp).unwrap();
        populate(&mut repo, demo_today(), 7).unwrap();
    }

    let mut cfg = AppConfig::default();
    let repo1 = Box::new(SqliteRepo::open(&tmp).unwrap());
    let accounts_before = repo1.accounts().unwrap().len();
    handle_command(cli_acc.command.unwrap(), repo1, None, &mut cfg, None).expect("run account delete");

    let repo2 = Box::new(SqliteRepo::open(&tmp).unwrap());
    assert_eq!(repo2.accounts().unwrap().len(), accounts_before - 1);

    let cats_before = repo2.categories().unwrap().len();
    handle_command(cli_cat.command.unwrap(), repo2, None, &mut cfg, None).expect("run category delete");

    let repo3 = Box::new(SqliteRepo::open(&tmp).unwrap());
    assert_eq!(repo3.categories().unwrap().len(), cats_before - 1);

    let _ = std::fs::remove_file(&tmp);
}

#[test]
fn accounts_and_categories_footer_hints_have_no_generic_add() {
    let mut app = app();

    // Accounts tab (Tab 3)
    app.on_msg(press(KeyCode::Char('3')));
    assert_eq!(app.tab, Tab::Accounts);
    let screen_acc = screen(&mut app);
    assert!(screen_acc.contains("a add account"), "accounts page should show 'a add account'");
    assert_eq!(screen_acc.matches("a add").count(), 1, "accounts page should have exactly one 'a add' hint");

    // Categories tab (Tab 4)
    app.on_msg(press(KeyCode::Char('4')));
    assert_eq!(app.tab, Tab::Categories);
    let screen_cat = screen(&mut app);
    assert!(screen_cat.contains("a add category"), "categories page should show 'a add category'");
    assert_eq!(screen_cat.matches("a add").count(), 1, "categories page should have exactly one 'a add' hint");
}

#[test]
fn privacy_mode_masks_amounts_and_toggles() {
    let mut app = app();
    // Default: privacy mode off
    assert!(!app.config.ui.privacy_mode);
    let screen_unmasked = screen(&mut app);
    assert!(screen_unmasked.contains("net worth $"));

    // Toggle privacy with F2
    app.on_msg(press(KeyCode::F(2)));
    assert!(app.config.ui.privacy_mode);
    let screen_masked = screen(&mut app);
    assert!(screen_masked.contains("••••••"), "screen should contain masked bullets");
    assert!(screen_masked.contains("net worth ••••••"));

    // Toggle back
    app.on_msg(press(KeyCode::F(2)));
    assert!(!app.config.ui.privacy_mode);
}

#[test]
fn cli_transfer_and_filtered_search() {
    use clap::Parser;
    use walnut_core::repo::{Repository, TxFilter};
    use walnut_sqlite::SqliteRepo;
    use walnut_tui::cli::{Cli, Commands};
    use walnut_tui::cli_handler::handle_command;
    use walnut_tui::config::AppConfig;

    let cli_tx = Cli::try_parse_from([
        "walnut", "transfer",
        "--from", "Checking",
        "--to", "Savings",
        "--amount", "150.00",
        "--note", "Savings allocation",
        "--fee", "2.50",
        "--fee-category", "Bank Fees",
    ]).expect("parse transfer");
    assert!(matches!(cli_tx.command, Some(Commands::Transfer(_))));

    let cli_search = Cli::try_parse_from([
        "walnut", "search", "Netflix",
        "--flow", "expense",
        "--account", "Checking",
    ]).expect("parse search");
    assert!(matches!(cli_search.command, Some(Commands::Search(_))));

    let tmp = std::env::temp_dir().join(format!("walnut_test_xfer_{}.db", chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)));
    {
        let mut repo = SqliteRepo::open(&tmp).unwrap();
        populate(&mut repo, demo_today(), 7).unwrap();
        repo.add_category(walnut_core::model::NewCategory {
            name: "Bank Fees".into(), parent: None, flow: walnut_core::model::Flow::Expense,
            icon: walnut_core::model::Icon::new("$", '$', '$'), color: walnut_core::model::Rgb(10, 20, 30), archived: false,
        }).unwrap();
    }

    let mut cfg = AppConfig::default();
    let repo1 = Box::new(SqliteRepo::open(&tmp).unwrap());
    let txs_before = repo1.transactions(&TxFilter::default()).unwrap().len();

    handle_command(cli_tx.command.unwrap(), repo1, None, &mut cfg, None).expect("run transfer");

    let repo2 = Box::new(SqliteRepo::open(&tmp).unwrap());
    let txs_after = repo2.transactions(&TxFilter::default()).unwrap().len();
    assert_eq!(txs_after, txs_before + 3, "transfer should create two legs plus fee expense");
    let fee = repo2.transactions(&TxFilter::default()).unwrap().into_iter().find(|t| t.tags.iter().any(|tag| tag == "transfer-fee")).unwrap();
    assert_eq!(fee.amount.minor(), -250);
    assert_eq!(fee.category.and_then(|id| repo2.categories().unwrap().into_iter().find(|c| c.id == id).map(|c| c.name)), Some("Bank Fees".into()));

    let before_invalid = txs_after;
    let invalid_transfer = Cli::try_parse_from([
        "walnut", "transfer", "--from", "Checking", "--to", "Savings", "--amount", "50.00", "--fee", "not-money",
    ]).unwrap();
    let invalid_result = handle_command(invalid_transfer.command.unwrap(), Box::new(SqliteRepo::open(&tmp).unwrap()), None, &mut cfg, None);
    assert!(invalid_result.is_err());
    let after_rejection = SqliteRepo::open(&tmp).unwrap().transactions(&TxFilter::default()).unwrap().len();
    assert_eq!(after_rejection, before_invalid, "invalid fee input must not create partial transfer entries");

    let repo3 = Box::new(SqliteRepo::open(&tmp).unwrap());
    handle_command(cli_search.command.unwrap(), repo3, None, &mut cfg, None).expect("run filtered search");

    // Test category learn CLI command
    let cli_learn = Cli::try_parse_from(["walnut", "category", "learn", "--limit", "5"]).expect("parse category learn");
    assert!(matches!(cli_learn.command, Some(Commands::Category(_))));
    let repo4 = Box::new(SqliteRepo::open(&tmp).unwrap());
    handle_command(cli_learn.command.unwrap(), repo4, None, &mut cfg, None).expect("run category learn");

    let _ = std::fs::remove_file(&tmp);
}

#[test]
fn cli_can_skip_and_postpone_recurring_occurrences() {
    use clap::Parser;
    use walnut_core::model::{NewTransaction, TxKind, TxStatus};
    use walnut_core::recurrence::Recurrence;
    use walnut_core::repo::{Repository, TxFilter};
    use walnut_sqlite::SqliteRepo;
    use walnut_tui::cli::Cli;
    use walnut_tui::cli_handler::handle_command;
    use walnut_tui::config::AppConfig;

    let tmp = std::env::temp_dir().join(format!("walnut_occurrence_{}.db", chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)));
    let start = chrono::NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
    {
        let mut repo = SqliteRepo::open(&tmp).unwrap();
        let account = repo.add_account(walnut_core::repo::testing::sample_account("Checking", walnut_core::Currency::USD)).unwrap();
        repo.add_transaction(NewTransaction {
            account: account.id, category: None, title: "Monthly rent".into(), note: String::new(),
            amount: walnut_core::Money::from_minor(-10_000, walnut_core::Currency::USD), date: start,
            kind: TxKind::Repeating, status: TxStatus::Paid, rate_to_base: None,
            recurrence: Some(Recurrence::monthly(start)), tags: vec![], goal: None,
        }).unwrap();
    }
    let mut cfg = AppConfig::default();
    let skip = Cli::try_parse_from(["walnut", "recurring", "skip", "Monthly rent", "--date", "2026-02-01"]).unwrap();
    handle_command(skip.command.unwrap(), Box::new(SqliteRepo::open(&tmp).unwrap()), None, &mut cfg, None).unwrap();
    let postpone = Cli::try_parse_from(["walnut", "recurring", "postpone", "Monthly rent", "--date", "2026-03-01", "--to", "2026-03-08"]).unwrap();
    handle_command(postpone.command.unwrap(), Box::new(SqliteRepo::open(&tmp).unwrap()), None, &mut cfg, None).unwrap();

    let mut repo = SqliteRepo::open(&tmp).unwrap();
    assert_eq!(walnut_core::scheduler::materialize_recurring(&mut repo, chrono::NaiveDate::from_ymd_opt(2026, 3, 2).unwrap()).unwrap(), 0);
    let entries = repo.transactions(&TxFilter::default()).unwrap();
    assert!(!entries.iter().any(|tx| tx.date == chrono::NaiveDate::from_ymd_opt(2026, 2, 1).unwrap()));
    assert!(entries.iter().any(|tx| tx.date == chrono::NaiveDate::from_ymd_opt(2026, 3, 8).unwrap() && tx.recurrence.is_none()));
    assert_eq!(entries.iter().filter(|tx| tx.recurrence.is_some()).count(), 1);

    let mut repo = SqliteRepo::open(&tmp).unwrap();
    assert_eq!(walnut_core::scheduler::materialize_recurring(&mut repo, chrono::NaiveDate::from_ymd_opt(2026, 4, 1).unwrap()).unwrap(), 1);
    let already_materialized = Cli::try_parse_from(["walnut", "recurring", "skip", "Monthly rent", "--date", "2026-04-01"]).unwrap();
    assert!(handle_command(already_materialized.command.unwrap(), Box::new(SqliteRepo::open(&tmp).unwrap()), None, &mut cfg, None).is_err());
    let count_after_rejection = SqliteRepo::open(&tmp).unwrap().transactions(&TxFilter::default()).unwrap().len();
    assert_eq!(count_after_rejection, 3, "rejecting an existing occurrence must not alter the schedule");
    let _ = std::fs::remove_file(&tmp);
}

#[test]
fn tui_transfer_form_creates_paired_transactions() {
    let mut app = app();
    let xfer_cat = app.repo.add_category(walnut_core::model::NewCategory {
        name: "Transfers".into(),
        parent: None,
        flow: walnut_core::model::Flow::Transfer,
        icon: walnut_core::model::Icon::new("⇄", '⇄', '⇄'),
        color: walnut_core::model::Rgb::from_hex("#7a889b").unwrap(),
        archived: false,
    }).expect("add transfer category").id;
    let fee_cat = app.repo.add_category(walnut_core::model::NewCategory {
        name: "Selected Fees".into(), parent: None, flow: walnut_core::model::Flow::Expense,
        icon: walnut_core::model::Icon::new("$", '$', '$'), color: walnut_core::model::Rgb(20, 30, 40), archived: false,
    }).expect("add fee category").id;
    app.reload();

    let before = app.data.transactions.len();
    app.on_msg(press(KeyCode::Char('a')));
    let Overlay::Form(ref mut form) = app.overlay else { panic!("form not open") };
    form.category = Some(xfer_cat);
    form.category_auto = false;
    form.amount.set("250.00");
    form.transfer_fee.set("3.00");
    form.transfer_fee_category = app.data.categories.iter().filter(|c| c.flow == walnut_core::model::Flow::Expense).position(|c| c.id == fee_cat).unwrap();
    form.title.set("Savings Deposit");
    assert_ne!(form.account, form.transfer_account);

    app.on_msg(press(KeyCode::Enter));
    assert!(matches!(app.overlay, Overlay::None), "form should close on save");
    assert_eq!(app.data.transactions.len(), before + 3, "saving transfer form should create both legs and fee expense");
    let fee = app.data.transactions.iter().find(|t| t.tags.iter().any(|tag| tag == "transfer-fee")).unwrap();
    assert_eq!(fee.amount.minor(), -300);
    assert_eq!(fee.category, Some(fee_cat));
    app.on_msg(press(KeyCode::Char('u')));
    assert_eq!(app.data.transactions.len(), before, "undo should remove all three entries in the transfer batch");
}

#[test]
fn theme_loaded_from_file_and_custom_themes_discoverable() {
    use ratatui::style::Color;
    use walnut_tui::theme::Theme;

    // Verify kaladin-sylphrena theme colors from file
    let ks = Theme::load("kaladin-sylphrena");
    assert_eq!(ks.name, "kaladin-sylphrena");
    assert_eq!(ks.bg, Color::Rgb(15, 23, 42));       // Kholinar Navy
    assert_eq!(ks.surface, Color::Rgb(30, 41, 59));  // Stormblessed Charcoal
    assert_eq!(ks.accent, Color::Rgb(0, 229, 255));   // Honorspren Luminous Cyan
    assert_eq!(ks.good, Color::Rgb(56, 189, 248));    // Radiant Syl Blue
    assert_eq!(ks.bad, Color::Rgb(153, 27, 27));      // Shash Brand Crimson
    assert_eq!(ks.selection_bg, Color::Rgb(29, 78, 216)); // Bridge Four Cobalt

    // Verify custom theme created after the fact
    let custom_path = std::env::temp_dir().join(format!("test_custom_theme_{}.toml", chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)));
    let custom_toml = r##"
name = "cyber-test"
bg = "#010203"
surface = "#111213"
border = "#212223"
text = "#313233"
muted = "#414243"
accent = "#FF00FF"
good = "#00FF00"
warn = "#FFFF00"
bad = "#FF0000"
income = "#00FF00"
expense = "#FF0000"
selection_bg = "#123456"
colour = true
"##;
    std::fs::write(&custom_path, custom_toml).expect("write custom theme file");

    let loaded_from_path = Theme::from_file(&custom_path).expect("parse custom theme from file");
    assert_eq!(loaded_from_path.name, "cyber-test");
    assert_eq!(loaded_from_path.bg, Color::Rgb(1, 2, 3));
    assert_eq!(loaded_from_path.accent, Color::Rgb(255, 0, 255));
    assert_eq!(loaded_from_path.selection_bg, Color::Rgb(18, 52, 86));

    // Also test loading directly via string path
    let loaded_via_load = Theme::load(custom_path.to_str().unwrap());
    assert_eq!(loaded_via_load.name, "cyber-test");
    assert_eq!(loaded_via_load.bg, Color::Rgb(1, 2, 3));

    let _ = std::fs::remove_file(&custom_path);
}

#[test]
fn cli_theme_commands_work() {
    use clap::Parser;
    use walnut_core::repo::MemoryRepo;
    use walnut_tui::cli::{Cli, Commands};
    use walnut_tui::cli_handler::handle_command;
    use walnut_tui::config::AppConfig;

    let cli_list = Cli::try_parse_from(["walnut", "theme", "list"]).expect("parse theme list");
    assert!(matches!(cli_list.command, Some(Commands::Theme(_))));

    let mut cfg = AppConfig::default();
    let config_path = isolated_config_path("theme");
    let repo1 = Box::new(MemoryRepo::new());
    handle_command(cli_list.command.unwrap(), repo1, None, &mut cfg, Some(&config_path)).expect("run theme list");

    let cli_install = Cli::try_parse_from(["walnut", "theme", "install"]).expect("parse theme install");
    let repo2 = Box::new(MemoryRepo::new());
    handle_command(cli_install.command.unwrap(), repo2, None, &mut cfg, Some(&config_path)).expect("run theme install");

    let cli_set = Cli::try_parse_from(["walnut", "theme", "set", "kaladin-sylphrena"]).expect("parse theme set");
    let repo3 = Box::new(MemoryRepo::new());
    handle_command(cli_set.command.unwrap(), repo3, None, &mut cfg, Some(&config_path)).expect("run theme set");
    assert_eq!(cfg.general.theme.as_deref(), Some("kaladin-sylphrena"));
    assert!(config_path.with_file_name("themes").join("dark.toml").exists());
    assert!(config_path.exists());
    let _ = std::fs::remove_dir_all(config_path.parent().unwrap());
}

#[test]
fn cli_settings_command_print_get_set() {
    use clap::Parser;
    use walnut_core::repo::MemoryRepo;
    use walnut_tui::cli::{Cli, Commands};
    use walnut_tui::cli_handler::handle_command;
    use walnut_tui::config::AppConfig;

    // Test --print flag
    let cli_print = Cli::try_parse_from(["walnut", "settings", "--print"]).expect("parse settings print");
    assert!(matches!(cli_print.command, Some(Commands::Settings(_))));

    let mut cfg = AppConfig::default();
    let config_path = isolated_config_path("settings");
    let repo1 = Box::new(MemoryRepo::new());
    handle_command(cli_print.command.unwrap(), repo1, None, &mut cfg, Some(&config_path)).expect("run settings print");

    // Test --set key=value
    let cli_set_flow = Cli::try_parse_from(["walnut", "settings", "--set", "default_flow=investment"]).expect("parse settings set flow");
    let repo2 = Box::new(MemoryRepo::new());
    handle_command(cli_set_flow.command.unwrap(), repo2, None, &mut cfg, Some(&config_path)).expect("run settings set flow");
    assert_eq!(cfg.general.default_flow.as_deref(), Some("investment"));

    let cli_set_date = Cli::try_parse_from(["walnut", "settings", "--set", "date_format=DD/MM/YYYY"]).expect("parse settings set date");
    let repo3 = Box::new(MemoryRepo::new());
    handle_command(cli_set_date.command.unwrap(), repo3, None, &mut cfg, Some(&config_path)).expect("run settings set date");
    assert_eq!(cfg.formatting.date_format, "DD/MM/YYYY");

    let cli_set_fiscal = Cli::try_parse_from(["walnut", "settings", "--set", "fiscal_year_start=4"]).expect("parse settings set fiscal");
    let repo4 = Box::new(MemoryRepo::new());
    handle_command(cli_set_fiscal.command.unwrap(), repo4, None, &mut cfg, Some(&config_path)).expect("run settings set fiscal");
    assert_eq!(cfg.general.fiscal_year_start, Some(4));

    let cli_set_tags = Cli::try_parse_from(["walnut", "settings", "--set", "default_tags=tax,travel,groceries"]).expect("parse settings set tags");
    let repo_tags = Box::new(MemoryRepo::new());
    handle_command(cli_set_tags.command.unwrap(), repo_tags, None, &mut cfg, Some(&config_path)).expect("run settings set tags");
    assert_eq!(cfg.general.default_tags, Some(vec!["tax".into(), "travel".into(), "groceries".into()]));

    // Test --get key
    let cli_get_flow = Cli::try_parse_from(["walnut", "settings", "--get", "default_flow"]).expect("parse settings get flow");
    let repo5 = Box::new(MemoryRepo::new());
    handle_command(cli_get_flow.command.unwrap(), repo5, None, &mut cfg, Some(&config_path)).expect("run settings get flow");

    let cli_get_tags = Cli::try_parse_from(["walnut", "settings", "--get", "default_tags"]).expect("parse settings get tags");
    let repo_get_tags = Box::new(MemoryRepo::new());
    handle_command(cli_get_tags.command.unwrap(), repo_get_tags, None, &mut cfg, Some(&config_path)).expect("run settings get tags");

    // Test plain walnut settings (in test environment, CARGO_PKG_NAME is present so prints summary)
    let cli_plain = Cli::try_parse_from(["walnut", "settings"]).expect("parse plain settings");
    let repo6 = Box::new(MemoryRepo::new());
    handle_command(cli_plain.command.unwrap(), repo6, None, &mut cfg, Some(&config_path)).expect("run plain settings");
    assert!(config_path.exists());
    let _ = std::fs::remove_dir_all(config_path.parent().unwrap());
}

#[test]
fn settings_tab_interactive_row_cycling_all_rows() {
    let mut app = app();
    app.tab = Tab::Settings;
    app.settings_sel = 0; // Theme row

    // Verify initial theme
    let initial_theme = app.data.settings.theme.clone();
    app.on_msg(press(KeyCode::Right));
    assert_ne!(app.data.settings.theme, initial_theme, "cycling theme should change theme");

    // Row 1: Base currency
    app.settings_sel = 1;
    let initial_cur = app.data.settings.base_currency;
    app.on_msg(press(KeyCode::Right));
    assert_ne!(app.data.settings.base_currency, initial_cur, "cycling currency should change currency");

    // Row 2: Icon style
    app.settings_sel = 2;
    let initial_icon = app.data.settings.icon_style;
    app.on_msg(press(KeyCode::Right));
    assert_ne!(app.data.settings.icon_style, initial_icon, "cycling icon style should change style");

    // Row 6: Default flow
    app.settings_sel = 6;
    let initial_flow = app.config.general.default_flow.clone();
    app.on_msg(press(KeyCode::Right));
    assert_ne!(app.config.general.default_flow, initial_flow, "cycling flow should change default_flow");

    // Row 7: Date format
    app.settings_sel = 7;
    let initial_fmt = app.config.formatting.date_format.clone();
    app.on_msg(press(KeyCode::Right));
    assert_ne!(app.config.formatting.date_format, initial_fmt, "cycling date format should change date_format");

    // Row 8: Privacy mode
    app.settings_sel = 8;
    let initial_privacy = app.config.ui.privacy_mode;
    app.on_msg(press(KeyCode::Right));
    assert_ne!(app.config.ui.privacy_mode, initial_privacy, "cycling privacy should toggle privacy");

    // Row 9: Archived accounts
    app.settings_sel = 9;
    let initial_archived = app.config.ui.show_archived_accounts;
    app.on_msg(press(KeyCode::Right));
    assert_ne!(app.config.ui.show_archived_accounts, initial_archived, "cycling archived should toggle show_archived_accounts");

    // Row 10: Fiscal year start
    app.settings_sel = 10;
    let initial_fiscal = app.config.general.fiscal_year_start.unwrap_or(1);
    app.on_msg(press(KeyCode::Right));
    let new_fiscal = app.config.general.fiscal_year_start.unwrap_or(1);
    assert_ne!(new_fiscal, initial_fiscal, "cycling fiscal year should change month");

    // Test that the screen renders the interactive settings page
    let s = screen(&mut app);
    assert!(s.contains("Settings"), "screen should contain Settings header");
    assert!(s.contains("Base currency"), "screen should contain Base currency row");
    assert!(s.contains("Exchange rates"), "screen should contain Exchange rates");
}

#[test]
fn starter_template_seeds_clean_accounts_and_categories_without_transactions() {
    use walnut_core::Currency;
    use walnut_core::repo::{MemoryRepo, Repository, TxFilter};
    use walnut_core::sample::{demo_today, seed_starter_template};

    let mut repo = MemoryRepo::new();
    seed_starter_template(&mut repo, Currency::EUR, demo_today()).expect("seed starter template");

    // Paused recurring templates seeded (all upcoming with future dates, zero paid/historical transactions)
    let txs = repo.transactions(&TxFilter::default()).expect("get txs");
    assert_eq!(txs.len(), 4, "starter template should have 4 recurring template placeholders");
    for tx in &txs {
        assert_eq!(tx.status, walnut_core::model::TxStatus::Upcoming);
        assert!(tx.recurrence.is_some());
        assert!(!tx.tags.is_empty());
    }

    // Accounts seeded in EUR
    let accounts = repo.accounts().expect("get accounts");
    assert_eq!(accounts.len(), 5, "starter template should have 5 accounts");
    for acc in &accounts {
        assert_eq!(acc.currency, Currency::EUR);
        assert_eq!(acc.opening_balance.minor(), 0);
    }
    let names: Vec<&str> = accounts.iter().map(|a| a.name.as_str()).collect();
    assert!(names.contains(&"Checking"));
    assert!(names.contains(&"Savings"));
    assert!(names.contains(&"Credit Card"));
    assert!(names.contains(&"Cash"));
    assert!(names.contains(&"Investments"));

    // Categories seeded (including transfer and investment)
    let categories = repo.categories().expect("get categories");
    assert!(categories.len() >= 15);
    assert!(categories.iter().any(|c| c.flow == walnut_core::model::Flow::Transfer));
    assert!(categories.iter().any(|c| c.flow == walnut_core::model::Flow::Investment));

    // Starter budget allocations (AllSpending + Category-scoped)
    let budgets = repo.budgets().expect("get budgets");
    assert_eq!(budgets.len(), 3);
    let b_names: Vec<&str> = budgets.iter().map(|b| b.name.as_str()).collect();
    assert!(b_names.contains(&"Monthly Spending"));
    assert!(b_names.contains(&"Groceries & Dining"));
    assert!(b_names.contains(&"Fun & Entertainment"));

    // Starter goal templates (Saving + Debt / Loan payoff)
    let goals = repo.goals().expect("get goals");
    assert_eq!(goals.len(), 2);
    let g_names: Vec<&str> = goals.iter().map(|g| g.name.as_str()).collect();
    assert!(g_names.contains(&"Emergency Fund"));
    assert!(g_names.contains(&"Credit Card Paydown"));
    assert!(goals.iter().any(|g| g.kind == walnut_core::model::GoalKind::Loan));
    assert!(goals.iter().any(|g| g.kind == walnut_core::model::GoalKind::Saving));

    // Base currency saved
    let settings = repo.settings().expect("get settings");
    assert_eq!(settings.base_currency, Currency::EUR);
}

#[test]
fn transfer_shortcut_opens_transfer_form() {
    let mut app = app();
    app.on_msg(press(KeyCode::Char('T')));
    let Overlay::Form(form) = &app.overlay else { panic!("T did not open form") };
    assert_eq!(form.kind, walnut_tui::form::FormKind::Transfer);
    assert!(form.is_transfer(&app.data));
    assert!(form.title.value().starts_with("Transfer to "));
    let text = screen(&mut app);
    assert!(text.contains("(●) Transfer"));
    assert!(text.contains("Transfer to"));
}

#[test]
fn kind_is_locked_from_left_right_and_autofills_from_category() {
    let mut app = app();
    // Ensure we have an Income category and a parent+subcategory pair to cycle through.
    let food = app.repo.add_category(walnut_core::model::NewCategory {
        name: "Food".into(),
        icon: walnut_core::model::Icon::new("🍔", 'F', 'F'),
        color: walnut_core::model::Rgb(200, 100, 50),
        flow: walnut_core::model::Flow::Expense,
        parent: None,
        archived: false,
    }).unwrap();
    let coffee = app.repo.add_category(walnut_core::model::NewCategory {
        name: "Coffee".into(),
        icon: walnut_core::model::Icon::new("☕", 'C', 'C'),
        color: walnut_core::model::Rgb(150, 100, 50),
        flow: walnut_core::model::Flow::Expense,
        parent: Some(food.id),
        archived: false,
    }).unwrap();
    let salary = app.repo.add_category(walnut_core::model::NewCategory {
        name: "Salary".into(),
        icon: walnut_core::model::Icon::new("💰", '$', '$'),
        color: walnut_core::model::Rgb(50, 180, 100),
        flow: walnut_core::model::Flow::Income,
        parent: None,
        archived: false,
    }).unwrap();
    app.data = walnut_tui::data::Dataset::load(app.repo.as_ref(), app.data.today).unwrap();

    app.on_msg(press(KeyCode::Char('a')));
    // Initially on Amount; move up to Kind
    app.on_msg(press(KeyCode::BackTab)); // Account
    app.on_msg(press(KeyCode::BackTab)); // Kind

    // Left/Right/Space on Kind must NOT change form.kind
    app.on_msg(press(KeyCode::Right));
    app.on_msg(press(KeyCode::Char(' ')));
    let Overlay::Form(form) = &app.overlay else { panic!("expected form") };
    assert_eq!(form.field, walnut_tui::form::Field::Kind);
    assert_eq!(form.kind, walnut_tui::form::FormKind::Expense);

    // Move to Category and cycle until Salary (Income) is selected -> kind autofills to Income
    for _ in 0..5 {
        app.on_msg(press(KeyCode::Tab));
    }
    let Overlay::Form(form) = &app.overlay else { panic!("expected form") };
    assert_eq!(form.field, walnut_tui::form::Field::Category);

    for _ in 0..app.data.categories.len() + 2 {
        app.on_msg(press(KeyCode::Right));
        let Overlay::Form(f) = &app.overlay else { panic!("expected form") };
        if f.category == Some(salary.id) {
            break;
        }
    }
    let Overlay::Form(form) = &app.overlay else { panic!("expected form") };
    assert_eq!(form.category, Some(salary.id));
    assert_eq!(form.kind, walnut_tui::form::FormKind::Income);
    assert!(!form.expense);

    // Cycle to Food (Expense), then move to Subcategory and select Coffee
    for _ in 0..app.data.categories.len() + 2 {
        app.on_msg(press(KeyCode::Right));
        let Overlay::Form(f) = &app.overlay else { panic!("expected form") };
        if f.category == Some(food.id) {
            break;
        }
    }
    let Overlay::Form(form) = &app.overlay else { panic!("expected form") };
    assert_eq!(form.category, Some(food.id));
    assert_eq!(form.kind, walnut_tui::form::FormKind::Expense);

    app.on_msg(press(KeyCode::Tab)); // Subcategory
    app.on_msg(press(KeyCode::Right));
    let Overlay::Form(form) = &app.overlay else { panic!("expected form") };
    assert_eq!(form.field, walnut_tui::form::Field::Subcategory);
    assert_eq!(form.category, Some(coffee.id));
    assert_eq!(form.selected_parent_category(&app.data).map(|c| c.id), Some(food.id));
    assert_eq!(form.selected_subcategory(&app.data).map(|c| c.id), Some(coffee.id));

    // Close and verify editing an existing transaction with a subcategory preserves parent/sub/kind
    app.on_msg(press(KeyCode::Esc));
    let acct = app.data.accounts.first().unwrap().id;
    let tx = app.repo.add_transaction(walnut_core::model::NewTransaction {
        account: acct,
        category: Some(coffee.id),
        title: "Morning latte".into(),
        amount: walnut_core::money::Money::from_minor(-450, app.data.settings.base_currency),
        date: app.data.today,
        note: String::new(),
        recurrence: None,
        goal: None,
        tags: vec![],
        kind: walnut_core::model::TxKind::Normal,
        status: walnut_core::model::TxStatus::Paid,
        rate_to_base: None,
    }).unwrap();
    app.data = walnut_tui::data::Dataset::load(app.repo.as_ref(), app.data.today).unwrap();

    // Filter Transactions to "Morning latte" and edit it ('e')
    app.on_msg(press(KeyCode::Char('/')));
    type_text(&mut app, "Morning latte");
    app.on_msg(press(KeyCode::Enter));
    app.on_msg(press(KeyCode::Char('e')));
    let Overlay::Form(edit_form) = &app.overlay else { panic!("expected edit form") };
    assert_eq!(edit_form.editing.as_ref().map(|t| t.id), Some(tx.id));
    assert_eq!(edit_form.selected_parent_category(&app.data).map(|c| c.id), Some(food.id));
    assert_eq!(edit_form.selected_subcategory(&app.data).map(|c| c.id), Some(coffee.id));
    assert_eq!(edit_form.kind, walnut_tui::form::FormKind::Expense);
}

#[test]
fn executing_transfer_creates_both_withdrawal_and_deposit() {
    let mut app = app();
    let before = app.data.transactions.len();
    app.on_msg(press(KeyCode::Char('T')));
    assert!(matches!(app.overlay, Overlay::Form(_)));

    // Form starts on Field::Amount
    type_text(&mut app, "500.00");
    app.on_msg(press(KeyCode::Enter));

    assert!(matches!(app.overlay, Overlay::None), "valid transfer form should close on save");
    assert_eq!(app.data.transactions.len(), before + 2, "a paired transfer should add two transactions");

    // Verify the latest two transactions are the withdrawal and deposit
    let txs = &app.data.transactions;
    let withdrawal = txs.iter().find(|t| t.title.starts_with("Transfer to") && t.amount.minor() == -50000).expect("withdrawal tx");
    let deposit = txs.iter().find(|t| t.title.starts_with("Transfer from") && t.amount.minor() == 50000).expect("deposit tx");

    assert_eq!(withdrawal.kind, walnut_core::model::TxKind::Transfer);
    assert_eq!(deposit.kind, walnut_core::model::TxKind::Transfer);
    assert_ne!(withdrawal.account, deposit.account);
    assert!(withdrawal.tags.iter().any(|t| t == "transfer"));
    assert!(deposit.tags.iter().any(|t| t == "transfer"));
}

#[test]
fn transfer_validation_fails_when_source_and_dest_account_are_same() {
    let mut app = app();
    app.on_msg(press(KeyCode::Char('T')));
    let Overlay::Form(ref mut form) = app.overlay else { panic!("expected form") };
    // Force transfer_account to match account
    form.transfer_account = form.account;
    type_text(&mut app, "100.00");
    app.on_msg(press(KeyCode::Enter));

    let Overlay::Form(ref form) = app.overlay else { panic!("form should stay open on validation failure") };
    assert_eq!(form.field, walnut_tui::form::Field::TransferTo);
    assert!(form.errors.0.iter().any(|e| e.field == "transfer_to"));
}

#[test]
fn recurring_filter_and_palette_commands() {
    let mut app = app();

    // Palette filter command
    app.on_msg(press(KeyCode::Char(':')));
    assert!(matches!(app.overlay, Overlay::Palette(_)));
    type_text(&mut app, "Recurring schedules");
    app.on_msg(press(KeyCode::Enter));

    assert_eq!(app.tx.filter, walnut_tui::app::FlowFilter::Recurring);
    assert_eq!(app.tab, Tab::Transactions);
    let visible = app.visible_txs();
    assert!(!visible.is_empty(), "sample data has recurring transactions");
    for t in visible {
        assert!(t.recurrence.is_some(), "all visible txs in recurring filter must have recurrence");
    }

    // Cycling filter loops through All -> Expense -> Income -> Upcoming -> Recurring -> Uncategorized -> ThisMonth -> Transfers -> All
    app.on_msg(press(KeyCode::Char('f')));
    assert_eq!(app.tx.filter, walnut_tui::app::FlowFilter::Uncategorized);
    app.on_msg(press(KeyCode::Char('f')));
    assert_eq!(app.tx.filter, walnut_tui::app::FlowFilter::ThisMonth);
    app.on_msg(press(KeyCode::Char('f')));
    assert_eq!(app.tx.filter, walnut_tui::app::FlowFilter::Transfers);
    app.on_msg(press(KeyCode::Char('f')));
    assert_eq!(app.tx.filter, walnut_tui::app::FlowFilter::All);
    app.on_msg(press(KeyCode::Char('f')));
    assert_eq!(app.tx.filter, walnut_tui::app::FlowFilter::Expense);
    app.on_msg(press(KeyCode::Char('f')));
    assert_eq!(app.tx.filter, walnut_tui::app::FlowFilter::Income);
    app.on_msg(press(KeyCode::Char('f')));
    assert_eq!(app.tx.filter, walnut_tui::app::FlowFilter::Upcoming);
    app.on_msg(press(KeyCode::Char('f')));
    assert_eq!(app.tx.filter, walnut_tui::app::FlowFilter::Recurring);
}

#[test]
fn editing_recurring_transaction_preserves_past_occurrences_with_old_amount() {
    use walnut_core::model::{NewTransaction, TxKind, TxStatus};
    use walnut_core::money::Money;
    use walnut_core::recurrence::Recurrence;
    use chrono::NaiveDate;

    let mut app = app();
    app.tab = Tab::Transactions;
    let acct = app.data.accounts[0].id;
    let base = app.data.settings.base_currency;

    // Add a monthly recurring rent transaction starting 2026-01-01 for $1000
    let start_date = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
    let initial_rent = NewTransaction {
        account: acct,
        category: None,
        title: "Apartment Rent".into(),
        note: "Old rent rate".into(),
        amount: Money::from_minor(-100000, base),
        date: start_date,
        kind: TxKind::Normal,
        status: TxStatus::Paid,
        rate_to_base: None,
        recurrence: Some(Recurrence::monthly(start_date)),
        tags: vec![],
        goal: None,
    };
    let rent_tx = app.repo.add_transaction(initial_rent).expect("add rent tx");
    app.reload();

    // Select this recurring transaction
    let idx = app.visible_txs().iter().position(|t| t.id == rent_tx.id).expect("find rent tx");
    app.tx.table.select(Some(idx));

    // Open edit form
    app.on_msg(press(KeyCode::Char('e')));
    let Overlay::Form(ref mut form) = app.overlay else { panic!("expected form") };
    assert_eq!(form.recurrence, walnut_tui::form::RecurrenceFreq::Monthly);

    // Change amount to 1200.00 and effective date to 2026-06-01
    form.amount = walnut_tui::widgets::input::InputState::new("1200.00");
    form.date = walnut_tui::widgets::input::InputState::new("2026-06-01");
    app.on_msg(press(KeyCode::Enter));

    assert!(matches!(app.overlay, Overlay::None), "form should close on save");

    // All previous months (Jan, Feb, Mar, Apr, May 2026) must now exist in transactions at $1000 with recurrence: None
    let all_rent_txs: Vec<_> = app.data.transactions.iter().filter(|t| t.title == "Apartment Rent").collect();
    // 5 historical months + 1 updated schedule starting in June = 6 transactions
    assert_eq!(all_rent_txs.len(), 6);

    let jan = all_rent_txs.iter().find(|t| t.date == NaiveDate::from_ymd_opt(2026, 1, 1).unwrap()).unwrap();
    assert_eq!(jan.amount.minor(), -100000, "January rent should stay $1000");
    assert!(jan.recurrence.is_none(), "January rent should be a frozen one-off");

    let may = all_rent_txs.iter().find(|t| t.date == NaiveDate::from_ymd_opt(2026, 5, 1).unwrap()).unwrap();
    assert_eq!(may.amount.minor(), -100000, "May rent should stay $1000");
    assert!(may.recurrence.is_none(), "May rent should be a frozen one-off");

    let june = all_rent_txs.iter().find(|t| t.date == NaiveDate::from_ymd_opt(2026, 6, 1).unwrap()).unwrap();
    assert_eq!(june.amount.minor(), -120000, "June rent should be increased to $1200");
    assert!(june.recurrence.is_some(), "June rent should be the active recurring schedule");
    assert_eq!(june.id, rent_tx.id, "The original recurring transaction continues from the new date");
}

#[test]
fn cli_transfer_with_custom_title() {
    use clap::Parser;
    use walnut_core::repo::{Repository, TxFilter};
    use walnut_sqlite::SqliteRepo;
    use walnut_tui::cli::{Cli, Commands};
    use walnut_tui::cli_handler::handle_command;
    use walnut_tui::config::AppConfig;

    let tmp = std::env::temp_dir().join(format!("walnut_test_xfer_title_{}.db", chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)));
    {
        let mut repo = SqliteRepo::open(&tmp).unwrap();
        populate(&mut repo, demo_today(), 7).unwrap();
    }

    let cli_tx = Cli::try_parse_from([
        "walnut", "transfer",
        "--from", "Checking",
        "--to", "Savings",
        "--amount", "250.00",
        "--title", "Custom Monthly Savings Transfer",
    ]).expect("parse transfer with title");
    assert!(matches!(cli_tx.command, Some(Commands::Transfer(_))));

    let mut cfg = AppConfig::default();
    let repo1 = Box::new(SqliteRepo::open(&tmp).unwrap());
    handle_command(cli_tx.command.unwrap(), repo1, None, &mut cfg, None).expect("run transfer");

    let repo2 = Box::new(SqliteRepo::open(&tmp).unwrap());
    let txs = repo2.transactions(&TxFilter::default()).unwrap();
    let withdrawal = txs.iter().find(|t| t.title == "Custom Monthly Savings Transfer").expect("custom title withdrawal");
    assert_eq!(withdrawal.amount.minor(), -25000);
    assert_eq!(withdrawal.kind, walnut_core::model::TxKind::Transfer);

    let _ = std::fs::remove_file(&tmp);
}

#[test]
fn cli_add_with_repeat_and_search_recurring() {
    use clap::Parser;
    use walnut_core::repo::{Repository, TxFilter};
    use walnut_sqlite::SqliteRepo;
    use walnut_tui::cli::{Cli, Commands};
    use walnut_tui::cli_handler::handle_command;
    use walnut_tui::config::AppConfig;

    let tmp = std::env::temp_dir().join(format!("walnut_test_rec_add_{}.db", chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)));
    {
        let mut repo = SqliteRepo::open(&tmp).unwrap();
        populate(&mut repo, demo_today(), 7).unwrap();
    }

    let cli_add = Cli::try_parse_from([
        "walnut", "add", "Gym Membership", "-45.00",
        "--repeat", "monthly",
        "--account", "Checking",
    ]).expect("parse add with repeat");
    assert!(matches!(cli_add.command, Some(Commands::Add(_))));

    let mut cfg = AppConfig::default();
    let repo1 = Box::new(SqliteRepo::open(&tmp).unwrap());
    handle_command(cli_add.command.unwrap(), repo1, None, &mut cfg, None).expect("run add recurring");

    let repo2 = Box::new(SqliteRepo::open(&tmp).unwrap());
    let txs = repo2.transactions(&TxFilter::default()).unwrap();
    let gym = txs.iter().find(|t| t.title == "Gym Membership").expect("gym tx");
    assert!(gym.recurrence.is_some(), "gym tx must have recurrence");
    assert_eq!(gym.recurrence.unwrap().unit, walnut_core::recurrence::Unit::Month);

    // Search with --recurring flag
    let cli_search = Cli::try_parse_from([
        "walnut", "search", "Gym",
        "--recurring",
    ]).expect("parse search recurring");
    let repo3 = Box::new(SqliteRepo::open(&tmp).unwrap());
    handle_command(cli_search.command.unwrap(), repo3, None, &mut cfg, None).expect("run search recurring");

    let _ = std::fs::remove_file(&tmp);
}

#[test]
fn cli_recurring_commands_list_add_edit_materialize() {
    use clap::Parser;
    use walnut_core::repo::{Repository, TxFilter};
    use walnut_sqlite::SqliteRepo;
    use walnut_tui::cli::Cli;
    use walnut_tui::cli_handler::handle_command;
    use walnut_tui::config::AppConfig;

    let tmp = std::env::temp_dir().join(format!("walnut_test_recurring_crud_{}.db", chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)));
    {
        let mut repo = SqliteRepo::open(&tmp).unwrap();
        populate(&mut repo, demo_today(), 7).unwrap();
    }

    let mut cfg = AppConfig::default();

    // 1. List
    let cli_list = Cli::try_parse_from(["walnut", "recurring", "list"]).expect("parse recurring list");
    let repo1 = Box::new(SqliteRepo::open(&tmp).unwrap());
    handle_command(cli_list.command.unwrap(), repo1, None, &mut cfg, None).expect("run recurring list");

    // 2. Add recurring schedule
    let cli_add = Cli::try_parse_from([
        "walnut", "recurring", "add", "Cloud Hosting", "-80.00",
        "--repeat", "monthly",
        "--date", "2026-01-01",
    ]).expect("parse recurring add");
    let repo2 = Box::new(SqliteRepo::open(&tmp).unwrap());
    handle_command(cli_add.command.unwrap(), repo2, None, &mut cfg, None).expect("run recurring add");

    let repo3 = Box::new(SqliteRepo::open(&tmp).unwrap());
    let txs = repo3.transactions(&TxFilter::default()).unwrap();
    let cloud = txs.iter().find(|t| t.title == "Cloud Hosting").expect("cloud tx");
    assert_eq!(cloud.amount.minor(), -8000);
    assert!(cloud.recurrence.is_some());

    // 3. Edit recurring schedule (increase to $100 starting 2026-04-01)
    let cli_edit = Cli::try_parse_from([
        "walnut", "recurring", "edit", "Cloud Hosting",
        "--amount", "-100.00",
        "--date", "2026-04-01",
    ]).expect("parse recurring edit");
    let repo4 = Box::new(SqliteRepo::open(&tmp).unwrap());
    handle_command(cli_edit.command.unwrap(), repo4, None, &mut cfg, None).expect("run recurring edit");

    let repo5 = Box::new(SqliteRepo::open(&tmp).unwrap());
    let txs_after = repo5.transactions(&TxFilter::default()).unwrap();
    let cloud_txs: Vec<_> = txs_after.iter().filter(|t| t.title == "Cloud Hosting").collect();
    // 3 historical months (Jan, Feb, Mar) at $80 + 1 active schedule starting April at $100 = 4 txs
    assert_eq!(cloud_txs.len(), 4);

    let jan = cloud_txs.iter().find(|t| t.date == chrono::NaiveDate::from_ymd_opt(2026, 1, 1).unwrap()).unwrap();
    assert_eq!(jan.amount.minor(), -8000);
    assert!(jan.recurrence.is_none(), "historical occurrence is frozen");

    let apr = cloud_txs.iter().find(|t| t.date == chrono::NaiveDate::from_ymd_opt(2026, 4, 1).unwrap()).unwrap();
    assert_eq!(apr.amount.minor(), -10000);
    assert!(apr.recurrence.is_some(), "active recurring schedule starts April at new amount");

    // 4. Materialize
    let cli_mat = Cli::try_parse_from(["walnut", "recurring", "materialize", "--until", "2026-06-01"]).expect("parse recurring materialize");
    let repo6 = Box::new(SqliteRepo::open(&tmp).unwrap());
    handle_command(cli_mat.command.unwrap(), repo6, None, &mut cfg, None).expect("run recurring materialize");

    let _ = std::fs::remove_file(&tmp);
}

#[test]
fn cli_recurring_with_installments_count_and_end_date() {
    use clap::Parser;
    use walnut_core::repo::{Repository, TxFilter};
    use walnut_sqlite::SqliteRepo;
    use walnut_tui::cli::Cli;
    use walnut_tui::cli_handler::handle_command;
    use walnut_tui::config::AppConfig;

    let tmp = std::env::temp_dir().join(format!("walnut_test_rec_count_{}.db", chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)));
    {
        let mut repo = SqliteRepo::open(&tmp).unwrap();
        populate(&mut repo, demo_today(), 7).unwrap();
    }

    let mut cfg = AppConfig::default();

    // 1. Add recurring car payment with fixed installments count: 24 payments
    let cli_add = Cli::try_parse_from([
        "walnut", "recurring", "add", "Car Loan Installment", "-350.00",
        "--repeat", "monthly",
        "--date", "2026-01-01",
        "--count", "24",
    ]).expect("parse recurring add with count");
    let repo1 = Box::new(SqliteRepo::open(&tmp).unwrap());
    handle_command(cli_add.command.unwrap(), repo1, None, &mut cfg, None).expect("add car loan");

    let repo2 = Box::new(SqliteRepo::open(&tmp).unwrap());
    let txs = repo2.transactions(&TxFilter::default()).unwrap();
    let car = txs.iter().find(|t| t.title == "Car Loan Installment").expect("car loan tx");
    let rec = car.recurrence.expect("has recurrence");
    assert_eq!(rec.count(), Some(24));
    // 24 monthly installments starting 2026-01-01 ends at 2027-12-01
    assert_eq!(rec.end, Some(chrono::NaiveDate::from_ymd_opt(2027, 12, 1).unwrap()));

    // 2. Edit to clear end date (make it ongoing)
    let cli_edit = Cli::try_parse_from([
        "walnut", "recurring", "edit", "Car Loan Installment",
        "--clear-end",
    ]).expect("parse recurring edit clear end");
    let repo3 = Box::new(SqliteRepo::open(&tmp).unwrap());
    handle_command(cli_edit.command.unwrap(), repo3, None, &mut cfg, None).expect("clear end date");

    let repo4 = Box::new(SqliteRepo::open(&tmp).unwrap());
    let txs2 = repo4.transactions(&TxFilter::default()).unwrap();
    let car2 = txs2.iter().find(|t| t.title == "Car Loan Installment").unwrap();
    assert!(car2.recurrence.as_ref().unwrap().end.is_none());

    // 3. Edit with explicit end date
    let cli_edit_end = Cli::try_parse_from([
        "walnut", "recurring", "edit", "Car Loan Installment",
        "--end", "2028-06-30",
    ]).expect("parse recurring edit end date");
    let repo5 = Box::new(SqliteRepo::open(&tmp).unwrap());
    handle_command(cli_edit_end.command.unwrap(), repo5, None, &mut cfg, None).expect("set end date");

    let repo6 = Box::new(SqliteRepo::open(&tmp).unwrap());
    let txs3 = repo6.transactions(&TxFilter::default()).unwrap();
    let car3 = txs3.iter().find(|t| t.title == "Car Loan Installment").unwrap();
    assert_eq!(car3.recurrence.as_ref().unwrap().end, Some(chrono::NaiveDate::from_ymd_opt(2028, 6, 30).unwrap()));

    let _ = std::fs::remove_file(&tmp);
}

#[test]
fn forecast_toggle_on_dashboard_and_reports() {
    let mut app = app();
    assert_eq!(app.tab, Tab::Dashboard);
    assert!(!app.forecast_mode);

    // Press 'f' on Dashboard toggles forecast mode
    app.on_msg(press(KeyCode::Char('f')));
    assert!(app.forecast_mode);

    // Press 'f' again toggles back
    app.on_msg(press(KeyCode::Char('f')));
    assert!(!app.forecast_mode);

    // Switch to Reports tab ('7' in 1-based index)
    app.on_msg(press(KeyCode::Char('7')));
    assert_eq!(app.tab, Tab::Reports);

    // Press 'f' on Reports toggles forecast mode
    app.on_msg(press(KeyCode::Char('f')));
    assert!(app.forecast_mode);
}

#[test]
fn form_recurrence_end_installments_and_validation() {
    use walnut_tui::form::{Form, RecurrenceFreq};
    use walnut_tui::widgets::input::InputState;

    let app = app();
    let mut form = Form::new(&app.data);
    form.recurrence = RecurrenceFreq::Monthly;

    let start = chrono::NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();

    // 1. Empty string is ongoing (None)
    form.recurrence_end = InputState::new("");
    assert_eq!(form.parse_recurrence_end(start), Ok(None));

    // 2. Count like "24x"
    form.recurrence_end = InputState::new("24x");
    let res = form.parse_recurrence_end(start).unwrap();
    assert_eq!(res, Some(chrono::NaiveDate::from_ymd_opt(2027, 12, 1).unwrap()));

    // 3. Count like "12 installments"
    form.recurrence_end = InputState::new("12 installments");
    let res12 = form.parse_recurrence_end(start).unwrap();
    assert_eq!(res12, Some(chrono::NaiveDate::from_ymd_opt(2026, 12, 1).unwrap()));

    // 4. Explicit date YYYY-MM-DD
    form.recurrence_end = InputState::new("2026-06-30");
    assert_eq!(form.parse_recurrence_end(start), Ok(Some(chrono::NaiveDate::from_ymd_opt(2026, 6, 30).unwrap())));

    // 5. Date before start date fails
    form.recurrence_end = InputState::new("2025-12-31");
    assert!(form.parse_recurrence_end(start).is_err());

    // 6. Invalid input fails
    form.recurrence_end = InputState::new("invalid-date");
    assert!(form.parse_recurrence_end(start).is_err());
}

#[test]
fn quick_add_bar_prefills_transaction_form_and_autofills_kind() {
    let mut app = app();
    let acc1 = app.data.accounts.get(1).expect("second starter account").clone();
    let consulting = app.repo.add_category(walnut_core::model::NewCategory {
        name: "Consulting".into(),
        icon: walnut_core::model::Icon::new("💰", '$', '$'),
        color: walnut_core::model::Rgb(50, 180, 100),
        flow: walnut_core::model::Flow::Income,
        parent: None,
        archived: false,
    }).unwrap();
    app.data = walnut_tui::data::Dataset::load(app.repo.as_ref(), app.data.today).unwrap();

    // Press Shift+A to open Quick-Add bar
    app.on_msg(press(KeyCode::Char('A')));
    assert!(matches!(app.overlay, Overlay::QuickAdd(_)));
    let acc_tok = acc1.name.split_whitespace().next().unwrap();
    type_text(&mut app, &format!("1500 bonus @{acc_tok} #Consulting"));
    app.on_msg(press(KeyCode::Enter));

    let Overlay::Form(form) = &app.overlay else { panic!("expected Form opened from QuickAdd") };
    assert_eq!(form.amount.value(), "1500");
    assert_eq!(form.title.value(), "bonus");
    assert_eq!(form.category, Some(consulting.id));
    assert_eq!(form.kind, walnut_tui::form::FormKind::Income);
    assert_eq!(form.selected_account(&app.data).map(|a| a.id), Some(acc1.id));
}

#[test]
fn category_form_auto_suggests_and_filters_nerd_icons_live() {
    let mut app = app();
    app.on_msg(press(KeyCode::Char('4'))); // Categories tab
    app.on_msg(press(KeyCode::Char('a'))); // New Category form

    // Typing "Espresso" auto-suggests the Coffee Nerd glyph
    type_text(&mut app, "Espresso");
    let Overlay::CategoryForm(form) = &app.overlay else { panic!("expected CategoryForm") };
    assert!(form.nerd_auto);
    assert_eq!(form.nerd_icon.value(), "\u{f0f4}");

    // Tab to NerdIcon (Name -> Flow -> Icon -> NerdIcon)
    app.on_msg(press(KeyCode::Tab));
    app.on_msg(press(KeyCode::Tab));
    app.on_msg(press(KeyCode::Tab));
    let Overlay::CategoryForm(form) = &app.overlay else { panic!("expected CategoryForm") };
    assert_eq!(form.field, walnut_tui::form::CategoryField::NerdIcon);

    // Type keyword "uber" -> filters to Transport glyph
    type_text(&mut app, "uber");
    let Overlay::CategoryForm(form) = &app.overlay else { panic!("expected CategoryForm") };
    assert_eq!(form.nerd_query.value(), "uber");
    assert_eq!(form.nerd_icon.value(), "\u{f1b9}");

    // Submit and verify the saved category kept the selected Nerd glyph
    app.on_msg(press(KeyCode::Enter));
    let saved = app.data.categories.iter().find(|c| c.name == "Espresso").expect("Espresso category saved");
    assert_eq!(saved.icon.nerd, '\u{f1b9}');
}

#[test]
fn palette_scrolls_and_live_theme_picker_previews_and_reverts() {
    let mut app = app();
    let original_name = app.theme.name.clone();

    // Open palette and scroll down past the 12-row window
    app.on_msg(press(KeyCode::Char(':')));
    for _ in 0..18 {
        app.on_msg(press(KeyCode::Down));
    }
    let Overlay::Palette(p) = &app.overlay else { panic!("expected Palette") };
    assert_eq!(p.selected, 18);
    let matches = app.palette_matches("");
    let rendered = screen(&mut app);
    assert!(rendered.contains(&format!("(19/{})", matches.len())));

    // Filter to Switch theme (live preview) and open it
    type_text(&mut app, "switch theme");
    app.on_msg(press(KeyCode::Enter));
    assert!(matches!(app.overlay, Overlay::ThemePicker(_)));

    // Move down -> theme changes live; Esc -> reverts to original
    app.on_msg(press(KeyCode::Down));
    let Overlay::ThemePicker(tp) = &app.overlay else { panic!("expected ThemePicker") };
    let previewed = tp.themes[tp.selected].clone();
    assert_ne!(app.theme.name, original_name);
    let _ = screen(&mut app);

    app.on_msg(press(KeyCode::Esc));
    assert!(matches!(app.overlay, Overlay::None));
    assert_eq!(app.theme.name, original_name);

    // Reopen, move down, and Enter -> saves selection
    app.on_msg(press(KeyCode::Char(':')));
    type_text(&mut app, "switch theme");
    app.on_msg(press(KeyCode::Enter));
    app.on_msg(press(KeyCode::Down));
    app.on_msg(press(KeyCode::Enter));
    assert_eq!(app.config.general.theme.as_deref(), Some(previewed.as_str()));
}

#[test]
fn palette_backup_and_integrity_work_with_sqlite_repo() {
    let dir = std::env::temp_dir().join(format!("walnut-palette-sqlite-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let db_path = dir.join("test.db");
    let _ = std::fs::remove_file(&db_path);
    let mut sqlite = walnut_sqlite::SqliteRepo::open(&db_path).unwrap();
    populate(&mut sqlite, demo_today(), 7).unwrap();
    let mut app = App::new_with_config(
        Box::new(sqlite),
        demo_today(),
        Keymap::default(),
        walnut_tui::config::AppConfig::default(),
    )
    .unwrap();
    app.db_path = Some(db_path.clone());

    // Check database integrity via palette
    app.on_msg(press(KeyCode::Char(':')));
    type_text(&mut app, "check database integrity");
    app.on_msg(press(KeyCode::Enter));
    assert_eq!(app.toast.as_ref().map(|t| t.text.as_str()), Some("Database integrity OK"));

    // Backup database via palette
    app.on_msg(press(KeyCode::Char(':')));
    type_text(&mut app, "backup database");
    app.on_msg(press(KeyCode::Enter));
    let toast = app.toast.as_ref().map(|t| t.text.as_str()).unwrap_or("");
    assert!(toast.starts_with("Backup saved:"), "unexpected toast: {toast}");
    let backup_dir = dir.join("backups");
    assert!(backup_dir.exists());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn archiving_categories_budgets_and_goals_hides_from_lists_and_pickers_but_keeps_history() {
    let mut app = app();
    let cat_id = app.data.categories.iter().find(|c| c.parent.is_none() && c.flow == walnut_core::model::Flow::Expense).unwrap().id;
    let acct_id = app.data.accounts[0].id;
    app.repo.add_transaction(walnut_core::model::NewTransaction {
        account: acct_id,
        category: Some(cat_id),
        title: "Historical entry".into(),
        amount: walnut_core::money::Money::from_minor(-500, app.data.settings.base_currency),
        date: app.data.today,
        note: String::new(),
        recurrence: None,
        goal: None,
        tags: vec![],
        kind: walnut_core::model::TxKind::Normal,
        status: walnut_core::model::TxStatus::Paid,
        rate_to_base: None,
    }).unwrap();
    app.reload();

    // Archive the category via CategoryForm
    let cat = app.data.category(Some(cat_id)).unwrap().clone();
    let mut cf = walnut_tui::form::CategoryForm::new_edit(cat, &app.data);
    cf.field = walnut_tui::form::CategoryField::Archived;
    app.overlay = Overlay::CategoryForm(Box::new(cf));
    app.on_msg(press(KeyCode::Char(' ')));
    app.on_msg(press(KeyCode::Enter));

    // Hidden by default in visible_categories, shown when ToggleArchived ('v') is active
    assert!(!app.visible_categories().iter().any(|(c, _)| c.id == cat_id));
    app.on_msg(press(KeyCode::Char('v')));
    assert!(app.visible_categories().iter().any(|(c, _)| c.id == cat_id));
    app.on_msg(press(KeyCode::Char('v')));

    // Excluded from new transaction category picker, but Dataset::category still resolves history
    let mut tx_form = walnut_tui::form::Form::new(&app.data);
    for _ in 0..app.data.categories.len() + 2 {
        tx_form.cycle_category(&app.data, 1);
        assert_ne!(tx_form.category, Some(cat_id), "archived category must not appear in picker");
    }
    assert!(app.data.category(Some(cat_id)).is_some());

    // Archive a budget and a goal via their edit forms
    let b = app.data.budgets[0].clone();
    let mut bf = walnut_tui::form::BudgetForm::new_edit(b.clone());
    bf.field = walnut_tui::form::BudgetField::Archived;
    app.overlay = Overlay::BudgetForm(Box::new(bf));
    app.on_msg(press(KeyCode::Char(' ')));
    app.on_msg(press(KeyCode::Enter));
    assert!(!app.visible_budgets().iter().any(|x| x.id == b.id));

    let g = app.data.goals[0].clone();
    let mut gf = walnut_tui::form::GoalForm::new_edit(g.clone());
    gf.field = walnut_tui::form::GoalField::Archived;
    app.overlay = Overlay::GoalForm(Box::new(gf));
    app.on_msg(press(KeyCode::Char(' ')));
    app.on_msg(press(KeyCode::Enter));
    assert!(!app.visible_goals().iter().any(|x| x.id == g.id));

    // Toggle 'v' reveals archived budget and goal
    app.on_msg(press(KeyCode::Char('v')));
    assert!(app.visible_budgets().iter().any(|x| x.id == b.id));
    assert!(app.visible_goals().iter().any(|x| x.id == g.id));
}

#[test]
fn palette_groups_drilldown_mouse_scroll_and_tx_summary_work() {
    use ratatui::crossterm::event::{MouseEvent, MouseEventKind};

    let mut app = app();

    // 1. Top-level palette collapses groups when query is empty
    app.on_msg(press(KeyCode::Char(':')));
    let top = app.palette_matches("");
    assert!(top.iter().any(|(n, _)| n == "Go to ›"));
    assert!(top.iter().any(|(n, _)| n == "Edit account ›"));
    assert!(!top.iter().any(|(n, _)| n.starts_with("Edit account:")));

    // 2. Mouse ScrollDown / ScrollUp moves selection in palette
    app.on_msg(Msg::Mouse(MouseEvent {
        kind: MouseEventKind::ScrollDown,
        column: 10,
        row: 10,
        modifiers: KeyModifiers::NONE,
    }));
    let Overlay::Palette(p) = &app.overlay else { panic!("expected Palette") };
    assert_eq!(p.selected, 1);

    app.on_msg(Msg::Mouse(MouseEvent {
        kind: MouseEventKind::ScrollUp,
        column: 10,
        row: 10,
        modifiers: KeyModifiers::NONE,
    }));
    let Overlay::Palette(p) = &app.overlay else { panic!("expected Palette") };
    assert_eq!(p.selected, 0);

    // 3. Drill down into "Go to ›" (item 0), verify breadcrumb, and pop back with Esc
    app.on_msg(press(KeyCode::Enter));
    let Overlay::Palette(p) = &app.overlay else { panic!("expected Palette") };
    assert_eq!(p.scope, Some(walnut_tui::app::PaletteGroup::GoTo));
    assert!(screen(&mut app).contains("Command palette › Go to"));

    app.on_msg(press(KeyCode::Esc));
    let Overlay::Palette(p) = &app.overlay else { panic!("expected Palette back at root") };
    assert_eq!(p.scope, None);

    // 4. Drill into "Edit account ›" and open the first account
    type_text(&mut app, "edit account");
    app.on_msg(press(KeyCode::Enter));
    let Overlay::Palette(p) = &app.overlay else { panic!("expected EditAccount submenu") };
    assert_eq!(p.scope, Some(walnut_tui::app::PaletteGroup::EditAccount));
    app.on_msg(press(KeyCode::Enter));
    assert!(matches!(app.overlay, Overlay::AccountForm(_)));
    app.on_msg(press(KeyCode::Esc));

    // 5. Transactions page RHS bottom summary (visible & marked)
    app.on_msg(press(KeyCode::Char('2')));
    let tx_screen = screen(&mut app);
    assert!(tx_screen.contains("Summary ("));
    assert!(tx_screen.contains("Income"));
    assert!(tx_screen.contains("Expense"));
    assert!(tx_screen.contains("Net"));

    // Mark 2 transactions with Space -> summary switches to "Selected (2 marked)"
    app.on_msg(press(KeyCode::Char(' ')));
    app.on_msg(press(KeyCode::Down));
    app.on_msg(press(KeyCode::Char(' ')));
    let marked_screen = screen(&mut app);
    assert!(marked_screen.contains("Selected (2 marked)"));
}

#[test]
fn bulk_marked_visual_indicator_and_esc_clear() {
    let mut app = app();
    app.on_msg(press(KeyCode::Char('2')));
    let initial = screen(&mut app);
    assert!(!initial.contains("marked"), "no marked indicator initially:\n{initial}");
    assert!(!initial.contains("(Esc)"), "no Esc clear hint initially:\n{initial}");
    assert!(initial.contains("edit") && initial.contains("filter"));

    // Mark 3 rows using both Space and x
    app.on_msg(press(KeyCode::Char(' ')));
    app.on_msg(press(KeyCode::Down));
    app.on_msg(press(KeyCode::Char('x')));
    app.on_msg(press(KeyCode::Down));
    app.on_msg(press(KeyCode::Char(' ')));
    assert_eq!(app.tx.marked.len(), 3);

    let marked = screen(&mut app);
    assert!(marked.contains("3 marked (Esc)"), "expected header indicator:\n{marked}");
    assert!(marked.contains("Selected (3 marked)"), "expected RHS summary title:\n{marked}");
    assert!(marked.contains('●'), "expected bullet marker in table:\n{marked}");
    assert!(marked.contains("categorize") && marked.contains("paid") && marked.contains("delete") && marked.contains("clear"), "expected bulk footer hints:\n{marked}");

    // Unmark previous row -> count updates to 2
    app.on_msg(press(KeyCode::Up));
    app.on_msg(press(KeyCode::Char(' ')));
    assert_eq!(app.tx.marked.len(), 2);
    assert!(screen(&mut app).contains("2 marked (Esc)"));

    // Esc clears all marks and restores normal header/footer
    app.on_msg(press(KeyCode::Esc));
    assert!(app.tx.marked.is_empty());
    let cleared = screen(&mut app);
    assert!(!cleared.contains("marked"), "marked indicator should clear on Esc:\n{cleared}");
    assert!(!cleared.contains("(Esc)"));
}

#[test]
fn bulk_mark_paid_marks_only_upcoming_and_undoes_in_single_step() {
    use walnut_core::model::{NewTransaction, TxKind, TxStatus};
    use walnut_core::money::Money;

    let mut app = app();
    app.on_msg(press(KeyCode::Char('2')));
    let acct = app.data.accounts[0].id;
    let base = app.data.settings.base_currency;
    let today = demo_today();

    let add = |app: &mut App, title: &str, status: TxStatus| {
        app.repo
            .add_transaction(NewTransaction {
                account: acct,
                category: None,
                title: title.into(),
                note: String::new(),
                amount: Money::from_minor(-1500, base),
                date: today,
                kind: TxKind::Normal,
                status,
                rate_to_base: None,
                recurrence: None,
                tags: vec![],
                goal: None,
            })
            .unwrap()
    };

    let up_a = add(&mut app, "Upcoming Alpha", TxStatus::Upcoming);
    let up_b = add(&mut app, "Upcoming Beta", TxStatus::Upcoming);
    let paid_c = add(&mut app, "Already Paid Gamma", TxStatus::Paid);
    let up_unmarked = add(&mut app, "Upcoming Unmarked", TxStatus::Upcoming);
    app.reload();

    // Mark up_a, up_b, and paid_c (leaving up_unmarked untouched)
    for id in [up_a.id, up_b.id, paid_c.id] {
        let idx = app.visible_txs().iter().position(|t| t.id == id).unwrap();
        app.tx.table.select(Some(idx));
        app.on_msg(press(KeyCode::Char(' ')));
    }
    assert_eq!(app.tx.marked.len(), 3);

    app.on_msg(press(KeyCode::Char('p')));
    assert!(app.tx.marked.is_empty(), "marks should clear after bulk mark paid");
    assert_eq!(app.repo.transaction(up_a.id).unwrap().status, TxStatus::Paid);
    assert_eq!(app.repo.transaction(up_b.id).unwrap().status, TxStatus::Paid);
    assert_eq!(app.repo.transaction(paid_c.id).unwrap().status, TxStatus::Paid);
    assert_eq!(app.repo.transaction(up_unmarked.id).unwrap().status, TxStatus::Upcoming);
    assert!(app.toast.as_ref().is_some_and(|t| t.text.contains("Marked 2 as paid")));

    // Single undo reverts both up_a and up_b back to Upcoming
    app.on_msg(press(KeyCode::Char('u')));
    assert_eq!(app.repo.transaction(up_a.id).unwrap().status, TxStatus::Upcoming);
    assert_eq!(app.repo.transaction(up_b.id).unwrap().status, TxStatus::Upcoming);
    assert_eq!(app.repo.transaction(paid_c.id).unwrap().status, TxStatus::Paid);
    assert_eq!(app.repo.transaction(up_unmarked.id).unwrap().status, TxStatus::Upcoming);
}

#[test]
fn bulk_mark_paid_when_no_upcoming_marked_is_noop_and_preserves_marks() {
    use walnut_core::model::TxStatus;

    let mut app = app();
    app.on_msg(press(KeyCode::Char('2')));
    let paid_ids: Vec<_> = app
        .visible_txs()
        .iter()
        .filter(|t| t.status == TxStatus::Paid)
        .take(2)
        .map(|t| t.id)
        .collect();
    assert_eq!(paid_ids.len(), 2);

    for id in &paid_ids {
        let idx = app.visible_txs().iter().position(|t| t.id == *id).unwrap();
        app.tx.table.select(Some(idx));
        app.on_msg(press(KeyCode::Char(' ')));
    }

    app.on_msg(press(KeyCode::Char('p')));
    assert_eq!(app.tx.marked.len(), 2, "marks should remain when nothing changed");
    assert!(app.toast.as_ref().is_some_and(|t| t.text.contains("No upcoming items among marked")));
}

#[test]
fn bulk_delete_cancels_on_n_and_deletes_with_single_step_undo() {
    let mut app = app();
    app.on_msg(press(KeyCode::Char('2')));
    let total_before = app.data.transactions.len();
    let target_ids: Vec<_> = app.visible_txs().iter().take(3).map(|t| t.id).collect();
    let survivor_id = app.visible_txs()[3].id;

    for id in &target_ids {
        let idx = app.visible_txs().iter().position(|t| t.id == *id).unwrap();
        app.tx.table.select(Some(idx));
        app.on_msg(press(KeyCode::Char(' ')));
    }

    // Pressing d opens a single confirmation dialog for all 3
    app.on_msg(press(KeyCode::Char('d')));
    let confirm_screen = screen(&mut app);
    assert!(confirm_screen.contains("Delete 3 transactions?"), "expected bulk confirm:\n{confirm_screen}");

    // Cancel with 'n' keeps all transactions
    app.on_msg(press(KeyCode::Char('n')));
    assert!(matches!(app.overlay, Overlay::None));
    assert_eq!(app.data.transactions.len(), total_before);
    assert_eq!(app.tx.marked.len(), 3);

    // Confirm with 'y' deletes all 3 and clears marks
    app.on_msg(press(KeyCode::Char('d')));
    app.on_msg(press(KeyCode::Char('y')));
    assert_eq!(app.data.transactions.len(), total_before - 3);
    assert!(app.tx.marked.is_empty());
    assert!(app.repo.transaction(survivor_id).is_ok());
    for id in &target_ids {
        assert!(app.repo.transaction(*id).is_err());
    }

    // Single undo restores all 3 transactions
    app.on_msg(press(KeyCode::Char('u')));
    assert_eq!(app.data.transactions.len(), total_before);
}

#[test]
fn bulk_categorize_via_c_and_palette_supports_category_and_subcategory_with_single_undo() {
    use walnut_core::model::{Flow, Icon, NewCategory, NewTransaction, Rgb, TxKind, TxStatus};
    use walnut_core::money::Money;

    let mut app = app();
    app.on_msg(press(KeyCode::Char('2')));

    // Add an archived category to ensure CategoryPicker hides archived items
    let archived_cat = app
        .repo
        .add_category(NewCategory {
            name: "ArchivedHidden".into(),
            icon: Icon::new("📦", '📦', '□'),
            color: Rgb(0x88, 0x88, 0x88),
            flow: Flow::Expense,
            parent: None,
            archived: true,
        })
        .unwrap();

    // Ensure we have a top-level category and a subcategory
    let active_root = app
        .data
        .categories
        .iter()
        .find(|c| c.parent.is_none() && !c.archived)
        .unwrap()
        .id;
    let active_sub = app
        .repo
        .add_category(NewCategory {
            name: "BulkSubcat".into(),
            icon: Icon::new("📦", '📦', '□'),
            color: Rgb(0x44, 0xaa, 0x88),
            flow: Flow::Expense,
            parent: Some(active_root),
            archived: false,
        })
        .unwrap();

    let acct = app.data.accounts[0].id;
    let base = app.data.settings.base_currency;
    let tx1 = app
        .repo
        .add_transaction(NewTransaction {
            account: acct,
            category: Some(active_root),
            title: "Bulk Cat One".into(),
            note: String::new(),
            amount: Money::from_minor(-500, base),
            date: demo_today(),
            kind: TxKind::Normal,
            status: TxStatus::Paid,
            rate_to_base: None,
            recurrence: None,
            tags: vec![],
            goal: None,
        })
        .unwrap();
    let tx2 = app
        .repo
        .add_transaction(NewTransaction {
            account: acct,
            category: None,
            title: "Bulk Cat Two".into(),
            note: String::new(),
            amount: Money::from_minor(-900, base),
            date: demo_today(),
            kind: TxKind::Normal,
            status: TxStatus::Paid,
            rate_to_base: None,
            recurrence: None,
            tags: vec![],
            goal: None,
        })
        .unwrap();
    app.reload();

    for id in [tx1.id, tx2.id] {
        let idx = app.visible_txs().iter().position(|t| t.id == id).unwrap();
        app.tx.table.select(Some(idx));
        app.on_msg(press(KeyCode::Char(' ')));
    }

    // 1. Open via 'c' shortcut -> verify header & archived exclusion -> Esc cancels
    app.on_msg(press(KeyCode::Char('c')));
    assert!(matches!(app.overlay, Overlay::CategoryPicker(_)));
    let picker_screen = screen(&mut app);
    assert!(picker_screen.contains("Set category for 2 item(s)"), ":\n{picker_screen}");
    assert!(!picker_screen.contains(&archived_cat.name), "archived category must be hidden:\n{picker_screen}");
    app.on_msg(press(KeyCode::Esc));
    assert!(matches!(app.overlay, Overlay::None));

    // 2. Open via Command Palette -> select subcategory -> Enter applies in one batch
    app.on_msg(press(KeyCode::Char(':')));
    type_text(&mut app, "Set category for marked");
    app.on_msg(press(KeyCode::Enter));
    assert!(matches!(app.overlay, Overlay::CategoryPicker(_)));

    let tree = app.data.active_category_tree();
    let sub_pos = tree.iter().position(|(c, depth)| c.id == active_sub.id && *depth == 1).unwrap();
    for _ in 0..sub_pos {
        app.on_msg(press(KeyCode::Down));
    }
    app.on_msg(press(KeyCode::Enter));
    assert!(matches!(app.overlay, Overlay::None));
    assert!(app.tx.marked.is_empty());
    assert_eq!(app.repo.transaction(tx1.id).unwrap().category, Some(active_sub.id));
    assert_eq!(app.repo.transaction(tx2.id).unwrap().category, Some(active_sub.id));

    // 3. Single undo restores each transaction's distinct prior category
    app.on_msg(press(KeyCode::Char('u')));
    assert_eq!(app.repo.transaction(tx1.id).unwrap().category, Some(active_root));
    assert_eq!(app.repo.transaction(tx2.id).unwrap().category, None);

    // 4. Selecting a top-level category with 'c' works too
    for id in [tx1.id, tx2.id] {
        let idx = app.visible_txs().iter().position(|t| t.id == id).unwrap();
        app.tx.table.select(Some(idx));
        app.on_msg(press(KeyCode::Char(' ')));
    }
    app.on_msg(press(KeyCode::Char('c')));
    let root_pos = app.data.active_category_tree().iter().position(|(c, depth)| c.id == active_root && *depth == 0).unwrap();
    for _ in 0..root_pos {
        app.on_msg(press(KeyCode::Down));
    }
    app.on_msg(press(KeyCode::Enter));
    assert_eq!(app.repo.transaction(tx1.id).unwrap().category, Some(active_root));
    assert_eq!(app.repo.transaction(tx2.id).unwrap().category, Some(active_root));
}

#[test]
fn bulk_categorize_shortcut_c_is_noop_outside_transactions_tab() {
    let mut app = app();
    assert_eq!(app.tab, Tab::Dashboard);
    app.on_msg(press(KeyCode::Char('c')));
    assert!(matches!(app.overlay, Overlay::None));
}

#[test]
fn status_alerts_budget_thresholds_0_79_80_100_and_archived() {
    use walnut_core::budget::Period;
    use walnut_core::currency::Currency;
    use walnut_core::model::{
        AccountKind, BudgetScope, Flow, Icon, NewAccount, NewBudget, NewCategory, NewTransaction, Rgb,
        TxKind, TxStatus,
    };
    use walnut_core::money::Money;
    use walnut_core::repo::Repository;

    let today = demo_today();
    let mut repo = MemoryRepo::new();
    let acct = repo
        .add_account(NewAccount {
            name: "Checking".into(),
            kind: AccountKind::Checking,
            currency: Currency::USD,
            opening_balance: Money::from_minor(500_000, Currency::USD),
            archived: false,
        })
        .unwrap();
    let cat = repo
        .add_category(NewCategory {
            name: "Groceries".into(),
            parent: None,
            flow: Flow::Expense,
            icon: Icon::new("🛒", '🛒', 'G'),
            color: Rgb(0x44, 0xaa, 0x88),
            archived: false,
        })
        .unwrap();
    let budget = repo
        .add_budget(NewBudget {
            name: "Groceries".into(),
            limit: Money::from_minor(10_000, Currency::USD), // $100.00
            period: Period::Monthly,
            scope: BudgetScope::Categories(vec![cat.id]),
            income: false,
            archived: false,
        })
        .unwrap();

    let mut app = App::new_with_config(
        Box::new(repo),
        today,
        Keymap::default(),
        walnut_tui::config::AppConfig::default(),
    )
    .unwrap();

    // 0%: no alert
    assert!(app.budget_alerts().is_empty());

    // Add $79.00 spent (79%) -> still below 80% threshold
    app.repo
        .add_transaction(NewTransaction {
            account: acct.id,
            category: Some(cat.id),
            title: "Groceries 79".into(),
            note: String::new(),
            amount: Money::from_minor(-7_900, Currency::USD),
            date: today,
            kind: TxKind::Normal,
            status: TxStatus::Paid,
            rate_to_base: None,
            recurrence: None,
            tags: vec![],
            goal: None,
        })
        .unwrap();
    app.reload();
    assert!(app.budget_alerts().is_empty(), "79% should not trigger >=80% alert");

    // Add $1.00 spent (80%) -> triggers warning alert (not over)
    app.repo
        .add_transaction(NewTransaction {
            account: acct.id,
            category: Some(cat.id),
            title: "Groceries +1".into(),
            note: String::new(),
            amount: Money::from_minor(-100, Currency::USD),
            date: today,
            kind: TxKind::Normal,
            status: TxStatus::Paid,
            rate_to_base: None,
            recurrence: None,
            tags: vec![],
            goal: None,
        })
        .unwrap();
    app.reload();
    let alerts = app.budget_alerts();
    assert_eq!(alerts.len(), 1);
    assert_eq!(alerts[0].budget_id, budget.id);
    assert!(!alerts[0].over);
    assert!((alerts[0].fraction - 0.80).abs() < 1e-6);

    // Add $25.00 spent (105%) -> triggers over-limit alert
    app.repo
        .add_transaction(NewTransaction {
            account: acct.id,
            category: Some(cat.id),
            title: "Groceries +25".into(),
            note: String::new(),
            amount: Money::from_minor(-2_500, Currency::USD),
            date: today,
            kind: TxKind::Normal,
            status: TxStatus::Paid,
            rate_to_base: None,
            recurrence: None,
            tags: vec![],
            goal: None,
        })
        .unwrap();
    app.reload();
    let alerts = app.budget_alerts();
    assert_eq!(alerts.len(), 1);
    assert!(alerts[0].over);
    assert!((alerts[0].fraction - 1.05).abs() < 1e-6);

    // Archived budget is excluded even at 105%
    let mut archived_b = app.repo.budgets().unwrap().into_iter().find(|b| b.id == budget.id).unwrap();
    archived_b.archived = true;
    app.repo.update_budget(&archived_b).unwrap();
    app.reload();
    assert!(app.budget_alerts().is_empty());
}

#[test]
fn status_alerts_due_recurring_detection_and_dashboard_surface() {
    use chrono::Days;
    use walnut_core::model::{NewTransaction, TxKind, TxStatus};
    use walnut_core::money::Money;

    let mut app = app();
    let acct = app.data.accounts[0].id;
    let base = app.data.settings.base_currency;
    let today = demo_today();

    // Clear any existing upcoming items <= today so counts are exact
    for tx in app.data.transactions.clone() {
        if tx.status == TxStatus::Upcoming && tx.date <= today {
            app.repo.delete_transaction(tx.id).unwrap();
        }
    }

    let add_tx = |app: &mut App, title: &str, date, minor: i64, status: TxStatus| {
        app.repo
            .add_transaction(NewTransaction {
                account: acct,
                category: None,
                title: title.into(),
                note: String::new(),
                amount: Money::from_minor(minor, base),
                date,
                kind: TxKind::Normal,
                status,
                rate_to_base: None,
                recurrence: None,
                tags: vec![],
                goal: None,
            })
            .unwrap();
    };

    // 2 due/overdue upcoming items + 1 future upcoming + 1 paid past
    add_tx(&mut app, "Due Today", today, -2_500, TxStatus::Upcoming);
    add_tx(&mut app, "Overdue Bill", today - Days::new(3), -4_000, TxStatus::Upcoming);
    add_tx(&mut app, "Future Bill", today + Days::new(5), -9_900, TxStatus::Upcoming);
    add_tx(&mut app, "Past Paid", today - Days::new(2), -1_200, TxStatus::Paid);
    app.reload();

    let due = app.due_recurring_alert().expect("expected 2 due items");
    assert_eq!(due.count, 2);
    assert_eq!(due.total.minor(), -6_500);

    let text = screen(&mut app);
    assert!(text.contains("⚠ 2 due"), "expected header alert badge:\n{text}");
    assert!(text.contains("⚠ Alerts"), "expected dashboard alert banner:\n{text}");
    assert!(text.contains("2 due recurring (-$65)"), "expected due count & total:\n{text}");
    assert!(text.contains("3d late"), "expected overdue indicator in upcoming panel:\n{text}");

    // Privacy mode masks dollar figure in banner
    app.on_msg(press(KeyCode::Char('P')));
    let masked = screen(&mut app);
    assert!(masked.contains("2 due recurring (••••)"), "expected masked total:\n{masked}");
}

#[test]
fn jump_due_and_materialize_due_recurring_actions_and_palette() {
    use chrono::Days;
    use walnut_core::model::{NewTransaction, TxKind, TxStatus};
    use walnut_core::money::Money;
    use walnut_core::recurrence::Recurrence;

    let mut app = app();
    let acct = app.data.accounts[0].id;
    let base = app.data.settings.base_currency;
    let today = demo_today();

    // Add a recurring transaction whose next occurrence is due yesterday
    let start = today - Days::new(31);
    app.repo
        .add_transaction(NewTransaction {
            account: acct,
            category: None,
            title: "Due Monthly Sub".into(),
            note: String::new(),
            amount: Money::from_minor(-1_500, base),
            date: start,
            kind: TxKind::Normal,
            status: TxStatus::Paid,
            rate_to_base: None,
            recurrence: Some(Recurrence::monthly(start)),
            tags: vec![],
            goal: None,
        })
        .unwrap();
    app.reload();

    // 1. Shortcut 'J' jumps to Transactions filtered to Upcoming
    app.on_msg(press(KeyCode::Char('J')));
    assert_eq!(app.tab, Tab::Transactions);
    assert_eq!(app.tx.filter, walnut_tui::app::FlowFilter::Upcoming);

    // 2. Shortcut 'M' materializes due recurring occurrence(s)
    let before = app.data.transactions.len();
    app.on_msg(press(KeyCode::Char('M')));
    assert!(app.data.transactions.len() > before, "expected materialized occurrence");
    assert!(app.toast.as_ref().is_some_and(|t| t.text.contains("Materialized")));

    // 3. Running 'Materialize due recurring' again via Command Palette reports none left
    app.on_msg(press(KeyCode::Char(':')));
    type_text(&mut app, "Materialize due recurring");
    app.on_msg(press(KeyCode::Enter));
    assert!(app.toast.as_ref().is_some_and(|t| t.text.contains("No due recurring items")));
}

#[test]
fn status_alerts_dashboard_renders_budget_warnings_and_header_badges() {
    use walnut_core::budget::Period;
    use walnut_core::currency::Currency;
    use walnut_core::model::{
        AccountKind, BudgetScope, Flow, Icon, NewAccount, NewBudget, NewCategory, NewTransaction, Rgb,
        TxKind, TxStatus,
    };
    use walnut_core::money::Money;
    use walnut_core::repo::Repository;

    let today = demo_today();
    let mut repo = MemoryRepo::new();
    let acct = repo
        .add_account(NewAccount {
            name: "Checking".into(),
            kind: AccountKind::Checking,
            currency: Currency::USD,
            opening_balance: Money::from_minor(500_000, Currency::USD),
            archived: false,
        })
        .unwrap();
    let cat = repo
        .add_category(NewCategory {
            name: "Dining".into(),
            parent: None,
            flow: Flow::Expense,
            icon: Icon::new("🍜", '🍜', 'D'),
            color: Rgb(0xcc, 0x66, 0x44),
            archived: false,
        })
        .unwrap();
    repo.add_budget(NewBudget {
        name: "Dining".into(),
        limit: Money::from_minor(10_000, Currency::USD),
        period: Period::Monthly,
        scope: BudgetScope::Categories(vec![cat.id]),
        income: false,
        archived: false,
    })
    .unwrap();
    repo.add_transaction(NewTransaction {
        account: acct.id,
        category: Some(cat.id),
        title: "Ramen".into(),
        note: String::new(),
        amount: Money::from_minor(-9_000, Currency::USD),
        date: today,
        kind: TxKind::Normal,
        status: TxStatus::Paid,
        rate_to_base: None,
        recurrence: None,
        tags: vec![],
        goal: None,
    })
    .unwrap();

    let mut app = App::new_with_config(
        Box::new(repo),
        today,
        Keymap::default(),
        walnut_tui::config::AppConfig::default(),
    )
    .unwrap();

    let text = screen(&mut app);
    assert!(text.contains("⚠ 1 budget"), "expected singular header badge:\n{text}");
    assert!(text.contains("Budgets ≥80%: Dining 90%"), "expected budget warning in banner:\n{text}");

    // Add a second budget over 100% -> plural badge
    let b2 = app
        .repo
        .add_budget(NewBudget {
            name: "AllSpend".into(),
            limit: Money::from_minor(5_000, Currency::USD),
            period: Period::Monthly,
            scope: BudgetScope::AllSpending,
            income: false,
            archived: false,
        })
        .unwrap();
    app.reload();
    let text2 = screen(&mut app);
    assert!(text2.contains("⚠ 2 budgets"), "expected plural header badge:\n{text2}");
    assert!(text2.contains("AllSpend 180%"), "expected worst budget sorted first:\n{text2}");
    assert!(app.budget_alerts().iter().any(|b| b.budget_id == b2.id && b.over));
}

#[test]
fn jump_due_selects_first_due_item_over_future_upcoming() {
    use chrono::Days;
    use walnut_core::model::{NewTransaction, TxKind, TxStatus};
    use walnut_core::money::Money;

    let mut app = app();
    let acct = app.data.accounts[0].id;
    let base = app.data.settings.base_currency;
    let today = demo_today();

    for tx in app.data.transactions.clone() {
        if tx.status == TxStatus::Upcoming {
            app.repo.delete_transaction(tx.id).unwrap();
        }
    }
    app.repo
        .add_transaction(NewTransaction {
            account: acct,
            category: None,
            title: "Future Only".into(),
            note: String::new(),
            amount: Money::from_minor(-2_000, base),
            date: today + Days::new(10),
            kind: TxKind::Normal,
            status: TxStatus::Upcoming,
            rate_to_base: None,
            recurrence: None,
            tags: vec![],
            goal: None,
        })
        .unwrap();
    let due = app
        .repo
        .add_transaction(NewTransaction {
            account: acct,
            category: None,
            title: "Due Item".into(),
            note: String::new(),
            amount: Money::from_minor(-1_000, base),
            date: today - Days::new(1),
            kind: TxKind::Normal,
            status: TxStatus::Upcoming,
            rate_to_base: None,
            recurrence: None,
            tags: vec![],
            goal: None,
        })
        .unwrap();
    app.reload();

    app.on_msg(press(KeyCode::Char('J')));
    assert_eq!(app.tab, Tab::Transactions);
    assert_eq!(app.tx.filter, walnut_tui::app::FlowFilter::Upcoming);
    assert_eq!(app.selected_tx().map(|t| t.id), Some(due.id));
}

#[test]
fn flow_filter_cycles_all_presets_including_uncategorized_this_month_and_transfers() {
    use walnut_tui::app::FlowFilter;

    let mut app = app();
    app.on_msg(press(KeyCode::Char('2')));
    assert_eq!(app.tx.filter, FlowFilter::All);

    let expected = [
        FlowFilter::Expense,
        FlowFilter::Income,
        FlowFilter::Upcoming,
        FlowFilter::Recurring,
        FlowFilter::Uncategorized,
        FlowFilter::ThisMonth,
        FlowFilter::Transfers,
        FlowFilter::All,
    ];
    for f in expected {
        app.on_msg(press(KeyCode::Char('f')));
        assert_eq!(app.tx.filter, f);
    }
}

#[test]
fn flow_filter_uncategorized_this_month_and_transfers_filter_correctly() {
    use chrono::Months;
    use walnut_core::model::{NewTransaction, TxKind, TxStatus};
    use walnut_core::money::Money;
    use walnut_tui::app::FlowFilter;

    let mut app = app();
    app.on_msg(press(KeyCode::Char('2')));
    let acct1 = app.data.accounts[0].id;
    let cat = app.data.categories[0].id;
    let base = app.data.settings.base_currency;
    let today = demo_today();
    let prev_month = today - Months::new(2);

    // Clear existing transactions so assertions are exact
    for tx in app.data.transactions.clone() {
        app.repo.delete_transaction(tx.id).unwrap();
    }

    let uncat = app
        .repo
        .add_transaction(NewTransaction {
            account: acct1,
            category: None,
            title: "Mystery Charge".into(),
            note: String::new(),
            amount: Money::from_minor(-1_200, base),
            date: today,
            kind: TxKind::Normal,
            status: TxStatus::Paid,
            rate_to_base: None,
            recurrence: None,
            tags: vec![],
            goal: None,
        })
        .unwrap();
    let cat_old = app
        .repo
        .add_transaction(NewTransaction {
            account: acct1,
            category: Some(cat),
            title: "Old Categorized".into(),
            note: String::new(),
            amount: Money::from_minor(-3_000, base),
            date: prev_month,
            kind: TxKind::Normal,
            status: TxStatus::Paid,
            rate_to_base: None,
            recurrence: None,
            tags: vec![],
            goal: None,
        })
        .unwrap();
    let transfer = app
        .repo
        .add_transaction(NewTransaction {
            account: acct1,
            category: None,
            title: "Move Savings".into(),
            note: String::new(),
            amount: Money::from_minor(-5_000, base),
            date: today,
            kind: TxKind::Transfer,
            status: TxStatus::Paid,
            rate_to_base: None,
            recurrence: None,
            tags: vec![],
            goal: None,
        })
        .unwrap();
    app.reload();

    // Uncategorized excludes transfers and categorized items
    app.tx.filter = FlowFilter::Uncategorized;
    let uncat_ids: Vec<_> = app.visible_txs().iter().map(|t| t.id).collect();
    assert_eq!(uncat_ids, vec![uncat.id]);

    // ThisMonth includes today's items, excludes prev_month
    app.tx.filter = FlowFilter::ThisMonth;
    let month_ids: Vec<_> = app.visible_txs().iter().map(|t| t.id).collect();
    assert!(month_ids.contains(&uncat.id));
    assert!(month_ids.contains(&transfer.id));
    assert!(!month_ids.contains(&cat_old.id));

    // Transfers includes only TxKind::Transfer
    app.tx.filter = FlowFilter::Transfers;
    let transfer_ids: Vec<_> = app.visible_txs().iter().map(|t| t.id).collect();
    assert_eq!(transfer_ids, vec![transfer.id]);
}

#[test]
fn flow_filter_palette_submenu_and_active_chip_render() {
    use walnut_tui::app::{FlowFilter, PaletteGroup};

    let mut app = app();
    app.on_msg(press(KeyCode::Char('2')));

    // Open Command Palette -> Filter › -> choose "Uncategorized"
    app.on_msg(press(KeyCode::Char(':')));
    type_text(&mut app, "Filter");
    app.on_msg(press(KeyCode::Enter));
    let Overlay::Palette(p) = &app.overlay else { panic!("expected Filter submenu") };
    assert_eq!(p.scope, Some(PaletteGroup::Filter));

    type_text(&mut app, "Uncategorized");
    app.on_msg(press(KeyCode::Enter));
    assert_eq!(app.tx.filter, FlowFilter::Uncategorized);
    assert!(screen(&mut app).contains("uncategorized"));

    // Flattened palette search directly finds "Filter: This month" and "Filter: Transfers"
    app.on_msg(press(KeyCode::Char(':')));
    type_text(&mut app, "Filter: Transfers");
    app.on_msg(press(KeyCode::Enter));
    assert_eq!(app.tx.filter, FlowFilter::Transfers);
    assert!(screen(&mut app).contains("transfers"));
}

#[test]
fn budget_and_goal_income_expense_flow_in_tui() {
    let mut app = app();

    // 1. Create an Income budget via BudgetForm
    app.on_msg(press(KeyCode::Char('5'))); // Budgets tab
    app.on_msg(press(KeyCode::Char('a')));
    let Overlay::BudgetForm(_) = &app.overlay else { panic!("expected BudgetForm") };
    type_text(&mut app, "Bonus Target");
    app.on_msg(press(KeyCode::Tab)); // Limit
    type_text(&mut app, "1000");
    app.on_msg(press(KeyCode::Tab)); // Currency
    app.on_msg(press(KeyCode::Tab)); // Period
    app.on_msg(press(KeyCode::Tab)); // Flow
    app.on_msg(press(KeyCode::Right)); // toggle Expense -> Income
    app.on_msg(press(KeyCode::Enter));
    assert!(matches!(app.overlay, Overlay::None));

    let created_budget = app.data.budgets.iter().find(|b| b.name == "Bonus Target").unwrap();
    assert!(created_budget.income, "budget should be saved as Income");
    assert!(
        !app.budget_alerts().iter().any(|a| a.budget_id == created_budget.id),
        "income budget should not trigger spending warning alerts"
    );
    let b_screen = screen(&mut app);
    assert!(b_screen.contains("[Income]"), "expected [Income] badge on Budgets tab:\n{b_screen}");

    // 2. Create an Expense goal via GoalForm (default is Income; toggle to Expense)
    app.on_msg(press(KeyCode::Char('6'))); // Goals tab
    app.on_msg(press(KeyCode::Char('a')));
    let Overlay::GoalForm(_) = &app.overlay else { panic!("expected GoalForm") };
    type_text(&mut app, "Debt Payoff");
    app.on_msg(press(KeyCode::Tab)); // Target
    type_text(&mut app, "500");
    app.on_msg(press(KeyCode::Tab)); // Currency
    app.on_msg(press(KeyCode::Tab)); // Kind
    app.on_msg(press(KeyCode::Tab)); // Flow
    app.on_msg(press(KeyCode::Char(' '))); // toggle Income -> Expense
    app.on_msg(press(KeyCode::Enter));
    assert!(matches!(app.overlay, Overlay::None));

    let created_goal = app.data.goals.iter().find(|g| g.name == "Debt Payoff").unwrap();
    assert!(!created_goal.income, "goal should be saved as Expense");
    let g_screen = screen(&mut app);
    assert!(g_screen.contains("Expense"), "expected Expense label on Goals tab:\n{g_screen}");
}

#[test]
fn editing_budget_and_goal_flow_updates_progress_calculation() {
    use walnut_core::model::{NewTransaction, TxKind, TxStatus};
    use walnut_core::money::Money;

    let mut app = app();
    let acct = app.data.accounts[0].id;
    let base = app.data.settings.base_currency;
    let today = demo_today();

    // Edit the first budget ("Monthly spending") from Expense -> Income
    app.on_msg(press(KeyCode::Char('5')));
    app.on_msg(press(KeyCode::Char('e')));
    assert!(matches!(app.overlay, Overlay::BudgetForm(_)));
    // Edit fields: Name, Limit, Period, Flow, Archived -> 3 Tabs to Flow
    app.on_msg(press(KeyCode::Tab));
    app.on_msg(press(KeyCode::Tab));
    app.on_msg(press(KeyCode::Tab));
    app.on_msg(press(KeyCode::Char(' '))); // Expense -> Income
    app.on_msg(press(KeyCode::Enter));
    assert!(matches!(app.overlay, Overlay::None));

    let edited_budget = app.visible_budgets()[app.budget_sel];
    assert!(edited_budget.income);
    let conv = app.data.converter();
    let income_prog = edited_budget.progress(&app.data.transactions, &app.data.categories, &conv, today);
    let expected_income_total: i64 = app
        .data
        .transactions
        .iter()
        .filter(|t| t.counts_as_income() && t.date >= income_prog.window.0 && t.date <= income_prog.window.1)
        .map(|t| conv.to_base(t).map_or(0, |m| m.minor()))
        .sum();
    assert_eq!(income_prog.spent.minor(), expected_income_total);

    // Edit the first goal from Income -> Expense and link an expense transaction to it
    app.on_msg(press(KeyCode::Char('6')));
    let goal_id = app.visible_goals()[app.goal_sel].id;
    app.repo
        .add_transaction(NewTransaction {
            account: acct,
            category: None,
            title: "Goal Outflow".into(),
            note: String::new(),
            amount: Money::from_minor(-2_500, base),
            date: today,
            kind: TxKind::Normal,
            status: TxStatus::Paid,
            rate_to_base: None,
            recurrence: None,
            tags: vec![],
            goal: Some(goal_id),
        })
        .unwrap();
    app.reload();

    app.on_msg(press(KeyCode::Char('e')));
    assert!(matches!(app.overlay, Overlay::GoalForm(_)));
    // Edit fields: Name, Target, Kind, Flow, Deadline, Archived -> 3 Tabs to Flow
    app.on_msg(press(KeyCode::Tab));
    app.on_msg(press(KeyCode::Tab));
    app.on_msg(press(KeyCode::Tab));
    app.on_msg(press(KeyCode::Right)); // Income -> Expense
    app.on_msg(press(KeyCode::Enter));
    assert!(matches!(app.overlay, Overlay::None));

    let edited_goal = app.visible_goals()[app.goal_sel];
    assert!(!edited_goal.income);
    // Outflow (-2500) now counts positively toward Expense goal (capped >= 0 net)
    let conv = app.data.converter();
    let gp = edited_goal.progress(&app.data.transactions, &conv, today);
    assert_eq!(gp.saved.minor(), 0.max(
        app.data.transactions.iter()
            .filter(|t| t.goal == Some(goal_id) && t.status == TxStatus::Paid)
            .map(|t| -conv.to_base(t).map_or(0, |m| m.minor()))
            .sum::<i64>()
    ));
}

#[test]
fn budget_form_category_scope_picker_create_edit_and_preserves_multi_category() {
    use walnut_core::model::{BudgetScope, NewBudget};
    use walnut_core::budget::Period;
    use walnut_core::money::Money;

    let mut app = app();
    let first_cat = app.data.categories.iter().find(|c| !c.archived).unwrap().clone();

    // 1. Create a budget scoped to the first active category via BudgetForm
    app.on_msg(press(KeyCode::Char('5'))); // Budgets tab
    app.on_msg(press(KeyCode::Char('a')));
    let Overlay::BudgetForm(_) = &app.overlay else { panic!("expected BudgetForm") };
    type_text(&mut app, "Scoped Dining");
    app.on_msg(press(KeyCode::Tab)); // Limit
    type_text(&mut app, "300");
    app.on_msg(press(KeyCode::Tab)); // Currency
    app.on_msg(press(KeyCode::Tab)); // Period
    app.on_msg(press(KeyCode::Tab)); // Flow
    app.on_msg(press(KeyCode::Tab)); // Scope
    app.on_msg(press(KeyCode::Right)); // All -> first active category
    app.on_msg(press(KeyCode::Enter));
    assert!(matches!(app.overlay, Overlay::None));

    let created = app.data.budgets.iter().find(|b| b.name == "Scoped Dining").unwrap();
    assert_eq!(created.scope, BudgetScope::Categories(vec![first_cat.id]));

    // 2. Multi-category budget edited without touching Scope preserves all categories
    let cats: Vec<_> = app.data.categories.iter().filter(|c| !c.archived).take(2).map(|c| c.id).collect();
    assert_eq!(cats.len(), 2);
    let base = app.data.settings.base_currency;
    let multi = app
        .repo
        .add_budget(NewBudget {
            name: "Multi Scope".into(),
            limit: Money::from_minor(50_000, base),
            period: Period::Monthly,
            scope: BudgetScope::Categories(cats.clone()),
            income: false,
            archived: false,
        })
        .unwrap();
    app.reload();
    let idx = app.visible_budgets().iter().position(|b| b.id == multi.id).unwrap();
    app.budget_sel = idx;
    app.on_msg(press(KeyCode::Char('e')));
    app.on_msg(press(KeyCode::Enter)); // save immediately without changing Scope
    let reloaded = app.data.budgets.iter().find(|b| b.id == multi.id).unwrap();
    assert_eq!(reloaded.scope, BudgetScope::Categories(cats));
}

#[test]
fn transaction_form_goal_picker_links_and_unlinks_goal() {
    use walnut_tui::form::Field;

    let mut app = app();
    let goal = app.data.goals.iter().find(|g| !g.archived).unwrap().clone();

    // Open New transaction form and fill Amount + Title + Goal
    app.on_msg(press(KeyCode::Char('a')));
    let Overlay::Form(_) = &app.overlay else { panic!("expected Form") };
    type_text(&mut app, "45.00");
    // Advance focus to Title
    for _ in 0..20 {
        if let Overlay::Form(f) = &app.overlay && f.field == Field::Title {
            break;
        }
        app.on_msg(press(KeyCode::Tab));
    }
    assert!(matches!(&app.overlay, Overlay::Form(f) if f.field == Field::Title), "expected focus on Title");
    type_text(&mut app, "Goal Contribution");
    // Advance focus to Goal
    for _ in 0..20 {
        if let Overlay::Form(f) = &app.overlay && f.field == Field::Goal {
            break;
        }
        app.on_msg(press(KeyCode::Tab));
    }
    assert!(matches!(&app.overlay, Overlay::Form(f) if f.field == Field::Goal), "expected focus on Goal");
    app.on_msg(press(KeyCode::Right)); // (none) -> first active goal
    app.on_msg(press(KeyCode::Enter));
    assert!(matches!(app.overlay, Overlay::None));

    let added = app.data.transactions.iter().find(|t| t.title == "Goal Contribution").unwrap().clone();
    assert_eq!(added.goal, Some(goal.id));

    // Switch to Transactions tab so 'e' edits the selected transaction
    app.on_msg(press(KeyCode::Char('2')));
    assert_eq!(app.selected_tx().map(|t| t.id), Some(added.id));
    app.on_msg(press(KeyCode::Char('e')));
    for _ in 0..20 {
        if let Overlay::Form(f) = &app.overlay && f.field == Field::Goal {
            break;
        }
        app.on_msg(press(KeyCode::Tab));
    }
    assert!(matches!(&app.overlay, Overlay::Form(f) if f.field == Field::Goal), "expected focus on Goal in edit");
    app.on_msg(press(KeyCode::Left)); // first active goal -> (none)
    app.on_msg(press(KeyCode::Enter));
    assert!(matches!(app.overlay, Overlay::None));

    let updated = app.data.transactions.iter().find(|t| t.id == added.id).unwrap();
    assert_eq!(updated.goal, None);
}

#[test]
fn cli_budget_and_goal_flow_flags_create_and_edit() {
    use clap::Parser;
    use walnut_core::repo::Repository;
    use walnut_core::sample::populate;
    use walnut_sqlite::SqliteRepo;
    use walnut_tui::cli::Cli;
    use walnut_tui::cli_handler::handle_command;
    use walnut_tui::config::AppConfig;

    let tmp = std::env::temp_dir().join(format!(
        "walnut_test_budget_goal_flow_{}.db",
        chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
    ));
    {
        let mut repo = SqliteRepo::open(&tmp).unwrap();
        populate(&mut repo, demo_today(), 7).unwrap();
    }
    let mut cfg = AppConfig::default();

    // budget add --flow income -> edit --flow expense
    let cli_add_b = Cli::try_parse_from([
        "walnut", "budget", "add", "--name", "Bonus Target", "--limit", "1000", "--flow", "income",
    ])
    .unwrap();
    handle_command(cli_add_b.command.unwrap(), Box::new(SqliteRepo::open(&tmp).unwrap()), None, &mut cfg, None).unwrap();
    let repo_check = SqliteRepo::open(&tmp).unwrap();
    let b = repo_check.budgets().unwrap().into_iter().find(|b| b.name == "Bonus Target").unwrap();
    assert!(b.income);

    let cli_edit_b = Cli::try_parse_from([
        "walnut", "budget", "edit", "Bonus Target", "--flow", "expense",
    ])
    .unwrap();
    handle_command(cli_edit_b.command.unwrap(), Box::new(SqliteRepo::open(&tmp).unwrap()), None, &mut cfg, None).unwrap();
    let b2 = repo_check.budgets().unwrap().into_iter().find(|b| b.name == "Bonus Target").unwrap();
    assert!(!b2.income);

    // goal add --flow expense -> edit --flow income
    let cli_add_g = Cli::try_parse_from([
        "walnut", "goal", "add", "--name", "Loan Paydown", "--target", "2500", "--kind", "loan", "--flow", "expense",
    ])
    .unwrap();
    handle_command(cli_add_g.command.unwrap(), Box::new(SqliteRepo::open(&tmp).unwrap()), None, &mut cfg, None).unwrap();
    let g = repo_check.goals().unwrap().into_iter().find(|g| g.name == "Loan Paydown").unwrap();
    assert!(!g.income);

    let cli_edit_g = Cli::try_parse_from([
        "walnut", "goal", "edit", "Loan Paydown", "--flow", "income",
    ])
    .unwrap();
    handle_command(cli_edit_g.command.unwrap(), Box::new(SqliteRepo::open(&tmp).unwrap()), None, &mut cfg, None).unwrap();
    let g2 = repo_check.goals().unwrap().into_iter().find(|g| g.name == "Loan Paydown").unwrap();
    assert!(g2.income);

    let _ = std::fs::remove_file(&tmp);
}

#[test]
fn budget_form_multi_category_scope_toggle_and_reset() {
    use walnut_core::model::BudgetScope;
    use walnut_tui::form::BudgetField;

    let mut app = app();
    app.on_msg(press(KeyCode::Char('5'))); // Tab::Budgets
    app.on_msg(press(KeyCode::Char('a'))); // Add budget
    assert!(matches!(app.overlay, Overlay::BudgetForm(_)));

    type_text(&mut app, "Food & Transit");
    app.on_msg(press(KeyCode::Tab)); // Limit
    type_text(&mut app, "500");
    for _ in 0..8 {
        if let Overlay::BudgetForm(f) = &app.overlay
            && f.field == BudgetField::Scope
        {
            break;
        }
        app.on_msg(press(KeyCode::Tab));
    }
    let (cat1, cat2) = {
        let Overlay::BudgetForm(f) = &app.overlay else { panic!("expected BudgetForm") };
        assert_eq!(f.field, BudgetField::Scope);
        assert_eq!(f.scope, BudgetScope::AllSpending);
        assert!(f.scope_options.len() >= 2);
        (f.scope_options[0].0, f.scope_options[1].0)
    };

    // Right -> cursor 1 (cat1), Space -> enters multi-select
    app.on_msg(press(KeyCode::Right));
    app.on_msg(press(KeyCode::Char(' ')));
    {
        let Overlay::BudgetForm(f) = &app.overlay else { panic!("expected BudgetForm") };
        assert!(f.scope_multi);
        assert_eq!(f.scope, BudgetScope::Categories(vec![cat1]));
    }

    // Right -> cursor 2 (cat2) WITHOUT clobbering cat1; Space -> adds cat2
    app.on_msg(press(KeyCode::Right));
    {
        let Overlay::BudgetForm(f) = &app.overlay else { panic!("expected BudgetForm") };
        assert_eq!(f.scope_cursor, 2);
        assert_eq!(f.scope, BudgetScope::Categories(vec![cat1]));
    }
    app.on_msg(press(KeyCode::Char(' ')));
    {
        let Overlay::BudgetForm(f) = &app.overlay else { panic!("expected BudgetForm") };
        assert_eq!(f.scope, BudgetScope::Categories(vec![cat1, cat2]));
    }
    let ui = screen(&mut app);
    assert!(ui.contains("[✓]") && ui.contains("(2 selected)"), "expected multi-select UI:\n{ui}");

    // Unchecking cat2 then cat1 falls back to AllSpending and clears scope_multi
    app.on_msg(press(KeyCode::Char(' ')));
    app.on_msg(press(KeyCode::Left));
    app.on_msg(press(KeyCode::Char(' ')));
    {
        let Overlay::BudgetForm(f) = &app.overlay else { panic!("expected BudgetForm") };
        assert!(!f.scope_multi);
        assert_eq!(f.scope, BudgetScope::AllSpending);
    }

    // Re-select cat1 + cat2, test Space at cursor 0 resets, then re-select and submit
    app.on_msg(press(KeyCode::Right));
    app.on_msg(press(KeyCode::Char(' ')));
    app.on_msg(press(KeyCode::Right));
    app.on_msg(press(KeyCode::Char(' ')));
    app.on_msg(press(KeyCode::Left));
    app.on_msg(press(KeyCode::Left));
    app.on_msg(press(KeyCode::Left)); // cursor 0
    app.on_msg(press(KeyCode::Char(' ')));
    {
        let Overlay::BudgetForm(f) = &app.overlay else { panic!("expected BudgetForm") };
        assert!(!f.scope_multi);
        assert_eq!(f.scope, BudgetScope::AllSpending);
    }

    app.on_msg(press(KeyCode::Right));
    app.on_msg(press(KeyCode::Char(' ')));
    app.on_msg(press(KeyCode::Right));
    app.on_msg(press(KeyCode::Char(' ')));
    app.on_msg(press(KeyCode::Enter));
    assert!(matches!(app.overlay, Overlay::None));
    let saved = app.data.budgets.iter().find(|b| b.name == "Food & Transit").unwrap();
    assert_eq!(saved.scope, BudgetScope::Categories(vec![cat1, cat2]));
}

#[test]
fn transaction_date_stepper_and_typing_edge_cases() {
    use walnut_tui::form::Field;

    let mut app = app();
    let today = app.data.today;
    app.on_msg(press(KeyCode::Char('a')));
    app.on_msg(press(KeyCode::Tab)); // Field::Date
    {
        let Overlay::Form(f) = &app.overlay else { panic!("expected Form") };
        assert_eq!(f.field, Field::Date);
        assert_eq!(f.date.value(), today.format("%Y-%m-%d").to_string());
    }

    // ] and + step forward 1 day; [ steps back 1 day; t resets to today
    app.on_msg(press(KeyCode::Char(']')));
    app.on_msg(press(KeyCode::Char('+')));
    {
        let Overlay::Form(f) = &app.overlay else { panic!("expected Form") };
        assert_eq!(f.date.value(), (today + chrono::Duration::days(2)).format("%Y-%m-%d").to_string());
    }
    app.on_msg(press(KeyCode::Char('[')));
    {
        let Overlay::Form(f) = &app.overlay else { panic!("expected Form") };
        assert_eq!(f.date.value(), (today + chrono::Duration::days(1)).format("%Y-%m-%d").to_string());
    }
    app.on_msg(press(KeyCode::Char('t')));
    {
        let Overlay::Form(f) = &app.overlay else { panic!("expected Form") };
        assert_eq!(f.date.value(), today.format("%Y-%m-%d").to_string());
    }

    // Clear date -> invalid/empty falls back to today before stepping
    for _ in 0..10 {
        app.on_msg(press(KeyCode::Backspace));
    }
    app.on_msg(press(KeyCode::Char('[')));
    {
        let Overlay::Form(f) = &app.overlay else { panic!("expected Form") };
        assert_eq!(f.date.value(), (today - chrono::Duration::days(1)).format("%Y-%m-%d").to_string());
    }

    // Typing YYYY-MM-DD with '-' still works without stepping
    for _ in 0..10 {
        app.on_msg(press(KeyCode::Backspace));
    }
    type_text(&mut app, "2026-01-31");
    {
        let Overlay::Form(f) = &app.overlay else { panic!("expected Form") };
        assert_eq!(f.date.value(), "2026-01-31");
    }
    // Stepping across month boundary
    app.on_msg(press(KeyCode::Char(']')));
    {
        let Overlay::Form(f) = &app.overlay else { panic!("expected Form") };
        assert_eq!(f.date.value(), "2026-02-01");
    }
}

#[test]
fn transactions_tab_custom_sort_orders_and_chip_click() {
    use ratatui::crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
    use walnut_tui::app::{TxChipKind, TxSort};

    let mut app = app();
    app.on_msg(press(KeyCode::Char('2'))); // Tab::Transactions
    assert_eq!(app.tx.sort, TxSort::DateDesc);

    // DateAsc
    app.on_msg(press(KeyCode::Char('s')));
    assert_eq!(app.tx.sort, TxSort::DateAsc);
    let txs = app.visible_txs();
    assert!(txs.windows(2).all(|w| w[0].date <= w[1].date));
    assert!(screen(&mut app).contains("date ↑"));

    // AmountDesc
    app.on_msg(press(KeyCode::Char('s')));
    assert_eq!(app.tx.sort, TxSort::AmountDesc);
    let txs = app.visible_txs();
    assert!(txs.windows(2).all(|w| w[0].amount.abs().minor() >= w[1].amount.abs().minor()));
    assert!(screen(&mut app).contains("amount ↓"));

    // AmountAsc
    app.on_msg(press(KeyCode::Char('s')));
    assert_eq!(app.tx.sort, TxSort::AmountAsc);
    let txs = app.visible_txs();
    assert!(txs.windows(2).all(|w| w[0].amount.abs().minor() <= w[1].amount.abs().minor()));

    // TitleAsc
    app.on_msg(press(KeyCode::Char('s')));
    assert_eq!(app.tx.sort, TxSort::TitleAsc);
    let txs = app.visible_txs();
    assert!(txs.windows(2).all(|w| w[0].title.to_lowercase() <= w[1].title.to_lowercase()));

    // TitleDesc
    app.on_msg(press(KeyCode::Char('s')));
    assert_eq!(app.tx.sort, TxSort::TitleDesc);
    let txs = app.visible_txs();
    assert!(txs.windows(2).all(|w| w[0].title.to_lowercase() >= w[1].title.to_lowercase()));

    // Clicking the Sort chip cycles back to DateDesc
    let sort_rect = app
        .hits
        .tx_chips
        .iter()
        .find(|(_, k)| *k == TxChipKind::Sort)
        .map(|(r, _)| *r)
        .expect("sort chip rect recorded");
    app.on_msg(Msg::Mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: sort_rect.x,
        row: sort_rect.y,
        modifiers: KeyModifiers::NONE,
    }));
    assert_eq!(app.tx.sort, TxSort::DateDesc);
}

#[test]
fn transactions_tab_scoped_filter_chips_palette_and_mouse_clear() {
    use ratatui::crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
    use walnut_tui::app::TxChipKind;

    let mut app = app();
    let acct = app.data.accounts[0].clone();
    let cat = app.data.categories[0].clone();
    let goal = app.data.goals[0].clone();
    // Link a transaction to the goal so goal filter has results
    let mut linked = app.data.transactions[0].clone();
    linked.goal = Some(goal.id);
    app.repo.update_transaction(&linked).unwrap();
    app.reload();

    // Filter by Account via Command Palette
    app.on_msg(press(KeyCode::Char(':')));
    type_text(&mut app, &format!("Account: {}", acct.name));
    app.on_msg(press(KeyCode::Enter));
    assert_eq!(app.tab, Tab::Transactions);
    assert_eq!(app.tx.account_filter, Some(acct.id));
    assert!(app.visible_txs().iter().all(|t| t.account == acct.id));

    // Filter by Category via Command Palette
    app.on_msg(press(KeyCode::Char(':')));
    type_text(&mut app, &format!("Category: {}", cat.name));
    app.on_msg(press(KeyCode::Enter));
    assert_eq!(app.tx.category_filter, vec![cat.id]);

    // Filter by Goal via Command Palette
    app.on_msg(press(KeyCode::Char(':')));
    type_text(&mut app, &format!("Goal: {}", goal.name));
    app.on_msg(press(KeyCode::Enter));
    assert_eq!(app.tx.goal_filter, Some(goal.id));

    let ui = screen(&mut app);
    assert!(ui.contains(&format!("acct:{}", acct.name)));
    assert!(ui.contains(&format!("cat:{}", cat.name)));
    assert!(ui.contains(&format!("goal:{}", goal.name)));

    // Clicking the Account chip clears only account_filter
    let acct_rect = app
        .hits
        .tx_chips
        .iter()
        .find(|(_, k)| *k == TxChipKind::Account)
        .map(|(r, _)| *r)
        .expect("account chip rect recorded");
    app.on_msg(Msg::Mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: acct_rect.x,
        row: acct_rect.y,
        modifiers: KeyModifiers::NONE,
    }));
    assert_eq!(app.tx.account_filter, None);
    assert_eq!(app.tx.category_filter, vec![cat.id]);
    assert_eq!(app.tx.goal_filter, Some(goal.id));

    // Esc clears all remaining scoped filters
    app.on_msg(press(KeyCode::Esc));
    assert!(!app.tx.has_scoped_filters());
}

#[test]
fn budget_and_goal_drill_down_on_enter_and_edit_on_e() {
    use walnut_tui::app::FlowFilter;

    let mut app = app();
    let budget = app.data.budgets.iter().find(|b| !b.archived).unwrap().clone();
    let (start, end) = budget
        .period
        .window_with_fiscal_year(app.data.today, app.config.general.fiscal_year_start.unwrap_or(1));

    // Budgets tab: Enter drills down into Transactions
    app.on_msg(press(KeyCode::Char('5')));
    app.on_msg(press(KeyCode::Enter));
    assert_eq!(app.tab, Tab::Transactions);
    assert_eq!(app.tx.date_range, Some((start, end)));
    assert_eq!(
        app.tx.filter,
        if budget.income { FlowFilter::Income } else { FlowFilter::Expense }
    );
    assert!(app.visible_txs().iter().all(|t| t.date >= start && t.date <= end));

    // Budgets tab: 'e' still opens BudgetForm
    app.on_msg(press(KeyCode::Char('5')));
    app.on_msg(press(KeyCode::Char('e')));
    assert!(matches!(app.overlay, Overlay::BudgetForm(_)));
    app.on_msg(press(KeyCode::Esc));

    // Goals tab: link a transaction to first goal, Enter drills down
    let goal = app.data.goals.iter().find(|g| !g.archived).unwrap().clone();
    let mut tx = app.data.transactions[0].clone();
    tx.goal = Some(goal.id);
    app.repo.update_transaction(&tx).unwrap();
    app.reload();

    app.on_msg(press(KeyCode::Char('6'))); // Tab::Goals
    app.on_msg(press(KeyCode::Enter));
    assert_eq!(app.tab, Tab::Transactions);
    assert_eq!(app.tx.goal_filter, Some(goal.id));
    assert!(app.visible_txs().iter().any(|t| t.id == tx.id));
    assert!(app.visible_txs().iter().all(|t| t.goal == Some(goal.id)));

    // Goals tab: 'e' still opens GoalForm
    app.on_msg(press(KeyCode::Char('6')));
    app.on_msg(press(KeyCode::Char('e')));
    assert!(matches!(app.overlay, Overlay::GoalForm(_)));
}

#[test]
fn command_palette_quick_export_csv_json_and_backup() {
    use walnut_core::repo::Repository;
    use walnut_sqlite::SqliteRepo;

    let nonce = chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0);
    let tmp_dir = std::env::temp_dir().join(format!("walnut_test_palette_export_{nonce}"));
    std::fs::create_dir_all(&tmp_dir).unwrap();
    let tmp_db = tmp_dir.join("walnut.db");
    {
        let mut repo = SqliteRepo::open(&tmp_db).unwrap();
        populate(&mut repo, demo_today(), 7).unwrap();
    }
    let repo = SqliteRepo::open(&tmp_db).unwrap();
    let mut app = App::new_with_config(
        Box::new(repo),
        demo_today(),
        Keymap::default(),
        walnut_tui::config::AppConfig::default(),
    )
    .unwrap();
    app.db_path = Some(tmp_db.clone());

    // Quick export CSV
    app.on_msg(press(KeyCode::Char(':')));
    type_text(&mut app, "Export CSV (quick save)");
    app.on_msg(press(KeyCode::Enter));
    let csv_file = std::fs::read_dir(tmp_dir.join("exports"))
        .unwrap()
        .filter_map(Result::ok)
        .find(|e| e.path().extension().is_some_and(|ext| ext == "csv"))
        .expect("quick csv export created");
    let csv_text = std::fs::read_to_string(csv_file.path()).unwrap();
    assert!(csv_text.lines().count() > 5);

    // Quick export JSON
    app.on_msg(press(KeyCode::Char(':')));
    type_text(&mut app, "Export JSON (quick save)");
    app.on_msg(press(KeyCode::Enter));
    let json_file = std::fs::read_dir(tmp_dir.join("exports"))
        .unwrap()
        .filter_map(Result::ok)
        .find(|e| e.path().extension().is_some_and(|ext| ext == "json"))
        .expect("quick json export created");
    let json_text = std::fs::read_to_string(json_file.path()).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&json_text).unwrap();
    assert!(parsed.as_array().is_some_and(|a| !a.is_empty()));

    // Backup database now
    app.on_msg(press(KeyCode::Char(':')));
    type_text(&mut app, "Backup database now");
    app.on_msg(press(KeyCode::Enter));
    let bak_file = std::fs::read_dir(tmp_dir.join("backups"))
        .unwrap()
        .filter_map(Result::ok)
        .find(|e| e.path().extension().is_some_and(|ext| ext == "db"))
        .expect("backup db created");
    let bak_repo = SqliteRepo::open(&bak_file.path()).unwrap();
    assert!(bak_repo.integrity_ok().unwrap());
    assert!(!bak_repo.transactions(&Default::default()).unwrap().is_empty());

    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[test]
fn transaction_form_goal_link_and_unlink_roundtrip() {
    use walnut_tui::form::Field;

    let mut app = app();
    let goal = app.data.goals.iter().find(|g| !g.archived).unwrap().clone();

    // Create tx linked to goal
    app.on_msg(press(KeyCode::Char('a')));
    type_text(&mut app, "25.00");
    app.on_msg(press(KeyCode::Tab)); // Date
    app.on_msg(press(KeyCode::Tab)); // Title
    type_text(&mut app, "Goal Contribution");
    for _ in 0..10 {
        if let Overlay::Form(f) = &app.overlay
            && f.field == Field::Goal
        {
            break;
        }
        app.on_msg(press(KeyCode::Tab));
    }
    app.on_msg(press(KeyCode::Right));
    app.on_msg(press(KeyCode::Enter));
    assert!(matches!(app.overlay, Overlay::None));

    let created = app
        .data
        .transactions
        .iter()
        .find(|t| t.title == "Goal Contribution")
        .unwrap()
        .clone();
    assert_eq!(created.goal, Some(goal.id));

    // Edit tx to unlink goal -> None
    app.on_msg(press(KeyCode::Char('2'))); // Transactions
    let idx = app.visible_txs().iter().position(|t| t.id == created.id).unwrap();
    app.tx.table.select(Some(idx));
    app.on_msg(press(KeyCode::Char('e')));
    for _ in 0..10 {
        if let Overlay::Form(f) = &app.overlay
            && f.field == Field::Goal
        {
            break;
        }
        app.on_msg(press(KeyCode::Tab));
    }
    app.on_msg(press(KeyCode::Left)); // back to (none)
    app.on_msg(press(KeyCode::Enter));
    assert!(matches!(app.overlay, Overlay::None));
    let updated = app
        .data
        .transactions
        .iter()
        .find(|t| t.id == created.id)
        .unwrap();
    assert_eq!(updated.goal, None);
}

#[test]
fn budget_form_preserves_added_scope_when_editing_other_fields() {
    use walnut_core::model::{BudgetScope, NewBudget};
    use walnut_core::money::Money;
    use walnut_core::budget::Period;
    use walnut_tui::form::BudgetField;

    let mut app = app();
    let tx_ids = vec![app.data.transactions[0].id, app.data.transactions[1].id];
    let added_budget = NewBudget {
        name: "Custom Added".into(),
        limit: Money::from_minor(30000, app.data.settings.base_currency),
        period: Period::Monthly,
        scope: BudgetScope::Added(tx_ids.clone()),
        income: false,
        archived: false,
    };
    app.repo.add_budget(added_budget).unwrap();
    app.reload();

    app.on_msg(press(KeyCode::Char('5'))); // Budgets
    let pos = app
        .visible_budgets()
        .iter()
        .position(|b| b.name == "Custom Added")
        .unwrap();
    app.budget_sel = pos;
    app.on_msg(press(KeyCode::Char('e')));
    for _ in 0..5 {
        if let Overlay::BudgetForm(f) = &app.overlay
            && f.field == BudgetField::Limit
        {
            break;
        }
        app.on_msg(press(KeyCode::Tab));
    }
    for _ in 0..6 {
        app.on_msg(press(KeyCode::Backspace));
    }
    type_text(&mut app, "450");
    app.on_msg(press(KeyCode::Enter));
    assert!(matches!(app.overlay, Overlay::None));
    let saved = app.data.budgets.iter().find(|b| b.name == "Custom Added").unwrap();
    assert_eq!(saved.scope, BudgetScope::Added(tx_ids));
    assert_eq!(saved.limit.to_decimal().to_string(), "450.00");
}

