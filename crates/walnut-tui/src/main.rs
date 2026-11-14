//! The `walnut` binary: sets up the terminal, starts the input thread and runs the event loop.

use std::io::stdout;
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

use color_eyre::Result;
use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyEventKind};
use ratatui::crossterm::execute;
use walnut_core::impex::{export_csv, export_json, import_csv, import_json};
use walnut_core::rates::{RateProvider, StaticRates};
use walnut_core::repo::{MemoryRepo, Repository, TxFilter};
use walnut_core::sample::{demo_rates, demo_today, populate, seed_starter_categories};
use walnut_core::scheduler::materialize_recurring;
use walnut_diesel::DieselRepo;
use walnut_sqlite::SqliteRepo;
use walnut_tui::app::{App, Msg};
use walnut_tui::config::AppConfig;
use walnut_tui::keymap::Keymap;
use walnut_tui::theme::Theme;
use walnut_tui::ui;

// ANCHOR: main
fn main() -> Result<()> {
    color_eyre::install()?; // pretty error reports; also restores the terminal before printing them

    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("Walnut — Multi-currency expense tracker with a terminal UI\n");
        println!("USAGE:");
        println!("  walnut [OPTIONS]");
        println!("  walnut export [OPTIONS] [FILE.csv | FILE.json]");
        println!("  walnut import [OPTIONS] <FILE.csv | FILE.json>\n");
        println!("OPTIONS:");
        println!("  --clean             Start fresh without demo transactions (seeds default categories)");
        println!("  --db [FILE]         Use SQLite storage backend (default: walnut.db)");
        println!("  --diesel [FILE]     Use Diesel ORM storage backend (default: walnut.db)");
        println!("  --config [FILE]     Path to config.toml");
        println!("  -h, --help          Print help information");
        return Ok(());
    }

    let config_path = args.iter().position(|a| a == "--config").and_then(|i| args.get(i + 1)).map(Path::new);
    let cfg = AppConfig::load_or_default(config_path);

    let is_clean = args.iter().any(|a| a == "--clean");

    let mut repo: Box<dyn Repository> = if let Some(pos) = args.iter().position(|a| a == "--diesel") {
        let db_path = args.get(pos + 1).filter(|s| !s.starts_with("--")).map(Path::new).unwrap_or_else(|| Path::new("walnut.db"));
        let mut diesel_repo = DieselRepo::open(db_path).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
        if is_clean {
            if diesel_repo.categories().map(|c| c.is_empty()).unwrap_or(true) {
                seed_starter_categories(&mut diesel_repo).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
            }
        } else if diesel_repo.accounts().map(|a| a.is_empty()).unwrap_or(true) {
            populate(&mut diesel_repo, demo_today(), 7).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
        }
        Box::new(diesel_repo)
    } else if let Some(pos) = args.iter().position(|a| a == "--db") {
        let db_path = args.get(pos + 1).filter(|s| !s.starts_with("--")).map(Path::new).unwrap_or_else(|| Path::new("walnut.db"));
        let mut sqlite_repo = SqliteRepo::open(db_path).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
        if is_clean {
            if sqlite_repo.categories().map(|c| c.is_empty()).unwrap_or(true) {
                seed_starter_categories(&mut sqlite_repo).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
            }
        } else if sqlite_repo.accounts().map(|a| a.is_empty()).unwrap_or(true) {
            populate(&mut sqlite_repo, demo_today(), 7).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
        }
        Box::new(sqlite_repo)
    } else if let Some(ref db_path) = cfg.general.database_path {
        let mut sqlite_repo = SqliteRepo::open(Path::new(db_path)).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
        if is_clean {
            if sqlite_repo.categories().map(|c| c.is_empty()).unwrap_or(true) {
                seed_starter_categories(&mut sqlite_repo).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
            }
        } else if sqlite_repo.accounts().map(|a| a.is_empty()).unwrap_or(true) {
            populate(&mut sqlite_repo, demo_today(), 7).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
        }
        Box::new(sqlite_repo)
    } else {
        let mut mem = MemoryRepo::new();
        if is_clean {
            seed_starter_categories(&mut mem).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
        } else {
            populate(&mut mem, demo_today(), 7).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
        }
        Box::new(mem)
    };

    // Subcommands: export and import
    if args.get(1).map(|s| s.as_str()) == Some("export") {
        let target_file = args.get(2).filter(|s| !s.starts_with("--"));
        let is_json = target_file.map(|f| f.ends_with(".json")).unwrap_or(false);
        let content = if is_json {
            export_json(repo.as_ref(), &TxFilter::default()).map_err(|e| color_eyre::eyre::eyre!("{e}"))?
        } else {
            export_csv(repo.as_ref(), &TxFilter::default()).map_err(|e| color_eyre::eyre::eyre!("{e}"))?
        };
        if let Some(path) = target_file {
            std::fs::write(path, content)?;
            println!("Exported transactions to {path}");
        } else {
            print!("{content}");
        }
        return Ok(());
    }

    if args.get(1).map(|s| s.as_str()) == Some("import") {
        let file_path = args.get(2).ok_or_else(|| color_eyre::eyre::eyre!("Please provide a file to import: walnut import <file.csv|file.json>"))?;
        let content = std::fs::read_to_string(file_path)?;
        let count = if file_path.ends_with(".json") {
            import_json(repo.as_mut(), &content).map_err(|e| color_eyre::eyre::eyre!("{e}"))?
        } else {
            import_csv(repo.as_mut(), &content).map_err(|e| color_eyre::eyre::eyre!("{e}"))?
        };
        println!("Successfully imported {count} transactions from {file_path}");
        return Ok(());
    }

    // Materialize any due recurring transactions
    let _ = materialize_recurring(repo.as_mut(), demo_today());

    let mut keymap = Keymap::default();
    cfg.apply_to_keymap(&mut keymap);

    let mut app = App::new(repo, demo_today(), keymap).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
    if let Some(ref t) = cfg.general.theme {
        app.theme = Theme::from_env_or(t);
    }

    let (sender, receiver) = mpsc::channel();
    app.sender = Some(sender.clone());
    app.provider = Some(provider());
    spawn_input_thread(sender);

    let mut terminal = ratatui::init(); // raw mode + alternate screen + a panic hook that undoes both
    execute!(stdout(), EnableMouseCapture)?;
    let result = run(&mut terminal, &mut app, &receiver);
    execute!(stdout(), DisableMouseCapture)?;
    ratatui::restore();
    result
}
// ANCHOR_END: main

