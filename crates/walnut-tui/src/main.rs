//! The `walnut` binary: sets up the terminal, starts the input thread and runs the event loop.

use std::io::stdout;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

use clap::Parser;
use color_eyre::Result;
use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyEventKind};
use ratatui::crossterm::execute;
use walnut_core::rates::RateProvider;
#[cfg(not(feature = "http"))]
use walnut_core::rates::StaticRates;
use walnut_core::repo::{MemoryRepo, Repository};
#[cfg(not(feature = "http"))]
use walnut_core::sample::demo_rates;
use walnut_core::sample::{demo_today, populate, seed_starter_categories};
use walnut_core::scheduler::materialize_recurring;
use walnut_diesel::DieselRepo;
use walnut_sqlite::SqliteRepo;
use walnut_tui::app::{App, Msg};
use walnut_tui::cli::{Cli, Commands};
use walnut_tui::cli_handler::handle_command;
use walnut_tui::config::AppConfig;
use walnut_tui::keymap::Keymap;
use walnut_tui::ui;

// ANCHOR: main
fn main() -> Result<()> {
    color_eyre::install()?; // pretty error reports; also restores the terminal before printing them

    // Initialize structured file logger (~/.local/share/walnut/walnut.log)
    walnut_tui::logging::init();

    let cli = Cli::parse();

    let mut cfg = AppConfig::load_or_default(cli.config.as_deref());
    let is_clean = cli.clean;

    // Resolve storage backend
    let mut sqlite_storage: Option<SqliteRepo> = None;
    let mut repo: Box<dyn Repository> = if let Some(diesel_opt) = cli.diesel {
        let db_path = diesel_opt.unwrap_or_else(|| PathBuf::from("walnut.db"));
        let mut diesel_repo = DieselRepo::open(&db_path).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
        if is_clean {
            if diesel_repo.categories().map(|c| c.is_empty()).unwrap_or(true) {
                seed_starter_categories(&mut diesel_repo).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
            }
        } else if diesel_repo.accounts().map(|a| a.is_empty()).unwrap_or(true) {
            populate(&mut diesel_repo, demo_today(), 7).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
        }
        Box::new(diesel_repo)
    } else if let Some(ref db_path) = cli.db {
        let mut sqlite_repo = SqliteRepo::open(db_path).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
        if is_clean {
            if sqlite_repo.categories().map(|c| c.is_empty()).unwrap_or(true) {
                seed_starter_categories(&mut sqlite_repo).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
            }
        } else if sqlite_repo.accounts().map(|a| a.is_empty()).unwrap_or(true) {
            populate(&mut sqlite_repo, demo_today(), 7).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
        }
        sqlite_storage = Some(SqliteRepo::open(db_path).map_err(|e| color_eyre::eyre::eyre!("{e}"))?);
        Box::new(sqlite_repo)
    } else if let Some(ref db_path) = cfg.general.database_path {
        let path = Path::new(db_path);
        let mut sqlite_repo = SqliteRepo::open(path).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
        if is_clean {
            if sqlite_repo.categories().map(|c| c.is_empty()).unwrap_or(true) {
                seed_starter_categories(&mut sqlite_repo).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
            }
        } else if sqlite_repo.accounts().map(|a| a.is_empty()).unwrap_or(true) {
            populate(&mut sqlite_repo, demo_today(), 7).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
        }
        sqlite_storage = Some(SqliteRepo::open(path).map_err(|e| color_eyre::eyre::eyre!("{e}"))?);
        Box::new(sqlite_repo)
    } else {
        // If walnut.db exists in current directory or user is running CLI maintenance, use walnut.db
        let default_db = PathBuf::from("walnut.db");
        if default_db.exists() || matches!(cli.command, Some(Commands::Doctor(_)) | Some(Commands::Vacuum)) {
            let mut sqlite_repo = SqliteRepo::open(&default_db).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
            if is_clean {
                if sqlite_repo.categories().map(|c| c.is_empty()).unwrap_or(true) {
                    seed_starter_categories(&mut sqlite_repo).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
                }
            } else if sqlite_repo.accounts().map(|a| a.is_empty()).unwrap_or(true) {
                populate(&mut sqlite_repo, demo_today(), 7).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
            }
            sqlite_storage = Some(SqliteRepo::open(&default_db).map_err(|e| color_eyre::eyre::eyre!("{e}"))?);
            Box::new(sqlite_repo)
        } else {
            let mut mem = MemoryRepo::new();
            if is_clean {
                seed_starter_categories(&mut mem).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
            } else {
                populate(&mut mem, demo_today(), 7).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
            }
            Box::new(mem)
        }
    };

    // Materialize any due recurring transactions if auto_scheduler is enabled
    if cfg.maintenance.auto_scheduler {
        let _ = materialize_recurring(repo.as_mut(), demo_today());
    }

    // If a CLI subcommand was provided, execute it and exit
    if let Some(command) = cli.command {
        return handle_command(command, repo, sqlite_storage.as_ref(), &mut cfg, cli.config.as_deref());
    }

    // Otherwise launch TUI
    let mut keymap = Keymap::default();
    cfg.apply_to_keymap(&mut keymap);

    let mut app = App::new(repo, demo_today(), keymap).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
    app.theme = cfg.resolve_theme();
    app.config = cfg.clone();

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
