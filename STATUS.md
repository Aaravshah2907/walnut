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

### Current integration baseline (2026-11-19)

* Reference tag: `walnut-pre-web-integration-2026-11-19` at `119c90bc2b99d5bf7fbb0c1c21949ac0b3282b7c` (original repository before web integration work).
* Codebase comparison and staged web integration plan: [`CODEBASE_COMPARISON_REPORT.md`](CODEBASE_COMPARISON_REPORT.md).
* The updated project in `~/Downloads/walnut-project-updated` is a divergent snapshot without Git metadata. Treat it as a source for selected web, deployment, and learning materials; do not replace original core/TUI/storage files wholesale.
* Recommended direction: keep this repository's core and CLI/TUI as canonical; integrate the Axum server as a separate crate, then build web feature parity against the existing domain/repository APIs.

### Active milestone: Web API contract and integration preparation

Detailed tracker. `[x]` means completed for this design milestone; `[ ]` means outstanding. Contract items are proposals until reviewed and accepted during implementation.

#### A. Baseline and scope

- [x] A01 — Record the original repository reference tag and commit.
- [x] A02 — Confirm the comparison snapshot is not a Git checkout; compare by source tree.
- [x] A03 — Identify original core, storage, CLI, and TUI as canonical.
- [x] A04 — Inventory the web snapshot's current API routes and browser screens.
- [x] A05 — Confirm original analytics implementations and note stale roadmap entries.
- [x] A06 — Bound this milestone to API contract design, not server implementation.

#### B. Contract conventions

- [x] B01 — Propose versioned `/api/v1` routes for new stable contracts.
- [x] B02 — Define compatibility expectations for existing unversioned `/api` routes.
- [x] B03 — Define authenticated-resource boundary: identity comes from session, never a client-supplied user ID.
- [x] B04 — Define ISO date and RFC 3339 UTC timestamp formats.
- [x] B05 — Define typed IDs as opaque positive integers.
- [x] B06 — Define enum spelling and unknown-value handling.
- [x] B07 — Define exact money serialization as decimal strings plus currency codes.
- [x] B08 — Define a stable machine-readable error envelope and status mapping.
- [x] B09 — Propose bounded limit/offset pagination and deterministic transaction ordering.
- [x] B10 — Define composable transaction filter names and validation behavior.

#### C. First-slice resources and routes

- [x] C01 — Specify account representation and computed balance semantics.
- [x] C02 — Specify category representation and parent relationships.
- [x] C03 — Specify full transaction response shape against the original core model.
- [x] C04 — Inventory list/create/update/delete route needs for accounts.
- [x] C05 — Inventory list/create/update/delete route needs for categories.
- [x] C06 — Inventory list/read/create/update/delete route needs for transactions.
- [x] C07 — Specify that account selection is explicit for transaction creation.
- [x] C08 — Specify safe category/account delete semantics as required behavior, with policy detail still open.
- [x] C09 — Identify transfer creation as a dedicated atomic operation for a later slice.
- [x] C10 — Document current snapshot DTO omissions and compatibility differences.

#### D. Decisions and implementation readiness

- [x] D01 — Record unresolved choices rather than presenting them as implemented behavior.
- [x] D02 — Link contract and integration report from the tracker.
- [x] D03 — Review and settle the first-slice contract choices; future feature-specific behavior remains deferred.
- [x] D04 — Choose explicit `flow: expense|income` for normal transaction creation; map to core's `TransactionInput.expense` and normalize sign server-side.
- [x] D05 — Exclude account deletion from the first slice because SQLite cascades it to transactions; archive via PATCH. Defer category deletion because it nulls category references.
- [x] D06 — Choose bounded limit/offset pagination for the first release; cursor pagination remains a future scaling option.
- [x] D07 — Keep legacy `/api` routes during migration; add `/api/v1` as the new contract surface.
- [ ] D08 — Define API contract examples as executable fixtures or schema once implementation starts.
- [x] D09a — Add the snapshot's standalone `walnut-server` crate without replacing shared crates.
- [x] D09b — Confirm Cargo workspace metadata discovers the server package.
- [x] D09c — Compile the server crate and resolve initial integration issues; `cargo check -p walnut-server --all-targets` passes after fetching dependencies.
- [x] D10a — Add versioned read routes for accounts and categories.
- [x] D10b — Add a full transaction response DTO and versioned transaction list/read routes.
- [x] D10c — Add versioned normal transaction creation using an explicit account and `flow`.
- [x] D10d — Bound list sizes and offsets; return a page envelope with `has_more`.
- [x] D10e — Add transaction-list filters for date range, account/category, kind/status, flow, and text query `q`.
- [x] D10f — Add account create/update/archive routes; currency changes require an empty ledger and a replacement opening balance.
- [x] D10g — Add category create/update routes with name/color/flow validation and cycle-safe parent handling.
- [x] D10h — Add transaction update route using shared validation; preserve recurrence/tags/goal and reject single-leg transfer edits.
- [x] D10i — Add API-level checks for v1 responses, auth boundaries, validation, and core financial workflows.
- [x] D10j — Run `cargo check --workspace --all-targets --offline`; workspace compilation passes. Server tests are tracked in section E.

