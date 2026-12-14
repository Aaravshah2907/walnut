# Walnut Todo

Prioritized task list for Walnut (`walnut-core`, `walnut-sqlite`, `walnut-tui`, and web parity).
Ordered by dependency and impact: self-contained TUI form UX first, then command palette actions, then cross-layer schema/archiving changes, followed by the remaining web, local-mode, and deployment checklists from [`STATUS.md`](STATUS.md).

> **Cross-cutting requirement:** Any schema or data-model change must auto-migrate the existing `walnut.db` datafile cleanly and update the Cashew SQLite import (`crates/walnut-sqlite/src/cashew.rs`), using the local `cashew-*.sql` backup as reference.

---

## 1. TUI Transaction Form: Category, Subcategory, Kind Auto-Fill & Quick-Add

- [x] Add **Subcategory** selection alongside **Category** in the transaction add/edit form (`crates/walnut-tui/src/form.rs`, `app.rs`, `ui/overlays.rs`).
- [x] Auto-fill the transaction **Kind** (Expense / Income / etc.) from the chosen category/subcategory instead of cycling it manually with Left/Right.
- [x] Disable or guard Left/Right cycling on the auto-filled Kind field so users don't accidentally overwrite the category-derived kind.
- [x] Update transaction form hints from `← → to change` to autofill-type hints (`auto-filled from category` / `auto-fills Type`).
- [x] Remember the last-used account per category (or overall) as a smart default when opening the New Transaction form.
- [x] Add an optional 1-line **Quick-Add** bar (e.g., `250 coffee @Cash #Food`) that pre-fills amount, note, account, and category.
- [x] Add/update `walnut-tui` form tests covering category → subcategory selection and kind auto-fill/lock.
- [x] Add tests for smart defaults and quick-add parsing on create and edit.

## 2. TUI Category & Account Forms: Live Nerd Font Icon Search / Auto-Suggest