#[cfg(feature = "http")]
fn provider() -> Arc<dyn RateProvider + Send + Sync> {
    Arc::new(walnut_core::rates::ExchangeRateApi::new())
}

#[cfg(not(feature = "http"))]
fn provider() -> Arc<dyn RateProvider + Send + Sync> {
    Arc::new(StaticRates(demo_rates()))
}

// ANCHOR: run
fn run(terminal: &mut DefaultTerminal, app: &mut App, messages: &Receiver<Msg>) -> Result<()> {
    while !app.should_quit {
        terminal.draw(|frame| ui::draw(frame, app))?;
        // Block until something happens, then handle everything that is already waiting
        // before redrawing, so a burst of keystrokes costs one frame, not many.
        let Ok(first) = messages.recv() else { break };
        app.on_msg(first);
        while let Ok(more) = messages.try_recv() {
            app.on_msg(more);
        }
    }
    Ok(())
}
// ANCHOR_END: run

// ANCHOR: input_thread
/// Reads terminal events on its own thread and forwards them as `Msg`s. When nothing happens
/// for 250 ms it sends a `Tick`, which drives toast timeouts and spinners.
fn spawn_input_thread(sender: Sender<Msg>) {
    thread::spawn(move || {
        loop {
            let msg = match event::poll(Duration::from_millis(250)) {
                Ok(true) => match event::read() {
                    Ok(Event::Key(key)) if key.kind == KeyEventKind::Press => Msg::Key(key),
                    Ok(Event::Mouse(mouse)) => Msg::Mouse(mouse),
                    Ok(Event::Resize(..)) => Msg::Resize,
                    Ok(_) => continue,
                    Err(_) => break,
                },
                Ok(false) => Msg::Tick,
                Err(_) => break,
            };
            if sender.send(msg).is_err() {
                break; // the app has quit
            }
        }
    });
}
// ANCHOR_END: input_thread
