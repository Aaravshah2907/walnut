# Walnut Codebase Review and Web Integration Plan

Date: 2026-11-19  
Repositories reviewed:

- Original: `/Users/aaravshah2975/walnut`
- Updated snapshot: `/Users/aaravshah2975/Downloads/walnut-project-updated`
- Original reference tag: `walnut-pre-web-integration-2026-11-19` → `119c90bc2b99d5bf7fbb0c1c21949ac0b3282b7c`

## Executive summary

The original project is the stronger runtime baseline. It contains newer core, CLI, TUI, storage, and analytics work. The updated snapshot contributes a separate Axum API, a small Leptos browser client, deployment scaffolding, and Rust book materials. It should be treated as a source of selected additions, not as a replacement tree.

The most important correction to the earlier planning is that the original financial analytics roadmap is already substantially implemented in code: `forecast.rs`, `runway.rs`, and `anomaly.rs` are exported from `walnut-core`; the CLI has analytics commands; and the dashboard/reports expose a forecast mode. The original `STATUS.md` and `ANALYTICS_PLAN.md` are stale about this work and should be reconciled before planning implementation from scratch.

The main product gap is now web parity: the server API and browser UI expose only a small subset of the original’s existing financial model and workflows. Build web parity by reusing `walnut-core` and repository behavior while keeping the web crate and browser app isolated from TUI implementation details.

## Repository and snapshot comparison

The original working tree is at commit `119c90b` (`feat(import): make Cashew import atomic and previewable`). Its `git status --short` was clean when reviewed. The Downloads snapshot does not contain a `.git` repository, so it cannot be compared by commit ancestry; comparison here is by files and implementation surfaces.

The updated snapshot has additional files for:

- `crates/walnut-server`: Axum API, password/session/token handling, email verification abstraction, TOTP, per-user SQLite files, and API tests.
- `extras/leptos-ui`: a Leptos/WASM browser application with login and a small transaction dashboard.
- `deploy`: Dockerfile, Compose, Caddy, and backup script.
- `book/rustnotes`: Volumes 7 and 8 learning chapters and a book builder.
- Introductory examples and TUI render snapshots.

It also has many changed shared files. Those changes are not safe to copy over the original: the original has newer functionality in its model, repository, transaction workflows, CLI, TUI, and themes. For example, the original repository includes atomic transaction batch insertion, richer recurring behavior, and newer import behavior.

## Current feature inventory

### Original project: established capabilities

- Shared domain core for currencies, exact money, exchange rates, transactions, accounts, categories, recurring schedules, budgets, goals, settings, reports, validation, and repositories.
- SQLite and Diesel storage backends, with a shared repository contract and conformance coverage.
- CLI workflows for accounts, categories, budgets, goals, transfers, recurring transactions, import/export, backup, search, database checks, themes, settings, and shell completions.
- Eight TUI areas: dashboard, transactions, budgets, goals, accounts, categories, reports, and settings. Includes account/category management, privacy mode, file themes, transfer fees, and interactive settings.
- Financial analytics implementation exists in `walnut-core` and CLI/TUI code: velocity, forecast trajectories, safe-to-spend, runway/burn rate, subscription auditing, anomaly detection, and forecast display.

### Updated snapshot: web capabilities

- API routes cover health, registration, email verification, login/logout, current-user lookup, TOTP setup/enable, transaction list/create/delete, and account listing.
- Server uses `walnut-core` validation and `walnut-sqlite` persistence. Blocking SQLite/password work is dispatched via `spawn_blocking`.
- The Leptos browser UI provides login, recent transactions, a basic expense form, and a simple SVG cashflow visualization.
- Deployment files and separate SQLx/Leptos projects provide useful starting points, but are not integrated into the root workspace.

### Web parity gaps relative to the original

The browser/API do not yet expose the original’s full transaction model or operations: income selection, edits, transfers and fees, richer filters, recurring schedules and materialization, category selection workflows, import/export, and undo. Account API currently lists balances but does not provide account CRUD or archive management. There are no category, budget, goal, reports, settings, rates, theme, or analytics endpoints/screens. The browser client also does not yet implement registration/verification, current-user/session restoration, logout, or TOTP setup flows, despite server support for most of those APIs.

## Findings and recommendations

### 1. Keep the original as the canonical domain and storage baseline

Do not copy the updated versions of shared core/TUI/storage files over the original. Add the server as a new crate, adapt it to current APIs, and depend on the original `walnut-core` and `walnut-sqlite`. The original workspace uses `members = ["crates/*"]`, so a server crate placed there joins automatically; verify its manifest/lints and dependency resolution before adding substantial functionality.

The original `Repository` already provides most CRUD and query operations needed for API parity. Prefer adding missing core abstractions only when an actual feature needs them, and keep API request/response DTOs in the server layer rather than exposing database records directly.

### 2. Stabilize an explicit, versioned web API contract

Before implementing screens, define DTOs and semantics for amounts, currencies, dates, transaction kinds/status, filters, pagination, and errors. The current web DTO is intentionally narrow: transaction responses omit fields present in the core model (account, note, kind, status, recurrence, tags, goal, and rate), and the create request selects the first account implicitly. This prevents the web client from using the model correctly and makes later expansion harder.

