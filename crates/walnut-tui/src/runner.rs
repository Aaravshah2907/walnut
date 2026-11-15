//! Terminal runner for Walnut TUI applications.

use std::io::stdout;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

use color_eyre::Result;
use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyEventKind};
use ratatui::crossterm::execute;
use walnut_core::rates::RateProvider;
#[cfg(not(feature = "http"))]
use walnut_core::rates::StaticRates;
#[cfg(not(feature = "http"))]
use walnut_core::sample::demo_rates;
use crate::app::{App, Msg};
use crate::ui;

#[cfg(feature = "http")]
pub fn default_rate_provider() -> Arc<dyn RateProvider + Send + Sync> {
    Arc::new(walnut_core::rates::ExchangeRateApi::new())
}

#[cfg(not(feature = "http"))]
pub fn default_rate_provider() -> Arc<dyn RateProvider + Send + Sync> {
    Arc::new(StaticRates(demo_rates()))
}

/// Spawns input thread listening for terminal events.
pub fn spawn_input_thread(sender: Sender<Msg>) {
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
                break;
            }
        }
    });
}

/// Run an interactive TUI session with ratatui terminal lifecycle management.
pub fn run_app(mut app: App) -> Result<()> {
    let (sender, receiver) = mpsc::channel();
    app.sender = Some(sender.clone());
    if app.provider.is_none() {
        app.provider = Some(default_rate_provider());
    }
    spawn_input_thread(sender);

    let mut terminal = ratatui::init();
    execute!(stdout(), EnableMouseCapture)?;
    let result = run_loop(&mut terminal, &mut app, &receiver);
    execute!(stdout(), DisableMouseCapture)?;
    ratatui::restore();
    result
}

fn run_loop(terminal: &mut DefaultTerminal, app: &mut App, messages: &Receiver<Msg>) -> Result<()> {
    while !app.should_quit {
        terminal.draw(|frame| ui::draw(frame, app))?;
        let Ok(first) = messages.recv() else { break };
        app.on_msg(first);
        while let Ok(more) = messages.try_recv() {
            app.on_msg(more);
        }
    }
    Ok(())
}
