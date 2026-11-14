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
use walnut_core::rates::{RateProvider, StaticRates};
use walnut_core::repo::{MemoryRepo, Repository};
use walnut_core::sample::{demo_rates, demo_today, populate, seed_starter_categories};
use walnut_diesel::DieselRepo;
use walnut_sqlite::SqliteRepo;
use walnut_tui::app::{App, Msg};
use walnut_tui::keymap::Keymap;
use walnut_tui::ui;

// ANCHOR: main
fn main() -> Result<()> {
    color_eyre::install()?; // pretty error reports; also restores the terminal before printing them

    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("Walnut — Multi-currency expense tracker with a terminal UI\n");
        println!("USAGE:");
        println!("  walnut [OPTIONS]\n");
        println!("OPTIONS:");
        println!("  --clean             Start fresh without demo transactions (seeds default categories)");
        println!("  --db [FILE]         Use SQLite storage backend (default: walnut.db)");
        println!("  --diesel [FILE]     Use Diesel ORM storage backend (default: walnut.db)");
        println!("  -h, --help          Print help information");
        return Ok(());
    }

    let is_clean = args.iter().any(|a| a == "--clean");

    let repo: Box<dyn Repository> = if let Some(pos) = args.iter().position(|a| a == "--diesel") {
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
    } else {
        let mut mem = MemoryRepo::new();
        if is_clean {
            seed_starter_categories(&mut mem).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
        } else {
            populate(&mut mem, demo_today(), 7).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
        }
        Box::new(mem)
    };

    let mut app = App::new(repo, demo_today(), Keymap::default()).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;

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
