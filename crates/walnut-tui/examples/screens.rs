//! Renders the real app screens off-screen and writes frames (JSON) for the book.
//! Usage: cargo run -p walnut-tui --example screens -- <out-dir> [screen ...]
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyEventState, KeyModifiers};
use walnut_core::repo::MemoryRepo;
use walnut_core::sample::{demo_today, populate};
use walnut_tui::app::{App, Msg, Tab};
use walnut_tui::export::{buffer_to_json, buffer_to_text, render_to_buffer};
use walnut_tui::keymap::Keymap;

fn key(c: char) -> Msg {
    Msg::Key(KeyEvent { code: KeyCode::Char(c), modifiers: KeyModifiers::NONE, kind: KeyEventKind::Press, state: KeyEventState::NONE })
}

fn special(code: KeyCode) -> Msg {
    Msg::Key(KeyEvent { code, modifiers: KeyModifiers::NONE, kind: KeyEventKind::Press, state: KeyEventState::NONE })
}

fn make_app() -> App {
    let mut repo = MemoryRepo::new();
    populate(&mut repo, demo_today(), 7).unwrap();
    App::new(Box::new(repo), demo_today(), Keymap::default()).unwrap()
}

fn snap(app: &mut App, out: &str, name: &str, title: &str, w: u16, h: u16, text: bool) {
    let buf = render_to_buffer(w, h, |f| walnut_tui::ui::draw(f, app));
    let json = buffer_to_json(&buf, title, app.theme.text, app.theme.bg);
    std::fs::write(format!("{out}/{name}.json"), json.to_string()).unwrap();
    if text {
        println!("{}", buffer_to_text(&buf));
    }
}

fn keys(app: &mut App, text: &str) {
    for c in text.chars() {
        app.on_msg(key(c));
    }
}

fn main() {
    let out = std::env::args().nth(1).unwrap_or_else(|| "frames".into());
    let only: Vec<String> = std::env::args().skip(2).collect();
    std::fs::create_dir_all(&out).unwrap();
    let want = |n: &str| only.is_empty() || only.iter().any(|o| o == n);
    let show = !only.is_empty();
    let (w, h) = (110, 36);

    let mut app = make_app();
    if want("dashboard") {
        snap(&mut app, &out, "dashboard", "walnut — Dashboard", w, h, show);
    }
    app.on_msg(key('2'));
    if want("transactions") {
        snap(&mut app, &out, "transactions", "walnut — Transactions", w, h, show);
    }
    // search + filter + marks
    keys(&mut app, "/coffee");
    app.on_msg(special(KeyCode::Enter));
    keys(&mut app, "jjxx");
    if want("transactions_search") {
        snap(&mut app, &out, "transactions_search", "walnut — searching for \"coffee\", two marked", w, h, show);
    }
    app.on_msg(special(KeyCode::Esc));
    // the add form with validation errors
    app.on_msg(key('a'));
    keys(&mut app, "12.345");
    app.on_msg(special(KeyCode::Enter));
    if want("form_errors") {
        snap(&mut app, &out, "form_errors", "walnut — new transaction (validation errors)", w, h, show);
    }
    // fix it: amount, title with auto category
    app.on_msg(special(KeyCode::Esc));
    app.on_msg(key('a'));
    keys(&mut app, "4.50");
    app.on_msg(special(KeyCode::Tab));
    app.on_msg(special(KeyCode::Tab));
    keys(&mut app, "Coffee");
    if want("form_auto") {
        snap(&mut app, &out, "form_auto", "walnut — new transaction (category suggested from the title)", w, h, show);
    }
    app.on_msg(special(KeyCode::Esc));
    app.on_msg(key(':'));
    keys(&mut app, "thm");
    if want("palette") {
        snap(&mut app, &out, "palette", "walnut — command palette", w, h, show);
    }
    app.on_msg(special(KeyCode::Esc));
    app.on_msg(key('?'));
    if want("help") {
        snap(&mut app, &out, "help", "walnut — help", w, h, show);
    }
    app.on_msg(key('x'));
    app.on_msg(key('3'));
    if want("budgets") {
        snap(&mut app, &out, "budgets", "walnut — Budgets", w, h, show);
    }
    app.on_msg(key('4'));
    if want("goals") {
        snap(&mut app, &out, "goals", "walnut — Goals", w, h, show);
    }
    app.on_msg(key('5'));
    if want("reports") {
        snap(&mut app, &out, "reports", "walnut — Reports", w, h, show);
    }
    app.on_msg(key('6'));
    app.on_msg(special(KeyCode::Down));
    app.on_msg(special(KeyCode::Down));
    app.on_msg(special(KeyCode::Right));
    if want("settings") {
        snap(&mut app, &out, "settings", "walnut — Settings (Nerd Font icons on)", w, h, show);
    }
    // themes
    let mut app = make_app();
    app.on_msg(key('t'));
    if want("light") {
        snap(&mut app, &out, "light", "walnut — light theme", w, h, show);
    }
    app.on_msg(key('t'));
    app.on_msg(key('t'));
    if want("mono") {
        snap(&mut app, &out, "mono", "walnut — NO_COLOR / monochrome theme", w, h, show);
    }
    let _ = Tab::Dashboard;
}
