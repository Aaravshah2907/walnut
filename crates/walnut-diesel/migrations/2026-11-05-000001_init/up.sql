-- Walnut schema, version 1.
-- Money is always two columns: integer minor units + currency code (never a REAL).
-- Dates are ISO text (YYYY-MM-DD). Exchange rates are decimal text (exact).

CREATE TABLE settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE TABLE accounts (
    id            INTEGER PRIMARY KEY,
    name          TEXT    NOT NULL,
    kind          TEXT    NOT NULL,
    currency      TEXT    NOT NULL,
    opening_minor INTEGER NOT NULL,
    archived      INTEGER NOT NULL DEFAULT 0 CHECK (archived IN (0, 1))
);

CREATE TABLE categories (
    id          INTEGER PRIMARY KEY,
    name        TEXT    NOT NULL,
    parent_id   INTEGER REFERENCES categories (id) ON DELETE SET NULL,
    flow        TEXT    NOT NULL,
    icon_emoji  TEXT    NOT NULL,
    icon_nerd   INTEGER NOT NULL,
    icon_symbol TEXT    NOT NULL,
    color       TEXT    NOT NULL
);

CREATE TABLE goals (
    id           INTEGER PRIMARY KEY,
    name         TEXT    NOT NULL,
    kind         TEXT    NOT NULL,
    target_minor INTEGER NOT NULL,
    currency     TEXT    NOT NULL,
    deadline     TEXT
);

CREATE TABLE transactions (
    id           INTEGER PRIMARY KEY,
    account_id   INTEGER NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    category_id  INTEGER REFERENCES categories (id) ON DELETE SET NULL,
    goal_id      INTEGER REFERENCES goals (id) ON DELETE SET NULL,
    title        TEXT    NOT NULL,
    note         TEXT    NOT NULL DEFAULT '',
    amount_minor INTEGER NOT NULL,
    currency     TEXT    NOT NULL,
    date         TEXT    NOT NULL,
    kind         TEXT    NOT NULL,
    status       TEXT    NOT NULL,
    rate_to_base TEXT,
    recurrence   TEXT,
    tags         TEXT    NOT NULL DEFAULT '[]'
);

CREATE INDEX idx_transactions_date     ON transactions (date DESC, id DESC);
CREATE INDEX idx_transactions_account  ON transactions (account_id);
CREATE INDEX idx_transactions_category ON transactions (category_id);

CREATE TABLE budgets (
    id          INTEGER PRIMARY KEY,
    name        TEXT    NOT NULL,
    limit_minor INTEGER NOT NULL,
    currency    TEXT    NOT NULL,
    period      TEXT    NOT NULL,
    scope       TEXT    NOT NULL
);

CREATE TABLE rates (
    currency TEXT PRIMARY KEY,
    per_base TEXT NOT NULL
);

CREATE TABLE rate_meta (
    id          INTEGER PRIMARY KEY CHECK (id = 1),
    base        TEXT NOT NULL,
    fetched_at  TEXT,
    next_update TEXT
);
