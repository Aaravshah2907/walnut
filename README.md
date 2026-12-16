# Walnut

A fast, keyboard-driven multi-currency expense tracker and personal finance manager with a terminal UI (TUI) and comprehensive CLI, built in Rust.

---

## Architecture & Workspaces

```text
crates/
  walnut-core/     Domain models, integer minor unit Money arithmetic, 16 ISO currencies, 
                   exchange rates, budgets, recurring scheduler, CSV/JSON import/export, 
                   validation, and repository traits
  walnut-sqlite/   SQLite persistence (rusqlite): migrations, WAL mode, FTS5 full-text search, 
                   live atomic backups, and savepoints
  walnut-diesel/   Diesel ORM backend: Queryable/Insertable models, down/up migration tests,
                   and cross-compatibility bridge with rusqlite databases
  walnut-tui/      Terminal UI (ratatui) & CLI (clap): interactive views, modal forms, 
                   system clipboard yanking, external $EDITOR integration, customizable themes, 
                   file runner, and shell completions
  walnut-server/   Axum authentication and finance API used by the browser app
extras/walnut-web/ Leptos browser client compiled to WebAssembly; isolated Cargo workspace
themes/            17 standalone TOML theme definitions (Dark, Light, Kaladin-Sylphrena, Catppuccin, Nord, Dracula, etc.)
book/gen/          Generated outputs and screen frames used by the companion book
STATUS.md          Detailed implementation status across all features and modules
```

---

## Requirements

- **Rust 1.88+** (Edition 2024 recommended; verified with Rust 1.90+)
- **C compiler** (`cc`, `clang`, or `gcc`) for SQLite compilation from source
- **Trunk**, **wasm-bindgen-cli 0.2.130**, and the `wasm32-unknown-unknown` target for browser builds. `./setup.sh` checks for these and offers to install missing tools.

The browser app is standards based HTML, CSS, and WebAssembly and runs in current desktop and mobile browsers across macOS, Windows, and Linux. macOS is only needed for building locally; users access the app through a browser.

## Browser app

From the repository root, run the complete local web instance:

```bash
cargo run -p walnut-tui -- web
# or, after building/installing the walnut CLI from this checkout:
walnut web
```

This starts the Walnut API on `127.0.0.1:3000` and the browser app on `http://127.0.0.1:8087`. Keep the terminal open while using it; `Ctrl-C` stops the local instance. To avoid port conflicts, set both ports:

```bash
cargo run -p walnut-tui -- web --port 8088 --api-port 3001
```

The launcher configures Trunk to proxy `/api/...` requests to the Axum server on the same origin. This is required for registration, login, and the HttpOnly session cookie. Running `trunk serve` by itself does not start the API or configure this proxy; an unproxied registration POST can return `405 Method Not Allowed` from the frontend dev server.

### Local registration and email verification

The local development server does not send email. It logs the verification URL in the terminal running `walnut web`; open the URL on the browser port (`8087` by default). The browser submits the one-time token to the API and shows a confirmation or error notice. On success, the terminal logs `email verification completed successfully` and the browser stays on the login page so you can sign in. The server continues listening after the request; the terminal is occupied while it runs. Press `Ctrl-C` to stop both local processes.

Verification links are one-time and expire after 24 hours. If a link opens the login page, check the notice near the top: verification does not sign you in automatically. Links created by an older launcher may point to the API port instead of the browser port; restart with the current code and register again to get a fresh link.

Root `cargo build` and `cargo build --workspace` also compile the Leptos/WASM client through Trunk. Install the browser build prerequisites above before building. For a standalone optimized browser bundle, run `trunk build --release` in `extras/walnut-web`; deployment must serve those files and forward `/api` unchanged to the API server through the same origin. Production email delivery still requires configuring a real mail provider.

The browser currently supports registration and verification, login/TOTP, session restore/logout, accounts and categories, and transaction create/edit/delete/search/pagination/details. Remaining original-project parity work and the detailed regression-test matrix are tracked in [`STATUS.md`](STATUS.md), including transaction filters, transfers, recurrence, budgets, goals, reports, analytics, import/export, and settings workflows.

### Offline browser/API smoke test

Run the disposable end-to-end verification check with Python 3.9+ and Chrome/Chromium installed:

```bash
python3 scripts/web_e2e.py
```

The harness builds with Cargo offline, chooses free loopback ports, and uses a temporary auth database and browser profiles. It exercises valid, reused, invalid, and expired verification links in headless Chrome, checks health, and removes its own process tree and temporary data. It does not use the project `data/` directory or the TUI database. Set `CHROME_BIN` when Chrome/Chromium is not on `PATH` or in the standard macOS application location. Browser host resolution is restricted to loopback for this check.

