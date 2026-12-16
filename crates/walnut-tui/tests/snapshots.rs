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

fn render(app: &mut App) -> String {
    buffer_to_text(&render_to_buffer(110, 36, |f| walnut_tui::ui::draw(f, app)))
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
