# Walnut: project status

A Cashew-inspired expense tracker written in Rust, used as the running project for Volumes 7 and 8
of the "Rust from Scratch" notes. Everything below was checked with Rust 1.88+ (edition 2024):
`cargo check --workspace --all-targets` is clean and `cargo test --workspace` passes 71 tests.

Run it:  `cargo run -p walnut-tui`   (demo data, in memory)
Test it: `cargo test --workspace`
Regenerate the book's screenshots: `cargo run -p walnut-tui --example screens -- book/gen/frames`

## Implemented and verified

| Area | Where | What exists | Tests |
|---|---|---|---|
| Currencies | `crates/walnut-core/src/currency.rs` | 16 ISO currencies, minor units (USD 2, JPY 0, KWD 3), serde as code | 3 |
| Money | `walnut-core/src/money.rs` | integer minor units, exact parse/format, checked add/sub, 3 rounding modes, conversion, bill splitting (`allocate`) | 9 |
| Exchange rates | `walnut-core/src/rates.rs` | `RateTable`, cross rates via the base currency, `RateProvider` trait, parser for the open ExchangeRate-API JSON, staleness, attribution constants, blocking HTTP provider behind the `http` feature | 5 |
| Data model | `walnut-core/src/model.rs` | typed ids, `entity!` macro (New/stored pairs), accounts, categories + icons (emoji / Nerd Font / symbol), transactions (kinds: normal, subscription, repeating, borrowed, lent, transfer; status paid/upcoming), budgets, goals, settings | 2 |
| Recurrence | `walnut-core/src/recurrence.rs` | daily/weekly/monthly/yearly schedules, month-end clamping without drift | 3 |
| Scheduler | `walnut-core/src/scheduler.rs` | automated recurrence materializer: generates due occurrences without duplicates | 1 |
| Import / Export | `walnut-core/src/impex.rs` | CSV and JSON transaction export and import with quoted value support | 1 |
| Budgets and goals | `walnut-core/src/budget.rs` | periods, progress, pace, daily allowance, projection, status; goal progress and monthly amount needed | 3 |
| Reports | `walnut-core/src/report.rs` | base-currency conversion with stored rates, spending by category (with roll-up), monthly totals, daily spending, balances, net worth, balance series | via examples |
| Auto-category rules | `walnut-core/src/rules.rs` | learn from titles, suggest, autocomplete | 2 |
| Validation | `walnut-core/src/validate.rs` | raw form input to a trusted `NewTransaction`, structured error codes | 4 |
| Repository trait | `walnut-core/src/repo.rs` | `Repository`, `TxFilter`, `MemoryRepo`, reusable conformance suite (`repo::testing::run_all`) | 2 |
| Row codec | `walnut-core/src/codec.rs` | shared enum/JSON/date/decimal/money text conversions for SQL backends | 2 |
| Demo & clean seeding | `walnut-core/src/sample.rs` | deterministic demo generator (~600 txs) and `seed_starter_categories` for clean real databases | 2 |
| Runnable examples | `walnut-core/examples/` | `money_tour`, `recurrence_tour`, `rates_tour`, `budget_tour` (outputs in `book/gen/out/`) | n/a |
| SQLite backend | `crates/walnut-sqlite/` | `rusqlite` repository, migration runner (`user_version`), WAL + foreign keys, FTS5 search with triggers, re-entrant transactions (savepoints), safe filter-to-SQL, `VACUUM INTO` backup, integrity check; passes the conformance suite and produces data identical to `MemoryRepo` | 8 |
| Diesel ORM backend | `crates/walnut-diesel/` | `DieselRepo` implementing `Repository`, models (`Queryable`/`Insertable`/`AsChangeset`), embedded migrations runner, FTS5 search, down-migrations round-trip, migration compatibility bridge with `SqliteRepo`, and aggregate/join queries | 3 |
| CLI & Subcommands | `crates/walnut-tui/src/cli.rs`, `cli_handler.rs` | `clap`-powered CLI with subcommands: `add`, `export`, `import`, `backup`, `search`, `summary`, and shell `completions` (zsh, bash, fish) | manual / verified |
| Configuration | `crates/walnut-tui/src/config.rs` | TOML config loading (`~/.config/walnut/config.toml` or `--config`): themes, icon styles, default database path, and keymap overrides | 1 |
| TUI theme and widgets | `crates/walnut-tui/src/theme.rs`, `widgets/` | 4 themes (dark, light, high contrast, monochrome/`NO_COLOR`), budget bar (eighth blocks + pace marker), braille donut chart, calendar heat-map, text input with unicode-aware cursor | 6 |
| TUI app logic | `walnut-tui/src/app.rs`, `form.rs`, `keymap.rs`, `fuzzy.rs`, `data.rs` | message-based update loop, tabs, overlays (help, command palette, confirm, category picker, form), FTS5-backed search/filter, multi-select + bulk category, clipboard yanking (`y`), `$EDITOR` launch (`Ctrl-e`), undo, mouse, rate refresh on a background thread, remappable keys with config overrides, fuzzy matcher | 10 + 7 flow tests |
| TUI screens | `walnut-tui/src/ui/` | dashboard, transactions (+ details pane), budgets (pace chart), goals, reports, settings (+ attribution), overlays | via render tests |
| Terminal entry point & Logging | `walnut-tui/src/main.rs`, `logging.rs`, `clipboard.rs` | terminal setup/restore, input thread with ticks, event loop, CLI dispatcher, rolling file logging (`~/.local/share/walnut/walnut.log`), cross-platform clipboard copy | n/a |
| Screenshot pipeline | `walnut-tui/src/export.rs`, `examples/screens.rs`, `examples/widget_gallery.rs` | renders real screens off-screen (`TestBackend`) to JSON frames in `book/gen/frames/` | n/a |

