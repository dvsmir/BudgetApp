-- A file that was imported. Its transactions, and the categories and tags it created, point
-- to it, so that the import can be undone as a whole.
CREATE TABLE imports (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    file_name  TEXT NOT NULL,
    created_by INTEGER NOT NULL REFERENCES users (id),
    created_at INTEGER NOT NULL DEFAULT (unixepoch())
) STRICT;

ALTER TABLE transactions ADD COLUMN import_id INTEGER REFERENCES imports (id);
ALTER TABLE categories ADD COLUMN import_id INTEGER REFERENCES imports (id);
ALTER TABLE tags ADD COLUMN import_id INTEGER REFERENCES imports (id);

CREATE INDEX transactions_import ON transactions (import_id);
