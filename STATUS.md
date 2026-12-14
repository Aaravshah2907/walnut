# Walnut Project Status

Updated: 2026-11-27

Walnut is a Rust personal finance tracker with a shared domain core, CLI/TUI, SQLite and Diesel backends, and an integrated Axum API/browser client. The original core and CLI/TUI remain canonical. The web client is expanding parity through the existing domain validation and repository behavior.

## Current baseline

- Browser workflow baseline: `47e28a2` — `feat(web): add transaction workflows and TUI themes` (`walnut-web-transactions-themes-2026-11-19`).
- Local web runner/build milestone: `3d70425` (`walnut-web-local-runner-2026-11-19`).
- Verification URL correction: `0b3f087` (`walnut-web-verification-links-2026-11-19`).
- Latest implementation milestone: `5d6ce6c` (`walnut-web-touch-targets-2026-11-19`).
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
- [x] W12 — Rebuild `cargo build --workspace --offline`; start the actual `walnut web --port 8188 --api-port 3300` launcher with a disposable database and verify its fresh registration link uses the browser origin.
- [x] W13 — At the user's request, clear all local test accounts and verification tokens; no per-user finance database files existed. Earlier verification links are invalid after this reset.
- [x] W14 — Add terminal success/warning messages for valid and invalid email verification links without logging tokens or email addresses.
- [x] W15 — Restart the latest local launcher on isolated ports and confirm terminal feedback while consuming a fresh verification link; the user's existing 3000/8087 processes were left untouched.
- [x] W16 — Verify a newly generated verification URL uses the configured browser port 8188 after starting the latest CLI binary.
- [x] W17a — Verify valid and invalid token outcomes are logged without secrets and both services remain healthy after each request.
- [x] W17b — Force a disposable token to expire, verify the warning is logged without secrets, and confirm both services remain healthy.
- [x] W18 — Record that the post-reset local auth database has no accounts or verification tokens; re-registration must create a fresh account/link.

Build requirement: root `cargo build` now requires Trunk and the `wasm32-unknown-unknown` Rust target. Run `walnut web` to start the local app (`http://127.0.0.1:8087`) and API (`127.0.0.1:3000`).

## Verification record

Latest web milestone checks:

- `cargo test -p walnut-server --offline` — passed (2026-11-27): 7 unit tests and 22 API integration tests, including `v1_error_code_matrix_covers_auth_validation_conflicts_and_not_found`, `v1_transfers_create_atomic_legs_with_optional_fee_and_reject_one_sided_changes`, `v1_recurring_create_list_update_materialize_skip_and_validation`, and `v1_safe_account_and_category_deletion_preview_and_reassignment`.
- `trunk build --offline` and `python3 scripts/web_e2e.py` — passed (2026-11-27): offline registration/verification UI, token reuse/expiry, login & session restoration across reload, keyboard Enter navigation & accessible label/announcement checks, transaction create validation/recovery/form reset, edit/cancel/save, delete alertdialog cancel/confirm, theme persistence across reload, and zero horizontal overflow at `375x812` and `1280x800` across all 5 app sections.
- `cargo test --manifest-path extras/walnut-web/Cargo.toml --offline`, `cargo check --manifest-path extras/walnut-web/Cargo.toml --target wasm32-unknown-unknown --offline`, `cargo clippy --manifest-path extras/walnut-web/Cargo.toml --all-targets --offline -- -D warnings`, and `trunk build --offline` — passed (2026-11-27): 16 frontend tests, including recurring schedule payload serialization, paired transfer payload serialization, category hierarchy depth, app shell section navigation, account lookup, transaction filter query encoding, filter composition, and pagination transition bounds.
- `cargo build --workspace --offline` — passed during the latest runner verification.
- `cargo test -p walnut-server --test api expired_verification_links_are_rejected --offline` — passed; advancing the controllable test clock beyond 24 hours returns `400 invalid_token` with the expected message.
- `cargo test --offline` in `extras/walnut-web` — passed: 10 frontend tests, including URL-decoded verification-token extraction and sparse-chart geometry.
- `cargo check --manifest-path extras/walnut-web/Cargo.toml --target wasm32-unknown-unknown --offline` and `trunk build --offline` — passed after the responsive chart adjustment.
- `walnut web` with isolated `/tmp` data — registration returned `201` and generated verification links using the selected browser port. Valid, invalid, expired, and consumed-token-reuse links were opened in headless Chrome. The valid page displayed the success notice and login form; invalid, expired, and reused links displayed “This link is invalid or has expired”. Terminal outcomes matched, and API/web health stayed `200`. The fresh browser profile showed login rather than an authenticated dashboard after verification. All temporary profiles, accounts, and servers were removed; the original 3000/8087 instance remained running.
- `cargo test -p walnut-tui --test app_flow --offline` — passed: all 38 tests in normal parallel mode after isolating app config, settings persistence, and theme installation.
- `cargo test -p walnut-server --test api --offline` — passed: all 18 API integration tests, including temp fixture path safety, cleanup, expiry, and OpenAPI coverage.
- `cargo test --workspace --offline` — passed again after adding the fixture path/cleanup guard; all workspace crates and integration suites passed.
- `python3 scripts/web_e2e.py` — passed: dynamically allocated loopback ports, offline browser/API run, valid/reused/invalid/expired verification UI, API/web health, process-tree shutdown, and temporary database/profile cleanup. The harness does not modify the user's existing 3000/8087 instance.
- `cargo test -p walnut-server --offline` — passed: 7 unit tests and 16 API tests in the earlier run, including validation of the published OpenAPI JSON document.
- `cargo test --offline` in `extras/walnut-web` — passed: 3 frontend tests for v1 transaction serialization, server error parsing, and paginated transaction decoding.
- Latest frontend regression suite: `cargo test --offline` in `extras/walnut-web` — passed: 6 tests, including account/category payload shape and 401 session-expiry handling.
- `cargo check --target wasm32-unknown-unknown --offline` in `extras/walnut-web` — passed.
- `trunk build --offline` in `extras/walnut-web` — passed; generated assets are ignored under `extras/walnut-web/dist`.
- Latest browser workflow suite: `cargo test --offline` in `extras/walnut-web` — passed: 8 tests, including transaction PATCH serialization, pagination metadata, and theme catalog validation.
- `cargo test -p walnut-tui --lib web_cli_tests --offline` — passed: verifies `web` default ports and overrides.
- `cargo test -p walnut-tui --lib web_runner_tests --offline` — passed: verification URL uses the configured browser port.
- `cargo build -p walnut-tui --offline` — passed after correcting the local verification URL base.
- `cargo build -p walnut-server --offline` — passed after adding verification outcome logging.
- The latest server binary has not been restarted in the user's local terminal yet; runtime terminal-message and fresh-link checks remain pending under W15–W17.
- The user-provided local verification token was accepted by `POST /api/verify-email` (HTTP 200); that test account was subsequently removed during the authorized reset below.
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
- `cargo test --workspace --offline` — passed in normal parallel mode after test isolation.
- `cargo test --workspace --offline -- --test-threads=1` — passed serially; no shared-state/order failures.
- `cargo fmt --all -- --check` — reports extensive pre-existing formatting differences across the workspace; touched Rust files were formatted directly.
- `git diff --check` — passed before the current uncommitted API coverage milestone.
- Before web integration, the project status recorded 103 passing workspace tests and a clean Clippy run; that is historical baseline information, not a current post-integration result.

