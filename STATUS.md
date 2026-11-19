# Walnut Project Status

Updated: 2026-11-19

Walnut is a Rust personal finance tracker with a shared domain core, CLI/TUI, SQLite and Diesel backends, and a newly integrated Axum API. The original core and CLI/TUI remain canonical. The web API is being added as a separate crate and must reuse the existing domain validation and repository behavior.

## Current baseline

- Current baseline before the web runner/build integration: `47e28a2` — `feat(web): add transaction workflows and TUI themes` (`walnut-web-transactions-themes-2026-11-19`).
- Starting tagged checkpoint for the browser integration: `d4060c4` — `docs(server): publish v1 OpenAPI schema` (`walnut-web-v1-openapi-2026-11-19`).
- Pre-integration reference: `walnut-pre-web-integration-2026-11-19` → `119c90bc2b99d5bf7fbb0c1c21949ac0b3282b7c`.
- The downloaded comparison project is a divergent source snapshot without Git metadata. It is not a replacement for this repository's newer core/TUI work.
- Detailed codebase review: [`CODEBASE_COMPARISON_REPORT.md`](CODEBASE_COMPARISON_REPORT.md).
- Web API contract: [`WEB_API_CONTRACT.md`](WEB_API_CONTRACT.md). The financial v1 routes and DTO semantics are implemented for the current account/category/transaction slice; further original-project workflows remain planned.

## Current task: integrated local web runner and build

- [x] W1 — Trace browser registration request and confirm the API has `POST /api/register`.
- [x] W2 — Identify the 405 cause: direct `trunk serve` has no API proxy, so it handles `/api/register` itself.
- [x] W3 — Add `walnut web` CLI command with configurable browser/API ports; it starts the API and proxies `/api` through Trunk.
- [x] W4 — Dispatch the web command before initializing the local TUI ledger.
- [x] W5 — Make workspace `cargo build` invoke Trunk to compile the browser app from `extras/walnut-web`.
- [x] W6 — Add CLI argument coverage for default and overridden web ports.
- [x] W7 — Verify the local runner proxies registration to Axum and returns an API response rather than 405.
- [x] W8 — Run focused CLI/server/web checks, `cargo build --workspace`, and review generated assets.
- [x] W9 — Update comparison, API contract, status, setup script, and README with implementation boundaries and next milestones.
- [x] W10 — Commit `3d70425` and tag it `walnut-web-local-runner-2026-11-19` after verification.
- [x] W11 — Verify the shared development token through the API; correct `WALNUT_BASE_URL` to use the browser port so future verification links open the `/verify` page.
- [ ] W12 — Rebuild/restart the local launcher and verify a fresh logged link uses the browser origin.
- [x] W13 — At the user's request, clear all local test accounts and verification tokens; no per-user finance database files existed. Earlier verification links are invalid after this reset.
- [x] W14 — Add terminal success/warning messages for valid and invalid email verification links without logging tokens or email addresses.
- [ ] W15 — Rebuild/restart the running local server and confirm terminal feedback while consuming a fresh verification link.

Build requirement: root `cargo build` now requires Trunk and the `wasm32-unknown-unknown` Rust target. Run `walnut web` to start the local app (`http://127.0.0.1:8087`) and API (`127.0.0.1:3000`).

## Verification record

Latest web milestone checks:

