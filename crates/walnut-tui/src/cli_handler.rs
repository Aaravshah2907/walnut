//! Handlers for Walnut command-line subcommands.

use std::fs;
use std::io::{self, IsTerminal};
use std::net::TcpStream;
use std::process::{Child, Command, Stdio};
use std::str::FromStr;
use std::thread;
use std::time::{Duration, Instant};
use chrono::Local;
use clap::CommandFactory;
use color_eyre::Result;
use rust_decimal::Decimal;
use walnut_core::currency::Currency;
use walnut_core::impex::{export_csv, export_json, import_csv, import_json};
use walnut_core::model::*;
use walnut_core::money::{Money, Rounding};
use walnut_core::rates::RateTable;
use walnut_core::repo::{Repository, TxFilter};
use walnut_core::report::{Converter, account_balance, monthly_totals, net_worth};
use walnut_core::rules::TitleRules;
use walnut_sqlite::SqliteRepo;

use crate::cli::*;
use crate::config::AppConfig;
use crate::theme::Theme;

pub fn handle_command(
    cmd: Commands,
    mut repo: Box<dyn Repository>,
    mut sqlite_repo: Option<&mut SqliteRepo>,
    cfg: &mut AppConfig,
    config_path: Option<&std::path::Path>,
) -> Result<()> {
    match cmd {
        Commands::Add(args) => handle_add(repo.as_mut(), args),
        Commands::Export(args) => handle_export(repo.as_ref(), args),
        Commands::Import(args) => handle_import(repo.as_mut(), sqlite_repo.as_deref_mut(), args),
        Commands::Backup(args) => handle_backup(sqlite_repo.as_deref(), args),
        Commands::Search(args) => handle_search(repo.as_ref(), sqlite_repo.as_deref(), args),
        Commands::Summary => handle_summary(repo.as_ref()),
        Commands::Config(args) => handle_config(cfg, config_path, args),
        Commands::Completions(args) => handle_completions(args),
        Commands::Setup => handle_setup(),
        Commands::Doctor(args) => handle_doctor(sqlite_repo.as_deref(), args),
        Commands::Vacuum => handle_vacuum(sqlite_repo.as_deref()),
        Commands::Account(args) => handle_account(repo.as_mut(), args),
        Commands::Category(args) => handle_category(repo.as_mut(), args),
        Commands::Analytics(args) => handle_analytics(repo.as_ref(), args),
        Commands::Budget(args) => handle_budget(repo.as_mut(), args),
        Commands::Goal(args) => handle_goal(repo.as_mut(), args),
        Commands::Transfer(args) => handle_transfer(repo.as_mut(), args),
        Commands::Theme(args) => handle_theme(cfg, config_path, args),
        Commands::Settings(args) => handle_settings(repo, cfg, config_path, args),
        Commands::Recurring(args) => handle_recurring(repo.as_mut(), args),
        Commands::Web(_) => Err(color_eyre::eyre::eyre!(
            "The web command must be dispatched before local finance storage is opened."
        )),
    }
}

/// Start the API and Trunk dev server as a coordinated local web instance.
pub fn run_web(args: WebArgs) -> Result<()> {
    let tui_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let root = tui_dir.join("../..").canonicalize()?;
    let web_dir = root.join("extras/walnut-web");
    if !web_dir.join("index.html").exists() {
        return Err(color_eyre::eyre::eyre!(
            "Could not find the Walnut web app at {}",
            web_dir.display()
        ));
    }

    let api_addr = format!("127.0.0.1:{}", args.api_port);
    let web_base_url = local_web_base_url(args.port);
    let mut api = Command::new("cargo")
        .args(["run", "-p", "walnut-server"])
        .current_dir(&root)
        .env("WALNUT_ADDR", &api_addr)
        .env("WALNUT_BASE_URL", &web_base_url)
        .stdin(Stdio::null())
        .spawn()
        .map_err(|e| color_eyre::eyre::eyre!("Could not start walnut-server using cargo: {e}"))?;

    if let Err(error) = wait_for_api(&mut api, args.api_port) {
        let _ = api.kill();
        let _ = api.wait();
        return Err(error);
    }

    println!("Walnut API is running on http://{api_addr}");
    println!(
        "Starting the web app at http://127.0.0.1:{} (press Ctrl-C to stop)",
        args.port
    );
    let mut web = match Command::new("trunk")
        .args([
            "serve",
            "--address",
            "127.0.0.1",
            "--port",
            &args.port.to_string(),
            "--proxy-backend",
            &format!("http://{api_addr}/api/"),
            "--proxy-rewrite",
            "/api/",
        ])
        .current_dir(&web_dir)
        .spawn()
    {
        Ok(child) => child,
        Err(error) => {
            let _ = api.kill();
            let _ = api.wait();
            return Err(color_eyre::eyre::eyre!(
                "Could not start Trunk. Install it with `cargo install trunk --locked`: {error}"
            ));
        }
    };

    let web_result = web.wait();
    let _ = api.kill();
    let _ = api.wait();
    let status = web_result?;
    if !status.success() {
        return Err(color_eyre::eyre::eyre!("Trunk exited with {status}"));
    }
    Ok(())
}

fn wait_for_api(api: &mut Child, port: u16) -> Result<()> {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        if let Some(status) = api.try_wait()? {
            return Err(color_eyre::eyre::eyre!(
                "walnut-server exited before becoming ready ({status})"
            ));
        }
        if TcpStream::connect(("127.0.0.1", port)).is_ok() {
            return Ok(());
        }
        if Instant::now() >= deadline {
            return Err(color_eyre::eyre::eyre!(
                "Timed out waiting for walnut-server on 127.0.0.1:{port}"
            ));
        }
        thread::sleep(Duration::from_millis(100));
    }
}

fn local_web_base_url(port: u16) -> String {
    format!("http://127.0.0.1:{port}")
}

fn handle_add(repo: &mut dyn Repository, mut args: AddArgs) -> Result<()> {
    let accounts = repo.accounts()?;
    if accounts.is_empty() {
        return Err(color_eyre::eyre::eyre!(
            "No accounts found. Please initialize an account in Walnut before adding transactions."
        ));
    }

    // Launch interactive CLI wizard if title or amount is omitted
    if args.title.is_none() || args.amount.is_none() {
        println!("=== Walnut Transaction Wizard ===");
        let mut stdin = io::stdin().lines();

        if args.title.is_none() {
            print!("Transaction title / description: ");
            io::Write::flush(&mut io::stdout())?;
            let title_line = stdin.next().transpose()?.unwrap_or_default().trim().to_string();
            if title_line.is_empty() {
                return Err(color_eyre::eyre::eyre!("Title cannot be empty."));
            }
            args.title = Some(title_line);
        }

        if args.amount.is_none() {
            print!("Amount (negative for expense e.g. -12.50, positive for income e.g. 500): ");
            io::Write::flush(&mut io::stdout())?;
            let amt_line = stdin.next().transpose()?.unwrap_or_default().trim().to_string();
            if amt_line.is_empty() {
                return Err(color_eyre::eyre::eyre!("Amount cannot be empty."));
            }
            args.amount = Some(amt_line);
        }

        if args.account.is_none() && accounts.len() > 1 {
            println!("Select account:");
            for (i, acc) in accounts.iter().enumerate() {
                println!("  {}) {} ({})", i + 1, acc.name, acc.currency);
            }
            print!("Choice [1-{}, default 1]: ", accounts.len());
            io::Write::flush(&mut io::stdout())?;
            let choice_line = stdin.next().transpose()?.unwrap_or_default().trim().to_string();
            if let Ok(idx) = choice_line.parse::<usize>()
                && idx > 0 && idx <= accounts.len() {
                    args.account = Some(accounts[idx - 1].name.clone());
                }
        }
    }

    let title = args.title.expect("title resolved");
    let raw_amt_str = args.amount.expect("amount resolved");

    let account = if let Some(ref acct_query) = args.account {
        accounts
            .iter()
            .find(|a| a.name.eq_ignore_ascii_case(acct_query) || a.id.0.to_string() == *acct_query)
            .ok_or_else(|| color_eyre::eyre::eyre!("Account not found: {acct_query}"))?
    } else {
        &accounts[0]
    };

    let currency = if let Some(ref code) = args.currency {
        Currency::from_code(code).map_err(|e| color_eyre::eyre::eyre!("{e}"))?
    } else {
        account.currency
    };

    let raw_amt = raw_amt_str.replace(['$', '€', '£', '¥', ','], "");
    let amount = Money::parse(&raw_amt, currency).or_else(|_| {
        let dec = Decimal::from_str(&raw_amt)?;
        Money::from_decimal(dec, currency, Rounding::HalfEven).map_err(|e| color_eyre::eyre::eyre!("{e}"))
    })?;

    let categories = repo.categories()?;
    let category_id = if let Some(ref cat_query) = args.category {
        categories
            .iter()
            .find(|c| c.name.eq_ignore_ascii_case(cat_query) || c.id.0.to_string() == *cat_query)
            .map(|c| c.id)
            .ok_or_else(|| color_eyre::eyre::eyre!("Category not found: {cat_query}"))?
            .into()
    } else {
        // Auto-suggest category from title using TitleRules
        let mut rules = TitleRules::default();
        let txs = repo.transactions(&TxFilter::default())?;
        for t in txs.iter().rev() {
            if let Some(c) = t.category {
                rules.learn(&t.title, c);
            }
        }
        rules.suggest(&title)
    };

    let date = if let Some(ref d_str) = args.date {
        chrono::NaiveDate::parse_from_str(d_str, "%Y-%m-%d")?
    } else {
        Local::now().date_naive()
    };

    let tags = args
        .tags
        .map(|t| t.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect())
        .unwrap_or_default();

    let recurrence = if let Some(ref r_str) = args.repeat {
        let freq = crate::form::RecurrenceFreq::parse(r_str)
            .ok_or_else(|| color_eyre::eyre::eyre!("Invalid repeat frequency: '{r_str}'. Expected: monthly, bi-weekly, weekly, quarterly, yearly, daily"))?;
        let mut rec = freq.to_recurrence(date);
        if let Some(ref mut r) = rec {
            if let Some(count) = args.count {
                *r = r.with_count(count);
            } else if let Some(ref e_str) = args.end {
                let end_d = chrono::NaiveDate::parse_from_str(e_str, "%Y-%m-%d")
                    .map_err(|e| color_eyre::eyre::eyre!("Invalid end date: {e}"))?;
                if end_d < date {
                    return Err(color_eyre::eyre::eyre!("End date cannot be earlier than start date"));
                }
                r.end = Some(end_d);
            }
        }
        rec
    } else {
        None
    };

    let new_tx = NewTransaction {
        account: account.id,
        category: category_id,
        title: title.clone(),
        note: args.note.unwrap_or_default(),
        amount,
        date,
        kind: TxKind::Normal,
        status: TxStatus::Paid,
        rate_to_base: None,
        recurrence,
        tags,
        goal: None,
    };

    let created = repo.add_transaction(new_tx)?;
    let cat_name = categories
        .iter()
        .find(|c| Some(c.id) == created.category)
        .map(|c| c.name.as_str())
        .unwrap_or("Uncategorized");

    let rec_str = if let Some(ref r) = created.recurrence {
        format!(" [↻ {}]", crate::fmt::describe_recurrence(r))
    } else {
        String::new()
    };

    println!(
        "Recorded #{}: {} | {} | {} | {} ({}){}",
        created.id,
        created.date.format("%Y-%m-%d"),
        created.title,
        created.amount,
        account.name,
        cat_name,
        rec_str
    );
    Ok(())
}

