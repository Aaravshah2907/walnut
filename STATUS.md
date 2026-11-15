# Walnut: project status

A Cashew-inspired expense tracker written in Rust, used as the running project for Volumes 7 and 8
of the "Rust from Scratch" notes. Everything below was checked with Rust 1.88+ (edition 2024):
`cargo check --workspace --all-targets` and `cargo clippy --workspace` are 100% clean with zero warnings,
and `cargo test --workspace` passes 103 tests.

Run it:  `cargo run -p walnut-tui`   (demo data, in memory)
Test it: `cargo test --workspace`
Regenerate the book's screenshots: `cargo run -p walnut-tui --example screens -- book/gen/frames`

## Implemented and verified

| Area | Where | What exists | Tests |
|---|---|---|---|
| Currencies | `crates/walnut-core/src/currency.rs` | 16 ISO currencies, minor units (USD 2, JPY 0, KWD 3), serde as code | 3 |
| Money | `walnut-core/src/money.rs` | integer minor units, exact parse/format, checked add/sub, 3 rounding modes, conversion, bill splitting (`allocate`), `Neg` trait | 9 |
| Exchange rates | `walnut-core/src/rates.rs` | `RateTable`, cross rates via base currency, `RateProvider` trait, parser for open ExchangeRate-API JSON, staleness, attribution constants, blocking HTTP provider behind `http` feature | 5 |
| Data model | `walnut-core/src/model.rs` | typed ids, `entity!` macro (New/stored pairs), accounts, categories + icons (emoji / Nerd Font / symbol), transactions (kinds: normal, subscription, repeating, borrowed, lent, transfer; status paid/upcoming), budgets, goals, settings | 2 |
| Recurrence | `walnut-core/src/recurrence.rs` | daily/weekly/monthly/yearly schedules, month-end clamping without drift | 3 |
| Scheduler | `walnut-core/src/scheduler.rs` | automated recurrence materializer: generates due occurrences without duplicates; `recurring skip` and `postpone` exclusions preserve the original anchor | 1 |
| Import / Export | `walnut-core/src/impex.rs` | CSV and JSON transaction export and import with quoted value support | 1 |
| Budgets and goals | `walnut-core/src/budget.rs` | periods (with custom fiscal year start months 1..12), progress, pace, daily allowance, projection, status; goal progress and monthly target calculations | 3 |
| Reports | `walnut-core/src/report.rs` | base-currency conversion with stored rates, spending by category (with roll-up), monthly totals, daily spending, balances, net worth, balance series | via examples |
| Auto-category rules | `walnut-core/src/rules.rs` | learn from titles, suggest, autocomplete, CLI title rules retraining | 2 |
| Validation | `walnut-core/src/validate.rs` | raw form input to trusted `NewTransaction`, structured error codes | 4 |
| Repository trait | `walnut-core/src/repo.rs` | `Repository`, `TxFilter`, `MemoryRepo`, atomic transaction batch insert, reusable conformance suite (`repo::testing::run_all`) | 2 |
| Row codec | `walnut-core/src/codec.rs` | shared enum/JSON/date/decimal/money text conversions for SQL backends | 2 |
| Demo & clean seeding | `walnut-core/src/sample.rs` | deterministic demo generator (~600 txs) and `seed_starter_categories` for clean real databases | 2 |
| Runnable examples | `walnut-core/examples/` | `money_tour`, `recurrence_tour`, `rates_tour`, `budget_tour` (outputs in `book/gen/out/`) | n/a |
| SQLite backend | `crates/walnut-sqlite/` | `rusqlite` repository, migration runner (`user_version`), WAL + foreign keys, FTS5 search with triggers, re-entrant transactions (savepoints), safe filter-to-SQL, `VACUUM INTO` backup, integrity check; passes conformance suite | 9 |
| Diesel ORM backend | `crates/walnut-diesel/` | `DieselRepo` implementing `Repository`, models (`Queryable`/`Insertable`/`AsChangeset`), embedded migrations runner, FTS5 search, down-migrations round-trip, migration compatibility bridge with `SqliteRepo`, and aggregate/join queries | 3 |
| CLI & Subcommands | `crates/walnut-tui/src/cli.rs`, `cli_handler.rs` | `clap`-powered CLI: `add`, `export`, `import`, `backup`, `search` (with `--flow` & `--account`), `summary`, `account` (CRUD + `--force`), `category` (CRUD + `learn` + `--force`), `budget` (CRUD), `goal` (CRUD), `transfer`, `theme` (list/install/set), `settings` (interactive popup & headless get/set), `doctor`, `vacuum`, and `completions` (zsh, bash, fish) | manual / verified |
| Configuration | `crates/walnut-tui/src/config.rs` | TOML config loading (`~/.config/walnut/config.toml` or `--config`): default flow, fiscal year start, account sort order, privacy mode, archived accounts visibility, themes, icon styles, database path, keymap overrides | 1 |
| Theme Engine | `crates/walnut-tui/src/theme.rs`, `themes/` | 17 standalone `.toml` theme files (auto-installed to `~/.config/walnut/themes/`), including `kaladin-sylphrena`, `catppuccin-mocha`, `catppuccin-latte`, `nord`, `dracula`, `tokyo-night`, `gruvbox`, `contrast`, `mono`. Colors parsed strictly from theme files with dynamic discovery for user-added themes | 5 |
| TUI screens & Navigation | `walnut-tui/src/ui/` | 8 dedicated tabs: Dashboard, Transactions, Budgets, Goals, Accounts (with sort `s` & archived toggle `v`), Categories (with tree branch folding `Space` and inline budget gauge), Reports, and Settings (11 editable rows + Mascot graphic + Exchange rates attribution) | 23 integration tests |
| Privacy Mode & Formatting | `walnut-tui/src/fmt.rs`, `keymap.rs` | Global privacy mode toggle (`F2`/`P`) masking balances with `••••••`, configurable regional date formatting (`YYYY-MM-DD`, `DD/MM/YYYY`, `MM/DD/YYYY`) | 2 |
| Transfers & Pairing | `walnut-tui/src/form.rs`, `app.rs`, `cli_handler.rs` | atomic paired transfer legs plus optional fee expense; CLI accepts `--fee` / `--fee-category`; TUI lets users choose an expense category for its optional fee | 2 |
| Terminal Lifecycle & Runner | `walnut-tui/src/runner.rs`, `main.rs`, `logging.rs` | Dedicated terminal runner module with signal handling, alternate screen, mouse capture, background tick thread, and rolling file logging | verified |