Use explicit account/category identifiers in create/update requests, return enough data for the UI to render and edit records, and add pagination/filter parameters that map to `TxFilter`. Maintain stable machine-readable error codes. Avoid encoding money as binary floating-point in the browser; retain decimal strings and currency codes.

### 3. Complete authentication lifecycle before broad data features

The server has a useful auth foundation and tests for verification, session expiry, TOTP replay prevention, and user database separation. The browser does not yet complete registration/verification or session restoration and logout. Add those flows and an authenticated app shell before building protected feature pages.

Review production configuration as part of this milestone. The current executable uses `LogMailer`, which logs verification links instead of delivering mail; that is suitable for development only. TOTP secrets are stored in the auth database and should be protected at rest before production use. Add operational controls for rate limiting, origin/CSRF policy, secret management, session cleanup, and deployment configuration. Keep secure cookies enabled behind HTTPS.

### 4. Treat account separation and database lifecycle as core server concerns

The server uses one authentication database and a `user-{id}.db` file per account, which is a straightforward isolation model for an early deployment. Define file permissions, backup/restore behavior, migrations, cleanup, and failure recovery for both the auth DB and user DBs. Ensure every financial handler obtains its repository only from the authenticated user identity and test cross-user access at the API boundary.

### 5. Make analytics a parity and documentation task, not a new core build

The analytics core and original CLI/TUI already exist. First reconcile `STATUS.md` and `ANALYTICS_PLAN.md` with the code. Then expose shared analytics outputs through read-only API endpoints and browser views. Reuse the same converter, report functions, forecast, runway, and anomaly functions; do not reimplement financial formulas in Leptos.

### 6. Keep independent experiments and teaching assets isolated

Retain Leptos as its own workspace while it targets WASM. Keep the SQLx demo isolated because the updated notes identify an SQLite native-link conflict with rusqlite. Bring in the book sources independently from runtime crates. Treat Docker/Caddy/backup assets as drafts until paths, production mail, TLS, health checks, persistent volumes, and backup restore procedures are aligned with the integrated server.

## Suggested staged implementation

### Stage 0 — Make the baseline reviewable

- Keep the new tag as the rollback/reference point.
- Update `STATUS.md` and `ANALYTICS_PLAN.md` to reflect analytics already implemented.
- Add an integration checklist of original behaviors that must remain available.
- Record API DTO conventions and supported client/server versions.

### Stage 1 — Integrate the server skeleton

- Add `crates/walnut-server` from the updated snapshot as a separate crate.
- Adapt imports and interfaces to the original workspace and current core APIs; do not copy shared crates.
- Run the server health route and API tests against the original workspace dependency graph.
- Confirm the user repository is always derived from the authenticated principal.

### Stage 2 — Finish auth UX and production boundaries

- Implement browser registration, email verification, `/api/me` session restoration, logout, and TOTP setup/enable/disable flows.
- Add a real mailer adapter behind the existing `Mailer` trait; keep log delivery for local development.
- Decide and document CSRF/origin protections, rate limits, cookie policy, TOTP secret protection, and backup/restore behavior.

### Stage 3 — Build foundational web financial management

- Add account and category list/create/edit/archive/delete flows with validation and safe deletion behavior.
- Expand transaction list/create/update/delete to cover original transaction fields, account/category choice, kinds/status, notes/tags, and filtering.
- Add transfer creation as an atomic paired transaction operation, including optional fee support.
- Match original import/export semantics where appropriate, including preview and atomic import behavior.

### Stage 4 — Bring original planning features to web

- Add recurring/subscription management and occurrence materialization/skip/postpone controls.
- Add budgets and goals, including progress and relevant settings.
- Add reports, exchange rates, net worth, and analytics endpoints for forecast, runway, subscription audit, and anomalies.
- Build corresponding browser pages using shared core calculations and stable API DTOs.

### Stage 5 — Hardening, deployment, and learning content

- Align deployment files with integrated config and persistent storage; document HTTPS, environment variables, mail setup, backup, and restore.
- Validate operational readiness before public deployment, including migration behavior and user-data isolation.
- Add Rust notes and selected examples without coupling them to runtime builds.
- Use snapshots as supplemental UI evidence after adapting expected output to the original UI.

## Review checklist for each stage

- Original TUI/CLI workflows and repository behavior remain available.
- API handlers use shared validation and domain calculations.
- Each user can access only their own data; list, create, update, delete, search, and analytics paths follow the same authorization rule.
- Money stays exact and currency-aware end to end.
- Database and mail failures return stable client errors without leaking internal details.
- Documentation reflects implemented behavior rather than the older snapshot’s status.

## Scope and caveats

This report is a source-level comparison and integration review, not a production security audit or a claim that either repository currently passes a fresh build. The Downloads folder has no Git metadata, and the codebase status documents disagree with observed implementation: analytics are present in the original source despite being marked pending in its roadmap. Re-run the project’s normal verification commands when implementation begins, as required by the project workflow.
