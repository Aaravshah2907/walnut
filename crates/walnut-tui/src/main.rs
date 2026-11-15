//! The `walnut` binary: sets up storage, parses CLI arguments and runs the event loop.

use std::path::{Path, PathBuf};

use clap::Parser;
use color_eyre::Result;
use walnut_core::repo::{MemoryRepo, Repository};
use walnut_core::sample::{demo_today, populate, seed_starter_template};
use walnut_core::Currency;
use walnut_core::scheduler::materialize_recurring;
use walnut_diesel::DieselRepo;
use walnut_sqlite::SqliteRepo;
use walnut_tui::app::App;
use walnut_tui::cli::{Cli, Commands};
use walnut_tui::cli_handler::handle_command;
use walnut_tui::config::AppConfig;
use walnut_tui::keymap::Keymap;
use walnut_tui::runner::run_app;

// ANCHOR: main
fn main() -> Result<()> {
    color_eyre::install()?; // pretty error reports; also restores the terminal before printing them

    // Initialize structured file logger (~/.local/share/walnut/walnut.log)
    walnut_tui::logging::init();

    let cli = Cli::parse();

    let mut cfg = AppConfig::load_or_default(cli.config.as_deref());
    let is_clean = cli.clean;
    let base_cur = cfg.parsed_base_currency().unwrap_or(Currency::USD);

    // Resolve storage backend
    let mut sqlite_storage: Option<SqliteRepo> = None;
    let mut repo: Box<dyn Repository> = if let Some(diesel_opt) = cli.diesel {
        let db_path = diesel_opt.unwrap_or_else(|| PathBuf::from("walnut.db"));
        let mut diesel_repo = DieselRepo::open(&db_path).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
        if is_clean {
            if diesel_repo.categories().map(|c| c.is_empty()).unwrap_or(true) {
                seed_starter_template(&mut diesel_repo, base_cur, demo_today()).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
            }
        } else if diesel_repo.accounts().map(|a| a.is_empty()).unwrap_or(true) {
            populate(&mut diesel_repo, demo_today(), 7).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
        }
        Box::new(diesel_repo)
    } else if let Some(ref db_path) = cli.db {
        let mut sqlite_repo = SqliteRepo::open(db_path).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
        if is_clean {
            if sqlite_repo.categories().map(|c| c.is_empty()).unwrap_or(true) {
                seed_starter_template(&mut sqlite_repo, base_cur, demo_today()).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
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
                seed_starter_template(&mut sqlite_repo, base_cur, demo_today()).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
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
                    seed_starter_template(&mut sqlite_repo, base_cur, demo_today()).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
                }
            } else if sqlite_repo.accounts().map(|a| a.is_empty()).unwrap_or(true) {
                populate(&mut sqlite_repo, demo_today(), 7).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
            }
            sqlite_storage = Some(SqliteRepo::open(&default_db).map_err(|e| color_eyre::eyre::eyre!("{e}"))?);
            Box::new(sqlite_repo)
        } else {
            let mut mem = MemoryRepo::new();
            if is_clean {
                seed_starter_template(&mut mem, base_cur, demo_today()).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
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

    run_app(app)
}
// ANCHOR_END: main
