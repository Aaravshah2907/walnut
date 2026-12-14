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

fn initialize_repo<R: Repository>(repo: &mut R, is_clean: bool, base_cur: Currency) -> Result<()> {
    if is_clean {
        if repo.categories().map_or(true, |c| c.is_empty()) {
            seed_starter_template(repo, base_cur, demo_today()).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
        }
    } else if repo.accounts().map_or(true, |a| a.is_empty()) {
        populate(repo, demo_today(), 7).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
    }
    Ok(())
}

// ANCHOR: main
fn main() -> Result<()> {
    color_eyre::install()?; // pretty error reports; also restores the terminal before printing them

    // Initialize structured file logger (~/.local/share/walnut/walnut.log)
    walnut_tui::logging::init();

    let cli = Cli::parse();

    // The web command owns its API process and should not initialize the TUI's local ledger.
    if let Some(Commands::Web(args)) = cli.command.as_ref() {
        return walnut_tui::cli_handler::run_web(walnut_tui::cli::WebArgs {
            port: args.port,
            api_port: args.api_port,
        });
    }

    let mut cfg = AppConfig::load_or_default(cli.config.as_deref());
    let is_clean = cli.clean;
    // Do not seed demo content into an import target.
    let initialize = !matches!(cli.command, Some(Commands::Import(_)));
    let base_cur = cfg.parsed_base_currency().unwrap_or(Currency::USD);

    // A Cashew dry run is source-only: do not create or migrate the target database.
    if matches!(cli.command.as_ref(), Some(Commands::Import(args)) if args.dry_run) {
        return handle_command(
            cli.command.expect("dry-run import command was checked above"),
            Box::new(MemoryRepo::new()),
            None,
            &mut cfg,
            cli.config.as_deref(),
        );
    }

    // Resolve storage backend
    let mut sqlite_storage: Option<SqliteRepo> = None;
    let mut resolved_db_path: Option<PathBuf> = None;
    let mut repo: Box<dyn Repository> = if let Some(diesel_opt) = cli.diesel {
        let db_path = diesel_opt.unwrap_or_else(|| PathBuf::from("walnut.db"));
        resolved_db_path = Some(db_path.clone());
        let mut diesel_repo = DieselRepo::open(&db_path).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
        if initialize { initialize_repo(&mut diesel_repo, is_clean, base_cur)?; }
        Box::new(diesel_repo)
    } else if let Some(ref db_path) = cli.db {
        resolved_db_path = Some(db_path.clone());
        let mut sqlite_repo = SqliteRepo::open(db_path).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
        if initialize { initialize_repo(&mut sqlite_repo, is_clean, base_cur)?; }
        sqlite_storage = Some(SqliteRepo::open(db_path).map_err(|e| color_eyre::eyre::eyre!("{e}"))?);
        Box::new(sqlite_repo)
    } else if let Some(ref db_path) = cfg.general.database_path {
        let path = Path::new(db_path);
        resolved_db_path = Some(path.to_path_buf());
        let mut sqlite_repo = SqliteRepo::open(path).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
        if initialize { initialize_repo(&mut sqlite_repo, is_clean, base_cur)?; }
        sqlite_storage = Some(SqliteRepo::open(path).map_err(|e| color_eyre::eyre::eyre!("{e}"))?);
        Box::new(sqlite_repo)
    } else {
        // If walnut.db exists in current directory or user is running CLI maintenance, use walnut.db
        let default_db = PathBuf::from("walnut.db");
        if default_db.exists() || matches!(cli.command, Some(Commands::Doctor(_)) | Some(Commands::Vacuum)) {
            resolved_db_path = Some(default_db.clone());
            let mut sqlite_repo = SqliteRepo::open(&default_db).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
            if initialize { initialize_repo(&mut sqlite_repo, is_clean, base_cur)?; }
            sqlite_storage = Some(SqliteRepo::open(&default_db).map_err(|e| color_eyre::eyre::eyre!("{e}"))?);
            Box::new(sqlite_repo)
        } else {
            let mut mem = MemoryRepo::new();
            if initialize { initialize_repo(&mut mem, is_clean, base_cur)?; }
            Box::new(mem)
        }
    };

    // Materialize any due recurring transactions if auto_scheduler is enabled
    if cfg.maintenance.auto_scheduler && !matches!(cli.command, Some(Commands::Import(_))) {
        let _ = materialize_recurring(repo.as_mut(), demo_today());
    }

    // If a CLI subcommand was provided, execute it and exit
    if let Some(command) = cli.command {
        return handle_command(command, repo, sqlite_storage.as_mut(), &mut cfg, cli.config.as_deref());
    }

    // Otherwise launch TUI
    let mut keymap = Keymap::default();
    cfg.apply_to_keymap(&mut keymap);

    let mut app = App::new(repo, demo_today(), keymap).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
    app.theme = cfg.resolve_theme();
    app.config = cfg.clone();
    app.db_path = resolved_db_path;

    run_app(app)
}
// ANCHOR_END: main
