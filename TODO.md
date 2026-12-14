# Walnut Todo

Prioritized task list for Walnut (`walnut-core`, `walnut-sqlite`, `walnut-tui`, and web parity).
Ordered by dependency and impact: self-contained TUI form UX first, then command palette actions, then cross-layer schema/archiving changes, followed by web/deployment milestones.

---

## 1. TUI Transaction Form: Category, Subcategory & Kind Auto-Fill

- [ ] Add **Subcategory** selection alongside **Category** in the transaction add/edit form (`crates/walnut-tui/src/form.rs`, `app.rs`, `ui/overlays.rs`).
- [ ] Auto-fill the transaction **Kind** (Expense / Income / etc.) from the chosen category/subcategory instead of cycling it manually with Left/Right.
- [ ] Disable or guard Left/Right cycling on the auto-filled Kind field so users don't accidentally overwrite the category-derived kind.
- [ ] Add/update `walnut-tui` form tests covering category → subcategory selection and kind auto-fill on both create and edit.

## 2. TUI Category & Account Forms: Live Nerd Font Icon Search / Auto-Suggest

- [ ] Embed a compact static `(keywords, glyph)` table (a curated subset of Nerd Fonts' glyph-name index) in `walnut-tui` (extending `NERD_PRESETS` in `crates/walnut-tui/src/form.rs`).
- [ ] Filter the table live as the user types in the **Category Name** or **Nerd Icon** field (and reuse for Account forms where applicable).
- [ ] Display matching glyph suggestions inline or in a compact popup, and auto-suggest a matching preset when typing the category name.
- [ ] Add unit/app-flow tests for live filtering, selection, and fallback to manual icon entry.

## 3. TUI Command Palette Expansion

- [ ] Expand `Command` and `palette_matches` in `crates/walnut-tui/src/app.rs` (and `keymap.rs` where needed) with additional actions:
  - [ ] **Export** (CSV / JSON)
  - [ ] **Import** (CSV / JSON via file picker)
  - [ ] **Update** (refresh exchange rates / check for updates)
  - [ ] **Backup / DB integrity** & other common maintenance/navigation shortcuts
- [ ] Ensure palette actions give clear status/toast feedback and handle errors gracefully.
- [ ] Add tests for fuzzy matching and executing the new palette commands.

## 4. Archive Support for Goals, Budgets, Categories & Subcategories

*(Follows the existing `Account::archived` pattern in `crates/walnut-core/src/model.rs`.)*

- [ ] **Core (`crates/walnut-core`)**: Add `archived: bool` to `Goal`, `Budget`, and `Category` (covering both top-level categories and subcategories), plus repository methods/filters for archiving, unarchiving, and querying active vs. archived items.
- [ ] **Storage (`crates/walnut-sqlite` / Diesel)**: Add schema migration(s) for `archived` columns and update queries/mappers.
- [ ] **TUI (`crates/walnut-tui`)**: Add archive/unarchive actions and a toggle/filter to show or hide archived Goals, Budgets, Categories, and Subcategories.
- [ ] **Safety & Pickers**: Hide archived items from new-transaction/budget/goal pickers by default while preserving historical names/icons on existing transactions and reports.
- [ ] **Tests**: Cover migration, repository round-trips, picker exclusion, and TUI archive/unarchive flows.

---

## 5. Web, Local Runner & Deployment Roadmap (Rearranged)

Detailed checklists and stable test IDs live in [`STATUS.md`](STATUS.md). Recommended execution order:

1. **Test Harness & Local Runner Verification** — Finish remaining `A8–A14`, `B4–B7`, `C5–C9`, `E4–E6` checks in [`STATUS.md`](STATUS.md).
2. **Browser Visual, Auth & Existing Finance Workflows** — Complete deferred QA (`Q1–Q4`, `F6`) and API/workflow parity for transactions, transfers, and recurrence.
3. **Opt-In Local TUI Database Mode** — Implement and verify read-only preview first, then guarded editing against the local TUI SQLite file (`10.1–10.15`, `11.1–11.16`).
4. **Web Feature Parity** — Expose Budgets, Goals, Import/Export, Reports, Exchange Rates, Analytics, and Profile Settings (`5.1–5.9` + acceptance matrix).
5. **Production Hardening & Deployment** — Real mailer, TOTP encryption at rest, CSRF/rate limits, backup/restore verification (`6.1–6.8`).
