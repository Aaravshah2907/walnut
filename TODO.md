# Walnut Todo

Pending tasks for Walnut (`walnut-core`, `walnut-sqlite`, `walnut-tui`, and release tooling).
All web/browser and production server tasks are grouped at the end under **Section 4 (Optional)**.

> **Cross-cutting rules:**
> - Keep `cargo clippy --workspace --all-targets` at **0 warnings**.
> - Any schema/model change must auto-migrate `walnut.db` (with pre-migration auto-backup) and update `crates/walnut-sqlite/src/cashew.rs` using `cashew-*.sql` as reference.

---

## 1. Release Tooling & Formula (`scripts/release.sh`, `Formula/walnut.rb`)

- [x] **Clean `target/` & Fix `linux-arm64` Release Polling**: Remove `target/` after release in `scripts/release.sh`, wait for `walnut-linux-arm64.tar.gz.sha256`, handle Linux `aarch64` local packaging, and auto-insert `on_linux -> on_arm` in `Formula/walnut.rb`.
- [ ] **Cut Next Release**: Run `./scripts/release.sh <version>` to publish the 4-target pre-built binaries and update `Formula/walnut.rb` (`v0.1.9` → next version).

## 2. TUI Form Completeness (`crates/walnut-tui`)

- [x] **Budget Category Scope Picker (`BudgetForm`)**: Allow choosing `All Spending` or specific category/categories in `BudgetForm` instead of hardcoding `BudgetScope::AllSpending`.
- [x] **Transaction Goal Picker (`Form`)**: Add a `Goal` selector to the Transaction `Form` so transactions can be linked to or unlinked from a `Goal` directly in the TUI.
- [x] **Tests**: Add `app_flow` tests covering scoped budget creation/editing and linking/unlinking transaction goals in the TUI.

## 3. CLI Parity & Cashew Verification (`crates/walnut-tui`, `crates/walnut-sqlite`)

- [x] **CLI `--income` / `--expense` Flags (`budget` & `goal`)**: Add `--income` / `--expense` (or `--flow`) options to `walnut budget` and `walnut goal` subcommands in `crates/walnut-tui/src/cli.rs` and `cli_handler.rs`, plus unit tests.
- [x] **Cashew Real-Backup Smoke Check**: Run `walnut import` and `walnut import --update` against `cashew-2026-12-09-19-48-45-108.sql` in a temporary DB to verify end-to-end compatibility.

---

## 4. Web, Browser & Production Deployment (Optional)

*(Consolidated pending web/browser/server tasks from [`STATUS.md`](STATUS.md). Optional for TUI-only milestones.)*

### 4.1 Local Web Runner & Build Verification (Optional)
- [ ] A8 — Test API port already occupied: report startup failure clearly without attaching to an unrelated service.
- [ ] A9 — Test browser port already occupied: report the Trunk failure and shut down the API child.
- [ ] A10 — Test API child exits before readiness: stop polling and return its status promptly.
- [ ] A11 — Test API readiness timeout: terminate the child and return a useful timeout error.
- [ ] A12 — Test missing `cargo`/`trunk` executable handling and verify already-started child processes are cleaned up.
- [ ] A13 — Test Ctrl-C shutdown in a terminal: both child processes exit, ports release, and a subsequent `walnut web` can start.
- [ ] A14 — Test running the CLI from outside the repository working directory while resolving source paths from the compiled manifest path.
- [ ] B4 — Confirm changing a web source, stylesheet, or manifest causes the server build script to rebuild the browser bundle.
- [ ] B5 — Confirm a release-profile root build invokes `trunk build --release`.
- [ ] B6 — Confirm missing Trunk and missing WASM target fail with documented actionable setup/build messages.
- [ ] B7 — Exercise setup's install prompts on a clean Rust environment without assuming Homebrew, GNU tools, or macOS-only paths.
- [ ] C5 — Submit a valid registration through the browser origin and assert the proxied API returns `201`.
- [ ] C6 — Cover weak password, malformed JSON, duplicate registration, and valid registration responses through the same-origin proxy.
- [ ] C7 — Verify verification and login requests retain `/api/...` paths through Trunk.
- [ ] C8 — Verify `Set-Cookie` and subsequent authenticated requests work through the browser origin.
- [ ] C9 — Verify a non-API unknown path uses the SPA fallback while unknown `/api/...` routes remain API errors.
- [ ] E4 — Register again with a previously used test email and confirm it is accepted after cleanup.
- [ ] E5 — Confirm old pre-reset verification links remain invalid after re-registration and the new token works only once.
- [ ] E6 — Confirm local account cleanup does not run from normal startup, `walnut web`, or setup without explicit user action.