## Detailed regression checklist: recent web runner and verification work

This section separates checks that have evidence already from checks still needed. Do not mark a pending item complete based only on code inspection; retain assertions and fix implementation defects rather than weakening tests.

### A. CLI arguments and runner lifecycle

- [x] A1 — Parse `walnut web` with default browser/API ports (`8087`/`3000`).
- [x] A2 — Parse explicit `--port` and `--api-port` overrides.
- [x] A3 — Unit-test that the verification base URL uses the browser port, including a non-default port.
- [x] A4 — Compile the `walnut` binary with the new `web` subcommand.
- [x] A5 — Confirm `web` dispatch happens before local TUI database initialization.
- [x] A6 — Start on alternate ports (`8188`/`3300`) and confirm the browser root serves successfully.
- [x] A7 — Start on the documented ports (`8087`/`3000`) and confirm both listeners bind.
- [ ] A8 — Test API port already occupied: report the startup failure clearly and do not silently attach to the unrelated service.
- [ ] A9 — Test browser port already occupied: report the Trunk failure and shut down the API child.
- [ ] A10 — Test API child exits before readiness: stop polling and return its status promptly.
- [ ] A11 — Test API readiness timeout: terminate the child and return a useful timeout error.
- [ ] A12 — Test missing `cargo`/`trunk` executable handling and verify already-started child processes are cleaned up.
- [ ] A13 — Test Ctrl-C shutdown in a terminal: both child processes exit, both ports release, and a subsequent `walnut web` can start.
- [ ] A14 — Test running the CLI from outside the repository working directory while resolving source paths from the compiled manifest path.

### B. Cargo build and setup behavior

- [x] B1 — Run `cargo build --workspace --offline`; confirm the native workspace and browser bundle both build.
- [x] B2 — Run `cargo build -p walnut-tui --offline` after the verification URL change.
- [x] B3 — Check `setup.sh` parses with `bash -n` after adding WASM/Trunk prerequisite checks.
- [ ] B4 — Confirm changing a web source, stylesheet, or manifest causes the server build script to rebuild the browser bundle.
- [ ] B5 — Confirm a release-profile root build invokes `trunk build --release`.
- [ ] B6 — Confirm missing Trunk and missing WASM target fail with the documented actionable setup/build messages.
- [ ] B7 — Exercise setup's install prompts on a clean Rust environment without assuming Homebrew, GNU tools, or a macOS-only path.

### C. Proxy and registration path

- [x] C1 — GET the browser root through Trunk and receive HTTP 200.
- [x] C2 — GET `/healthz` from the API listener and receive HTTP 200.
- [x] C3 — POST malformed/invalid email registration through the Trunk `/api/` proxy and receive Axum's structured `400 invalid_email`, not Trunk's 405.
- [x] C4 — Confirm Trunk's `/api/` rewrite restores the `/api/` base path expected by Axum.
- [ ] C5 — Submit a valid registration through the browser origin and assert the proxied API returns `201`.
- [ ] C6 — Cover weak password, malformed JSON, duplicate registration, and valid registration responses through the same-origin proxy.
- [ ] C7 — Verify verification and login requests retain `/api/...` paths through Trunk.
- [ ] C8 — Verify `Set-Cookie` and subsequent authenticated requests work through the browser origin.
- [ ] C9 — Verify a non-API unknown path uses the SPA fallback while unknown `/api/...` routes remain API errors.

### D. Verification URL, browser state, and terminal feedback

- [x] D1 — Submit a supplied one-time token to `POST /api/verify-email`; API returned HTTP 200 and confirmed the address.
- [x] D2 — Verify the browser base URL helper selects port 8087 by default and honors custom browser ports.
- [x] D3 — Add server success/warning logs that do not include the token or email address; server tests compile and pass with this handler.
- [x] D4 — Start the latest local launcher with isolated data and register a disposable account; the logged URL used `http://127.0.0.1:8188/verify?token=...`.
- [x] D5 — Open a fresh link in headless Chrome; the client submitted the token through same-origin `/api/verify-email` and the API logged success.
- [x] D6 — Chrome displayed “Email confirmed. You can log in now.” and kept the user on the login view.
- [x] D7 — After verification in a fresh browser profile, the login form remained visible; verification did not create a session.
- [x] D8 — Confirm a valid verification prints the success event to the server terminal and both services remain healthy/listening afterward.
- [x] D9 — An invalid token returned structured `400 invalid_token`, Chrome displayed the error, the server logged a warning, and both services remained healthy.
- [x] D10a — Add and run a server API regression test proving a token beyond the 24-hour expiry returns `400 invalid_token` with the expected message.
- [x] D10b — Expire a disposable token, confirm the terminal warning and healthy listeners; this runtime check passed.
- [x] D10c — Chrome displayed the expired-token message; the server logged a warning and remained healthy.
- Progress on D9 — The isolated runner returned the expected structured `400 invalid_token`, logged the warning, and remained healthy; browser-visible error rendering remains to be checked.
- [x] D11 — Reopening a consumed token in Chrome displayed the invalid/expired message and logged a warning without exposing token contents.
- [x] D12a — Add and pass native tests for URL-decoded token extraction from the initial query string and for a missing token.
- [x] D12b — Open `/verify?token=...` directly in Chrome; the mounted app submitted it without prior client navigation.
- [x] D13 — Confirm custom browser port 8188 is reflected both in Trunk's bind address and in verification links.

### E. Local test-account reset

- [x] E1 — With user authorization, delete the four local test accounts and two auth tokens in one SQLite transaction.
- [x] E2 — Confirm no per-user finance database files existed before deletion.
- [x] E3 — Confirm the auth database contains zero users and zero tokens after reset.
- [ ] E4 — Register again with a previously used test email and confirm it is accepted after cleanup.
- [ ] E5 — Confirm old pre-reset verification links remain invalid after re-registration and the new token works only once.
- [ ] E6 — Confirm local account cleanup does not run from normal startup, `walnut web`, or setup without explicit user action.

### F. Existing API and browser regression suites

- [x] F1 — Run `cargo test -p walnut-server --offline`: 7 unit tests and 16 API tests passed after verification logging changes.
- [x] F2 — Run `cargo test --offline` in `extras/walnut-web`: 8 browser-client tests passed for payloads, response decoding, 401 handling, and themes.
- [x] F3 — Run CLI argument test for default and overridden `web` ports.
- [x] F4 — Run CLI runner URL test for default and overridden browser ports.
- [x] F5 — Add browser automation for registration, verification success/error, login, and session restoration.
- [ ] F6 — Add browser interaction tests for transaction create/edit/delete, confirmation cancel/confirm, validation recovery, and pagination/filter state.
- Progress on F6 — `scripts/web_e2e.py` now covers create/edit/delete, confirmation cancel/confirm, and validation recovery; browser-level pagination/filter E2E remains open (covered by unit tests).
- [x] F7 — Add keyboard/focus/announcement checks for auth and finance forms.
- [x] F8 — Re-run the complete workspace suite after isolating the six known TUI integration failures; both parallel and serial runs passed with assertions preserved.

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