Contract: [`WEB_API_CONTRACT.md`](WEB_API_CONTRACT.md). V1 account/category reads and writes plus transaction list/read/create/update are implemented and compile-checked. Server tests pass: 7 unit tests and 11 API tests.

#### E. V1 API regression tests (active)

- [x] E01 — Confirm unauthenticated requests to v1 financial routes return 401.
- [x] E02 — Check account page envelope, fields, and active/archive filtering.
- [x] E03 — Check account create, exact opening balance, and archive update.
- [x] E04 — Check account currency update constraints when ledger entries exist.
- [x] E05 — Check category listing by flow and page envelope.
- [x] E06 — Check category creation, parent clearing, and update behavior.
- [x] E07 — Check category cycle rejection.
- [x] E08 — Check transaction creation uses explicit account and signed exact amount.
- [x] E09 — Check transaction responses include account/category, tags, and other core model fields.
- [x] E10 — Check transaction filters for dates, account/category, kind/status, flow, and text.
- [x] E11 — Check transaction pagination bounds and `has_more` semantics.
- [x] E12 — Check transaction patch preserves recurrence/tags and rejects paired-transfer edits.
- [x] E13 — Check invalid filters, amounts/dates, and category colors return the documented error shape.
- [x] E14 — Run `cargo test -p walnut-server --offline`: 7 unit tests and 11 API tests pass.
- [x] E15 — Run `cargo check --workspace --all-targets --offline` after test additions.
- [x] E16 — Commit and tag the completed API test milestone.
- [x] E17 — Ensure per-user database initialization creates one empty Cash account, not demo accounts or template transactions.

* [x] **Option A: Interactive CLI Wizard for `walnut add`**: Interactive terminal prompts for title, amount, category suggestion, and account selection when arguments are omitted.
* [x] **Option B: Live Exchange-Rate Network Verification & Disk Cache**: Live HTTP testing under `--features http` against ExchangeRate-API with persistent local rate caching, dual purchase/today rates view, and user-configured currency lists.
* [x] **Option C: Database Maintenance & Integrity CLI**: `walnut doctor` / `walnut vacuum` to verify SQLite foreign-key integrity, PRAGMA checks, optimize WAL, and rebuild FTS5 indexes.
* [x] **Terminal Image & Mascot Graphic Display**: 24-bit ANSI half-block pixel display (`TerminalGraphic` widget) rendering the Walnut chestnut mascot inside the Settings view.
* [x] **Interactive File Browser Widget**: Full terminal directory navigator for imports, exports, and database file picking.
* [x] **Dedicated Accounts & Categories Screens**: Independent full-page views with CRUD, sorting, and collapsible tree hierarchy.
* [x] **File-Based Themes & Kaladin-Sylphrena Aesthetic**: Complete migration away from hard-coded colors to editable `.toml` theme files with automatic installation into `~/.config/walnut/themes/` and CLI theme manager.
* [x] **Interactive `walnut settings` Popup**: CLI command to pop up the interactive Settings editor in terminal or query/update properties headlessly.
* [x] **Financial Analytics, Forecasting & Burn-Rate Engine (implemented in source)**:
  * Cashflow velocity & 30/60/90-day trajectory forecasting.
  * Zero-cash runway calculator & operational burn rate.
  * Subscription auditor (creeping price hikes & annualized impact).
  * Statistical anomaly & outlier detector (Z-score > 2.5σ).
  * CLI analytics commands and forecast views in Dashboard/Reports are implemented. Reconcile this status against current verification results when next running the full workspace checks.
* [ ] **Web architecture and feature parity**: Integrate the updated snapshot's Axum API and Leptos browser client without replacing newer original code. Complete auth UX and review production boundaries, then expose accounts/categories, transactions/transfers, recurring schedules, budgets/goals, reports/settings, and shared analytics through the web API/UI. See the staged plan in `CODEBASE_COMPARISON_REPORT.md`.
* [ ] **Web deployment and learning materials**: Review and adapt the snapshot's Docker/Caddy/backup files after server configuration and storage paths are settled; bring in `book/rustnotes` independently from runtime code. Keep the Leptos and SQLx demos in their own workspaces as needed.

## Known limitations

* Screenshots are rendered by a custom tool from ratatui's off-screen buffer: colours and layout are exact, but your terminal's font will differ. Emoji icons show as images in the book.
* `MemoryRepo` and SQLite match on ASCII case-insensitive text search; non-ASCII case folding can differ.