### 4.2 Browser Visual, Accessibility & E2E QA (Optional)
- [ ] F6 — Add browser interaction tests for transaction create/edit/delete, confirmation cancel/confirm, validation recovery, and pagination/filter state.
- [ ] Q1 — Re-verify WCAG contrast ratios for `nord-light` (`--accent: #436186`) and `solarized-light` (`--accent: #1A6BA8`).
- [ ] Q2 — Extend `scripts/web_e2e.py` to exercise `Transfer` (paired + fee, `9.1.8`), `RecurringPanel` (`9.2.8`), safe delete dialogs, and transaction filter/pagination (`F6`).
- [ ] Q3 — Manually verify responsive layout and theme rendering on **Safari**, **Firefox**, **Windows**, and **Linux**.
- [ ] Q4 — Complete remaining `9.8.1–9.8.9` checks (`320px`–`1440px` widths, `200%` zoom, `prefers-reduced-motion`, `44px` target-height assertions).
- [ ] 9.8.1 — Capture baseline screenshots for login/registration, authenticated shell, transaction list/detail/form, accounts, and categories.
- [ ] 9.8.2 — Review screens at 320, 375, 768, 1024, and 1440 CSS-pixel widths; fix overflow and clipped controls.
- [ ] 9.8.3 — Verify 200% browser zoom and larger system text do not hide actions or break forms/tables.
- [ ] 9.8.4 — Check all 17 theme palettes for text/control contrast, focus visibility, error/success distinction, and disabled-state clarity.
- [ ] 9.8.5 — Run keyboard-only checks for navigation, forms, pagination, dialogs, and delete confirmation.
- [ ] 9.8.6 — Verify labels, accessible names, status announcements, and error association with form fields.
- [ ] 9.8.7 — Respect reduced-motion preferences and avoid relying on color alone for transaction flow/status.
- [ ] 9.8.8 — Review screenshot diffs after each shared CSS/token change and update baselines only for intentional changes.
- [ ] 9.8.9 — Verify interactive controls render at least 44px high at mobile and desktop viewports.

### 4.3 Opt-In Local TUI Database Mode for Web (Optional)
- [ ] 10.1–10.5 — Define explicit local-file mode flag, DB path precedence (`--db` > configured path), direct SQLite targeting without copying to `data/user-{id}.db`, shared v1 DTOs/validation, and isolated local identity.
- [ ] 10.6–10.10 — Show “Open local Walnut data” only when enabled, display mode/write-access banner, reject browser-supplied filesystem paths, bind loopback-only, and handle TUI/browser concurrent SQLite busy/refresh states.
- [ ] 10.11–10.15 — Preserve account/category safety rules, document backup expectations, update `WEB_API_CONTRACT.md`, ship read-only preview first, then explicitly enabled edit mode.
- [ ] 11.1–11.8 — Verify local-mode disabled/enabled isolation, TUI↔browser round-trips, `--db` precedence errors, and path-disclosure/traversal protections.
- [ ] 11.9–11.16 — Verify loopback-only bind, `user-{id}.db` isolation, concurrent TUI/browser reads/writes, mode-switch session isolation, backup/restore, and read-only immutability.

### 4.4 Web Feature Parity & Acceptance Matrix (Optional)
- [ ] 5.1–5.2 — Add budget & goal API list/create/update/delete and progress summaries.
- [ ] 5.3–5.4 — Add CSV/JSON import preview, validation report, atomic commit, and filtered export.
- [ ] 5.5–5.7 — Add reports (balances, net worth, category spending, cashflow), exchange-rate read/refresh, and analytics (forecast, runway, subscription audit, anomalies).
- [ ] 5.8–5.9 — Add browser pages for budgets, goals, reports, analytics, and profile settings.
- [ ] 9.1.1–9.1.8 — Transfer & fee API + browser acceptance checks (same/cross-currency, optional fee, atomic rollback, isolation, paired leg edit rejection).
- [ ] 9.2.1–9.2.8 — Recurrence & subscription API + browser acceptance checks (round-trips, month-end/leap-day, idempotent materialization, skip/postpone).
- [ ] 9.3.1–9.3.6 — Budgets & goals API + browser acceptance checks (validation, core parity, archived/active scoping, completion state).
- [ ] 9.4.1–9.4.8 — Reports & analytics API + browser acceptance checks (core parity, boundary cases, isolation, chart/total matching).
- [ ] 9.5.1–9.5.8 — Import, export, settings & exchange-rate API + browser acceptance checks (preview/atomic commit, duplicate handling, CSV escaping, offline fallback).

### 4.5 Production Operations, Security & Hardening (Optional)
- [ ] 6.1–6.4 — Replace `LogMailer`, encrypt TOTP secrets at rest with rotation/recovery, define CSRF/origin & rate-limit policies, and formalize DB permissions/migrations/backup-restore procedures.
- [ ] 6.5–6.8 — Add production secret validation, review HTTPS proxy cookie `Secure`/`SameSite` settings, add health checks/volumes/env docs, and validate backup restoration.
- [ ] 9.6.1–9.6.6 — Production regression tests (mailer/token non-disclosure, throttling/CSRF, session/TOTP replay, migration recovery, backup restore, proxy health/cookies).

### 4.6 Optional Project Materials (Optional)
- [ ] 7.1 — Add the Rust notes and builder independently from runtime crates.
- [ ] 7.2 — Keep the Leptos and SQLx examples in separate workspaces where native/WASM dependencies require it.
