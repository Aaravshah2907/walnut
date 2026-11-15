//! Handlers for Walnut command-line subcommands.

use std::fs;
use std::io;
use std::str::FromStr;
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

pub fn handle_command(
    cmd: Commands,
    mut repo: Box<dyn Repository>,
    sqlite_repo: Option<&SqliteRepo>,
    cfg: &mut AppConfig,
    config_path: Option<&std::path::Path>,
) -> Result<()> {
    match cmd {
        Commands::Add(args) => handle_add(repo.as_mut(), args),
        Commands::Export(args) => handle_export(repo.as_ref(), args),
        Commands::Import(args) => handle_import(repo.as_mut(), args),
        Commands::Backup(args) => handle_backup(sqlite_repo, args),
        Commands::Search(args) => handle_search(repo.as_ref(), sqlite_repo, args),
        Commands::Summary => handle_summary(repo.as_ref()),
        Commands::Config(args) => handle_config(cfg, config_path, args),
        Commands::Completions(args) => handle_completions(args),
        Commands::Setup => handle_setup(),
        Commands::Doctor(args) => handle_doctor(sqlite_repo, args),
        Commands::Vacuum => handle_vacuum(sqlite_repo),
        Commands::Account(args) => handle_account(repo.as_mut(), args),
        Commands::Category(args) => handle_category(repo.as_mut(), args),
    }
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
            if let Ok(idx) = choice_line.parse::<usize>() {
                if idx > 0 && idx <= accounts.len() {
                    args.account = Some(accounts[idx - 1].name.clone());
                }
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
        recurrence: None,
        tags,
        goal: None,
    };

    let created = repo.add_transaction(new_tx)?;
    let cat_name = categories
        .iter()
        .find(|c| Some(c.id) == created.category)
        .map(|c| c.name.as_str())
        .unwrap_or("Uncategorized");

    println!(
        "Recorded #{}: {} | {} | {} | {} ({})",
        created.id,
        created.date.format("%Y-%m-%d"),
        created.title,
        created.amount,
        account.name,
        cat_name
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

fn handle_import(repo: &mut dyn Repository, args: ImportArgs) -> Result<()> {
    let content = fs::read_to_string(&args.file)?;
    let count = if args.file.extension().and_then(|e| e.to_str()) == Some("json") {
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
    let transactions: Vec<Transaction> = if let Some(sql) = sqlite_repo {
        let matching_ids = sql.search(&args.query, args.limit).map_err(|e| color_eyre::eyre::eyre!("{e}"))?;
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
        list.truncate(args.limit);
        list
    };

    if transactions.is_empty() {
        println!("No matching transactions found.");
        return Ok(());
    }

    let accounts = repo.accounts()?;
    let categories = repo.categories()?;
    println!("Found {} matching transaction(s):", transactions.len());
    println!("ID     Date         Title                    Amount        Account        Category");
    println!("{}", "-".repeat(80));

    for t in transactions {
        let acct_name = accounts.iter().find(|a| a.id == t.account).map(|a| a.name.as_str()).unwrap_or("Unknown");
        let cat_name = categories.iter().find(|c| Some(c.id) == t.category).map(|c| c.name.as_str()).unwrap_or("-");
        println!(
            "{:<6} {:<12} {:<24} {:>12}  {:<14} {}",
            t.id.0,
            t.date.format("%Y-%m-%d"),
            if t.title.len() > 22 { format!("{}...", &t.title[..21]) } else { t.title },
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

fn handle_setup() -> Result<()> {
    let script_candidates = [
        std::path::PathBuf::from("./setup.sh"),
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("../../setup.sh")))
            .unwrap_or_default(),
    ];

    let script = script_candidates
        .iter()
        .find(|p| p.exists())
        .ok_or_else(|| color_eyre::eyre::eyre!("Could not locate setup.sh. Run from the repository root."))?;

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
                println!("Account Kind options: 1) Checking  2) Savings  3) Cash  4) CreditCard  5) Investment");
                print!("Choose kind [default: 1]: ");
                io::Write::flush(&mut io::stdout())?;
                let mut line = String::new();
                io::stdin().read_line(&mut line)?;
                match line.trim() {
                    "2" => AccountKind::Savings,
                    "3" => AccountKind::Cash,
                    "4" => AccountKind::CreditCard,
                    "5" => AccountKind::Investment,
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
                print!("Flow (1 for Expense, 2 for Income) [default: 1]: ");
                io::Write::flush(&mut io::stdout())?;
                let mut line = String::new();
                io::stdin().read_line(&mut line)?;
                if line.trim() == "2" {
                    Flow::Income
                } else {
                    Flow::Expense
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
    }
}