fn handle_export(repo: &dyn Repository, args: ExportArgs) -> Result<()> {
    let is_json = match args.format {
        ExportFormat::Json => true,
        ExportFormat::Csv => args.file.as_ref().map(|f| f.ends_with(".json")).unwrap_or(false),
    };

    let content = if is_json {
        export_json(repo, &TxFilter::default()).map_err(|e| color_eyre::eyre::eyre!("{e}"))?
    } else {
        export_csv(repo, &TxFilter::default()).map_err(|e| color_eyre::eyre::eyre!("{e}"))?
    };

    if let Some(path) = args.file {
        fs::write(&path, content)?;
        println!("Exported transactions to {}", path.display());
    } else {
        print!("{content}");
    }
    Ok(())
}

fn handle_import(repo: &mut dyn Repository, sqlite_repo: Option<&mut SqliteRepo>, args: ImportArgs) -> Result<()> {
    let bytes = fs::read(&args.file)?;
    if bytes.starts_with(b"SQLite format 3\0") {
        if args.dry_run {
            let preview = walnut_sqlite::cashew::preview_cashew(&args.file)
                .map_err(|e| color_eyre::eyre::eyre!("Cashew preview failed: {e}"))?;
            println!("Cashew import preview (no changes): {} wallet(s), {} categor(ies), {} goal(s), {} transaction(s) ({} historical), {} upcoming schedule(s), {} transfer pair(s), {} supported budget(s), {} skipped income budget(s).", preview.wallets, preview.categories, preview.goals, preview.transactions, preview.historical_transactions, preview.upcoming_schedules, preview.transfer_pairs, preview.supported_budgets, preview.skipped_income_budgets);
            for warning in preview.warnings { eprintln!("Warning: {warning}"); }
            return Ok(());
        }
        let summary = if let Some(sqlite_repo) = sqlite_repo {
            if args.update {
                let stamp = chrono::Local::now().format("%Y-%m-%d_%H-%M-%S");
                let backup_dir = args
                    .file
                    .parent()
                    .unwrap_or_else(|| std::path::Path::new("."))
                    .join("backups");
                let _ = fs::create_dir_all(&backup_dir);
                let _ = sqlite_repo.backup_to(&backup_dir.join(format!("pre-cashew-update-{stamp}.db")));
                walnut_sqlite::cashew::update_cashew_atomic(sqlite_repo, &args.file)
            } else {
                walnut_sqlite::cashew::import_cashew_atomic(sqlite_repo, &args.file)
            }
        } else {
            return Err(color_eyre::eyre::eyre!("Cashew imports require a SQLite-backed Walnut database for atomic writes. Run with --db <FILE> and without --diesel."));
        }
            .map_err(|e| color_eyre::eyre::eyre!("Cashew import failed: {e}"))?;
        println!("Cashew import complete: {} account(s) added, {} reused; {} categor(ies) added, {} reused; {} goal(s) added, {} reused; {} transaction(s) added; {} budget(s) added, {} reused, {} skipped.", summary.accounts_added, summary.accounts_reused, summary.categories_added, summary.categories_reused, summary.goals_added, summary.goals_reused, summary.transactions_added, summary.budgets_added, summary.budgets_reused, summary.budgets_skipped);
        for warning in summary.warnings { eprintln!("Warning: {warning}"); }
        return Ok(());
    }
    if args.dry_run {
        return Err(color_eyre::eyre::eyre!("--dry-run is currently supported only for Cashew SQLite backups."));
    }
    let content = String::from_utf8(bytes).map_err(|e| color_eyre::eyre::eyre!("Import file is neither a SQLite database nor valid UTF-8 text: {e}"))?;
    let count = if args.file.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("json")) {
        import_json(repo, &content).map_err(|e| color_eyre::eyre::eyre!("{e}"))?
    } else {
        import_csv(repo, &content).map_err(|e| color_eyre::eyre::eyre!("{e}"))?
    };
    println!("Successfully imported {count} transaction(s) from {}", args.file.display());
    Ok(())
}

fn handle_backup(sqlite_repo: Option<&SqliteRepo>, args: BackupArgs) -> Result<()> {
    if let Some(sql) = sqlite_repo {
        sql.backup_to(&args.dest).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
        println!("Atomic database backup created at: {}", args.dest.display());
        Ok(())
    } else {
        Err(color_eyre::eyre::eyre!(
            "Backup requires a SQLite database. Please pass --db [FILE]."
        ))
    }
}

fn handle_search(
    repo: &dyn Repository,
    sqlite_repo: Option<&SqliteRepo>,
    args: SearchArgs,
) -> Result<()> {
    let accounts = repo.accounts()?;
    let categories = repo.categories()?;

    let acct_filter_id = args.account.as_deref().and_then(|name| {
        accounts.iter().find(|a| a.id.0.to_string() == name || a.name.eq_ignore_ascii_case(name)).map(|a| a.id)
    });

    let fetch_limit = if args.flow.is_some() || args.account.is_some() { args.limit.max(500) } else { args.limit };
    let raw_transactions: Vec<Transaction> = if let Some(sql) = sqlite_repo {
        let matching_ids = sql.search(&args.query, fetch_limit).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
        let mut res = Vec::new();
        for id in matching_ids {
            if let Ok(tx) = sql.transaction(id) {
                res.push(tx);
            }
        }
        res
    } else {
        let filter = TxFilter {
            text: Some(args.query),
            ..Default::default()
        };
        let mut list = repo.transactions(&filter)?;
        list.truncate(fetch_limit);
        list
    };

    let mut transactions = Vec::new();
    for t in raw_transactions {
        if let Some(aid) = acct_filter_id
            && t.account != aid {
                continue;
            }
        if args.recurring && t.recurrence.is_none() {
            continue;
        }
        if let Some(target_flow) = args.flow {
            let matches_flow = match target_flow {
                CliFlow::Expense => t.amount.minor() < 0,
                CliFlow::Income => t.amount.minor() > 0,
                CliFlow::Investment => {
                    t.category.and_then(|cid| categories.iter().find(|c| c.id == cid)).map(|c| c.flow == Flow::Investment).unwrap_or(false)
                }
                CliFlow::Transfer => {
                    t.category.and_then(|cid| categories.iter().find(|c| c.id == cid)).map(|c| c.flow == Flow::Transfer).unwrap_or(false)
                }
            };
            if !matches_flow {
                continue;
            }
        }
        transactions.push(t);
        if transactions.len() >= args.limit {
            break;
        }
    }

    if transactions.is_empty() {
        println!("No matching transactions found.");
        return Ok(());
    }

    println!("Found {} matching transaction(s):", transactions.len());
    println!("ID     Date         Title                    Amount        Account        Category");
    println!("{}", "-".repeat(80));

    for t in transactions {
        let acct_name = accounts.iter().find(|a| a.id == t.account).map(|a| a.name.as_str()).unwrap_or("Unknown");
        let cat_name = categories.iter().find(|c| Some(c.id) == t.category).map(|c| c.name.as_str()).unwrap_or("-");
        let rec_tag = if t.recurrence.is_some() { " [↻]" } else { "" };
        let formatted_title = format!("{}{rec_tag}", t.title);
        println!(
            "{:<6} {:<12} {:<24} {:>12}  {:<14} {}",
            t.id.0,
            t.date.format("%Y-%m-%d"),
            if formatted_title.len() > 24 { format!("{}...", &formatted_title[..21]) } else { formatted_title },
            t.amount,
            acct_name,
            cat_name
        );
    }
    Ok(())
}

