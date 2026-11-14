# Walnut: project status

A Cashew-inspired expense tracker written in Rust, used as the running project for Volumes 7 and 8
of the "Rust from Scratch" notes. Everything below was checked with Rust 1.99.1 (edition 2024):
`cargo check --workspace --all-targets` is clean and `cargo test --workspace` passes 65 tests.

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
| Budgets and goals | `walnut-core/src/budget.rs` | periods, progress, pace, daily allowance, projection, status; goal progress and monthly amount needed | 3 |
| Reports | `walnut-core/src/report.rs` | base-currency conversion with stored rates, spending by category (with roll-up), monthly totals, daily spending, balances, net worth, balance series | via examples |
| Auto-category rules | `walnut-core/src/rules.rs` | learn from titles, suggest, autocomplete | 2 |
| Validation | `walnut-core/src/validate.rs` | raw form input to a trusted `NewTransaction`, structured error codes | 4 |
| Repository trait | `walnut-core/src/repo.rs` | `Repository`, `TxFilter`, `MemoryRepo`, reusable conformance suite (`repo::testing::run_all`) | 2 |
| Row codec | `walnut-core/src/codec.rs` | shared enum/JSON/date/decimal/money text conversions for SQL backends | 2 |
| Demo data | `walnut-core/src/sample.rs` | deterministic generator: ~600 transactions over a year, 5 accounts (3 currencies), subscriptions, trips, budgets, goals | 2 |
| Runnable examples | `walnut-core/examples/` | `money_tour`, `recurrence_tour`, `rates_tour`, `budget_tour` (outputs in `book/gen/out/`) | n/a |
| SQLite backend | `crates/walnut-sqlite/` | `rusqlite` repository, migration runner (`user_version`), WAL + foreign keys, FTS5 search with triggers, re-entrant transactions (savepoints), safe filter-to-SQL, `VACUUM INTO` backup, integrity check; passes the conformance suite and produces data identical to `MemoryRepo` | 8 |
| TUI theme and widgets | `crates/walnut-tui/src/theme.rs`, `widgets/` | 4 themes (dark, light, high contrast, monochrome/`NO_COLOR`), budget bar (eighth blocks + pace marker), braille donut chart, calendar heat-map, text input with unicode-aware cursor | 6 |
| TUI app logic | `walnut-tui/src/app.rs`, `form.rs`, `keymap.rs`, `fuzzy.rs`, `data.rs` | message-based update loop, tabs, overlays (help, command palette, confirm, category picker, form), search/filter, multi-select + bulk category, undo, mouse, rate refresh on a background thread, remappable keys with config overrides, fuzzy matcher | 10 + 7 flow tests |
| TUI screens | `walnut-tui/src/ui/` | dashboard, transactions (+ details pane), budgets (pace chart), goals, reports, settings (+ attribution), overlays | via render tests |
| Terminal entry point | `walnut-tui/src/main.rs` | terminal setup/restore, input thread with ticks, event loop | n/a |
| Screenshot pipeline | `walnut-tui/src/export.rs`, `examples/screens.rs`, `examples/widget_gallery.rs` | renders real screens off-screen (`TestBackend`) to JSON frames in `book/gen/frames/` | n/a |

## Scaffolded but NOT finished

| Item | Where | State |
|---|---|---|
| Diesel ORM backend | `crates/walnut-diesel/` | `DieselRepo` implementing `Repository`, models (`Queryable`/`Insertable`/`AsChangeset`), embedded migrations runner, and passes the shared conformance suite. Note: Diesel tracks migrations in its own table, so do not point it at a database created by `walnut-sqlite`. | 1 |

## Not started

* Command line: `clap` arguments, `--db`, subcommands (`add`, `export`, `import`, `backup`) and shell completions.
* Config file (TOML, platform paths via the `directories` crate) loaded into `Keymap::apply_overrides`, theme and icon style (the override method itself exists and is tested).
* The TUI still starts on in-memory demo data: wiring `SqliteRepo` as the default store (with first-run demo seeding).
* CSV / JSON import and export, backup and restore commands.
* File browser widget, clipboard, `$EDITOR` launch, logging to a file.
* Terminal image display (`ratatui-image`) and a recurring-transaction scheduler that materialises upcoming items.
* Multi-user accounts, email verification, TOTP two-factor (planned for Volume 8).
* Volume 8: web server (axum), API, SQLx store, Leptos front-end, auth, deployment. No code exists yet.
* Real network refresh of exchange rates has never been run against the live service (the sandbox had no access). The parser is tested against the documented response; the HTTP call compiles under `--features http`.

## Known limitations

* Screenshots are rendered by a custom tool from ratatui's off-screen buffer: colours and layout are exact, but your terminal's font will differ. Emoji icons show as images in the book.
* Search in the TUI is in-memory (substring); the SQLite FTS5 search is available as `SqliteRepo::search` but not yet wired into the UI.
* `MemoryRepo` and SQLite match on ASCII case-insensitive text search; non-ASCII case folding can differ.
