//! Deterministic screen-rendering snapshot checks across all 8 tabs and core overlays.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyEventState, KeyModifiers};
use walnut_core::repo::MemoryRepo;
use walnut_core::sample::{demo_today, populate};
use walnut_tui::app::{App, Msg, Tab};
use walnut_tui::config::AppConfig;
use walnut_tui::export::{buffer_to_text, render_to_buffer};
use walnut_tui::keymap::Keymap;

fn demo_app() -> App {
    let mut repo = MemoryRepo::new();
    populate(&mut repo, demo_today(), 7).unwrap();
    App::new_with_config(Box::new(repo), demo_today(), Keymap::default(), AppConfig::default()).unwrap()
}

fn render_size(app: &mut App, width: u16, height: u16) -> String {
    buffer_to_text(&render_to_buffer(width, height, |f| walnut_tui::ui::draw(f, app)))
}

fn render(app: &mut App) -> String {
    render_size(app, 110, 36)
}

fn key(code: KeyCode) -> Msg {
    Msg::Key(KeyEvent {
        code,
        modifiers: KeyModifiers::NONE,
        kind: KeyEventKind::Press,
        state: KeyEventState::NONE,
    })
}

#[test]
fn snapshot_all_eight_tabs_render_expected_panels_and_chrome() {
    let mut app = demo_app();

    let expectations: &[(Tab, &[&str])] = &[
        (Tab::Dashboard, &["Walnut", "net worth", "Checking", "Spending", "Cash flow", "Net worth", "Budgets", "Upcoming"]),
        (Tab::Transactions, &["filter all", "search (press /)", "Date", "Category", "Title", "Account", "Amount", "Details", "Summary ("]),
        (Tab::Accounts, &["Accounts", "Checking", "Savings", "Euro Card", "Cash"]),
        (Tab::Categories, &["Categories", "Food", "Groceries", "Coffee"]),
        (Tab::Budgets, &["Budgets", "Monthly spending", "watch out", "of"]),
        (Tab::Goals, &["Goals", "Emergency fund", "Contributions", "Income"]),
        (Tab::Reports, &["Daily spending", "Net worth · 90 days", "←/→ range"]),
        (Tab::Settings, &["Settings", "Theme", "Base currency", "Icon style", "Date format", "Fiscal year start"]),
    ];

    for (tab, needles) in expectations {
        app.tab = *tab;
        let text = render(&mut app);
        assert_eq!(text.lines().count(), 36, "{tab:?} should fill 36 rows");
        for needle in *needles {
            assert!(text.contains(needle), "{tab:?} screen missing {needle:?}:\n{text}");
        }
    }
}

#[test]
fn snapshot_help_and_command_palette_overlays_render_cleanly() {
    let mut app = demo_app();

    app.on_msg(key(KeyCode::Char('?')));
    let help = render(&mut app);
    assert!(help.contains("Keybindings") || help.contains("Help"), "help overlay:\n{help}");
    assert!(help.contains("Quit"), "help missing Quit:\n{help}");

    app.on_msg(key(KeyCode::Esc));
    app.on_msg(key(KeyCode::Char(':')));
    let palette = render(&mut app);
    assert!(palette.contains("Command palette"), "palette overlay:\n{palette}");
    assert!(palette.contains("Go to ›"), "palette missing Go to group:\n{palette}");
    assert!(palette.contains("Filter ›"), "palette missing Filter group:\n{palette}");
}