fn handle_summary(repo: &dyn Repository) -> Result<()> {
    let settings = repo.settings()?;
    let rates = repo.rates()?.unwrap_or_else(|| RateTable::new(settings.base_currency));
    let conv = Converter { base: settings.base_currency, rates: &rates };

    let accounts = repo.accounts()?;
    let txs = repo.transactions(&TxFilter::default())?;

    let total_net_worth = net_worth(&accounts, &txs, &conv);
    let today = Local::now().date_naive();
    let monthly = monthly_totals(&txs, &conv, today, 1);
    let current_month = monthly.first();

    println!("=== Walnut Financial Summary ===");
    println!("Base Currency: {}", settings.base_currency);
    println!("Net Worth:     {}\n", total_net_worth);

    if let Some(m) = current_month {
        println!("This Month ({} {}):", m.year, m.month);
        println!("  Income:      {}", m.income);
        println!("  Spending:    {}", m.expense);
        println!("  Net Flow:    {}\n", m.net());
    }

    println!("Accounts:");
    for a in &accounts {
        if a.archived { continue; }
        let balance = account_balance(a, &txs);
        let converted = if a.currency != settings.base_currency {
            format!(" (~ {})", conv.convert(balance).unwrap_or(balance))
        } else {
            String::new()
        };
        println!("  • {:<16} {:>12}{}", a.name, balance, converted);
    }
    Ok(())
}

fn handle_completions(args: CompletionsArgs) -> Result<()> {
    let mut cmd = Cli::command();
    clap_complete::generate(args.shell, &mut cmd, "walnut", &mut io::stdout());
    Ok(())
}

fn handle_config(
    cfg: &mut AppConfig,
    config_path: Option<&std::path::Path>,
    args: ConfigArgs,
) -> Result<()> {
    match args.action {
        ConfigSubcommand::Get { key } => {
            if let Some(val) = cfg.get_property(&key) {
                println!("{val}");
            } else {
                return Err(color_eyre::eyre::eyre!("Key not found: {key}"));
            }
        }
        ConfigSubcommand::Set { key, value } => {
            cfg.set_property(&key, &value).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
            cfg.save(config_path).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
            println!("Updated {} = {}", key, value);
        }
        ConfigSubcommand::List => {
            println!("=== Walnut Configuration & Preferences ===");
            let keys = [
                ("theme", "Color Theme"),
                ("icon_style", "Icon Style (emoji, nerd, symbol)"),
                ("base_currency", "Base / National Currency Code"),
                ("secondary_currency", "Secondary / International Reference Currency"),
                ("displayed_currencies", "Displayed Currencies in Rates Dashboard (comma-separated)"),
                ("database_path", "Default Database File"),
                ("default_account", "Default Account"),
                ("number_format", "Number Format (period_comma, comma_period, space_comma, indian)"),
                ("date_format", "Date Format (YYYY-MM-DD, DD/MM/YYYY, MM/DD/YYYY)"),
                ("show_cents", "Show Cents / Minor Units"),
                ("currency_placement", "Currency Symbol Placement (prefix, suffix)"),
                ("privacy_mode", "Privacy Mode (mask amounts)"),
                ("confirm_delete", "Confirm Before Deleting"),
                ("page_step", "Page Up / Down Step Size"),
                ("week_starts_on", "First Day of Week (monday, sunday)"),
                ("auto_backup", "Auto Backup Database on Exit"),
                ("auto_scheduler", "Auto Advance Recurring Transactions"),
                ("undo_limit", "Maximum Undo History"),
            ];

            for (k, desc) in keys {
                let val = cfg.get_property(k).unwrap_or_else(|| "<default>".into());
                println!("  {:<20} = {:<18} ({})", k, val, desc);
            }
        }
    }
    Ok(())
}

fn find_setup_script(cwd: &std::path::Path, exe: Option<&std::path::Path>) -> Option<std::path::PathBuf> {
    let canonical_exe = exe.and_then(|p| p.canonicalize().ok());
    let script_candidates = [
        cwd.join("setup.sh"),
        exe.and_then(|p| p.parent().map(|d| d.join("../../setup.sh")))
            .unwrap_or_default(),
        canonical_exe
            .as_ref()
            .and_then(|p| p.parent().map(|d| d.join("../share/walnut/setup.sh")))
            .unwrap_or_default(),
        exe.and_then(|p| p.parent().map(|d| d.join("../share/walnut/setup.sh")))
            .unwrap_or_default(),
    ];
    script_candidates.into_iter().find(|p| p.exists())
}

fn handle_setup() -> Result<()> {
    let cwd = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
    let exe = std::env::current_exe().ok();
    let script = find_setup_script(&cwd, exe.as_deref())
        .ok_or_else(|| color_eyre::eyre::eyre!("Could not locate setup.sh. Run from the repository root or reinstall via Homebrew."))?;

    let status = std::process::Command::new("bash")
        .arg(script)
        .status()
        .map_err(|e| color_eyre::eyre::eyre!("Failed to execute setup script: {e}"))?;

    if !status.success() {
        return Err(color_eyre::eyre::eyre!("Setup script exited with status {:?}", status.code()));
    }
    Ok(())
}

fn handle_doctor(sqlite: Option<&SqliteRepo>, args: DoctorArgs) -> Result<()> {
    let Some(sqlite) = sqlite else {
        println!("Note: 'doctor' checks are specific to SQLite database files.");
        return Ok(());
    };

    println!("=== Walnut Database Doctor ===");
    println!("Checking database integrity...");
    let issues = sqlite.doctor_check().map_err(|e| color_eyre::eyre::eyre!("{e}"))?;

    if issues.is_empty() {
        println!("  ✓ PRAGMA integrity_check passed: ok");
        println!("  ✓ PRAGMA foreign_key_check passed: 0 violations");
    } else {
        println!("  ✗ Found {} issue(s):", issues.len());
        for issue in issues {
            println!("    - {issue}");
        }
    }

    if args.rebuild_fts {
        println!("Rebuilding FTS5 full-text search index...");
        sqlite.rebuild_fts().map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
        println!("  ✓ FTS5 search index rebuilt successfully.");
    }

    Ok(())
}

fn handle_vacuum(sqlite: Option<&SqliteRepo>,) -> Result<()> {
    let Some(sqlite) = sqlite else {
        println!("Note: 'vacuum' is specific to SQLite database files.");
        return Ok(());
    };

    println!("Optimizing and vacuuming SQLite database...");
    sqlite.vacuum().map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
    println!("✓ Database vacuumed and defragmented successfully.");
    Ok(())
}

fn handle_account(repo: &mut dyn Repository, args: AccountArgs) -> Result<()> {
    match args.command {
        AccountCommands::List => {
            let accounts = repo.accounts()?;
            let txs = repo.transactions(&TxFilter::default())?;
            println!("\n=== Walnut Accounts ===");
            if accounts.is_empty() {
                println!("No accounts configured. Run 'walnut account add' to create one.");
                return Ok(());
            }
            println!(
                "{:<5} {:<24} {:<14} {:<8} {:>14} {:<10}",
                "ID", "Name", "Kind", "Currency", "Balance", "Archived"
            );
            println!("{:-<77}", "");
            for a in &accounts {
                let bal = account_balance(a, &txs);
                let kind_str = format!("{:?}", a.kind);
                let archived_str = if a.archived { "YES" } else { "No" };
                println!(
                    "{:<5} {:<24} {:<14} {:<8} {:>14} {:<10}",
                    a.id.0, a.name, kind_str, a.currency.code(), bal.to_string(), archived_str
                );
            }
            println!();
            Ok(())
        }
        AccountCommands::Add(args) => {
            let name = if let Some(n) = args.name {
                n.trim().to_string()
            } else {
                print!("Account name: ");
                io::Write::flush(&mut io::stdout())?;
                let mut line = String::new();
                io::stdin().read_line(&mut line)?;
                line.trim().to_string()
            };
            if name.is_empty() {
                return Err(color_eyre::eyre::eyre!("Account name cannot be empty"));
            }

            let kind: AccountKind = if let Some(k) = args.kind {
                k.into()
            } else {
                println!("Account Kind options: 1) Checking  2) Current  3) Salaried  4) Expense  5) Savings  6) Cash  7) CreditCard  8) Investment");
                print!("Choose kind [default: 1]: ");
                io::Write::flush(&mut io::stdout())?;
                let mut line = String::new();
                io::stdin().read_line(&mut line)?;
                match line.trim() {
                    "2" => AccountKind::Current,
                    "3" => AccountKind::Salaried,
                    "4" => AccountKind::Expense,
                    "5" => AccountKind::Savings,
                    "6" => AccountKind::Cash,
                    "7" => AccountKind::CreditCard,
                    "8" => AccountKind::Investment,
                    _ => AccountKind::Checking,
                }
            };

            let currency: Currency = if let Some(c) = args.currency {
                Currency::from_str(&c).map_err(|e| color_eyre::eyre::eyre!("{e}"))?
            } else {
                let settings = repo.settings()?;
                print!("Currency code [default: {}]: ", settings.base_currency.code());
                io::Write::flush(&mut io::stdout())?;
                let mut line = String::new();
                io::stdin().read_line(&mut line)?;
                let c_str = line.trim();
                if c_str.is_empty() {
                    settings.base_currency
                } else {
                    Currency::from_str(c_str).map_err(|e| color_eyre::eyre::eyre!("{e}"))?
                }
            };

            let opening = if let Some(o) = args.opening {
                Money::parse(&o, currency).map_err(|e| color_eyre::eyre::eyre!("{e}"))?
            } else {
                print!("Opening balance [default: 0.00]: ");
                io::Write::flush(&mut io::stdout())?;
                let mut line = String::new();
                io::stdin().read_line(&mut line)?;
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    Money::zero(currency)
                } else {
                    Money::parse(trimmed, currency).map_err(|e| color_eyre::eyre::eyre!("{e}"))?
                }
            };

            let new_acct = NewAccount {
                name,
                kind,
                currency,
                opening_balance: opening,
                archived: false,
            };
            let created = repo.add_account(new_acct)?;
            println!("✓ Account created: [{}] {} ({:?}, {})", created.id.0, created.name, created.kind, created.currency.code());
            Ok(())
        }
        AccountCommands::Edit(args) => {
            let accounts = repo.accounts()?;
            let target = accounts.iter().find(|a| {
                a.id.0.to_string() == args.id_or_name || a.name.eq_ignore_ascii_case(&args.id_or_name)
            }).ok_or_else(|| color_eyre::eyre::eyre!("Account '{}' not found", args.id_or_name))?;

            let mut updated = target.clone();
            let mut changed = false;

            if let Some(new_name) = args.name {
                let n = new_name.trim();
                if !n.is_empty() {
                    updated.name = n.to_string();
                    changed = true;
                }
            }

            if let Some(new_kind) = args.kind {
                updated.kind = new_kind.into();
                changed = true;
            }

            if let Some(arch) = args.archived {
                updated.archived = arch;
                changed = true;
            }

            if !changed {
                println!("No changes specified for account [{}] {}", target.id.0, target.name);
                return Ok(());
            }

            repo.update_account(&updated)?;
            println!("✓ Account [{}] {} updated successfully.", updated.id.0, updated.name);
            Ok(())
        }
        AccountCommands::Delete(args) => {
            let accounts = repo.accounts()?;
            let target = accounts.iter().find(|a| {
                a.id.0.to_string() == args.id_or_name || a.name.eq_ignore_ascii_case(&args.id_or_name)
            }).ok_or_else(|| color_eyre::eyre::eyre!("Account '{}' not found", args.id_or_name))?;

            if !args.force {
                let txs = repo.transactions(&TxFilter { account: Some(target.id), ..Default::default() })?;
                if !txs.is_empty() {
                    println!("Note: Account [{}] {} has {} linked transaction(s).", target.id.0, target.name, txs.len());
                }
            }

            repo.delete_account(target.id)?;
            println!("✓ Account [{}] {} deleted.", target.id.0, target.name);
            Ok(())
        }
    }
}

