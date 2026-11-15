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
    App::new(Box::new(repo), demo_today(), Keymap::default()).unwrap()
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
    app.on_msg(press(KeyCode::Char('6')));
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
    app.on_msg(press(KeyCode::Char('3')));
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
    app.on_msg(press(KeyCode::Char('4')));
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