---

## Quick Start & Setup Wizard

Install Walnut via **Homebrew** (pre-built multi-arch binaries — no Rust compilation required):

```bash
brew install Aaravshah2907/walnut/walnut
```

Or run the streamlined onboarding wizard (auto-detects macOS `arm64`/`x86_64` and Linux `x86_64`/`arm64`, downloads the pre-built binary before falling back to `cargo install`, configures preferences, initializes or imports your database, and sets up shell completions):

```bash
./setup.sh
```

Or run setup via an already-installed CLI:
```bash
walnut setup
```

The setup script walks through:
1. **Binary setup**: Uses an existing/Homebrew binary, downloads the matching pre-built release tarball to `~/.local/bin/walnut`, or builds from source (`cargo build --release -p walnut-tui`).
2. **Preferences**: Lets you choose a color theme, base currency, number format (`1,234.56`, `1.234,56`, `1,23,456.78`), and date format.
3. **Database Mode**:
   - `Clean Starter Template`: Real personal database (`walnut.db`) pre-seeded with 5 standard accounts, categories, and starter budget/goal templates with zero dummy transactions.
   - `Demo Data`: Full year of deterministic sample accounts, budgets, goals, and transactions.
   - `In-Memory`: Temporary non-persistent exploration session.
   - `Import from Cashew`: Fresh import or incremental `--update` merge from a Cashew SQLite backup.
4. **Shell Integration & Autocompletions**: Adds `~/.local/bin` to `PATH` (or configures aliases) and generates completion scripts into `~/.config/shell/completions/`.
5. **Keymap Guide & Launch**: Displays quick keybindings and optionally launches Walnut immediately.

---

## Terminal UI (TUI) Keybindings

| Key | Action |
| :--- | :--- |
| `1` - `8` | Switch Tabs: `Dashboard`, `Transactions`, `Budgets`, `Goals`, `Accounts`, `Categories`, `Reports`, `Settings` |
| `j` / `k` or `↓` / `↑` | Navigate down / up in tables, lists, and settings rows |
| `h` / `l` or `←` / `→` | Adjust value (cycle setting options, report timeframes, or sort orders) |
| `a` | Add new entry (Transaction in Dashboard/Tx views, Account on Tab 3, Category on Tab 4, Budget on Tab 5, Goal on Tab 6) |
| `A` | Quick-add 1-line transaction (`"4.50 Coffee"` / `"250 Groceries Checking"`) |
| `e` or `Enter` | Edit selected entry or drill into details |
| `d` | Delete selected entry or all marked transactions (with confirmation; single-step undo via `u`) |
| `Space` or `x` | Mark / unmark transactions for bulk actions, or fold/unfold category branches |
| `c` | Bulk-assign category or subcategory for marked (or selected) transactions |
| `F2` or `P` | **Privacy Mode**: Mask sensitive balances and net worth with `••••••` |
| `s` | **Sort Order**: Cycle account sort order (Default, Balance, Kind, Alphabetical) |
| `v` | **Toggle Archived**: Show or hide archived accounts, categories, budgets, and goals |
| `Esc` | Clear marks, exit search, or cancel open modal |
| `/` | Live full-text search (BM25 ranked with SQLite FTS5) |
| `f` | Cycle transaction filters (`all`, `expenses`, `income`, `upcoming`, `recurring`, `uncategorized`, `this month`, `transfers`) or forecast mode |
| `p` | Mark selected (or all marked) upcoming transaction(s) as `paid` |
| `J` / `M` | Jump to due/overdue upcoming items / Materialize due recurring items |
| `u` | Undo last transaction addition, modification, bulk edit, or deletion |
| `y` | **Yank**: Copy selected transaction details directly to system clipboard |
| `Ctrl-e` | **External $EDITOR**: Open `$EDITOR` on transaction note (both in list & form) |
| `t` | Cycle theme preset across all installed themes |
| `i` | Cycle icon set (`emoji`, `Nerd Font`, `symbol`) |
| `r` | Refresh currency exchange rates |
| `:` or `Ctrl-p` | Command palette (grouped drilldown, fuzzy search, mouse scroll) |
| `?` | Help screen overlay |
| `q` or `Ctrl-c` | Quit application |

---

## CLI Subcommands

Walnut provides a full `clap`-powered CLI for scripting, automations, and quick queries without launching the full TUI:

### 1. Add Transaction
```bash
# Quick expense
walnut add "Coffee with Alice" -4.50

# Specify account, category, and date
walnut add "Salary" 3500.00 --account "Checking" --category "Income" --date "2026-11-01"
```