fn handle_category(repo: &mut dyn Repository, args: CategoryArgs) -> Result<()> {
    match args.command {
        CategoryCommands::List => {
            let categories = repo.categories()?;
            println!("\n=== Walnut Categories ===");
            if categories.is_empty() {
                println!("No categories configured. Run 'walnut category add' to create one.");
                return Ok(());
            }
            println!("{:<5} {:<24} {:<10} {:<6} {:<10} {:<6}", "ID", "Name", "Flow", "Icon", "Color", "Parent");
            println!("{:-<65}", "");
            for c in &categories {
                let flow_str = match c.flow {
                    Flow::Expense => "Expense",
                    Flow::Income => "Income",
                    Flow::Investment => "Investment",
                    Flow::Transfer => "Transfer",
                };
                let parent_str = c.parent.map(|p| p.0.to_string()).unwrap_or_else(|| "-".into());
                println!(
                    "{:<5} {:<24} {:<10} {:<6} {:<10} {:<6}",
                    c.id.0, c.name, flow_str, c.icon.emoji, c.color.to_hex(), parent_str
                );
            }
            println!();
            Ok(())
        }
        CategoryCommands::Add(args) => {
            let name = if let Some(n) = args.name {
                n.trim().to_string()
            } else {
                print!("Category name: ");
                io::Write::flush(&mut io::stdout())?;
                let mut line = String::new();
                io::stdin().read_line(&mut line)?;
                line.trim().to_string()
            };
            if name.is_empty() {
                return Err(color_eyre::eyre::eyre!("Category name cannot be empty"));
            }

            let flow: Flow = if let Some(f) = args.flow {
                f.into()
            } else {
                print!("Flow (1 for Expense, 2 for Income, 3 for Investment, 4 for Transfer) [default: 1]: ");
                io::Write::flush(&mut io::stdout())?;
                let mut line = String::new();
                io::stdin().read_line(&mut line)?;
                match line.trim() {
                    "2" => Flow::Income,
                    "3" => Flow::Investment,
                    "4" => Flow::Transfer,
                    _ => Flow::Expense,
                }
            };

            let icon_str = if let Some(i) = args.icon {
                i.trim().to_string()
            } else {
                print!("Emoji icon [default: 🏷️]: ");
                io::Write::flush(&mut io::stdout())?;
                let mut line = String::new();
                io::stdin().read_line(&mut line)?;
                let trimmed = line.trim();
                if trimmed.is_empty() { "🏷️".to_string() } else { trimmed.to_string() }
            };

            let color = if let Some(c) = args.color {
                Rgb::from_hex(&c).ok_or_else(|| color_eyre::eyre::eyre!("Invalid hex color code: {}", c))?
            } else {
                print!("Hex color [default: #64748b]: ");
                io::Write::flush(&mut io::stdout())?;
                let mut line = String::new();
                io::stdin().read_line(&mut line)?;
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    Rgb(100, 116, 139)
                } else {
                    Rgb::from_hex(trimmed).ok_or_else(|| color_eyre::eyre::eyre!("Invalid hex color code: {}", trimmed))?
                }
            };

            let parent = if let Some(p) = args.parent {
                let cats = repo.categories()?;
                let matched = cats.iter().find(|c| c.id.0.to_string() == p || c.name.eq_ignore_ascii_case(&p))
                    .ok_or_else(|| color_eyre::eyre::eyre!("Parent category '{}' not found", p))?;
                Some(matched.id)
            } else {
                None
            };

            let new_cat = NewCategory {
                name,
                parent,
                flow,
                icon: Icon::new(&icon_str, '•', '•'),
                color,
                archived: false,
            };
            let created = repo.add_category(new_cat)?;
            println!("✓ Category created: [{}] {} ({})", created.id.0, created.name, created.icon.emoji);
            Ok(())
        }
        CategoryCommands::Edit(args) => {
            let categories = repo.categories()?;
            let target = categories.iter().find(|c| {
                c.id.0.to_string() == args.id_or_name || c.name.eq_ignore_ascii_case(&args.id_or_name)
            }).ok_or_else(|| color_eyre::eyre::eyre!("Category '{}' not found", args.id_or_name))?;

            let mut updated = target.clone();
            let mut changed = false;

            if let Some(new_name) = args.name {
                let n = new_name.trim();
                if !n.is_empty() {
                    updated.name = n.to_string();
                    changed = true;
                }
            }

            if let Some(icon) = args.icon {
                let i = icon.trim();
                if !i.is_empty() {
                    updated.icon = Icon::new(i, '•', '•');
                    changed = true;
                }
            }

            if let Some(color) = args.color {
                let hex = color.trim();
                if !hex.is_empty() {
                    updated.color = Rgb::from_hex(hex).ok_or_else(|| color_eyre::eyre::eyre!("Invalid hex color: {hex}"))?;
                    changed = true;
                }
            }

            if let Some(parent_str) = args.parent {
                let p = parent_str.trim();
                if p.eq_ignore_ascii_case("none") || p == "0" || p.is_empty() {
                    updated.parent = None;
                    changed = true;
                } else {
                    let matched = categories.iter().find(|c| c.id.0.to_string() == p || c.name.eq_ignore_ascii_case(p))
                        .ok_or_else(|| color_eyre::eyre::eyre!("Parent category '{p}' not found"))?;
                    if matched.id == updated.id {
                        return Err(color_eyre::eyre::eyre!("Category cannot be its own parent"));
                    }
                    updated.parent = Some(matched.id);
                    changed = true;
                }
            }

            if !changed {
                println!("No changes specified for category [{}] {}", target.id.0, target.name);
                return Ok(());
            }

            repo.update_category(&updated)?;
            println!("✓ Category [{}] {} updated successfully.", updated.id.0, updated.name);
            Ok(())
        }
        CategoryCommands::Delete(args) => {
            let categories = repo.categories()?;
            let target = categories.iter().find(|c| {
                c.id.0.to_string() == args.id_or_name || c.name.eq_ignore_ascii_case(&args.id_or_name)
            }).ok_or_else(|| color_eyre::eyre::eyre!("Category '{}' not found", args.id_or_name))?;

            if !args.force {
                let txs = repo.transactions(&TxFilter { category: Some(target.id), ..Default::default() })?;
                if !txs.is_empty() {
                    println!("Note: Category [{}] {} is referenced in {} transaction(s).", target.id.0, target.name, txs.len());
                }
            }

            repo.delete_category(target.id)?;
            println!("✓ Category [{}] {} deleted.", target.id.0, target.name);
            Ok(())
        }
        CategoryCommands::Learn(args) => {
            let txs = repo.transactions(&TxFilter::default())?;
            let categories = repo.categories()?;
            let mut rules = TitleRules::default();
            let mut learned_instances = 0;
            for t in &txs {
                if let Some(c) = t.category {
                    rules.learn(&t.title, c);
                    learned_instances += 1;
                }
            }
            println!("\n=== Walnut Auto-Categorization Rule Learning ===");
            println!("Analyzed {} transactions across {} categories.", txs.len(), categories.len());
            println!("Learned {learned_instances} title-to-category associations.");
            println!("\nTop Learned Rules:");
            println!("  {:<28} -> {:<20}", "Normalized Title Pattern", "Predicted Category");
            println!("  {}", "-".repeat(54));

            let mut unique_titles: Vec<String> = txs
                .iter()
                .filter(|t| t.category.is_some())
                .map(|t| walnut_core::rules::normalize(&t.title))
                .collect();
            unique_titles.sort();
            unique_titles.dedup();

            let mut shown = 0;
            for title in &unique_titles {
                if let Some(cat_id) = rules.suggest(title) {
                    let cat_name = categories
                        .iter()
                        .find(|c| c.id == cat_id)
                        .map(|c| c.name.as_str())
                        .unwrap_or("unknown");
                    println!("  {:<28} -> {}", title, cat_name);
                    shown += 1;
                    if shown >= args.limit {
                        break;
                    }
                }
            }
            if unique_titles.len() > args.limit {
                println!("  ... and {} more rule pattern(s).", unique_titles.len() - args.limit);
            }
            println!("\n✓ Rule auto-categorization models refreshed.");
            Ok(())
        }
    }
}