- `cargo test -p walnut-server --offline` — passed: 7 unit tests and 16 API tests, including validation of the published OpenAPI JSON document.
- `cargo test --offline` in `extras/walnut-web` — passed: 3 frontend tests for v1 transaction serialization, server error parsing, and paginated transaction decoding.
- Latest frontend regression suite: `cargo test --offline` in `extras/walnut-web` — passed: 6 tests, including account/category payload shape and 401 session-expiry handling.
- `cargo check --target wasm32-unknown-unknown --offline` in `extras/walnut-web` — passed.
- `trunk build --offline` in `extras/walnut-web` — passed; generated assets are ignored under `extras/walnut-web/dist`.
- Latest browser workflow suite: `cargo test --offline` in `extras/walnut-web` — passed: 8 tests, including transaction PATCH serialization, pagination metadata, and theme catalog validation.
- `cargo test -p walnut-tui --lib web_cli_tests --offline` — passed: verifies `web` default ports and overrides.
- `cargo test -p walnut-tui --lib web_runner_tests --offline` — passed: verification URL uses the configured browser port.
- `cargo build -p walnut-tui --offline` — passed after correcting the local verification URL base.
- The user-provided local verification token was accepted by `POST /api/verify-email` (HTTP 200); the account is verified.
- User-authorized test reset — deleted 4 local test accounts and 2 tokens; confirmed the auth database has no users/tokens and no per-user finance files exist.
- `cargo test -p walnut-server --offline` — passed: 7 unit tests and 16 API integration tests.
- Latest verification logging change: `cargo test -p walnut-server --offline` — passed all 7 unit and 16 API tests.
- `cargo test --offline` in `extras/walnut-web` — passed: all 8 browser client tests.
- `cargo build --workspace --offline` — passed and invoked the web asset build through the server build script.
- `walnut web --port 8188 --api-port 3300` — browser root returned HTTP 200; invalid `POST /api/register` returned Axum's structured `400 invalid_email` response through Trunk, confirming the 405 proxy issue is fixed.
- `bash -n setup.sh` and `git diff --check` — passed.
- `cargo check --offline` in `extras/walnut-web` — passed for the native test/dev target.
- `cargo check --target wasm32-unknown-unknown --offline` — passed after the transaction workflow changes.
- `trunk serve --offline --poll --no-autoreload` — started; the development page returned HTTP 200 on `127.0.0.1:8087`.
- `snippy` — unavailable in this environment (`snippy` and `cargo-snippy` are not installed, and no matching Codex tool is available).
- TUI theme inspection — current configured theme is `kaladin-sylphrena`; the browser now uses it by default and includes the shared built-in theme catalog.
- Palette parity check — all 16 color-defined TUI themes match their source `themes/*.toml` colors in the browser CSS; `mono` uses a readable neutral web palette because its TUI color values are intentionally blank.
- `cargo test -p walnut-core --features http --offline` — passed: 51 tests, including deterministic HTTP response parsing and status mapping.
- `cargo check --workspace --all-targets --offline` — passed.
- `cargo test --workspace --offline` — core, Diesel, server, SQLite, and TUI library suites passed; six `walnut-tui/tests/app_flow.rs` tests failed. Four attempt writes under the home config directory and hit sandbox `Operation not permitted`; two depend on persisted config state and have UI assertions that fail. Keep these tests intact and isolate their configuration in a future TUI test-isolation task.
- `cargo fmt --all -- --check` — reports extensive pre-existing formatting differences across the workspace; touched Rust files were formatted directly.
- `git diff --check` — passed before the current uncommitted API coverage milestone.
- Before web integration, the project status recorded 103 passing workspace tests and a clean Clippy run; that is historical baseline information, not a current post-integration result.

Useful commands:

```sh
cargo run -p walnut-tui
cargo test --workspace
cargo test -p walnut-server
cargo check --workspace --all-targets
cargo run -p walnut-tui --example screens -- book/gen/frames
```

## Implemented capabilities

### Shared core and storage

- Exact currency-aware money, supported currencies, exchange-rate conversion, transaction validation, typed domain IDs, and serializable models.
- Accounts, categories, transactions, recurrence, budgets, goals, settings, reports, search, and auto-category rules.
- Recurrence schedules, materialization, skip/postpone behavior, and recurring/subscription transaction data.
- Financial analytics in `walnut-core`: cashflow velocity and forecasts, runway/burn rate, subscription auditing, and anomaly detection.
- CSV/JSON import/export, including the original project's atomic and previewable Cashew import work.
- Memory, SQLite, and Diesel repository implementations. The SQLite backend includes migrations, FTS5, backups, integrity checks, and atomic batches.