### 2. Fund Transfers
```bash
# Transfer between accounts with automated double-entry records
walnut transfer --from "Checking" --to "Savings" --amount 250.00 --note "Monthly savings"

# Record a $15 transfer fee as an expense (optionally choose the fee category)
walnut transfer --from "Checking" --to "Brokerage" --amount 985.00 --fee 15.00 --fee-category "Bank Fees"
```

### 3. Interactive Settings Popup & Configuration
```bash
# Pop up the interactive settings editor UI in your terminal
walnut settings

# Non-interactive dump
walnut settings --print

# Query or update properties directly
walnut settings --get theme
walnut settings --set theme=kaladin-sylphrena
walnut settings --set default_flow=expense
walnut settings --set date_format=DD/MM/YYYY
```

### 4. Theme Management
```bash
# List all discovered themes and search paths
walnut theme list

# Install/re-export all default theme TOML files to ~/.config/walnut/themes/
walnut theme install

# Set the active theme
walnut theme set kaladin-sylphrena
```

### 5. Filtered Search (FTS5 BM25 Ranked)
```bash
walnut search "groceries"
walnut search "salary" --flow income --account Checking
walnut search "coffee" --limit 5
```

### 6. Accounts, Categories, Budgets & Goals Management
```bash
# Accounts
walnut account list
walnut account add --name "Crypto Wallet" --currency USD --kind Cash
walnut account delete "Crypto Wallet" --force

# Categories & auto-categorization learning
walnut category list
walnut category add --name "Gym" --flow expense
walnut category learn --limit 10

# Budgets & Goals (supports Expense and Income flows; toggleable in TUI forms & synced via Cashew import)
walnut budget list
walnut goal list

# Import or incrementally update from a Cashew SQLite backup
walnut import path/to/cashew.db
walnut import path/to/cashew.db --update

# Skip a scheduled occurrence without shifting its recurring schedule
walnut recurring skip "Cloud Hosting" --date 2026-12-01

# Postpone that scheduled occurrence to a new date
walnut recurring postpone "Cloud Hosting" --date 2026-12-01 --to 2026-12-08
```

### 7. Financial Summary
```bash
walnut summary
```
Prints total net worth, individual account balances converted to base currency, and recent cashflow.

### 8. Data Import & Export
```bash
# Export transactions matching filter
walnut export --format csv --output ~/Desktop/txs.csv
walnut export --format json --output ~/Desktop/txs.json --account "Savings"

# Import from CSV or JSON
walnut import --file ~/Desktop/txs.csv
```

### 9. Atomic Live Database Backup
```bash
walnut backup --output ~/.backups/walnut_backup.db
```

### 10. Database Health Check (`walnut doctor`) & Optimization (`walnut vacuum`)
```bash
# Run integrity & constraint audit
walnut doctor
walnut doctor --rebuild-fts

# Defragment tables and checkpoint WAL
walnut vacuum
```

---

## Shell Autocompletions

Walnut generates autocompletion scripts for all subcommands and parameters.

### Enable in Zsh
Add the following to your `~/.zshrc`:
```bash
# Walnut zsh autocompletion
fpath=(~/.config/shell/completions $fpath)
autoload -Uz compinit && compinit
```

### Enable in Bash
Add the following to your `~/.bashrc`:
```bash
# Walnut bash autocompletion
[ -f ~/.config/shell/completions/walnut.bash ] && source ~/.config/shell/completions/walnut.bash
```

### Enable in Fish
```fish
source ~/.config/shell/completions/walnut.fish
```

---

## Color Themes

Walnut features a completely file-based theme engine. All themes are read directly from editable `.toml` files installed in `~/.config/walnut/themes/` and workspace `./themes/`:

- **Stormlight Archive**: `kaladin-sylphrena` (Windrunner light & storm palette)
- **Catppuccin**: `catppuccin-mocha` (Dark), `catppuccin-latte` (Light)
- **Nord**: `nord` (Dark), `nord-light` (Light)
- **Tokyo Night**: `tokyo-night` (Dark), `tokyo-night-day` (Light)
- **Solarized**: `solarized-dark` (Dark), `solarized-light` (Light)
- **Gruvbox**: `gruvbox-dark` (Dark), `gruvbox-light` (Light)
- **Dracula**: `dracula` (Dark)
- **Contrast & Mono**: `contrast` (High contrast), `mono` (Monochrome)
- **Custom Themes**: Drop any `.toml` file with hex color definitions into `~/.config/walnut/themes/` and Walnut will immediately discover and load it without rebuilding.

---

## Running Tests

All 103 tests across all workspace crates run cleanly with:
```bash
cargo test --workspace
```
And workspace linters:
```bash
cargo clippy --workspace
```