fn handle_analytics(repo: &dyn Repository, args: AnalyticsArgs) -> Result<()> {
    let settings = repo.settings()?;
    let rate_table = repo.rates()?.unwrap_or_else(|| RateTable::new(settings.base_currency));
    let conv = Converter { base: settings.base_currency, rates: &rate_table };
    let accounts = repo.accounts()?;
    let categories = repo.categories()?;
    let txs = repo.transactions(&TxFilter::default())?;
    let today = Local::now().date_naive();

    match args.command {
        AnalyticsCommands::Forecast(args) => {
            let acct_filter = if let Some(ref a_name) = args.account {
                let found = accounts.iter().find(|a| a.id.0.to_string() == *a_name || a.name.eq_ignore_ascii_case(a_name))
                    .ok_or_else(|| color_eyre::eyre::eyre!("Account '{}' not found", a_name))?;
                Some(found.id)
            } else {
                None
            };

            let forecast = walnut_core::forecast::generate_forecast(
                &accounts,
                &txs,
                &conv,
                today,
                args.horizon,
                acct_filter,
            );

            println!("\n=== Cashflow Velocity & Forecast ({}) ===", forecast.currency.code());
            println!("  Starting Balance : {}", forecast.starting_balance);
            println!("  Daily Avg Spend  : {} (7d EMA: {}, 30d EMA: {})",
                forecast.velocity.daily_avg_spend,
                forecast.velocity.ema_7d_spend,
                forecast.velocity.ema_30d_spend
            );
            println!("  Daily Avg Income : {}", forecast.velocity.daily_avg_income);
            println!("  Net Daily Velocity: {}", forecast.velocity.daily_net_velocity);

            println!("\n{:<12} {:>6} {:>16} {:>16} {:>16} {:>14}",
                "Date", "Offset", "Expected", "Conservative", "Optimistic", "Commitments"
            );
            println!("{:-<84}", "");

            // Sample milestones: day 7, 14, 30, 60, 90 (or every 10 days)
            let milestones = [7, 14, 30, 45, 60, 75, 90];
            for p in &forecast.trajectory {
                if milestones.contains(&p.day_offset) || p.day_offset == args.horizon || p.scheduled_commitments.minor() != 0 {
                    let commit_str = if p.scheduled_commitments.minor() != 0 {
                        p.scheduled_commitments.to_string()
                    } else {
                        "-".into()
                    };
                    println!(
                        "{:<12} {:>5}d {:>16} {:>16} {:>16} {:>14}",
                        p.date, p.day_offset, p.expected_balance, p.conservative_balance, p.optimistic_balance, commit_str
                    );
                }
            }
            println!();
            Ok(())
        }
        AnalyticsCommands::Runway(args) => {
            let buffer = if let Some(ref b) = args.buffer {
                Some(Money::parse(b, settings.base_currency).map_err(|e| color_eyre::eyre::eyre!("{e}"))?)
            } else {
                None
            };

            let runway = walnut_core::runway::calculate_runway(
                &accounts,
                &txs,
                &conv,
                today,
                args.lookback,
                buffer,
            );

            println!("\n=== Operational Runway & Burn Rate Clock ({}) ===", runway.currency.code());
            println!("  Liquid Balance       : {}", runway.liquid_balance);
            println!("  Daily Net Burn       : {}", runway.net_daily_burn);
            println!("  Monthly Net Burn     : {}", runway.net_monthly_burn);
            println!("  Gross Monthly Spend  : {}", runway.gross_monthly_spend);
            println!("  Health Status        : {:?}", runway.status);

            match runway.days_until_zero {
                Some(days) => {
                    let dep_date = runway.depletion_date.map(|d| d.to_string()).unwrap_or_else(|| "Unknown".into());
                    println!("  \x1b[31;1mRunway Clock         : {} days (estimated zero cash date: {})\x1b[0m", days, dep_date);
                }
                None => {
                    println!("  \x1b[32;1mRunway Clock         : Surplus / Infinite (Net positive cashflow)\x1b[0m");
                }
            }
            println!("  Zero-Income Survival : {} days (depletion: {})",
                runway.zero_income_runway_days, runway.zero_income_depletion_date
            );
            println!();
            Ok(())
        }
        AnalyticsCommands::Subscriptions => {
            let subs = walnut_core::anomaly::audit_subscriptions(&txs, &categories, &conv);
            println!("\n=== Subscription & Recurring Cost Audit ===");
            if subs.is_empty() {
                println!("No repeating subscriptions detected.");
                return Ok(());
            }

            println!(
                "{:<24} {:<16} {:>12} {:<12} {:>16} {:<14}",
                "Subscription", "Category", "Amount", "Frequency", "Annualized Cost", "Alerts"
            );
            println!("{:-<96}", "");

            for s in &subs {
                let freq = format!("{:?} ({})", s.recurrence.unit, s.recurrence.every);
                let alert = if let Some(pct) = s.price_increase_pct {
                    format!("▲ +{:.1}% hike", pct)
                } else {
                    "-".into()
                };
                println!(
                    "{:<24} {:<16} {:>12} {:<12} {:>16} {:<14}",
                    s.title, s.category_name, s.latest_amount, freq, s.annualized_cost, alert
                );
            }
            println!();
            Ok(())
        }
        AnalyticsCommands::Anomalies(args) => {
            let spikes = walnut_core::anomaly::detect_anomalies(&txs, &categories, &conv, args.threshold);
            println!("\n=== Statistical Spending Anomalies (Threshold: Z > {:.1}σ) ===", args.threshold);
            if spikes.is_empty() {
                println!("No spending anomalies detected above the statistical threshold.");
                return Ok(());
            }

            println!(
                "{:<12} {:<24} {:<16} {:>14} {:>14} {:>8}",
                "Date", "Title", "Category", "Amount", "Category Mean", "Z-Score"
            );
            println!("{:-<92}", "");

            for sp in &spikes {
                println!(
                    "{:<12} {:<24} {:<16} {:>14} {:>14} {:>7.1}σ",
                    sp.date, sp.title, sp.category_name, sp.amount, sp.category_mean, sp.z_score
                );
            }
            println!();
            Ok(())
        }
    }
}

fn handle_budget(repo: &mut dyn Repository, args: BudgetArgs) -> Result<()> {
    match args.command {
        BudgetCommands::List => {
            let budgets = repo.budgets()?;
            let categories = repo.categories()?;
            let txs = repo.transactions(&TxFilter::default())?;
            let settings = repo.settings()?;
            let rate_table = repo.rates()?.unwrap_or_else(|| RateTable::new(settings.base_currency));
            let conv = Converter { base: settings.base_currency, rates: &rate_table };
            let today = Local::now().date_naive();

            println!("\n=== Walnut Budgets ===");
            if budgets.is_empty() {
                println!("No budgets configured. Run 'walnut budget add' to create one.");
                return Ok(());
            }
            println!(
                "{:<5} {:<24} {:<10} {:>14} {:>14} {:>8} {:<10}",
                "ID", "Name", "Period", "Spent", "Limit", "Used", "Status"
            );
            println!("{:-<87}", "");
            for b in &budgets {
                let p = b.progress(&txs, &categories, &conv, today);
                let period_str = format!("{:?}", b.period);
                let pct = format!("{:.0}%", p.fraction * 100.0);
                let status_str = match p.status {
                    walnut_core::budget::BudgetStatus::OnTrack => "On Track",
                    walnut_core::budget::BudgetStatus::Warning => "Watch Out",
                    walnut_core::budget::BudgetStatus::Over => "OVER",
                };
                println!(
                    "{:<5} {:<24} {:<10} {:>14} {:>14} {:>8} {:<10}",
                    b.id.0, b.name, period_str, p.spent.to_string(), b.limit.to_string(), pct, status_str
                );
            }
            println!();
            Ok(())
        }
        BudgetCommands::Add(args) => {
            let name = if let Some(n) = args.name {
                n.trim().to_string()
            } else {
                print!("Budget name: ");
                io::Write::flush(&mut io::stdout())?;
                let mut line = String::new();
                io::stdin().read_line(&mut line)?;
                line.trim().to_string()
            };
            if name.is_empty() {
                return Err(color_eyre::eyre::eyre!("Budget name cannot be empty"));
            }

            let currency: Currency = if let Some(c) = args.currency {
                Currency::from_str(&c).map_err(|e| color_eyre::eyre::eyre!("{e}"))?
            } else {
                repo.settings()?.base_currency
            };

            let limit = if let Some(l) = args.limit {
                Money::parse(&l, currency).map_err(|e| color_eyre::eyre::eyre!("{e}"))?
            } else {
                print!("Limit amount: ");
                io::Write::flush(&mut io::stdout())?;
                let mut line = String::new();
                io::stdin().read_line(&mut line)?;
                Money::parse(line.trim(), currency).map_err(|e| color_eyre::eyre::eyre!("{e}"))?
            };

            let period = if let Some(p) = args.period {
                p.into()
            } else {
                walnut_core::budget::Period::Monthly
            };

            let new_budget = NewBudget {
                name,
                limit,
                period,
                scope: BudgetScope::AllSpending,
                income: args.flow.is_some_and(crate::cli::CliBudgetFlow::is_income),
                archived: false,
            };
            let created = repo.add_budget(new_budget)?;
            println!("✓ Budget created: [{}] {} ({:?}, limit {})", created.id.0, created.name, created.period, created.limit);
            Ok(())
        }
        BudgetCommands::Edit(args) => {
            let budgets = repo.budgets()?;
            let target = budgets.iter().find(|b| {
                b.id.0.to_string() == args.id_or_name || b.name.eq_ignore_ascii_case(&args.id_or_name)
            }).ok_or_else(|| color_eyre::eyre::eyre!("Budget '{}' not found", args.id_or_name))?;

            let mut updated = target.clone();
            let mut changed = false;

            if let Some(new_name) = args.name {
                let n = new_name.trim();
                if !n.is_empty() {
                    updated.name = n.to_string();
                    changed = true;
                }
            }

            if let Some(l_str) = args.limit {
                let m = Money::parse(&l_str, target.limit.currency()).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
                updated.limit = m;
                changed = true;
            }

            if let Some(p) = args.period {
                updated.period = p.into();
                changed = true;
            }

            if let Some(f) = args.flow {
                updated.income = f.is_income();
                changed = true;
            }

            if !changed {
                println!("No changes specified for budget [{}] {}", target.id.0, target.name);
                return Ok(());
            }

            repo.update_budget(&updated)?;
            println!("✓ Budget [{}] {} updated successfully.", updated.id.0, updated.name);
            Ok(())
        }
        BudgetCommands::Delete(args) => {
            let budgets = repo.budgets()?;
            let target = budgets.iter().find(|b| {
                b.id.0.to_string() == args.id_or_name || b.name.eq_ignore_ascii_case(&args.id_or_name)
            }).ok_or_else(|| color_eyre::eyre::eyre!("Budget '{}' not found", args.id_or_name))?;

            repo.delete_budget(target.id)?;
            println!("✓ Budget [{}] {} deleted.", target.id.0, target.name);
            Ok(())
        }
    }
}

