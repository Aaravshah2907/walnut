# Walnut Codebase Comparison and Integration Plan

Date: 2026-11-19  
Canonical project: `/Users/aaravshah2975/walnut`
Reference snapshot: `/Users/aaravshah2975/Downloads/walnut-project-updated`

## Current assessment

The original repository remains the canonical product and domain model. The downloaded snapshot is a source reference, not a replacement: its server and Leptos client have been selectively integrated while the original core, CLI/TUI, and storage work remain intact. The browser app is in `extras/walnut-web` as a nested Cargo workspace; the Axum API is `crates/walnut-server` and reuses `walnut-core` and `walnut-sqlite`.

The latest committed browser milestone is `47e28a2` (`walnut-web-transactions-themes-2026-11-19`), which added account/category management, transaction list/search/pagination/details/create/edit/delete, and TUI-aligned browser themes. The current integration adds `walnut web`, automatic browser asset compilation from root `cargo build`, and a Trunk proxy that forwards browser auth requests to Axum with the API path restored.

## Capability comparison

| Area | Original project | Updated snapshot contribution | Current integrated state |
|---|---|---|---|
| Domain and storage | Rich core, SQLite/Diesel repositories, exact money, validation, recurrence, budgets, goals, analytics, import/export | Changes to shared files are older/divergent | Original remains canonical; API uses core and SQLite |
| CLI/TUI | Extensive commands and eight TUI areas, themes, transfers, settings, analytics | Separate server/web tooling | Preserved; `walnut web` starts the local web and API processes |
| Web API | No initial API | Axum auth and financial endpoints | Auth lifecycle and account/category/transaction v1 endpoints are integrated |
| Browser client | No initial browser app | Leptos WASM auth and simple ledger | Leptos app includes auth/TOTP, account/category workflows, transaction CRUD/search/paging, themes |
| Deployment/learning | Existing book and project-specific workflows | Docker/Caddy/backup drafts, SQLx example, additional Rust notes | Deployment hardening and selected teaching assets remain separate follow-up work |

## What the 405 meant

The browser calls `POST /api/register`; the Axum router implements that method and path. Running `trunk serve` directly serves the frontend but, without a backend proxy, the request is sent to Trunk itself and receives `405 Method Not Allowed`. The supported local entry point is `walnut web`, which starts the API and serves Trunk with `/api` proxied to the API. Production deployments must provide the same-origin `/api` proxy. See [`WEB_API_CONTRACT.md`](WEB_API_CONTRACT.md).

## Existing original-project capabilities that still need web support

These should be implemented by adding API DTOs/routes over existing core behavior, followed by browser flows. Do not duplicate financial calculations or replace existing core/TUI code.

1. **Transfers and fees** — atomic paired transfer operation using the repository batch behavior; represent optional fee/category, and reject one-sided edits.
2. **Recurring transactions** — create/edit/list schedules, materialize occurrences, skip/postpone, and subscription controls.
3. **Budgets and goals** — CRUD plus progress calculations and status views.
4. **Reports and analytics** — balances, net worth, category spending, cashflow, forecast, runway, subscription audit, anomalies. Call shared report/analytics code.
5. **Import/export** — CSV/JSON export and import preview, validation report, and atomic commit compatible with current CLI behavior.
6. **Settings and rates** — base currency, date/number preferences, privacy settings, and exchange-rate display/refresh with attribution.
7. **Complete transaction parity** — structured filters, richer kinds/statuses and recurrence-aware controls, loading/error/retry states, accessibility and browser interaction coverage.

The original analytics are already implemented in core/CLI/TUI. This is a web exposure and parity task, not a new analytics-engine task. Destructive account/category deletion needs preview and reassignment semantics before it is added; current account archival and category preservation are safer.

## Next steps, ordered to limit conflicts

### A. Local web workflow — implemented and verified

- `walnut web` starts both processes, serves the browser, and proxies registration to Axum. Trunk strips `/api/`, so its backend base path restores `/api/` for Axum's route table.
- The end-to-end registration probe now returns Axum's `400 invalid_email`, instead of the earlier frontend-server 405.
- The local mailer logs verification URLs. The launcher now sets `WALNUT_BASE_URL` to the browser port so these URLs land on the Leptos verification page; the API port only serves `/api/...` routes.
- Root `cargo build --workspace` compiles `extras/walnut-web`; setup and README list Trunk and WASM prerequisites.
- The CLI dispatches before TUI storage initialization and defaults to loopback ports.

### B. Close the current browser workflow slice

- Add transaction filters (account, category, dates, kind, flow, status), loading/retry states, and pagination-preserving filter behavior.
- Add browser-level tests for auth, validation, create/edit/delete and keyboard/accessibility behavior.
- Finish the server stable-error-code audit and reconcile OpenAPI examples with actual handler semantics.

### C. Add missing original features in dependency order

- Transfers first, because recurring transactions and reports depend on correct movement semantics.
- Recurring schedules and occurrence operations.
- Budgets/goals and progress views.
- Reports and analytics via shared core functions.
- Import/export and settings/rates after API contracts stabilize.

For each feature: document DTO semantics, add API tests, implement browser UI, add client tests, then update status and contract docs. Preserve original repository interfaces and current API compatibility routes.

### D. Harden operations before public deployment

- Replace development `LogMailer` with a configured delivery adapter; protect TOTP secrets at rest.
- Define origin/CSRF controls, authentication throttling, secret handling, session revocation, database permissions/migrations, and backup restore.
- Align Docker/Caddy/backup files with current server configuration and verify persistent storage and restore behavior.

## Guardrails

- Keep `walnut-core`, SQLite/Diesel semantics, and the current TUI as the source of domain truth.
- Keep the Leptos client isolated as a nested workspace; do not copy divergent snapshot versions of shared core/TUI files.
- Preserve exact decimal money and authenticated-user scoping in every API operation.
- Do not expose account/category deletion until its data consequences are explicit and tested.
- Preserve failing tests and fix the implementation/test isolation rather than weakening assertions. The current full workspace run previously showed six TUI integration failures, four involving sandbox home-directory writes and two involving persisted configuration; these are tracked in `STATUS.md`.

## Reference points

- Current implementation tracker and verification record: [`STATUS.md`](STATUS.md).
- API and local development contract: [`WEB_API_CONTRACT.md`](WEB_API_CONTRACT.md).
- Latest committed browser checkpoint: `47e28a2` / `walnut-web-transactions-themes-2026-11-19`.
- The snapshot has no Git metadata, so comparison is by source files and implementation surfaces rather than commit history.