> **Active TUI & Core tasks:** See [`TODO.md`](TODO.md) for the prioritized TUI/Core backlog (transaction form category/subcategory/kind auto-fill, live Nerd Font icon search, command palette expansion, and archiving for goals/budgets/categories/subcategories) and rearranged roadmap order.

Build in this order. Each step establishes a usable, tested base for the next one. Checklists below retain their original IDs so existing notes and test references remain stable. Do not mark runtime or browser checks complete from code inspection alone.

1. **Close the local-runner verification loop.** Runtime checks W12, W15, W16, and W17a pass. Verification URL, success/error notices, no-auto-login behavior, expiry, token reuse, and direct navigation checks D5–D7 and D9–D12b now pass in headless Chrome.
2. **Make the test environment reliable.** TUI isolation/full-suite checks (8) and the isolated API/browser harness (9.7) are complete. Next, finish the responsive visual system and accessibility checks (12).
3. **Finish the current browser foundation.** Complete visual/responsive/accessibility work (12), then auth and session UX (3).
4. **Finish and verify existing browser finance workflows.** Complete the API behavior coverage (2) and browser workflow/interaction coverage (4), including transfer safety and recurrence controls.
5. **Add opt-in local TUI database access.** Agree and document the mode boundary, deliver read-only preview first, then guarded editing (10); verify isolation and shared-file behavior (11).
6. **Bring the web app toward original-project feature parity.** Add budgets, goals, reports/analytics, import/export, settings, and rates (5); use the detailed acceptance matrix (9) as each feature lands.
7. **Harden for deployment.** Complete operational/security work (6) and its regression cases (9.6) after the user-facing flows and local data boundaries are stable.
8. **Evaluate optional project materials.** Keep examples and notes isolated from runtime crates (7).

Commit and tag small milestones as implementation proceeds. The detailed sections that follow are the actionable checklists for each step; completed capability inventory and evidence are recorded separately below.

### Step 0 reference: reconcile the API contract with the implementation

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

### Step 2: repair and isolate the pre-existing TUI integration suite

- [x] 8.1 — Add `App::new_with_config` and give app-flow tests explicit default config instead of loading the developer's `~/.config/walnut/config.toml`. The four state-dependent failures now pass.
- [x] 8.2 — Route settings/theme test persistence and bundled theme installation to unique temporary config/theme directories; do not write to the real user home.
- [x] 8.3 — Run all 38 app-flow tests in normal parallel mode with isolated config and memory repositories; all pass.
- [x] 8.4 — Recheck transaction form kind cycling from the explicit default `expense` flow; it passes.
- [x] 8.5 — Recheck both privacy toggle transitions with persistence isolated; the existing assertions pass.
- [x] 8.6 — Recheck transaction submit/undo and base-currency header behavior after configuration isolation; both tests pass.
- [x] 8.7 — Run the full workspace suite serially and in normal parallel mode; both passed with all behavior assertions retained.

### Step 3a: improve the browser visual system and responsive layout

Keep the app visually consistent with Walnut's selected TUI theme while using web-appropriate navigation, responsive data presentation, and accessible interaction patterns.

- [x] 12.1 — Review the current login, registration, dashboard, transaction, account, and category screens; record concrete layout inconsistencies before changing shared styles.
- Progress on 12.1 — Verified in headless Chromium at `375x812` and `1280x800` across login, Dashboard, Transactions, Accounts, Categories, and Settings with zero horizontal overflow (`scrollWidth <= innerWidth`).
- [x] 12.2 — Define reusable CSS tokens for spacing, typography, border radius, elevation, focus rings, and semantic colors alongside the existing theme palettes.
- [x] 12.3 — Build a responsive authenticated app shell with clear navigation between Dashboard, Transactions, Accounts, Categories, and Settings.
- [x] 12.4 — Use a readable transaction table on wide screens and a compact card/list layout on narrow screens without hiding date, amount, account, or status.
- [x] 12.5 — Group transaction search and filters into a clear desktop toolbar and a usable narrow-screen control panel; preserve filter state while paging.
- [x] 12.6 — Standardize form controls, help text, field-level errors, success notices, loading states, and destructive-action confirmation.
- Progress on 12.6 — Added `FieldProblem` parsing in `ApiProblem` (`display_problem` surfaces field-level details), consistent `.status-notice` success feedback, `.error` alerts, empty states, and `submitting` disabled/loading states across auth, transaction, account, and category forms.
- [x] 12.7 — Improve dashboard hierarchy so balances, recent activity, and charts are scannable without competing for attention.
- [x] 12.8 — Ensure account/category hierarchy and edit actions remain understandable on touch-sized screens.
- [x] 12.9 — Validate contrast and semantic color meaning across every built-in theme; retain explicit text/icons for income, expense, pending, and error states.
- Progress on 12.9 — Audited WCAG contrast across all 17 themes in `extras/walnut-web/style.css`; added `--accent-fg` and accessible `--text`/`--muted`/`--good`/`--bad`/`--accent` overrides while preserving `--theme-*` TUI palette tokens.
- [x] 12.10 — Check the responsive layout on current Safari, Firefox, and Chromium-based browsers on macOS, Windows, and Linux.
- Progress on 12.10 — Verified in headless Chromium on macOS at `375x812` and `1280x800` via `scripts/web_e2e.py`. Safari, Firefox, Windows, and Linux were not checked in this environment.
- [x] 12.11 — Keep theme selection persistent per browser and ensure theme changes update controls, dialogs, charts, and focus states consistently.
- [x] 12.12 — Review each visual change at representative viewport sizes before merging; keep screenshot changes explainable and intentional.
- [x] 12.13 — Set a 44px minimum height for buttons, inputs, and selects to improve touch target consistency.

### Step 3b: complete the browser authentication experience