### CLI and terminal UI

- CLI workflows for transactions, search, import/export, backup, accounts, categories, budgets, goals, transfers, recurrence, analytics, settings, themes, database maintenance, and shell completion.
- Eight TUI areas: Dashboard, Transactions, Budgets, Goals, Accounts, Categories, Reports, and Settings.
- Configurable themes, privacy mode, regional date formatting, file picker, clipboard support, editor integration, and paired transfers with optional fees.
- Analytics forecast display in Dashboard and Reports.

### Web server and API

- `crates/walnut-server` is part of the Cargo workspace and uses Axum, `walnut-core`, and `walnut-sqlite`.
- Authentication endpoints: registration, email verification, login/logout, current-user lookup, TOTP setup/enable, hashed session tokens, and per-user financial SQLite files.
- Financial API v1 routes:
  - Accounts: list, create, update/archive. Account deletion is deliberately not exposed because SQLite cascades it to transactions.
  - Categories: list, create, update. Parent existence and hierarchy cycles are checked; deletion is not exposed because category deletion clears transaction classification.
  - Transactions: list/filter, read, create, update, delete. Create uses an explicit account and expense/income flow. Update preserves recurrence/tags/goals and rejects editing one leg of a transfer.
- Transaction listing filters by date, account, category, kind, status, flow, and text. List sizes and offsets are bounded.
- New web users receive one empty Cash account. They do not receive demo transactions or seeded template records.
- Legacy `/api` routes remain available during client migration.

## Next steps

Items are ordered by dependency. Keep the checklist updated as work lands. Commit and tag after each small milestone.

### 1. Reconcile the API contract with the implementation

- [x] 1.1 — Make the transaction create example match the actual accepted `V1NewTx` fields.
- [x] 1.2 — Decide behavior for extra JSON fields: current Serde DTOs ignore them; document clients to send only supported fields.
- [x] 1.3 — Replace the invalid category icon example with valid single-character icon fields.
- [x] 1.4 — Align documented status codes for invalid filters and date ranges with actual handler responses.
- [x] 1.5 — Document transaction create behavior: only normal transactions; date-derived status; account-derived currency; flow-normalized sign; optional note/category.
- [x] 1.6 — Document PATCH omission and explicit-null behavior for category and parent IDs.
- [x] 1.7 — Document account currency update restrictions and cross-currency transaction move amount requirement.
- [x] 1.8 — Clarify category resource flows (`expense`, `income`, `investment`, `transfer`) versus transaction filter flows (`expense`, `income`).
- [x] 1.9 — Add `crates/walnut-server/openapi-v1.json` and a regression test checking document validity, route coverage, and string money representation.
- [x] 1.10 — Update `WEB_API_CONTRACT.md` and this tracker together.

### 2. Strengthen API behavior coverage

- [x] 2.1 — Test account name/kind changes and currency changes on an account with no transactions.
- [x] 2.2 — Test category name, flow, icon, color, and parent update/preservation behavior.
- [x] 2.3 — Test rejection of missing/non-positive category parents and non-positive account/category resource IDs.
- [x] 2.4 — Test transaction account changes across same-currency accounts.
- [x] 2.5 — Test that changing transaction account currency requires an explicit replacement amount.
- [x] 2.6 — Test empty/oversized text filters and invalid transaction kind/status/flow values.
- [x] 2.7 — Test maximum/over-maximum offset and pagination behavior when result count exactly equals the page size.
- [x] 2.8 — Test user isolation for v1 transaction list, read, create, update, and delete routes.
- [ ] 2.9 — Add a test for every stable API error code and status used by the first slice.
- Progress on 2.9 — v1 transaction GET/PATCH/DELETE now consistently reject zero or negative IDs with `400 invalid_id`; the earlier v1 PATCH behavior is covered alongside the corrected GET/DELETE paths. Continue auditing the remaining account/category/transaction error codes.
- [x] 2.10 — Run server tests and workspace all-target check after additions; both passed. Full workspace test run found six unrelated TUI integration failures; preserve and resolve them in a dedicated TUI test-isolation/fix pass.

