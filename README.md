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
                   and shell completions
book/gen/          Generated outputs and screen frames used by the companion book
STATUS.md          Detailed implementation status across all features and modules
```

---

## Requirements

- **Rust 1.88+** (Edition 2024 recommended; verified with Rust 1.90+)
- **C compiler** (`cc`, `clang`, or `gcc`) for SQLite compilation from source

---

## Quick Start & Setup Wizard

Run the interactive onboarding setup script to test the workspace, configure preferences, pick a database mode, and set up your shell aliases and autocompletions:

```bash
./setup.sh
```

Or run it via the installed CLI:
```bash
walnut setup
```

The setup script walks through:
1. **Toolchain check**: Verifies `cargo` and C compilers.
2. **Test suite check**: Runs the 71-test workspace verification.
3. **Preferences**: Lets you choose a color theme, base currency, number format (`1,234.56`, `1.234,56`, `1,23,456.78`), and date format.
4. **Database Mode**:
   - `Clean / Fresh`: Real personal database (`walnut.db`) pre-seeded with starter categories and zero accounts/transactions.
   - `Demo Data`: Full year of deterministic sample accounts, budgets, goals, and transactions.
   - `In-Memory`: Temporary non-persistent exploration session.
5. **CLI & Autocompletions**: Configures aliases (`~/.config/shell/aliases.sh`, `~/.zshrc`, `~/.bashrc`) and generates completion scripts into `~/.config/shell/completions/`.

---

## Terminal UI (TUI) Keybindings

| Key | Action |
| :--- | :--- |
| `1` - `6` | Switch Tabs: `Dashboard`, `Transactions`, `Budgets`, `Goals`, `Reports`, `Settings` |
| `j` / `k` or `↓` / `↑` | Navigate down / up in tables and lists |
| `h` / `l` or `←` / `→` | Adjust value (e.g. report timeframes: 30d, 90d, 180d, 365d) |
| `a` | Add new entry (Transaction form, Account, Budget, or Goal) |
| `e` or `Enter` | Edit selected transaction or drill into details |
| `d` | Delete selected or marked transactions (with confirmation dialog) |
| `Space` or `x` | Mark / unmark transaction for multi-select bulk operations |
| `Esc` | Clear marks, exit search, or cancel open modal |
| `/` | Live full-text search (BM25 ranked with SQLite FTS5) |
| `f` | Cycle transaction filters (`all`, `expenses`, `income`, `upcoming`) |
| `p` | Mark selected upcoming transaction as `paid` |
| `u` | Undo last transaction addition, modification, or deletion |
| `y` | **Yank**: Copy selected transaction details directly to system clipboard |
| `Ctrl-e` | **External $EDITOR**: Open `$EDITOR` on transaction note (both in list & form) |
| `t` | Cycle theme preset |
| `i` | Cycle icon set (`emoji`, `Nerd Font`, `symbol`) |
| `r` | Refresh currency exchange rates |
| `:` or `Ctrl-p` | Command palette |
| `?` | Help screen overlay |
| `q` or `Ctrl-c` | Quit application |

---

## CLI Subcommands

Walnut provides a full `clap`-powered CLI for scripting, automations, and quick queries without launching the TUI:

### 1. Add Transaction
```bash
# Quick expense
walnut add "Coffee with Alice" -4.50

# Specify account, category, and date
walnut add "Salary" 3500.00 --account "Checking" --category "Income" --date "2026-11-01"
```

### 2. Search (FTS5 BM25 Ranked)
```bash
walnut search "groceries"
walnut search "coffee" --limit 5
```

### 3. Financial Summary
```bash
walnut summary
```
Prints total net worth, individual account balances converted to base currency, and recent cashflow.

### 4. Configuration & Preferences Management
```bash
walnut config list
walnut config get ui.theme
walnut config set ui.theme sylphrena-kaladin
walnut config set formatting.number_format indian
walnut config set general.base_currency EUR
```

### 5. Data Import & Export
```bash
# Export transactions matching filter
walnut export --format csv --output ~/Desktop/txs.csv
walnut export --format json --output ~/Desktop/txs.json --account "Savings"

# Import from CSV or JSON
walnut import --file ~/Desktop/txs.csv
```

### 6. Atomic Live Database Backup
```bash
walnut backup --output ~/.backups/walnut_backup.db
```

### 7. Interactive Setup Wizard
```bash
walnut setup
```

### 8. Database Health Check (`walnut doctor`)
Verify SQLite PRAGMA integrity, inspect foreign-key constraints, and optionally rebuild the FTS5 search index:
```bash
# Run integrity & constraint audit
walnut doctor

# Rebuild FTS5 full-text index
walnut doctor --rebuild-fts
```

### 9. Database Optimization (`walnut vacuum`)
Defragment SQLite tables, checkpoint WAL logs, and shrink file size on disk:
```bash
walnut vacuum
```

---

## Shell Autocompletions

Walnut includes autocompletion scripts for all subcommands and parameters. Completion files are stored at `~/.config/shell/completions/`.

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

---

## Color Themes

Walnut includes 12 built-in themes for both dark and light modes, as well as support for user-defined custom TOML theme files:

- **Stormlight Archive**: `sylphrena-kaladin` (Windrunner light & storm palette)
- **Catppuccin**: `catppuccin-mocha` (Dark), `catppuccin-latte` (Light)
- **Nord**: `nord` (Dark), `nord-light` (Light)
- **Tokyo Night**: `tokyo-night` (Dark), `tokyo-night-day` (Light)
- **Solarized**: `solarized-dark` (Dark), `solarized-light` (Light)
- **Gruvbox**: `gruvbox-dark` (Dark), `gruvbox-light` (Light)
- **Dracula**: `dracula` (Dark)
- **Custom**: Define your own hex palette in a TOML file and point `theme = "custom"` with `custom_path = "/path/to/theme.toml"`.

---

## Running Tests

All 71 tests across all crates run with:
```bash
cargo test --workspace
```
