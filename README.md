# Walnut

A multi-currency expense tracker with a terminal UI, built to teach Rust.

```
crates/
  walnut-core/     money, currencies, rates, budgets, goals, reports, validation, repository trait
  walnut-sqlite/   SQLite storage (rusqlite): migrations, FTS5 search, backups
  walnut-diesel/   Diesel ORM storage (scaffold only, see STATUS.md)
  walnut-tui/      terminal UI (ratatui): widgets, screens, app logic, screenshot exporter
book/gen/          generated outputs and screen frames used by the notes
STATUS.md          what is implemented, what is scaffolded, what is left
```

Requirements: Rust 1.88 or newer (developed on 1.99.1) and a C compiler (SQLite is built from source).

```
cargo run -p walnut-tui                       # the app, with demo data
cargo test --workspace                        # 65 tests
cargo run -p walnut-core --example money_tour # small runnable tours of the core library
```

Keys inside the app: `1-6` tabs, `j/k` move, `a` add, `e` edit, `d` delete, `space` mark, `/` search,
`f` filter, `p` mark paid, `u` undo, `:` command palette, `?` help, `q` quit.
Use a terminal with true colour and Unicode (Ghostty and iTerm2 work well).