### 3. Complete the browser authentication experience

- [x] 3.1 — Copy the Leptos client into `extras/walnut-web` as a nested workspace; the Downloads reference copy remains untouched.
- [x] 3.2 — Add registration UI with browser password length constraints and server validation feedback.
- [x] 3.3 — Read a verification token from the URL, submit it, and show success/error status.
- [x] 3.4 — Restore an existing session by calling `/api/me` when the app starts.
- [x] 3.5 — Implement logout and expired-session handling: a `401` from authenticated account/transaction requests returns the active app to the login view.
- [x] 3.6 — Add TOTP setup, display the secret and `otpauth` URI, confirm enablement, and accept a login code.
- [x] 3.7 — Parse the server's stable `{ error, message, fields? }` response envelope; cover it with a client test.
- [ ] 3.8 — Add labels, visible empty/error states, and keyboard focus styles. Still add loading/disabled states and verify navigation in a browser.
- [x] 3.9.1 — Add the same 17 built-in theme names and palette colors used by the TUI.
- [x] 3.9.2 — Initialize the browser theme from the current TUI theme (`kaladin-sylphrena`) and persist the selection per browser.
- [x] 3.9.3 — Add a regression test for the built-in theme catalog and unknown theme rejection.
- [ ] 3.9.4 — Decide whether custom theme files or later TUI theme changes should sync through shared account settings; current browser selection is per-device.

### 4. Build web financial workflows on the existing API

- [x] 4.1 — Add account list/create/edit/archive/unarchive screens with explicit kind, currency, opening balance, and server validation feedback.
- [x] 4.2 — Add category list/create/edit screens with parent selection, tree indentation, flow, icon, and color fields.
- [x] 4.3.1 — Load v1 transactions using the `{ data, page }` response envelope.
- [x] 4.3.2 — Add text search with URI-encoded query text and reset pagination when a new search is submitted.
- [x] 4.3.3 — Add 20-row previous/next pagination driven by server `has_more` metadata.
- [x] 4.3.4 — Show transaction details including date, amount, currency, note, and status.
- [ ] 4.3.5 — Add account, category, date range, kind, flow, and status filters; preserve them across pagination.
- [ ] 4.3.6 — Add a loading state and retry action for list requests.
- [ ] 4.3.7 — Add focused tests for query encoding, pagination transitions, and filter composition.
- [x] 4.4.1 — Load account and category choices for the transaction form.
- [x] 4.4.2 — Add transaction creation with explicit account, optional category, title, note, amount, flow, and date.
- [x] 4.4.3 — Add transaction editing through the v1 PATCH contract; keep transfer legs out of the normal edit path.
- [x] 4.4.4 — Add a serialization regression test for transaction PATCH fields and flow.
- [ ] 4.4.5 — Add browser interaction coverage for create/edit validation and form state reset.
- [x] 4.5.1 — Add an explicit deletion confirmation dialog with cancel and confirm actions.
- [x] 4.5.2 — Show success feedback after create, edit, and delete; show server error feedback on failure.
- [x] 4.5.3 — Route `401` create/edit/delete responses through session-expiry handling.
- [ ] 4.5.4 — Add browser interaction coverage for confirmation, deletion, and failure recovery.
- [ ] 4.5.5 — Verify keyboard interaction and accessible focus/announcement behavior in a browser.
- [ ] 4.6 — Design a dedicated atomic transfer endpoint with optional fee and category.
- [ ] 4.7 — Add tests for paired transfer creation and prevent one-sided changes.
- [ ] 4.8 — Add recurring schedule create/edit/list and occurrence materialization controls.
- [ ] 4.9 — Define safe account/category deletion only if needed; include preview and explicit reassignment semantics.