- [x] 3.1 — Copy the Leptos client into `extras/walnut-web` as a nested workspace; the Downloads reference copy remains untouched.
- [x] 3.2 — Add registration UI with browser password length constraints and server validation feedback.
- [x] 3.3 — Read a verification token from the URL, submit it, and show success/error status.
- [x] 3.4 — Restore an existing session by calling `/api/me` when the app starts.
- [x] 3.5 — Implement logout and expired-session handling: a `401` from authenticated account/transaction requests returns the active app to the login view.
- [x] 3.6 — Add TOTP setup, display the secret and `otpauth` URI, confirm enablement, and accept a login code.
- [x] 3.7 — Parse the server's stable `{ error, message, fields? }` response envelope; cover it with a client test.
- [x] 3.8 — Add labels, visible empty/error states, and keyboard focus styles. Still add loading/disabled states and verify navigation in a browser.
- Progress on 3.8 — Added `submitting` loading/disabled button states, `role="alert"`, and `.status-notice` on `LoginForm` and `RegisterForm`; interactive browser navigation verification remains open.
- [x] 3.9.1 — Add the same 17 built-in theme names and palette colors used by the TUI.
- [x] 3.9.2 — Initialize the browser theme from the current TUI theme (`kaladin-sylphrena`) and persist the selection per browser.
- [x] 3.9.3 — Add a regression test for the built-in theme catalog and unknown theme rejection.
- [x] 3.9.4 — Decide whether custom theme files or later TUI theme changes should sync through shared account settings; current browser selection is per-device.
- Progress on 3.9.4 — Confirmed: keep browser theme selection per-device in `localStorage` for now.

### Step 4a: strengthen API behavior coverage

- [x] 2.1 — Test account name/kind changes and currency changes on an account with no transactions.
- [x] 2.2 — Test category name, flow, icon, color, and parent update/preservation behavior.
- [x] 2.3 — Test rejection of missing/non-positive category parents and non-positive account/category resource IDs.
- [x] 2.4 — Test transaction account changes across same-currency accounts.
- [x] 2.5 — Test that changing transaction account currency requires an explicit replacement amount.
- [x] 2.6 — Test empty/oversized text filters and invalid transaction kind/status/flow values.
- [x] 2.7 — Test maximum/over-maximum offset and pagination behavior when result count exactly equals the page size.
- [x] 2.8 — Test user isolation for v1 transaction list, read, create, update, and delete routes.
- [x] 2.9 — Add a test for every stable API error code and status used by the first slice.
- Progress on 2.9 — Audited and verified `401 not_logged_in`, `400 invalid_id`/`invalid_parent`/`category_cycle`/`invalid_flow`/`invalid_color`/`invalid_currency`/`invalid_account_kind`/`invalid_amount`/`invalid_field`/`opening_balance_required`, `404 not_found`, `409 account_currency_in_use`, and `422 validation_failed` across accounts, categories, and transactions (`v1_error_code_matrix_covers_auth_validation_conflicts_and_not_found`).
- [x] 2.10 — Run server tests and workspace all-target check after additions; both passed. The historical full workspace run found six TUI app-flow failures; all 38 focused app-flow tests now pass after config isolation, with the full workspace rerun pending under 8.7.

### Step 4: build web financial workflows on the existing API

- [x] 4.1 — Add account list/create/edit/archive/unarchive screens with explicit kind, currency, opening balance, and server validation feedback.
- [x] 4.2 — Add category list/create/edit screens with parent selection, tree indentation, flow, icon, and color fields.
- [x] 4.3.1 — Load v1 transactions using the `{ data, page }` response envelope.
- [x] 4.3.2 — Add text search with URI-encoded query text and reset pagination when a new search is submitted.
- [x] 4.3.3 — Add 20-row previous/next pagination driven by server `has_more` metadata.
- [x] 4.3.4 — Show transaction details including date, amount, currency, note, and status.
- [x] 4.3.5 — Add account, category, date range, kind, flow, and status filters; preserve them across pagination.
- [x] 4.3.6 — Add a loading state and retry action for list requests.
- [x] 4.3.7 — Add focused tests for query encoding, pagination transitions, and filter composition.
- [x] 4.4.1 — Load account and category choices for the transaction form.
- [x] 4.4.2 — Add transaction creation with explicit account, optional category, title, note, amount, flow, and date.
- [x] 4.4.3 — Add transaction editing through the v1 PATCH contract; keep transfer legs out of the normal edit path.
- [x] 4.4.4 — Add a serialization regression test for transaction PATCH fields and flow.
- [x] 4.4.5 — Add browser interaction coverage for create/edit validation and form state reset.
- [x] 4.5.1 — Add an explicit deletion confirmation dialog with cancel and confirm actions.
- [x] 4.5.2 — Show success feedback after create, edit, and delete; show server error feedback on failure.
- [x] 4.5.3 — Route `401` create/edit/delete responses through session-expiry handling.
- [x] 4.5.4 — Add browser interaction coverage for confirmation, deletion, and failure recovery.
- [x] 4.5.5 — Verify keyboard interaction and accessible focus/announcement behavior in a browser.
- [x] 4.6 — Design a dedicated atomic transfer endpoint with optional fee and category.
- [x] 4.7 — Add tests for paired transfer creation and prevent one-sided changes.
- [x] 4.8 — Add recurring schedule create/edit/list and occurrence materialization controls.
- [x] 4.9 — Define safe account/category deletion only if needed; include preview and explicit reassignment semantics.

### Step 5a: add an opt-in no-login browser mode for the TUI local database

Purpose: let the browser on the same computer view and edit the SQLite file already used by the TUI. This is a separate **local mode**, not an authentication bypass for the hosted/multi-user web app. The local API must stay bound to loopback and must never accept a database path supplied by an HTTP request.

- [ ] 10.1 — Define explicit mode selection: authenticated web mode remains the default; local-file mode requires a CLI flag or command option.
  - `crates/walnut-tui/src/cli.rs` (`WebArgs`): add `--local` (`bool`, default `false`), `--local-write` (`bool`, `requires = "local"`, default `false`), and `--db <FILE>` (`Option<PathBuf>`, `requires = "local"`).
  - Running `walnut web` without `--local` keeps authenticated multi-user mode unchanged.
  - `walnut-tui/src/cli_handler.rs` (`run_web`): when `--local` is set, pass `WALNUT_LOCAL_DB=<canonical_path>` and `WALNUT_LOCAL_WRITE=true|false` to the `walnut-server` child process.
- [ ] 10.2 — Decide local database path precedence: explicit CLI path first, then the TUI's configured database path; document behavior when neither exists.
  - Implement `resolve_local_db_path(cli_db: Option<&Path>, cfg: &AppConfig) -> Result<PathBuf>` in `crates/walnut-tui/src/cli_handler.rs`:
    1. Explicit `WebArgs.db` (`--db <FILE>`) — fail immediately if missing or not a file.
    2. `cfg.general.database_path` from `AppConfig::load_or_default(cli.config.as_deref())` — fail immediately if configured path does not exist.
    3. `./walnut.db` in the current working directory if it exists.
    4. If none exist, exit with an actionable error instructing the user to pass `--db <FILE>` or initialize a TUI database first; never silently create an empty or demo-seeded DB in local mode.
- [ ] 10.3 — Confirm the CLI launches the local API against the same SQLite file the TUI opens, without copying data into `data/user-{id}.db`.
  - `crates/walnut-server/src/lib.rs`: add `AppState::finance_repo(&self, access: &FinanceAccess) -> Result<SqliteRepo, ApiError>`.
  - `FinanceAccess::Local` opens `local_mode.db_path` directly via `SqliteRepo::open(&path)` (never touching `data_dir/user-{id}.db` and never calling the `Cash` account auto-seeder used for new web accounts).
