-- Full-text search over transactions (SQLite FTS5), kept in sync by triggers.

CREATE VIRTUAL TABLE transactions_fts USING fts5 (
    title, note, tags,
    content = 'transactions',
    content_rowid = 'id',
    tokenize = 'unicode61 remove_diacritics 2'
);

CREATE TRIGGER transactions_ai AFTER INSERT ON transactions BEGIN
    INSERT INTO transactions_fts (rowid, title, note, tags) VALUES (new.id, new.title, new.note, new.tags);
END;

CREATE TRIGGER transactions_ad AFTER DELETE ON transactions BEGIN
    INSERT INTO transactions_fts (transactions_fts, rowid, title, note, tags)
    VALUES ('delete', old.id, old.title, old.note, old.tags);
END;

CREATE TRIGGER transactions_au AFTER UPDATE ON transactions BEGIN
    INSERT INTO transactions_fts (transactions_fts, rowid, title, note, tags)
    VALUES ('delete', old.id, old.title, old.note, old.tags);
    INSERT INTO transactions_fts (rowid, title, note, tags) VALUES (new.id, new.title, new.note, new.tags);
END;

INSERT INTO transactions_fts (transactions_fts) VALUES ('rebuild');