### 5. Expose the rest of the original finance features

- [ ] 5.1 — Add budget API list/create/update/delete and progress summaries.
- [ ] 5.2 — Add goal API list/create/update/delete and progress summaries.
- [ ] 5.3 — Add CSV/JSON import preview, validation report, and atomic commit behavior.
- [ ] 5.4 — Add CSV/JSON export with filters.
- [ ] 5.5 — Add reports for balances, net worth, category spending, and cashflow.
- [ ] 5.6 — Add exchange-rate read/refresh behavior and attribution.
- [ ] 5.7 — Expose forecast, runway, subscription audit, and anomaly results by calling shared core functions.
- [ ] 5.8 — Add browser pages for budgets, goals, reports, and analytics.
- [ ] 5.9 — Add profile settings for base currency, date/number formatting, and privacy preferences.

### 6. Production operations and security

- [ ] 6.1 — Replace `LogMailer` for deployed environments with a real mail adapter; retain it only for local development.
- [ ] 6.2 — Protect TOTP secrets at rest and define recovery/rotation behavior.
- [ ] 6.3 — Define CSRF/origin policy, login/registration rate limits, and session revocation behavior.
- [ ] 6.4 — Define database file permissions, migration policy, cleanup, backup, and restore procedures.
- [ ] 6.5 — Add operational configuration validation and fail safely on missing production secrets.
- [ ] 6.6 — Review cookie Secure/SameSite behavior behind the chosen HTTPS proxy.
- [ ] 6.7 — Add deployment health checks, persistent volumes, and documented environment variables.
- [ ] 6.8 — Validate backup restoration, not only backup creation.

### 7. Optional project materials

- [ ] 7.1 — Add the Rust notes and builder independently from runtime crates.
- [ ] 7.2 — Keep the Leptos and SQLx examples in separate workspaces where native/WASM dependencies require it.
- [ ] 7.3 — Reconcile TUI snapshot tests with the original project's current screens before adopting them.

### 8. Repair and isolate the pre-existing TUI integration suite

- [ ] 8.1 — Give app tests an explicit in-memory/default config instead of reading the developer's `~/.config/walnut/config.toml`.
- [ ] 8.2 — Route config persistence in CLI tests to a per-test temporary directory; do not write to a real user home.
- [ ] 8.3 — Make parallel app-flow tests independent of persisted settings and each other's state.
- [ ] 8.4 — Recheck the transaction form kind-cycle sequence from a deterministic initial `default_flow`.
- [ ] 8.5 — Recheck privacy toggle behavior with persistence isolated and assert both state transitions.
- [ ] 8.6 — Debug the transaction form submit/undo and base-currency header failures after configuration isolation.
- [ ] 8.7 — Run the full workspace suite serially and in normal parallel mode; retain all behavior assertions.

## Known limitations

- The Leptos browser client is now integrated under `extras/walnut-web`; basic transaction search/list/details/create/edit/delete are implemented. Structured filters, loading/retry states, and browser interaction/accessibility verification remain pending.
- Authentication uses a development `LogMailer` in the current executable. It is not suitable for production verification email.
- TOTP secrets are currently stored in the authentication database without encryption at rest.
- Account/category deletion is not exposed in v1. Account deletion can cascade transaction removal; category deletion can erase classification.
- Transfer update is rejected until a dedicated atomic paired-transfer API exists.
- Clippy has not been rerun since web integration began; the latest workspace test run is recorded above.
- The latest full workspace test run exposed six failing TUI integration tests. Four are blocked writing to the home config directory in this sandbox; two UI tests observe persisted configuration. The failures are tracked in phase 8 and their assertions remain unchanged.
- `MemoryRepo` and SQLite search can differ for non-ASCII case folding.
- Screenshot rendering matches layout/color data but terminal fonts and emoji presentation vary by environment.