fn handle_goal(repo: &mut dyn Repository, args: GoalArgs) -> Result<()> {
    match args.command {
        GoalCommands::List => {
            let goals = repo.goals()?;
            let txs = repo.transactions(&TxFilter::default())?;
            let settings = repo.settings()?;
            let rate_table = repo.rates()?.unwrap_or_else(|| RateTable::new(settings.base_currency));
            let conv = Converter { base: settings.base_currency, rates: &rate_table };
            let today = Local::now().date_naive();

            println!("\n=== Walnut Goals ===");
            if goals.is_empty() {
                println!("No goals configured. Run 'walnut goal add' to create one.");
                return Ok(());
            }
            println!(
                "{:<5} {:<24} {:<10} {:>14} {:>14} {:>8} {:<12}",
                "ID", "Name", "Kind", "Saved", "Target", "Progress", "Deadline"
            );
            println!("{:-<89}", "");
            for g in &goals {
                let p = g.progress(&txs, &conv, today);
                let kind_str = format!("{:?}", g.kind);
                let pct = format!("{:.0}%", p.fraction * 100.0);
                let deadline_str = g.deadline.map(|d| d.to_string()).unwrap_or_else(|| "-".into());
                println!(
                    "{:<5} {:<24} {:<10} {:>14} {:>14} {:>8} {:<12}",
                    g.id.0, g.name, kind_str, p.saved.to_string(), g.target.to_string(), pct, deadline_str
                );
            }
            println!();
            Ok(())
        }
        GoalCommands::Add(args) => {
            let name = if let Some(n) = args.name {
                n.trim().to_string()
            } else {
                print!("Goal name: ");
                io::Write::flush(&mut io::stdout())?;
                let mut line = String::new();
                io::stdin().read_line(&mut line)?;
                line.trim().to_string()
            };
            if name.is_empty() {
                return Err(color_eyre::eyre::eyre!("Goal name cannot be empty"));
            }

            let currency: Currency = if let Some(c) = args.currency {
                Currency::from_str(&c).map_err(|e| color_eyre::eyre::eyre!("{e}"))?
            } else {
                repo.settings()?.base_currency
            };

            let target = if let Some(t) = args.target {
                Money::parse(&t, currency).map_err(|e| color_eyre::eyre::eyre!("{e}"))?
            } else {
                print!("Target amount: ");
                io::Write::flush(&mut io::stdout())?;
                let mut line = String::new();
                io::stdin().read_line(&mut line)?;
                Money::parse(line.trim(), currency).map_err(|e| color_eyre::eyre::eyre!("{e}"))?
            };

            let kind = if let Some(k) = args.kind {
                k.into()
            } else {
                GoalKind::Saving
            };

            let deadline = if let Some(d_str) = args.deadline {
                Some(chrono::NaiveDate::parse_from_str(d_str.trim(), "%Y-%m-%d").map_err(|e| color_eyre::eyre::eyre!("{e}"))?)
            } else {
                None
            };

            let new_goal = NewGoal {
                name,
                kind,
                target,
                deadline,
                income: args.flow.map_or(kind == GoalKind::Saving, crate::cli::CliBudgetFlow::is_income),
                archived: false,
            };
            let created = repo.add_goal(new_goal)?;
            println!("✓ Goal created: [{}] {} ({:?}, target {})", created.id.0, created.name, created.kind, created.target);
            Ok(())
        }
        GoalCommands::Edit(args) => {
            let goals = repo.goals()?;
            let target = goals.iter().find(|g| {
                g.id.0.to_string() == args.id_or_name || g.name.eq_ignore_ascii_case(&args.id_or_name)
            }).ok_or_else(|| color_eyre::eyre::eyre!("Goal '{}' not found", args.id_or_name))?;

            let mut updated = target.clone();
            let mut changed = false;

            if let Some(new_name) = args.name {
                let n = new_name.trim();
                if !n.is_empty() {
                    updated.name = n.to_string();
                    changed = true;
                }
            }

            if let Some(t_str) = args.target {
                let m = Money::parse(&t_str, target.target.currency()).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
                updated.target = m;
                changed = true;
            }

            if let Some(k) = args.kind {
                updated.kind = k.into();
                changed = true;
            }

            if let Some(f) = args.flow {
                updated.income = f.is_income();
                changed = true;
            }

            if let Some(d_str) = args.deadline {
                let d = d_str.trim();
                if d.eq_ignore_ascii_case("none") || d.is_empty() {
                    updated.deadline = None;
                    changed = true;
                } else {
                    let date = chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
                    updated.deadline = Some(date);
                    changed = true;
                }
            }

            if !changed {
                println!("No changes specified for goal [{}] {}", target.id.0, target.name);
                return Ok(());
            }

            repo.update_goal(&updated)?;
            println!("✓ Goal [{}] {} updated successfully.", updated.id.0, updated.name);
            Ok(())
        }
        GoalCommands::Delete(args) => {
            let goals = repo.goals()?;
            let target = goals.iter().find(|g| {
                g.id.0.to_string() == args.id_or_name || g.name.eq_ignore_ascii_case(&args.id_or_name)
            }).ok_or_else(|| color_eyre::eyre::eyre!("Goal '{}' not found", args.id_or_name))?;

            repo.delete_goal(target.id)?;
            println!("✓ Goal [{}] {} deleted.", target.id.0, target.name);
            Ok(())
        }
    }
}

fn handle_transfer(repo: &mut dyn Repository, args: TransferArgs) -> Result<()> {
    let accounts = repo.accounts()?;
    let from_acct = accounts
        .iter()
        .find(|a| a.id.0.to_string() == args.from || a.name.eq_ignore_ascii_case(&args.from))
        .ok_or_else(|| color_eyre::eyre::eyre!("Source account '{}' not found", args.from))?
        .clone();
    let to_acct = accounts
        .iter()
        .find(|a| a.id.0.to_string() == args.to || a.name.eq_ignore_ascii_case(&args.to))
        .ok_or_else(|| color_eyre::eyre::eyre!("Destination account '{}' not found", args.to))?
        .clone();

    if from_acct.id == to_acct.id {
        return Err(color_eyre::eyre::eyre!("Source and destination accounts must be different"));
    }

    let parsed_amount = Money::parse(&args.amount, from_acct.currency).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
    if parsed_amount.minor() <= 0 {
        return Err(color_eyre::eyre::eyre!("Transfer amount must be positive"));
    }

    let date = match args.date {
        Some(d) => chrono::NaiveDate::parse_from_str(&d, "%Y-%m-%d")
            .map_err(|_| color_eyre::eyre::eyre!("Invalid date format: {d} (expected YYYY-MM-DD)"))?,
        None => Local::now().date_naive(),
    };
    let fee = args.fee.as_deref().map(|text| {
        let fee = Money::parse(text, from_acct.currency).map_err(|e| color_eyre::eyre::eyre!("Invalid transfer fee: {e}"))?;
        if fee.minor() <= 0 { return Err(color_eyre::eyre::eyre!("Transfer fee must be positive")); }
        Ok(fee)
    }).transpose()?;
    let categories = repo.categories()?;
    let fee_category = if let Some(query) = args.fee_category.as_deref() {
        Some(categories.iter().find(|c| c.flow == Flow::Expense &&
            (c.name.eq_ignore_ascii_case(query) || c.id.0.to_string() == query))
            .ok_or_else(|| color_eyre::eyre::eyre!("Expense fee category '{query}' not found"))?.id)
    } else {
        categories.iter().find(|c| c.flow == Flow::Expense).map(|c| c.id)
    };
    if fee.is_some() && fee_category.is_none() {
        return Err(color_eyre::eyre::eyre!("No expense category available for transfer fee; create one or use --fee-category"));
    }

    let categories = repo.categories()?;
    let transfer_cat = categories.iter().find(|c| c.flow == Flow::Transfer).map(|c| c.id);

    let note_text = args.note.unwrap_or_default();
    let withdrawal_title = args.title.clone().unwrap_or_else(|| format!("Transfer to {}", to_acct.name));
    let deposit_title = format!("Transfer from {}", from_acct.name);

    // 1. Withdrawal from source
    let withdrawal = NewTransaction {
        date,
        amount: Money::from_minor(-parsed_amount.minor(), from_acct.currency),
        title: withdrawal_title,
        account: from_acct.id,
        category: transfer_cat,
        status: TxStatus::Paid,
        kind: TxKind::Transfer,
        note: note_text.clone(),
        rate_to_base: None,
        recurrence: None,
        tags: vec!["transfer".into()],
        goal: None,
    };

    // 2. Deposit to destination
    let to_amount = if from_acct.currency == to_acct.currency {
        parsed_amount
    } else {
        let rates = repo.rates()?.unwrap_or_else(|| RateTable::new(to_acct.currency));
        let conv = Converter {
            base: to_acct.currency,
            rates: &rates,
        };
        conv.convert(parsed_amount)
            .unwrap_or_else(|_| Money::from_minor(parsed_amount.minor(), to_acct.currency))
    };

    let deposit = NewTransaction {
        date,
        amount: to_amount,
        title: deposit_title,
        account: to_acct.id,
        category: transfer_cat,
        status: TxStatus::Paid,
        kind: TxKind::Transfer,
        note: note_text,
        rate_to_base: None,
        recurrence: None,
        tags: vec!["transfer".into()],
        goal: None,
    };
    let mut batch = vec![withdrawal, deposit];
    if let Some(fee) = fee {
        batch.push(NewTransaction {
            account: from_acct.id,
            category: fee_category,
            title: format!("Transfer fee: {}", to_acct.name),
            note: format!("Fee for transfer to {}", to_acct.name),
            amount: fee.neg(), date, kind: TxKind::Normal, status: TxStatus::Paid,
            rate_to_base: None, recurrence: None, tags: vec!["transfer-fee".into()], goal: None,
        });
    }
    repo.add_transactions_atomic(batch)?;

    println!("✓ Successfully transferred {} from {} to {}.", parsed_amount, from_acct.name, to_acct.name);
    Ok(())
}