- [x] Embed a compact static `(keywords, glyph)` table (a curated subset of Nerd Fonts' glyph-name index) in `walnut-tui` (extending `NERD_PRESETS` in `crates/walnut-tui/src/form.rs`).
- [x] Filter the table live as the user types in the **Category Name** or **Nerd Icon** field (and reuse for Account forms where applicable).
- [x] Display matching glyph suggestions inline or in a compact popup, and auto-suggest a matching preset when typing the category name.
- [x] Add unit/app-flow tests for live filtering, selection, and fallback to manual icon entry.

## 3. TUI Command Palette & Theme UX

- [x] Expand `Command` and `palette_matches` in `crates/walnut-tui/src/app.rs` (and `keymap.rs` where needed) with additional actions:
  - [x] **Export** (CSV / JSON)
  - [x] **Import** (CSV / JSON / Cashew `.db` via file picker)
  - [x] **Update** (refresh exchange rates / check for updates)
  - [x] **Backup / Restore Backup / DB integrity** & other common maintenance/navigation/view shortcuts (privacy, archived, sort, mark paid, yank, editor, clear filters)
- [x] Add **Live Theme Preview** in the Command Palette / Settings theme picker (previewing colors while navigating, reverting on `Esc`, saving on `Enter`).
- [x] Ensure palette & theme picker overlays are scrollable, overflow-safe, give clear status/toast feedback, and handle errors gracefully.
- [x] Add tests for fuzzy matching, scrolling, live theme preview, and executing the new palette commands.

## 4. Archive Support & Data Safety (`walnut-core`, `walnut-sqlite`, `walnut-tui`)

*(Archiving follows the existing `Account::archived` pattern in `crates/walnut-core/src/model.rs`.)*

- [x] **Core (`crates/walnut-core`)**: Add `archived: bool` to `Goal`, `Budget`, and `Category` (covering both top-level categories and subcategories), plus repository methods/filters for archiving, unarchiving, and querying active vs. archived items.
- [x] **Storage (`crates/walnut-sqlite` / Diesel)**: Add auto-migrating schema migration(s) for `archived` columns on `walnut.db` and update queries/mappers.
- [x] **Cashew Import (`crates/walnut-sqlite/src/cashew.rs`)**: Update Cashew SQLite import to map archived/closed flags (and any new fields) consistently using `cashew-*.sql` as reference.
- [x] **CLI DB Update via Cashew (`crates/walnut-tui/src/cli.rs`, `cli_handler.rs`, `cashew.rs`)**: Add a CLI entry to update/sync an existing `walnut.db` from a Cashew SQLite backup (with `--dry-run` preview and auto-backup).
- [x] **Auto-Backup**: Automatically copy `walnut.db` to a timestamped backup before running schema migrations or CSV/JSON imports.
- [x] **TUI (`crates/walnut-tui`)**: Add archive/unarchive actions and a toggle/filter to show or hide archived Goals, Budgets, Categories, and Subcategories.
- [x] **Safety & Pickers**: Hide archived items from new-transaction/budget/goal pickers by default while preserving historical names/icons on existing transactions and reports.
- [x] **Tests**: Cover migration, auto-backup, repository round-trips, picker exclusion, and TUI archive/unarchive flows.

## 5. TUI Power-User Workflows & Polish

- [ ] **Bulk Selection & Batch Actions**: Support multi-select rows in Transactions (e.g., `Space` to toggle) to bulk-assign category/subcategory, bulk-mark cleared/reconciled, or bulk-delete with a single confirmation.
- [ ] **Dashboard & Status Alerts**: Surface due/overdue recurring items and budgets ≥80% spent directly on the Dashboard or status line, with a one-key shortcut to materialize or inspect.
- [ ] **Saved Filter Presets**: Add quick filter chips/keys in Transactions (`Uncategorized`, `This Month`, `Transfers`, `Pending/Scheduled`) alongside the existing FTS5 search.

## 6. Release & Homebrew Distribution

- [x] **Pre-built Binary Formula (`Formula/walnut.rb`, `scripts/release.sh`)**: Distribute pre-built release tarballs (`bin.install "walnut"`) instead of building from source with `cargo` during `brew install`.
- [ ] **Improve Install Command (`setup.sh`, `README.md`, `Formula/walnut.rb`)**: Streamline the install command/UX for fresh environments (pre-built binary install vs. source setup, clearer prompts, and cross-platform detection).
- [ ] **Release Pipeline Verification**: Ensure every `scripts/release.sh` push syncs multi-arch pre-built binary URLs/SHA256s to the Homebrew tap (and consider adding `linux-arm64` if needed) so end users never reconstruct the executable.

---

## 7. Local Web Runner & Build Verification (from [`STATUS.md`](STATUS.md))

### CLI Runner Lifecycle
- [ ] A8 — Test API port already occupied: report the startup failure clearly and do not silently attach to the unrelated service.
- [ ] A9 — Test browser port already occupied: report the Trunk failure and shut down the API child.
- [ ] A10 — Test API child exits before readiness: stop polling and return its status promptly.
- [ ] A11 — Test API readiness timeout: terminate the child and return a useful timeout error.
- [ ] A12 — Test missing `cargo`/`trunk` executable handling and verify already-started child processes are cleaned up.
- [ ] A13 — Test Ctrl-C shutdown in a terminal: both child processes exit, both ports release, and a subsequent `walnut web` can start.
- [ ] A14 — Test running the CLI from outside the repository working directory while resolving source paths from the compiled manifest path.

### Cargo Build & Setup
- [ ] B4 — Confirm changing a web source, stylesheet, or manifest causes the server build script to rebuild the browser bundle.
- [ ] B5 — Confirm a release-profile root build invokes `trunk build --release`.
- [ ] B6 — Confirm missing Trunk and missing WASM target fail with the documented actionable setup/build messages.
- [ ] B7 — Exercise setup's install prompts on a clean Rust environment without assuming Homebrew, GNU tools, or a macOS-only path.

### Proxy, Registration & Test-Account Reset
- [ ] C5 — Submit a valid registration through the browser origin and assert the proxied API returns `201`.
- [ ] C6 — Cover weak password, malformed JSON, duplicate registration, and valid registration responses through the same-origin proxy.
- [ ] C7 — Verify verification and login requests retain `/api/...` paths through Trunk.
- [ ] C8 — Verify `Set-Cookie` and subsequent authenticated requests work through the browser origin.
- [ ] C9 — Verify a non-API unknown path uses the SPA fallback while unknown `/api/...` routes remain API errors.
- [ ] E4 — Register again with a previously used test email and confirm it is accepted after cleanup.
- [ ] E5 — Confirm old pre-reset verification links remain invalid after re-registration and the new token works only once.
- [ ] E6 — Confirm local account cleanup does not run from normal startup, `walnut web`, or setup without explicit user action.

---

## 8. Browser Visual, Accessibility & Existing Workflow QA

### Existing Browser E2E & Cross-Browser Checks
- [ ] F6 — Add browser interaction tests for transaction create/edit/delete, confirmation cancel/confirm, validation recovery, and pagination/filter state.
- [ ] Q1 — Re-verify WCAG contrast ratios for `nord-light` (`--accent: #436186`) and `solarized-light` (`--accent: #1A6BA8`) after the final button-text contrast adjustment.
- [ ] Q2 — Extend `scripts/web_e2e.py` to exercise the `Transfer` form (paired + fee, `9.1.8`), `RecurringPanel` (create/edit/materialize/skip, `9.2.8`), `AccountsPanel`/`CategoriesPanel` safe delete preview/reassignment dialogs, and transaction filter/pagination state (`F6`).
- [ ] Q3 — Manually verify responsive layout and theme rendering on **Safari**, **Firefox**, **Windows**, and **Linux** (complementing headless Chromium on macOS under `12.10`).
- [ ] Q4 — Complete remaining `9.8.1–9.8.9` checks: baseline screenshots, `320px`/`768px`/`1024px`/`1440px` widths, `200%` zoom, `prefers-reduced-motion`, and `44px` computed target-height assertions.

### Responsive Visual & Accessibility Matrix (`9.8`)
- [ ] 9.8.1 — Capture baseline screenshots for login/registration, authenticated shell, transaction list/detail/form, accounts, and categories.
- [ ] 9.8.2 — Review the screens at 320, 375, 768, 1024, and 1440 CSS-pixel widths; fix overflow and clipped controls.
- [ ] 9.8.3 — Verify 200% browser zoom and larger system text do not hide actions or break forms/tables.
- [ ] 9.8.4 — Check all 17 theme palettes for text/control contrast, focus visibility, error/success distinction, and disabled-state clarity.
- [ ] 9.8.5 — Run keyboard-only checks for navigation, forms, pagination, dialogs, and delete confirmation.
- [ ] 9.8.6 — Verify labels, accessible names, status announcements, and error association with form fields.
- [ ] 9.8.7 — Respect reduced-motion preferences and avoid relying on color alone to communicate transaction flow/status.
- [ ] 9.8.8 — Review screenshot diffs after each shared CSS/token change and update baselines only for intentional visual changes.
- [ ] 9.8.9 — Verify interactive controls render at least 44px high at mobile and desktop viewports.

---

## 9. Opt-In Local TUI Database Mode (Web)

### Design & Implementation (`10`)
- [ ] 10.1 — Define explicit mode selection: authenticated web mode remains the default; local-file mode requires a CLI flag or command option.
- [ ] 10.2 — Decide local database path precedence: explicit CLI path first, then the TUI's configured database path; document behavior when neither exists.
- [ ] 10.3 — Confirm the CLI launches the local API against the same SQLite file the TUI opens, without copying data into `data/user-{id}.db`.
- [ ] 10.4 — Reuse the existing v1 DTOs, core validation, and repository behavior; avoid a second set of finance rules for local mode.
- [ ] 10.5 — Separate local identity from authenticated `CurrentUser` handling so no-login access is enabled only for the explicit local mode.
- [ ] 10.6 — Show an “Open local Walnut data” choice only when the API confirms local mode is enabled; keep login/register for authenticated mode.
- [ ] 10.7 — Make mode and write access visible in the UI before editing; explain that edits affect the TUI database directly.
- [ ] 10.8 — Do not accept arbitrary filesystem paths from browser requests; keep path selection and validation in the local CLI/server process.
- [ ] 10.9 — Reject non-loopback bind addresses in local mode and keep local mode disabled in production configuration.
- [ ] 10.10 — Define how the UI refreshes data changed by the TUI and how concurrent browser/TUI writes surface SQLite busy/conflict errors.
- [ ] 10.11 — Preserve existing account/category safety rules and transaction confirmation behavior in local mode.
- [ ] 10.12 — Document backup expectations and ensure local mode never resets, deletes, or migrates user data silently.
- [ ] 10.13 — Update `WEB_API_CONTRACT.md` with the mode boundary, local endpoint behavior, and error responses before implementing local endpoints.
- [ ] 10.14 — Deliver the first local-data milestone as a read-only preview of accounts, categories, and transactions from the selected TUI database.
- [ ] 10.15 — After read-only parity is verified, add an explicitly enabled edit mode with visible write-state and confirmation for destructive actions.

### Verification & Isolation (`11`)
- [ ] 11.1 — With local mode disabled, assert the local-data choice is unavailable and all existing login/auth behavior is unchanged.
- [ ] 11.2 — With local mode enabled, assert the UI can load data without a login session and the auth database is not used as a local identity store.
- [ ] 11.3 — Open a TUI-created SQLite file and compare account, category, and transaction values with the TUI repository.
- [ ] 11.4 — Edit a transaction in the browser, reopen/refresh the TUI, and assert the same change is present in the same database file.
- [ ] 11.5 — Edit data in the TUI while the browser is open, refresh the browser, and assert it sees the new values without stale cached state.
- [ ] 11.6 — Verify creating/editing/deleting from the browser writes only to the explicitly selected local database.
- [ ] 11.7 — Verify `--db`, configured database path, and missing-path cases follow the documented precedence and produce clear errors.
- [ ] 11.8 — Verify a browser request cannot change the database path, read an arbitrary file, or disclose the absolute path.
- [ ] 11.9 — Verify local mode binds only to loopback and rejects remote/network bind configuration.
- [ ] 11.10 — Verify authenticated web mode still isolates each user's `user-{id}.db` and cannot see the local TUI database.
- [ ] 11.11 — Exercise simultaneous TUI/browser reads and writes; assert no partial transactions and clear handling of lock/busy errors.
- [ ] 11.12 — Verify switching modes cannot carry a local no-login identity or session into authenticated mode.
- [ ] 11.13 — Verify browser reload, logout, and app restart do not delete or reset the local database.
- [ ] 11.14 — Run backup/restore against a database edited in local browser mode and verify restored values in the TUI.
- [ ] 11.15 — In read-only preview mode, assert all write routes are unavailable and the source database remains byte-for-byte/data-equivalent unchanged.
- [ ] 11.16 — In edit mode, assert create/update/delete use the same file and that the read-only mode cannot be enabled accidentally by a browser request.

---

## 10. Web Feature Parity & Acceptance Matrix

### Core Feature Endpoints & Pages (`5`)
- [ ] 5.1 — Add budget API list/create/update/delete and progress summaries.
- [ ] 5.2 — Add goal API list/create/update/delete and progress summaries.
- [ ] 5.3 — Add CSV/JSON import preview, validation report, and atomic commit behavior.
- [ ] 5.4 — Add CSV/JSON export with filters.
- [ ] 5.5 — Add reports for balances, net worth, category spending, and cashflow.
- [ ] 5.6 — Add exchange-rate read/refresh behavior and attribution.
- [ ] 5.7 — Expose forecast, runway, subscription audit, and anomaly results by calling shared core functions.
- [ ] 5.8 — Add browser pages for budgets, goals, reports, and analytics.
- [ ] 5.9 — Add profile settings for base currency, date/number formatting, and privacy preferences.

### Transfers & Fees (`9.1`)
- [ ] 9.1.1 — Create a same-currency transfer and assert exactly two linked legs with equal/opposite amounts.
- [ ] 9.1.2 — Create a cross-currency transfer and assert explicit source/destination currencies and conversion/rate behavior.
- [ ] 9.1.3 — Include an optional fee and assert it is recorded once with the chosen fee category and correct expense sign.
- [ ] 9.1.4 — Force the second leg or fee write to fail and assert the atomic operation leaves no partial rows.
- [ ] 9.1.5 — Reject source equal to destination, missing/archived accounts, invalid amount, invalid date, and invalid category.
- [ ] 9.1.6 — Verify one user's transfer cannot be listed, read, edited, or deleted by another user.
- [ ] 9.1.7 — Reject one-sided transfer leg edits/deletes and verify the pair remains unchanged.
- [ ] 9.1.8 — Browser test source/destination selection, fee toggle, validation errors, confirmation, and refreshed balances.

### Recurrence & Subscription Controls (`9.2`)
- [ ] 9.2.1 — Round-trip each supported schedule unit and interval through API DTOs.
- [ ] 9.2.2 — Test month-end and leap-day dates against the shared recurrence implementation.
- [ ] 9.2.3 — Materialize a due occurrence once; retry and assert no duplicate transaction.
- [ ] 9.2.4 — Assert future occurrences are not created early and end-date boundaries are inclusive as specified.
- [ ] 9.2.5 — Skip one occurrence without shifting later schedule dates.
- [ ] 9.2.6 — Postpone one occurrence and verify original schedule semantics remain intact.
- [ ] 9.2.7 — Reject malformed cadence, non-positive interval, invalid account/category, and cross-user recurrence IDs.
- [ ] 9.2.8 — Browser test create/edit/list, materialize, skip, postpone, empty state, and error recovery.

### Budgets & Goals (`9.3`)
- [ ] 9.3.1 — Test budget create/update/delete DTO validation, currency, date/period boundaries, and duplicate names if uniqueness is chosen.
- [ ] 9.3.2 — Compare budget spend/progress/pace values with shared core calculations for empty, partial, exactly-at-limit, and over-limit periods.
- [ ] 9.3.3 — Test category-scoped and account-scoped budgets across archived and active resources.
- [ ] 9.3.4 — Test goal create/update/delete, target amount, deadline, contributions, remaining amount, and monthly-needed calculations.
- [ ] 9.3.5 — Reject invalid amounts, dates, currencies, resource IDs, and cross-user reads/writes.
- [ ] 9.3.6 — Browser test forms, progress rendering, completion state, validation, and deletion confirmation.

### Reports & Analytics (`9.4`)
- [ ] 9.4.1 — Compare account balances and net worth endpoint values with `walnut-core` report functions for multiple currencies.
- [ ] 9.4.2 — Compare category roll-ups, monthly totals, and cashflow across inclusive date boundaries.
- [ ] 9.4.3 — Test forecast horizon boundaries, empty history, one-period history, and exact decimal/currency output.
- [ ] 9.4.4 — Test runway with positive/zero/negative cashflow and insufficient history; define stable unavailable-result behavior.
- [ ] 9.4.5 — Test subscription audit price changes, annualized totals, and false-positive boundaries against core.
- [ ] 9.4.6 — Test anomaly thresholds and verify ordinary records are not reported as outliers.
- [ ] 9.4.7 — Verify reports and analytics enforce user isolation and bounded date/query inputs.
- [ ] 9.4.8 — Browser tests compare visible totals and charts with the API response and cover empty/error states.

### Import, Export, Settings & Rates (`9.5`)
- [ ] 9.5.1 — Preview valid CSV/JSON without mutating the database; assert counts, warnings, and normalized values.
- [ ] 9.5.2 — Commit a valid import atomically and compare imported values with the preview.
- [ ] 9.5.3 — Inject a bad row/write failure and assert no partial import is committed.
- [ ] 9.5.4 — Test duplicate detection/handling explicitly before implementing import parity.
- [ ] 9.5.5 — Test CSV escaping, commas, quotes, newlines, Unicode, large decimal values, and filtered exports.
- [ ] 9.5.6 — Test settings persistence, invalid values, defaults, and behavior after reload without overwriting malformed config.
- [ ] 9.5.7 — Test exchange-rate refresh success, stale/failure fallback, attribution, supported currencies, and no-network behavior.
- [ ] 9.5.8 — Browser tests cover preview-before-commit, cancellation, export filters, settings reload, and rate refresh feedback.

---

## 11. Production Operations, Security & Hardening

### Implementation (`6`)
- [ ] 6.1 — Replace `LogMailer` for deployed environments with a real mail adapter; retain it only for local development.
- [ ] 6.2 — Protect TOTP secrets at rest and define recovery/rotation behavior.
- [ ] 6.3 — Define CSRF/origin policy, login/registration rate limits, and session revocation behavior.
- [ ] 6.4 — Define database file permissions, migration policy, cleanup, backup, and restore procedures.
- [ ] 6.5 — Add operational configuration validation and fail safely on missing production secrets.
- [ ] 6.6 — Review cookie Secure/SameSite behavior behind the chosen HTTPS proxy.
- [ ] 6.7 — Add deployment health checks, persistent volumes, and documented environment variables.
- [ ] 6.8 — Validate backup restoration, not only backup creation.

### Production & Deployment Regressions (`9.6`)
- [ ] 9.6.1 — Test mail provider success/failure and ensure API responses do not disclose secrets or verification tokens.
- [ ] 9.6.2 — Test login/registration throttling and origin/CSRF enforcement at the HTTP boundary.
- [ ] 9.6.3 — Test session expiration, logout revocation, TOTP replay, recovery/rotation, and secret-at-rest handling.
- [ ] 9.6.4 — Test migrations from the previous schema, interrupted migration recovery, and per-user database permissions.
- [ ] 9.6.5 — Restore a backup into a clean directory and verify auth plus representative user finance data.
- [ ] 9.6.6 — Exercise health checks, persistent-volume restart, and HTTPS cookie behavior through the chosen proxy.

---

## 12. Optional Project Materials & Deferred TUI Snapshots

- [ ] 7.1 — Add the Rust notes and builder independently from runtime crates.
- [ ] 7.2 — Keep the Leptos and SQLx examples in separate workspaces where native/WASM dependencies require it.
- [ ] 7.3 — Reconcile TUI snapshot tests with the original project's current screens before adopting them.