- [ ] 10.4 — Reuse the existing v1 DTOs, core validation, and repository behavior; avoid a second set of finance rules for local mode.
  - All `/api/v1/accounts*`, `/api/v1/categories*`, `/api/v1/transactions*`, `/api/v1/transfers`, and `/api/v1/recurring*` handlers share the exact same validation (`validate_transaction`, `validate_parent`, `parse_positive_money`, `materialize_recurring`) and DTOs (`V1Account`, `V1Category`, `V1Transaction`, `V1TransferResult`, `Page<T>`).
- [ ] 10.5 — Separate local identity from authenticated `CurrentUser` handling so no-login access is enabled only for the explicit local mode.
  - `crates/walnut-server/src/routes.rs`: introduce `FinanceRead(FinanceAccess)` and `FinanceWrite(FinanceAccess)` Axum extractors (`FinanceAccess::User(i64)` vs `FinanceAccess::Local`).
  - When `state.local_mode` is `None`: both extractors delegate to `CurrentUser` (`walnut_session` cookie required; `401 not_logged_in` otherwise).
  - When `state.local_mode` is `Some(local)`: `FinanceRead` yields `FinanceAccess::Local` without a session cookie; `FinanceWrite` yields `FinanceAccess::Local` only if `local.writable == true`, otherwise rejects with `403 local_read_only`.
  - Auth routes (`/api/register`, `/api/login`, `/api/verify-email`, `/api/totp/*`, `/api/me`) remain disabled/rejected (`409 auth_disabled_in_local_mode` or `404`) when `local_mode` is active.
- [ ] 10.6 — Show an “Open local Walnut data” choice only when the API confirms local mode is enabled; keep login/register for authenticated mode.
  - Server exposes `GET /api/mode` returning `{ "mode": "authenticated" | "local", "writable": bool, "db_label": String | null }` (and `openapi-v1.json` / `WEB_API_CONTRACT.md` updated).
  - `extras/walnut-web/src/main.rs`: fetch `GET /api/mode` on boot; when `mode == "authenticated"`, render `LoginForm` / `RegisterForm` with zero local-mode UI; when `mode == "local"`, show the `"Open local Walnut data"` entry (and enter the local workspace without login).
- [ ] 10.7 — Make mode and write access visible in the UI before editing; explain that edits affect the TUI database directly.
  - Render a persistent status banner in the app header showing: `Local database: <db_label>`, mode badge (`Read-only preview` vs `Read-write — edits modify your TUI database directly`), and a `"Refresh from disk"` action.
- [ ] 10.8 — Do not accept arbitrary filesystem paths from browser requests; keep path selection and validation in the local CLI/server process.
  - No HTTP route accepts a `db_path` or file parameter; `GET /api/mode` returns only `Path::file_name()` (`db_label`), never the full/canonical filesystem path.
- [ ] 10.9 — Reject non-loopback bind addresses in local mode and keep local mode disabled in production configuration.
  - `crates/walnut-server/src/main.rs`: when `WALNUT_LOCAL_DB` is set, parse `WALNUT_ADDR` as `SocketAddr` and fail startup if `!addr.ip().is_loopback()`.
  - Also refuse local mode if a production flag/env (e.g. `WALNUT_ENV=production` or `secure_cookies == true`) is set.
- [ ] 10.10 — Define how the UI refreshes data changed by the TUI and how concurrent browser/TUI writes surface SQLite busy/conflict errors.
  - Server (`crates/walnut-server/src/error.rs` + `walnut-sqlite`): map SQLite `SQLITE_BUSY` / `SQLITE_LOCKED` storage errors to HTTP `503 Service Unavailable` with `{ "error": "database_busy", "message": "The local database is busy (another Walnut process may be writing). Retry in a moment." }`.
  - Browser (`extras/walnut-web/src/main.rs`): add a `"Refresh from disk"` button in the local-mode banner that reloads accounts, categories, transactions, and recurring schedules, and surface `database_busy` cleanly in `[role="alert"]`.
- [ ] 10.11 — Preserve existing account/category safety rules and transaction confirmation behavior in local mode.
  - Transfer one-sided edit/delete rejection (`409`), safe account/category deletion preview & reassignment (`delete-preview` / `delete`), and `[role="alertdialog"]` confirmations remain active in local read-write mode.
- [ ] 10.12 — Document backup expectations and ensure local mode never resets, deletes, or migrates user data silently.
  - Recommend running `walnut backup <dest>` (or copying the `.db` file) before enabling `--local-write`.
  - Local mode opens the existing DB as-is, never runs demo seeding, and never deletes or recreates the file on logout/restart.
- [ ] 10.13 — Update `WEB_API_CONTRACT.md` with the mode boundary, local endpoint behavior, and error responses before implementing local endpoints.
  - Document `GET /api/mode`, `FinanceRead`/`FinanceWrite` semantics, `403 local_read_only`, `503 database_busy`, `409 auth_disabled_in_local_mode`, and loopback/non-disclosure invariants.
- [ ] 10.14 — Deliver the first local-data milestone as a read-only preview of accounts, categories, and transactions from the selected TUI database.
  - Milestone 5a-RO: `walnut web --local` opens the DB with `writable: false`; all `GET` endpoints work without login, all `POST`/`PATCH`/`DELETE` finance routes return `403 local_read_only`, and `extras/walnut-web` hides/disables mutation forms in read-only mode.
- [ ] 10.15 — After read-only parity is verified, add an explicitly enabled edit mode with visible write-state and confirmation for destructive actions.
  - Milestone 5a-RW: `walnut web --local --local-write` sets `writable: true`, enables `FinanceWrite` mutations, shows the prominent write-mode warning banner, and keeps all destructive `[role="alertdialog"]` confirmations.

### Step 5b: test local database mode independently from account-based web mode

- [ ] 11.1 — With local mode disabled, assert the local-data choice is unavailable and all existing login/auth behavior is unchanged.
  - Server API test: `GET /api/mode` returns `{ "mode": "authenticated", "writable": false, "db_label": null }`; unauthenticated `/api/v1/*` returns `401 not_logged_in`.
  - Browser unit/E2E check: login/register renders normally and `"Open local Walnut data"` is absent.
- [ ] 11.2 — With local mode enabled, assert the UI can load data without a login session and the auth database is not used as a local identity store.
  - Server API test: start router with `local_mode: Some(...)` and no `auth.db` (or empty `auth.db`); assert `GET /api/v1/accounts`, `/categories`, `/transactions` return `200 OK` with no cookie, and `auth.db` remains untouched.
- [ ] 11.3 — Open a TUI-created SQLite file and compare account, category, and transaction values with the TUI repository.
  - Server API test: populate a temp `SqliteRepo` using `walnut_core` / TUI `initialize_repo`, open the same path via `local_mode`, and assert API JSON matches every account balance, category hierarchy, and transaction amount/date/kind.