fn install_themes_for_config(config_path: Option<&std::path::Path>) -> Option<std::path::PathBuf> {
    let default_config_path = AppConfig::default_path();
    let directory = config_path
        .or(default_config_path.as_deref())
        .and_then(std::path::Path::parent)
        .map(|parent| parent.join("themes"));
    if let Some(directory) = &directory {
        crate::theme::install_default_themes_at(directory);
    }
    directory
}

fn handle_theme(cfg: &mut AppConfig, config_path: Option<&std::path::Path>, args: ThemeArgs) -> Result<()> {
    match args.command.unwrap_or(ThemeCommands::List) {
        ThemeCommands::List => {
            install_themes_for_config(config_path);
            let themes = Theme::all_theme_names();
            let active = cfg.general.theme.as_deref().unwrap_or("dark");
            println!("Installed & Discovered Themes ({} total):\n", themes.len());
            for name in &themes {
                let is_active = name == active;
                let mark = if is_active { "● (active)" } else { " " };
                let theme = Theme::load(name);
                println!("  {mark:<11} {name:<22} [bg: {:?}, accent: {:?}]", theme.bg, theme.accent);
            }
            println!("\nTheme search directories:");
            for dir in crate::theme::theme_directories() {
                println!("  - {}", dir.display());
            }
            println!("\nTo add a custom theme, drop any .toml theme file into one of the directories above.");
        }
        ThemeCommands::Install => {
            let directory = install_themes_for_config(config_path);
            println!("Default theme files installed successfully!");
            if let Some(dir) = directory {
                println!("Location: {}", dir.display());
            }
        }
        ThemeCommands::Set(args) => {
            let loaded = Theme::load(&args.name);
            cfg.general.theme = Some(args.name.clone());
            cfg.save(config_path).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
            println!("Theme set to '{}' (loaded: {})", args.name, loaded.name);
        }
    }
    Ok(())
}

fn handle_settings(
    repo: Box<dyn Repository>,
    cfg: &mut AppConfig,
    config_path: Option<&std::path::Path>,
    args: SettingsArgs,
) -> Result<()> {
    if let Some(ref get_key) = args.get {
        match cfg.get_property(get_key) {
            Some(val) => println!("{val}"),
            None => println!("(not set)"),
        }
        return Ok(());
    }

    if let Some(ref set_expr) = args.set {
        let (k, v) = set_expr.split_once('=').ok_or_else(|| {
            color_eyre::eyre::eyre!("Invalid property expression: expected <KEY>=<VALUE>")
        })?;
        cfg.set_property(k.trim(), v.trim())
            .map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
        cfg.save(config_path)
            .map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
        println!("✓ Setting '{}' updated to '{}'.", k.trim(), v.trim());
        return Ok(());
    }

    let is_interactive = !args.print
        && io::stdout().is_terminal()
        && std::env::var("CARGO_PKG_NAME").is_err()
        && std::env::var("WALNUT_NON_INTERACTIVE").is_err();
    if !is_interactive {
        print_settings_summary(cfg);
        return Ok(());
    }

    let mut keymap = crate::keymap::Keymap::default();
    cfg.apply_to_keymap(&mut keymap);
    let mut app = crate::app::App::new(repo, walnut_core::sample::demo_today(), keymap)
        .map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
    app.tab = crate::app::Tab::Settings;
    app.theme = cfg.resolve_theme();
    app.config = cfg.clone();

    crate::runner::run_app(app)?;
    Ok(())
}

fn print_settings_summary(cfg: &AppConfig) {
    println!("════════════════════════════════════════════════════════");
    println!("                 WALNUT CONFIGURATION                   ");
    println!("════════════════════════════════════════════════════════");
    println!("  Theme:                 {}", cfg.general.theme.as_deref().unwrap_or("dark"));
    println!("  Base Currency:         {}", cfg.general.base_currency.as_deref().unwrap_or("USD"));
    println!("  Icon Style:            {}", cfg.general.icon_style.as_deref().unwrap_or("emoji"));
    println!("  Default Account:       {}", cfg.general.default_account.as_deref().unwrap_or("None"));
    println!("  Default Category:      {}", cfg.general.default_category.as_deref().unwrap_or("None"));
    println!("  Default Flow:          {}", cfg.general.default_flow.as_deref().unwrap_or("expense"));
    println!("  Date Format:           {}", cfg.formatting.date_format);
    println!("  Privacy Mode:          {}", if cfg.ui.privacy_mode { "Enabled (Masked)" } else { "Disabled" });
    println!("  Archived Accounts:     {}", if cfg.ui.show_archived_accounts { "Shown" } else { "Hidden" });
    println!("  Fiscal Year Start:     Month {}", cfg.general.fiscal_year_start.unwrap_or(1));
    println!("  Account Sort:          {}", cfg.general.account_sort.as_deref().unwrap_or("default"));
    if let Some(tags) = &cfg.general.default_tags {
        println!("  Default Tags:          {}", tags.join(", "));
    }
    println!("════════════════════════════════════════════════════════");
    println!("Tip: Run 'walnut settings' in an interactive terminal to launch the settings editor popup.");
}