## Pending Roadmap

* [x] **Option A: Interactive CLI Wizard for `walnut add`**: Interactive terminal prompts for title, amount, category suggestion, and account selection when arguments are omitted.
* [x] **Option B: Live Exchange-Rate Network Verification & Disk Cache**: Live HTTP testing under `--features http` against ExchangeRate-API with persistent local rate caching, dual purchase/today rates view, and user-configured currency lists.
* [x] **Option C: Database Maintenance & Integrity CLI**: `walnut doctor` / `walnut vacuum` to verify SQLite foreign-key integrity, PRAGMA checks, optimize WAL, and rebuild FTS5 indexes.
* [x] **Terminal Image & Mascot Graphic Display**: 24-bit ANSI half-block pixel display (`TerminalGraphic` widget) rendering the Walnut chestnut mascot inside the Settings view.
* [x] **Interactive File Browser Widget**: Full terminal directory navigator for imports, exports, and database file picking.
* [x] **Dedicated Accounts & Categories Screens**: Independent full-page views with CRUD, sorting, and collapsible tree hierarchy.
* [x] **File-Based Themes & Kaladin-Sylphrena Aesthetic**: Complete migration away from hard-coded colors to editable `.toml` theme files with automatic installation into `~/.config/walnut/themes/` and CLI theme manager.
* [x] **Interactive `walnut settings` Popup**: CLI command to pop up the interactive Settings editor in terminal or query/update properties headlessly.
* [ ] **Option 1 (Next Focus): Financial Analytics, Forecasting & Burn-Rate Engine**:
  * Cashflow velocity & 30/60/90-day trajectory forecasting.
  * Zero-cash runway calculator & operational burn rate.
  * Subscription auditor (creeping price hikes & annualized impact).
  * Statistical anomaly & outlier detector (Z-score > 2.5σ).
  * Dedicated high-density forecasting & analytics tab in TUI.
* [ ] **Option 2: Multi-User Web Architecture (Volume 8)**: Scaffolding `axum` HTTP server, JWT authentication, TOTP two-factor, and Leptos frontend.

## Known limitations

* Screenshots are rendered by a custom tool from ratatui's off-screen buffer: colours and layout are exact, but your terminal's font will differ. Emoji icons show as images in the book.
* `MemoryRepo` and SQLite match on ASCII case-insensitive text search; non-ASCII case folding can differ.