## Pending Roadmap

* [x] **Option A: Interactive CLI Wizard for `walnut add`**: Interactive terminal prompts for title, amount, category suggestion, and account selection when arguments are omitted.
* [x] **Option B: Live Exchange-Rate Network Verification & Disk Cache**: Live HTTP testing under `--features http` against ExchangeRate-API with persistent local rate caching, dual purchase/today rates view, and user-configured currency lists.
* [x] **Option C: Database Maintenance & Integrity CLI**: `walnut doctor` / `walnut vacuum` to verify SQLite foreign-key integrity, PRAGMA checks, optimize WAL, and rebuild FTS5 indexes.
* [x] **Terminal Image & Mascot Graphic Display**: 24-bit ANSI half-block pixel display (`TerminalGraphic` widget) rendering the Walnut chestnut mascot inside the Settings view.
* [x] **Option 1: Interactive File Browser Widget**: Full terminal directory navigator for imports, exports, and database file picking.
* [ ] **Option 1 (New Focus): Financial Analytics, Forecasting & Burn-Rate Engine**:
  * Cashflow velocity & 30/60/90-day trajectory forecasting.
  * Zero-cash runway calculator & operational burn rate.
  * Subscription auditor (creeping price hikes & annualized impact).
  * Statistical anomaly & outlier detector (Z-score > 2.5σ).
  * `walnut analytics` CLI subcommands (`forecast`, `runway`, `subscriptions`, `anomalies`).
  * High-density Braille sparkline widgets and forecasting overlay in TUI.
* [ ] **Option 3: Packaging & Release Engineering**: (Postponed for now).
* [ ] **Option 2: Multi-User Web Architecture (Volume 8)**: Scaffolding `axum` HTTP server, JWT authentication, TOTP two-factor, and Leptos frontend.

## Known limitations

* Screenshots are rendered by a custom tool from ratatui's off-screen buffer: colours and layout are exact, but your terminal's font will differ. Emoji icons show as images in the book.
* `MemoryRepo` and SQLite match on ASCII case-insensitive text search; non-ASCII case folding can differ.