#[test]
fn snapshot_forms_theme_picker_and_quick_add_overlays_render_cleanly() {
    let mut app = demo_app();

    // 1. Transaction form
    app.on_msg(key(KeyCode::Char('a')));
    let tx_form = render(&mut app);
    assert!(tx_form.contains("New transaction") && tx_form.contains("Category") && tx_form.contains("Subcategory"), "tx form:\n{tx_form}");
    app.on_msg(key(KeyCode::Esc));

    // 2. Quick-add bar
    app.on_msg(key(KeyCode::Char('A')));
    let quick = render(&mut app);
    assert!(quick.contains("Quick add"), "quick add:\n{quick}");
    app.on_msg(key(KeyCode::Esc));

    // 3. Account form
    app.on_msg(key(KeyCode::Char('3')));
    app.on_msg(key(KeyCode::Char('a')));
    let acct_form = render(&mut app);
    assert!(acct_form.contains("New account") && acct_form.contains("Currency"), "acct form:\n{acct_form}");
    app.on_msg(key(KeyCode::Esc));

    // 4. Category form
    app.on_msg(key(KeyCode::Char('4')));
    app.on_msg(key(KeyCode::Char('a')));
    let cat_form = render(&mut app);
    assert!(cat_form.contains("New category") && cat_form.contains("Nerd Icon"), "cat form:\n{cat_form}");
    app.on_msg(key(KeyCode::Esc));

    // 5. Budget form (with Flow field)
    app.on_msg(key(KeyCode::Char('5')));
    app.on_msg(key(KeyCode::Char('a')));
    let bud_form = render(&mut app);
    assert!(bud_form.contains("New budget") && bud_form.contains("Flow") && bud_form.contains("Expense"), "budget form:\n{bud_form}");
    app.on_msg(key(KeyCode::Esc));

    // 6. Goal form (with Flow field)
    app.on_msg(key(KeyCode::Char('6')));
    app.on_msg(key(KeyCode::Char('a')));
    let goal_form = render(&mut app);
    assert!(goal_form.contains("New goal") && goal_form.contains("Flow") && goal_form.contains("Income"), "goal form:\n{goal_form}");
    app.on_msg(key(KeyCode::Esc));

    // 7. Theme picker overlay
    app.on_msg(key(KeyCode::Char(':')));
    for ch in "Switch theme".chars() {
        app.on_msg(key(KeyCode::Char(ch)));
    }
    app.on_msg(key(KeyCode::Enter));
    let theme_picker = render(&mut app);
    assert!(theme_picker.contains("Theme ("), "theme picker:\n{theme_picker}");
}

#[test]
fn snapshot_interactive_states_filter_chip_marked_privacy_and_narrow_terminal() {
    let mut app = demo_app();

    // Dashboard in privacy mode masks balances
    app.on_msg(key(KeyCode::Char('P')));
    let priv_dash = render(&mut app);
    assert!(priv_dash.contains("net worth ••••••"), "privacy header:\n{priv_dash}");
    assert!(priv_dash.contains("••••••"), "privacy balances:\n{priv_dash}");
    app.on_msg(key(KeyCode::Char('P')));

    // Transactions with Transfers filter chip + 2 marked items
    app.on_msg(key(KeyCode::Char('2')));
    for _ in 0..7 {
        app.on_msg(key(KeyCode::Char('f')));
    }
    app.on_msg(key(KeyCode::Char(' ')));
    app.on_msg(key(KeyCode::Char(' ')));
    let tx_marked = render(&mut app);
    assert!(tx_marked.contains("transfers"), "filter chip:\n{tx_marked}");
    assert!(tx_marked.contains("2 marked"), "marked indicator:\n{tx_marked}");
    assert!(tx_marked.contains("Selected (2 marked)"), "RHS summary:\n{tx_marked}");

    // Narrow 80x24 terminal renders Dashboard & Transactions without panicking or losing frame height
    app.tab = Tab::Dashboard;
    let narrow_dash = render_size(&mut app, 80, 24);
    assert_eq!(narrow_dash.lines().count(), 24);
    assert!(narrow_dash.contains("Walnut"));

    app.tab = Tab::Transactions;
    let narrow_tx = render_size(&mut app, 80, 24);
    assert_eq!(narrow_tx.lines().count(), 24);
    assert!(narrow_tx.contains("Transactions"));
}