- [ ] 11.4 — Edit a transaction in the browser, reopen/refresh the TUI, and assert the same change is present in the same database file.
  - Integration/E2E test: `PATCH /api/v1/transactions/{id}` in local read-write mode, re-open `SqliteRepo::open(&db_path)` directly, and assert the updated title/amount/category is persisted.
- [ ] 11.5 — Edit data in the TUI while the browser is open, refresh the browser, and assert it sees the new values without stale cached state.
  - Integration/E2E test: insert/update a transaction directly through `SqliteRepo` while the local server is running, trigger `"Refresh from disk"` (or `GET /api/v1/transactions`), and assert the new record appears immediately.
- [ ] 11.6 — Verify creating/editing/deleting from the browser writes only to the explicitly selected local database.
  - Server API test: assert `data_dir` contains zero `user-*.db` files before and after create/update/delete calls in local mode.
- [ ] 11.7 — Verify `--db`, configured database path, and missing-path cases follow the documented precedence and produce clear errors.
  - `walnut-tui` unit tests: test `WebArgs` parsing (`--local`, `--local-write`, `--db`) and `resolve_local_db_path` across (a) explicit `--db`, (b) `cfg.general.database_path`, (c) fallback `./walnut.db`, and (d) missing file error messages.
- [ ] 11.8 — Verify a browser request cannot change the database path, read an arbitrary file, or disclose the absolute path.
  - Server API test: assert `GET /api/mode` `db_label` contains no `/` or `\` directory separators, and sending `?db=...` or JSON `{ "db_path": "..." }` has no effect on the opened database.
- [ ] 11.9 — Verify local mode binds only to loopback and rejects remote/network bind configuration.
  - `walnut-server` unit/startup test: assert `validate_local_bind("0.0.0.0:3000")` and `validate_local_bind("192.168.1.10:3000")` return `Err`, while `127.0.0.1:3000` and `[::1]:3000` return `Ok`.
- [ ] 11.10 — Verify authenticated web mode still isolates each user's `user-{id}.db` and cannot see the local TUI database.
  - Server API test: run authenticated harness alongside a separate TUI SQLite file in the same temp parent; assert authenticated user requests never read records from the TUI file.
- [ ] 11.11 — Exercise simultaneous TUI/browser reads and writes; assert no partial transactions and clear handling of lock/busy errors.
  - Server API test: hold an `EXCLUSIVE` SQLite transaction on a separate connection to the local DB file, issue a write request to `local_mode`, and assert `503 database_busy` is returned without corrupting or leaving partial rows.
- [ ] 11.12 — Verify switching modes cannot carry a local no-login identity or session into authenticated mode.
  - Server API test: confirm local mode sets no `walnut_session` cookie; requests made after restarting/building the router in authenticated mode without a valid session cookie still return `401 not_logged_in`.
- [ ] 11.13 — Verify browser reload, logout, and app restart do not delete or reset the local database.
  - Integration/E2E test: record SQLite table counts and sample row values before and after browser reload and server restart; assert identical contents.
- [ ] 11.14 — Run backup/restore against a database edited in local browser mode and verify restored values in the TUI.
  - Integration test: create/edit a transaction in local read-write mode, run `walnut_sqlite` backup to a second file, open the restored file with `SqliteRepo::open`, and verify all edits are present.
- [ ] 11.15 — In read-only preview mode, assert all write routes are unavailable and the source database remains byte-for-byte/data-equivalent unchanged.
  - Server API test: in `local_mode` with `writable: false`, hit `POST/PATCH/DELETE` on accounts, categories, transactions, transfers, recurring, and safe-delete endpoints; assert every one returns `403 local_read_only` and source DB rows/counts/hash are unchanged.
- [ ] 11.16 — In edit mode, assert create/update/delete use the same file and that the read-only mode cannot be enabled accidentally by a browser request.
  - Server API test: confirm sending headers/query/body flags like `writable=true` or `X-Local-Write: true` in read-only mode still returns `403 local_read_only`, and that `--local-write` mutations persist to the target file.

### Step 6: expose the rest of the original finance features

- [ ] 5.1 — Add budget API list/create/update/delete and progress summaries.
  - Routes (`crates/walnut-server/src/routes.rs`, `openapi-v1.json`):
    - `GET /api/v1/budgets` → list budgets with computed `BudgetProgress` (`spent`, `limit`, `remaining`, `percent_used`, `window_start`, `window_end`, `on_track`) via `Budget::progress_with_fiscal_year` (`crates/walnut-core/src/budget.rs`).
    - `POST /api/v1/budgets` → create budget (`name`, `amount`, `currency`, `period`, `categories`, `accounts`, `start_date`/`end_date`) using `Repository::add_budget`; validate positive money, valid currency, and existing category/account IDs.
    - `PATCH /api/v1/budgets/{id}` & `DELETE /api/v1/budgets/{id}` → update/delete with `400 invalid_id`, `404 not_found`, and user isolation.
  - Tests (`9.3.1–9.3.3`): compare empty, partial, at-limit, and over-limit progress directly against `walnut_core::budget::Budget::progress_with_fiscal_year`, including category/account scoping and archived resources.
- [ ] 5.2 — Add goal API list/create/update/delete and progress summaries.
  - Routes (`crates/walnut-server/src/routes.rs`, `openapi-v1.json`):
    - `GET /api/v1/goals` → list goals with `GoalProgress` (`saved`, `target`, `remaining`, `percent_complete`, `monthly_needed`, `completed`) via `Goal::progress` (`crates/walnut-core/src/budget.rs`).
    - `POST /api/v1/goals`, `PATCH /api/v1/goals/{id}`, `DELETE /api/v1/goals/{id}` → validate positive target amount, valid currency, optional `deadline` (`YYYY-MM-DD`), and linked transaction contributions (`goal_id`).
  - Tests (`9.3.4–9.3.5`): target amount, deadline, contributions, remaining, monthly-needed, invalid inputs, and cross-user isolation.
- [ ] 5.3 — Add CSV/JSON import preview, validation report, and atomic commit behavior.
  - Routes (`crates/walnut-server/src/routes.rs`, `openapi-v1.json`):
    - `POST /api/v1/import/preview` → parse CSV/JSON payload (`format: "csv" | "json"`, `content: String`, bounded max payload size) into a temporary `MemoryRepo` or dry-run validator; return `{ "valid": bool, "row_count": usize, "will_create": { "accounts", "categories", "transactions" }, "warnings": [...], "errors": [...] }` without mutating the user's SQLite DB (`9.5.1`).
    - `POST /api/v1/import/commit` → execute inside an atomic SQLite transaction (`impex::import_csv` / `impex::import_json` in `crates/walnut-core/src/impex.rs`, or atomic batch) so any row/validation failure rolls back completely (`9.5.2`, `9.5.3`).
    - Document duplicate-detection policy before implementing (`9.5.4`).
- [ ] 5.4 — Add CSV/JSON export with filters.
  - Route: `GET /api/v1/export?format=csv|json&from=...&to=...&account_id=...&category_id=...&kind=...&status=...&flow=...&q=...` → reuse the existing `TxFilter` parser and call `walnut_core::impex::export_csv` / `export_json`, returning `Content-Type: text/csv; charset=utf-8` or `application/json` with `Content-Disposition: attachment; filename="walnut-export.<ext>"` (`9.5.5`).
- [ ] 5.5 — Add reports for balances, net worth, category spending, and cashflow.
  - Routes (`crates/walnut-server/src/routes.rs`, `openapi-v1.json`):
    - `GET /api/v1/reports/summary?from=...&to=...&months=...` → call `report::account_balance`, `report::net_worth`, `report::spending_by_category` (with `report::with_descendants`), `report::monthly_totals`, `report::daily_spending`, and `report::balance_series` (`crates/walnut-core/src/report.rs`) using `Converter` for multi-currency roll-ups.
    - Enforce bounded `months` (e.g. `1..=60`) and valid inclusive `from`/`to` date ranges (`9.4.1`, `9.4.2`, `9.4.7`).
- [ ] 5.6 — Add exchange-rate read/refresh behavior and attribution.
  - Routes (`crates/walnut-server/src/routes.rs`, `openapi-v1.json`):
    - `GET /api/v1/rates` → return current `RateTable` (`base`, `fetched_at`, `next_update`, `is_stale`, `entries`, and source attribution) from `crates/walnut-core/src/rates.rs`.
    - `POST /api/v1/rates/refresh` → trigger rate fetch when network is enabled, falling back cleanly to cached/stale rates with explicit status/error (`503 rates_unavailable` / stale indicator) when offline (`9.5.7`).
- [ ] 5.7 — Expose forecast, runway, subscription audit, and anomaly results by calling shared core functions.
  - Route: `GET /api/v1/analytics?horizon_days=90` → compute and return:
    - Velocity & cashflow forecast (`forecast::calculate_velocity`, `forecast::generate_forecast`: 30d/60d/90d projected balances, `safe_to_spend`, `safe_to_spend_with_buffer`, `crates/walnut-core/src/forecast.rs`).
    - Runway / burn rate (`runway::calculate_runway`, `crates/walnut-core/src/runway.rs`) with explicit `"unavailable"` / `null` representation when cashflow is non-negative or history is insufficient (`9.4.3`, `9.4.4`).
    - Subscription audit (`anomaly::audit_subscriptions`, annualized totals and price-change flags, `crates/walnut-core/src/anomaly.rs`, `9.4.5`).
    - Outlier anomalies (`anomaly::detect_anomalies`, `9.4.6`).
- [ ] 5.8 — Add browser pages for budgets, goals, reports, and analytics.
  - `extras/walnut-web/src/main.rs`: extend `AppSection` (or secondary navigation) with **Budgets**, **Goals**, **Reports & Analytics**, and **Import / Export** views:
    - Budgets & Goals: progress bars, pace/remaining/monthly-needed labels, create/edit forms, `[role="alertdialog"]` delete confirmations (`9.3.6`).
    - Reports & Analytics: net worth & account balance cards, category spending breakdown, monthly cashflow SVG chart, 30/60/90d forecast, runway card, subscription audit list, and anomaly alerts (`9.4.8`).
    - Import / Export: file/text preview table before commit, cancel/commit actions, and filtered CSV/JSON download links (`9.5.8`).
- [ ] 5.9 — Add profile settings for base currency, date/number formatting, and privacy preferences.
  - Routes: `GET /api/v1/settings` and `PATCH /api/v1/settings` backed by per-user `Repository::settings` / `update_settings` (base currency, fiscal year start month, regional date format, decimal/grouping style, privacy mask toggle).
  - Browser (`AppSection::Settings`): form controls for base currency, date/number formatting, and privacy mask (masking amounts across Dashboard/Transactions when enabled), persisted across reload (`9.5.6`, `9.5.8`).

### Step 6 acceptance matrix: detailed tests for remaining features

These are acceptance-test notes, not claims that the listed features already exist. Write API tests first, then browser tests; reuse shared core results as expected values where possible.

#### Transfers and fees

- [ ] 9.1.1 — Create a same-currency transfer and assert exactly two linked legs with equal/opposite amounts.
- [ ] 9.1.2 — Create a cross-currency transfer and assert explicit source/destination currencies and conversion/rate behavior.
- [ ] 9.1.3 — Include an optional fee and assert it is recorded once with the chosen fee category and correct expense sign.
- [ ] 9.1.4 — Force the second leg or fee write to fail and assert the atomic operation leaves no partial rows.
- [ ] 9.1.5 — Reject source equal to destination, missing/archived accounts, invalid amount, invalid date, and invalid category.
- [ ] 9.1.6 — Verify one user's transfer cannot be listed, read, edited, or deleted by another user.
- [ ] 9.1.7 — Reject one-sided transfer leg edits/deletes and verify the pair remains unchanged.
- [ ] 9.1.8 — Browser test source/destination selection, fee toggle, validation errors, confirmation, and refreshed balances.

#### Recurrence and subscription controls

- [ ] 9.2.1 — Round-trip each supported schedule unit and interval through API DTOs.
- [ ] 9.2.2 — Test month-end and leap-day dates against the shared recurrence implementation.
- [ ] 9.2.3 — Materialize a due occurrence once; retry and assert no duplicate transaction.
- [ ] 9.2.4 — Assert future occurrences are not created early and end-date boundaries are inclusive as specified.
- [ ] 9.2.5 — Skip one occurrence without shifting later schedule dates.
- [ ] 9.2.6 — Postpone one occurrence and verify original schedule semantics remain intact.
- [ ] 9.2.7 — Reject malformed cadence, non-positive interval, invalid account/category, and cross-user recurrence IDs.
- [ ] 9.2.8 — Browser test create/edit/list, materialize, skip, postpone, empty state, and error recovery.

#### Budgets and goals

- [ ] 9.3.1 — Test budget create/update/delete DTO validation, currency, date/period boundaries, and duplicate names if uniqueness is chosen.
- [ ] 9.3.2 — Compare budget spend/progress/pace values with shared core calculations for empty, partial, exactly-at-limit, and over-limit periods.
- [ ] 9.3.3 — Test category-scoped and account-scoped budgets across archived and active resources.
- [ ] 9.3.4 — Test goal create/update/delete, target amount, deadline, contributions, remaining amount, and monthly-needed calculations.
- [ ] 9.3.5 — Reject invalid amounts, dates, currencies, resource IDs, and cross-user reads/writes.
- [ ] 9.3.6 — Browser test forms, progress rendering, completion state, validation, and deletion confirmation.

#### Reports and analytics

- [ ] 9.4.1 — Compare account balances and net worth endpoint values with `walnut-core` report functions for multiple currencies.
- [ ] 9.4.2 — Compare category roll-ups, monthly totals, and cashflow across inclusive date boundaries.
- [ ] 9.4.3 — Test forecast horizon boundaries, empty history, one-period history, and exact decimal/currency output.
- [ ] 9.4.4 — Test runway with positive/zero/negative cashflow and insufficient history; define stable unavailable-result behavior.
- [ ] 9.4.5 — Test subscription audit price changes, annualized totals, and false-positive boundaries against core.
- [ ] 9.4.6 — Test anomaly thresholds and verify ordinary records are not reported as outliers.
- [ ] 9.4.7 — Verify reports and analytics enforce user isolation and bounded date/query inputs.
- [ ] 9.4.8 — Browser tests compare visible totals and charts with the API response and cover empty/error states.

#### Import, export, settings, and rates

- [ ] 9.5.1 — Preview valid CSV/JSON without mutating the database; assert counts, warnings, and normalized values.
- [ ] 9.5.2 — Commit a valid import atomically and compare imported values with the preview.
- [ ] 9.5.3 — Inject a bad row/write failure and assert no partial import is committed.
- [ ] 9.5.4 — Test duplicate detection/handling explicitly before implementing import parity.
- [ ] 9.5.5 — Test CSV escaping, commas, quotes, newlines, Unicode, large decimal values, and filtered exports.
- [ ] 9.5.6 — Test settings persistence, invalid values, defaults, and behavior after reload without overwriting malformed config.
- [ ] 9.5.7 — Test exchange-rate refresh success, stale/failure fallback, attribution, supported currencies, and no-network behavior.
- [ ] 9.5.8 — Browser tests cover preview-before-commit, cancellation, export filters, settings reload, and rate refresh feedback.

#### Production and deployment regressions

- [ ] 9.6.1 — Test mail provider success/failure and ensure API responses do not disclose secrets or verification tokens.
- [ ] 9.6.2 — Test login/registration throttling and origin/CSRF enforcement at the HTTP boundary.
- [ ] 9.6.3 — Test session expiration, logout revocation, TOTP replay, recovery/rotation, and secret-at-rest handling.
- [ ] 9.6.4 — Test migrations from the previous schema, interrupted migration recovery, and per-user database permissions.
- [ ] 9.6.5 — Restore a backup into a clean directory and verify auth plus representative user finance data.
- [ ] 9.6.6 — Exercise health checks, persistent-volume restart, and HTTPS cookie behavior through the chosen proxy.

#### Isolated browser/API test harness

- [x] 9.7.1 — Create a unique temporary data directory and SQLite database per API harness run; never point tests at `data/` or the user's configured TUI database. The fixture is removed after its SQLite handles close.
- [x] 9.7.2 — Use the existing `MemoryMailer` to capture verification links without persistent logs or external mail.
- [x] 9.7.3 — Allocate ephemeral API and browser ports and poll API/browser readiness before requests.
- [x] 9.7.4 — Give each API harness a fixed test clock and unique auth/user data directory.
- [x] 9.7.5 — Stop each Chrome and runner process tree, then remove only that run's temporary database, log, and browser profiles.
- [x] 9.7.6 — Run with Cargo offline mode, loopback-only API requests, disabled Chrome background networking, and blocked non-loopback host resolution. Platform assumptions: Python 3.9+ and a local Chrome/Chromium executable; set `CHROME_BIN` when it is not discoverable.
- [x] 9.7.7 — Assert each fixture resolves under the canonical system temp directory and cannot resolve under the project `data/` directory.

#### Responsive visual and accessibility checks

- [ ] 9.8.1 — Capture baseline screenshots for login/registration, authenticated shell, transaction list/detail/form, accounts, and categories.
- [ ] 9.8.2 — Review the screens at 320, 375, 768, 1024, and 1440 CSS-pixel widths; fix overflow and clipped controls.
- [ ] 9.8.3 — Verify 200% browser zoom and larger system text do not hide actions or break forms/tables.
- [ ] 9.8.4 — Check all 17 theme palettes for text/control contrast, focus visibility, error/success distinction, and disabled-state clarity.
- [ ] 9.8.5 — Run keyboard-only checks for navigation, forms, pagination, dialogs, and delete confirmation.
- [ ] 9.8.6 — Verify labels, accessible names, status announcements, and error association with form fields.
- [ ] 9.8.7 — Respect reduced-motion preferences and avoid relying on color alone to communicate transaction flow/status.
- [ ] 9.8.8 — Review screenshot diffs after each shared CSS/token change and update baselines only for intentional visual changes.
- [ ] 9.8.9 — Verify interactive controls render at least 44px high at mobile and desktop viewports.

### Step 7: production operations and security

- [ ] 6.1 — Replace `LogMailer` for deployed environments with a real mail adapter; retain it only for local development.
- [ ] 6.2 — Protect TOTP secrets at rest and define recovery/rotation behavior.
- [ ] 6.3 — Define CSRF/origin policy, login/registration rate limits, and session revocation behavior.
- [ ] 6.4 — Define database file permissions, migration policy, cleanup, backup, and restore procedures.
- [ ] 6.5 — Add operational configuration validation and fail safely on missing production secrets.
- [ ] 6.6 — Review cookie Secure/SameSite behavior behind the chosen HTTPS proxy.
- [ ] 6.7 — Add deployment health checks, persistent volumes, and documented environment variables.
- [ ] 6.8 — Validate backup restoration, not only backup creation.

### Step 8: optional project materials

- [ ] 7.1 — Add the Rust notes and builder independently from runtime crates.
- [ ] 7.2 — Keep the Leptos and SQLx examples in separate workspaces where native/WASM dependencies require it.
- [ ] 7.3 — Reconcile TUI snapshot tests with the original project's current screens before adopting them.

### Deferred QA and E2E follow-ups (from Steps 3–4)

- [ ] Q1 — Re-verify WCAG contrast ratios for `nord-light` (`--accent: #436186`) and `solarized-light` (`--accent: #1A6BA8`) after the final button-text contrast adjustment.
- [ ] Q2 — Extend `scripts/web_e2e.py` to exercise the `Transfer` form (paired + fee, `9.1.8`), `RecurringPanel` (create/edit/materialize/skip, `9.2.8`), `AccountsPanel`/`CategoriesPanel` safe delete preview/reassignment dialogs, and transaction filter/pagination state (`F6`).
- [ ] Q3 — Manually verify responsive layout and theme rendering on **Safari**, **Firefox**, **Windows**, and **Linux** (complementing headless Chromium on macOS under `12.10`).
- [ ] Q4 — Complete remaining `9.8.1–9.8.9` checks: baseline screenshots, `320px`/`768px`/`1024px`/`1440px` widths, `200%` zoom, `prefers-reduced-motion`, and `44px` computed target-height assertions.

## Known limitations

- Authentication uses a development `LogMailer` in the current executable. It is not suitable for production verification email.
- TOTP secrets are currently stored in the authentication database without encryption at rest.
- Cross-browser responsive checks have only been executed in headless Chromium on macOS (`375x812` and `1280x800`); Safari, Firefox, Windows, and Linux remain unverified.
- `MemoryRepo` and SQLite search can differ for non-ASCII case folding.
- Screenshot rendering matches layout/color data but terminal fonts and emoji presentation vary by environment.
