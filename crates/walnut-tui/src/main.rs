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
use walnut_core::sample::{demo_rates, demo_today, populate};
use walnut_diesel::DieselRepo;
use walnut_sqlite::SqliteRepo;
use walnut_tui::app::{App, Msg};
use walnut_tui::keymap::Keymap;
use walnut_tui::ui;

// ANCHOR: main
fn main() -> Result<()> {
    color_eyre::install()?; // pretty error reports; also restores the terminal before printing them

    let args: Vec<String> = std::env::args().collect();
    let repo: Box<dyn Repository> = if let Some(pos) = args.iter().position(|a| a == "--diesel") {
        let db_path = args.get(pos + 1).map(Path::new).unwrap_or_else(|| Path::new("walnut.db"));
        let diesel_repo = DieselRepo::open(db_path).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
        Box::new(diesel_repo)
    } else if let Some(pos) = args.iter().position(|a| a == "--db") {
        let db_path = args.get(pos + 1).map(Path::new).unwrap_or_else(|| Path::new("walnut.db"));
        let sqlite_repo = SqliteRepo::open(db_path).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
        Box::new(sqlite_repo)
    } else {
        let mut mem = MemoryRepo::new();
        populate(&mut mem, demo_today(), 7).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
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