fn handle_recurring(repo: &mut dyn Repository, args: RecurringArgs) -> Result<()> {
    match args.command {
        RecurringCommands::List => {
            let txs = repo.transactions(&TxFilter::default())?;
            let accounts = repo.accounts()?;
            let mut recurring: Vec<_> = txs.into_iter().filter(|t| t.recurrence.is_some()).collect();
            if recurring.is_empty() {
                println!("No recurring transaction schedules found.");
                return Ok(());
            }
            recurring.sort_by_key(|t| t.date);
            println!("Active Recurring Schedules ({} total):", recurring.len());
            println!("{:<6} {:<16} {:<24} {:>12}  {:<14} Start Date", "ID", "Frequency", "Title", "Amount", "Account");
            println!("{}", "-".repeat(84));
            for t in recurring {
                let rec = t.recurrence.unwrap();
                let freq_str = crate::fmt::describe_recurrence(&rec);
                let acct_name = accounts.iter().find(|a| a.id == t.account).map(|a| a.name.as_str()).unwrap_or("Unknown");
                let title = if t.title.len() > 22 { format!("{}...", &t.title[..21]) } else { t.title };
                println!(
                    "{:<6} {:<16} {:<24} {:>12}  {:<14} {}",
                    t.id.0,
                    freq_str,
                    title,
                    t.amount,
                    acct_name,
                    rec.start.format("%Y-%m-%d")
                );
            }
        }
        RecurringCommands::Add(args) => {
            let accounts = repo.accounts()?;
            if accounts.is_empty() {
                return Err(color_eyre::eyre::eyre!("No accounts found."));
            }
            let account = if let Some(ref acct_query) = args.account {
                accounts
                    .iter()
                    .find(|a| a.name.eq_ignore_ascii_case(acct_query) || a.id.0.to_string() == *acct_query)
                    .ok_or_else(|| color_eyre::eyre::eyre!("Account not found: {acct_query}"))?
            } else {
                &accounts[0]
            };

            let raw_amt = args.amount.replace(['$', '€', '£', '¥', ','], "");
            let amount = Money::parse(&raw_amt, account.currency).or_else(|_| {
                let dec = rust_decimal::Decimal::from_str(&raw_amt)?;
                Money::from_decimal(dec, account.currency, Rounding::HalfEven).map_err(|e| color_eyre::eyre::eyre!("{e}"))
            })?;

            let date = if let Some(ref d_str) = args.date {
                chrono::NaiveDate::parse_from_str(d_str, "%Y-%m-%d")?
            } else {
                Local::now().date_naive()
            };

            let freq = crate::form::RecurrenceFreq::parse(&args.repeat)
                .ok_or_else(|| color_eyre::eyre::eyre!("Invalid frequency '{}'. Valid options: monthly, bi-weekly, weekly, quarterly, yearly, daily", args.repeat))?;
            let mut recurrence = freq.to_recurrence(date)
                .ok_or_else(|| color_eyre::eyre::eyre!("Frequency must not be one-off for recurring schedule"))?;
            if let Some(count) = args.count {
                recurrence = recurrence.with_count(count);
            } else if let Some(ref e_str) = args.end {
                let end_d = chrono::NaiveDate::parse_from_str(e_str, "%Y-%m-%d")
                    .map_err(|e| color_eyre::eyre::eyre!("Invalid end date: {e}"))?;
                if end_d < date {
                    return Err(color_eyre::eyre::eyre!("End date cannot be earlier than start date"));
                }
                recurrence.end = Some(end_d);
            }

            let categories = repo.categories()?;
            let category_id = if let Some(ref cat_query) = args.category {
                categories
                    .iter()
                    .find(|c| c.name.eq_ignore_ascii_case(cat_query) || c.id.0.to_string() == *cat_query)
                    .map(|c| c.id)
            } else {
                None
            };

            let new_tx = NewTransaction {
                account: account.id,
                category: category_id,
                title: args.title.clone(),
                note: args.note.unwrap_or_default(),
                amount,
                date,
                kind: TxKind::Normal,
                status: if date <= Local::now().date_naive() { TxStatus::Paid } else { TxStatus::Upcoming },
                rate_to_base: None,
                recurrence: Some(recurrence),
                tags: vec![],
                goal: None,
            };

            let created = repo.add_transaction(new_tx)?;
            println!("✓ Added recurring schedule #{}: {} ({} at {})", created.id, created.title, freq.label(), created.amount);
        }
        RecurringCommands::Edit(args) => {
            let txs = repo.transactions(&TxFilter::default())?;
            let old = txs
                .iter()
                .find(|t| t.recurrence.is_some() && (t.id.0.to_string() == args.id_or_title || t.title.eq_ignore_ascii_case(&args.id_or_title)))
                .cloned()
                .ok_or_else(|| color_eyre::eyre::eyre!("Recurring transaction '{}' not found", args.id_or_title))?;

            let old_rec = old.recurrence.unwrap();
            let new_date = if let Some(ref d_str) = args.date {
                chrono::NaiveDate::parse_from_str(d_str, "%Y-%m-%d")?
            } else {
                old.date
            };

            let new_amount = if let Some(ref a_str) = args.amount {
                let raw = a_str.replace(['$', '€', '£', '¥', ','], "");
                Money::parse(&raw, old.currency()).or_else(|_| {
                    let dec = rust_decimal::Decimal::from_str(&raw)?;
                    Money::from_decimal(dec, old.currency(), Rounding::HalfEven).map_err(|e| color_eyre::eyre::eyre!("{e}"))
                })?
            } else {
                old.amount
            };

            let mut new_rec = if let Some(ref r_str) = args.repeat {
                let freq = crate::form::RecurrenceFreq::parse(r_str)
                    .ok_or_else(|| color_eyre::eyre::eyre!("Invalid frequency '{r_str}'"))?;
                freq.to_recurrence(new_date)
            } else {
                Some(walnut_core::recurrence::Recurrence {
                    start: new_date,
                    ..old_rec
                })
            };

            if let Some(ref mut r) = new_rec {
                if args.clear_end {
                    r.end = None;
                } else if let Some(count) = args.count {
                    *r = r.with_count(count);
                } else if let Some(ref e_str) = args.end {
                    let end_d = chrono::NaiveDate::parse_from_str(e_str, "%Y-%m-%d")
                        .map_err(|e| color_eyre::eyre::eyre!("Invalid end date: {e}"))?;
                    if end_d < new_date {
                        return Err(color_eyre::eyre::eyre!("End date cannot be earlier than effective start date"));
                    }
                    r.end = Some(end_d);
                }
            }

            let new_title = args.title.unwrap_or(old.title.clone());
            let new_note = args.note.unwrap_or(old.note.clone());

            // Preserve prior occurrences as frozen one-offs with the old amount
            let today = Local::now().date_naive();
            let end_prev = new_date.pred_opt().unwrap_or(new_date);
            let mut preserved_count = 0;
            if end_prev >= old_rec.start {
                let prev_dates = old_rec.between(old_rec.start, end_prev);
                let existing = repo.transactions(&TxFilter {
                    account: Some(old.account),
                    ..Default::default()
                })?;

                for occ_date in prev_dates {
                    let other_exists = existing.iter().find(|e| e.id != old.id && e.date == occ_date && e.title == old.title);
                    if let Some(other) = other_exists {
                        if other.recurrence.is_some() {
                            let mut frozen = other.clone();
                            frozen.recurrence = None;
                            repo.update_transaction(&frozen)?;
                            preserved_count += 1;
                        }
                    } else {
                        let status = if occ_date <= today { TxStatus::Paid } else { TxStatus::Upcoming };
                        let hist = NewTransaction {
                            account: old.account,
                            category: old.category,
                            title: old.title.clone(),
                            note: old.note.clone(),
                            amount: old.amount,
                            date: occ_date,
                            kind: old.kind,
                            status,
                            rate_to_base: old.rate_to_base,
                            recurrence: None,
                            tags: old.tags.clone(),
                            goal: old.goal,
                        };
                        repo.add_transaction(hist)?;
                        preserved_count += 1;
                    }
                }
            }

            let mut updated = old.clone();
            updated.date = new_date;
            updated.amount = new_amount;
            updated.title = new_title;
            updated.note = new_note;
            updated.recurrence = new_rec;
            repo.update_transaction(&updated)?;

            println!("✓ Updated recurring schedule #{}: {} ({} from {})", updated.id, updated.title, updated.amount, updated.date);
            if preserved_count > 0 {
                println!("  Preserved {preserved_count} past occurrence(s) at old rate {}.", old.amount);
            }
        }
        RecurringCommands::Materialize(args) => {
            let until_date = if let Some(ref d_str) = args.until {
                chrono::NaiveDate::parse_from_str(d_str, "%Y-%m-%d")?
            } else {
                Local::now().date_naive()
            };
            let count = walnut_core::scheduler::materialize_recurring(repo, until_date)
                .map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
            println!("✓ Materialized {count} recurring transaction occurrence(s) up to {}.", until_date);
        }
        RecurringCommands::Skip(args) => handle_recurring_occurrence(repo, args.id_or_title, args.date, None)?,
        RecurringCommands::Postpone(args) => handle_recurring_occurrence(repo, args.id_or_title, args.date, Some(args.to))?,
    }
    Ok(())
}

fn handle_recurring_occurrence(repo: &mut dyn Repository, id_or_title: String, date: String, postpone_to: Option<String>) -> Result<()> {
            let scheduled = chrono::NaiveDate::parse_from_str(&date, "%Y-%m-%d")
                .map_err(|_| color_eyre::eyre::eyre!("Invalid scheduled date (expected YYYY-MM-DD)"))?;
            let all = repo.transactions(&TxFilter::default())?;
            let template = all.iter().find(|t| t.recurrence.is_some() &&
                (t.id.0.to_string() == id_or_title || t.title.eq_ignore_ascii_case(&id_or_title)))
                .ok_or_else(|| color_eyre::eyre::eyre!("Recurring schedule '{}' not found", id_or_title))?.clone();
            if template.recurrence.unwrap().nth(0).is_none() {
                return Err(color_eyre::eyre::eyre!("Invalid recurrence schedule"));
            }
            let rec = template.recurrence.expect("filtered recurrence");
            if !rec.between(scheduled, scheduled).contains(&scheduled) {
                return Err(color_eyre::eyre::eyre!("{scheduled} is not a scheduled date for '{}'", template.title));
            }
            let postpone_date = postpone_to.as_deref().map(|d| {
                let parsed = chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d")
                    .map_err(|_| color_eyre::eyre::eyre!("Invalid postpone date (expected YYYY-MM-DD)"))?;
                if parsed <= scheduled { return Err(color_eyre::eyre::eyre!("Postpone date must be after scheduled date")); }
                Ok(parsed)
            }).transpose()?;
            let existing = all.iter().any(|t| t.account == template.account && t.title == template.title && t.date == scheduled && t.amount == template.amount);
            if existing { return Err(color_eyre::eyre::eyre!("An occurrence already exists on {scheduled}")); }
            let mut updated_template = template.clone();
            let skip_tag = format!("__walnut_skip:{scheduled}");
            if !updated_template.tags.contains(&skip_tag) {
                updated_template.tags.push(skip_tag);
                repo.update_transaction(&updated_template)?;
            }
            if let Some(new_date) = postpone_date {
                let mut moved = template.into_new();
                moved.date = new_date;
                moved.recurrence = None;
                moved.status = if new_date > Local::now().date_naive() { TxStatus::Upcoming } else { TxStatus::Paid };
                repo.add_transaction(moved)?;
                println!("✓ Occurrence on {scheduled} postponed to {new_date}.");
            } else { println!("✓ Occurrence on {scheduled} skipped; the recurrence schedule is unchanged."); }
    Ok(())
}

#[cfg(test)]
mod web_runner_tests {
    use super::local_web_base_url;

    #[test]
    fn verification_urls_use_the_browser_port() {
        assert_eq!(local_web_base_url(8087), "http://127.0.0.1:8087");
        assert_eq!(local_web_base_url(9090), "http://127.0.0.1:9090");
    }

    #[cfg(unix)]
    #[test]
    fn setup_script_resolves_from_symlinked_homebrew_pkgshare() {
        let root = std::env::temp_dir().join(format!(
            "walnut-brew-setup-test-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let cellar_bin = root.join("Cellar/walnut/0.1.2/bin");
        let cellar_share = root.join("Cellar/walnut/0.1.2/share/walnut");
        let prefix_bin = root.join("bin");
        let empty_cwd = root.join("empty_cwd");
        std::fs::create_dir_all(&cellar_bin).unwrap();
        std::fs::create_dir_all(&cellar_share).unwrap();
        std::fs::create_dir_all(&prefix_bin).unwrap();
        std::fs::create_dir_all(&empty_cwd).unwrap();

        let real_bin = cellar_bin.join("walnut");
        let linked_bin = prefix_bin.join("walnut");
        let setup_sh = cellar_share.join("setup.sh");
        std::fs::write(&real_bin, "").unwrap();
        std::fs::write(&setup_sh, "#!/usr/bin/env bash\n").unwrap();
        std::os::unix::fs::symlink(&real_bin, &linked_bin).unwrap();

        let found = super::find_setup_script(&empty_cwd, Some(&linked_bin));
        assert_eq!(found.unwrap().canonicalize().unwrap(), setup_sh.canonicalize().unwrap());

        let _ = std::fs::remove_dir_all(&root);
    }
}

