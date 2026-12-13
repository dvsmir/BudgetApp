-- AUTOINCREMENT keeps the id of a deleted record from being used again. Otherwise an old
-- browser tab could change a new record that happens to have the same id and version.

CREATE TABLE accounts (
    id       INTEGER PRIMARY KEY AUTOINCREMENT,
    name     TEXT NOT NULL,
    name_key TEXT NOT NULL UNIQUE,
    currency TEXT NOT NULL CHECK (currency IN ('EUR', 'USD', 'RUB')),
    type     TEXT NOT NULL CHECK (type IN ('onBudget', 'tracking')),
    archived INTEGER NOT NULL DEFAULT 0 CHECK (archived IN (0, 1)),
    version  INTEGER NOT NULL DEFAULT 1
) STRICT;

CREATE TABLE categories (
    id       INTEGER PRIMARY KEY AUTOINCREMENT,
    type     TEXT NOT NULL CHECK (type IN ('income', 'expense')),
    name     TEXT NOT NULL,
    name_key TEXT NOT NULL,
    archived INTEGER NOT NULL DEFAULT 0 CHECK (archived IN (0, 1)),
    version  INTEGER NOT NULL DEFAULT 1,
    UNIQUE (type, name_key)
) STRICT;

CREATE TABLE tags (
    id       INTEGER PRIMARY KEY AUTOINCREMENT,
    name     TEXT NOT NULL,
    name_key TEXT NOT NULL UNIQUE,
    archived INTEGER NOT NULL DEFAULT 0 CHECK (archived IN (0, 1)),
    version  INTEGER NOT NULL DEFAULT 1
) STRICT;

CREATE TABLE transfers (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    category_id INTEGER REFERENCES categories (id),
    note        TEXT,
    created_by  INTEGER NOT NULL REFERENCES users (id),
    version     INTEGER NOT NULL DEFAULT 1
) STRICT;

-- One entry in an account, like one row of a bank statement. Amounts are in hundredths of
-- the account's currency. Positive amounts increase the balance.
CREATE TABLE transactions (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    account_id INTEGER NOT NULL REFERENCES accounts (id),
    date       TEXT NOT NULL,
    amount     INTEGER NOT NULL,
    payee      TEXT,
    note       TEXT,
    created_by INTEGER NOT NULL REFERENCES users (id),
    created_at INTEGER NOT NULL DEFAULT (unixepoch()),
    updated_at INTEGER NOT NULL DEFAULT (unixepoch()),
    version    INTEGER NOT NULL DEFAULT 1
) STRICT;

CREATE INDEX transactions_account ON transactions (account_id);
CREATE INDEX transactions_date ON transactions (date, id);

-- What the money of an entry was for. The lines add up to the entry's amount.
CREATE TABLE transaction_lines (
    id             INTEGER PRIMARY KEY,
    transaction_id INTEGER NOT NULL REFERENCES transactions (id) ON DELETE CASCADE,
    position       INTEGER NOT NULL,
    kind           TEXT NOT NULL CHECK (
        kind IN ('income', 'expense', 'refund', 'transfer', 'opening', 'revaluation')
    ),
    amount         INTEGER NOT NULL,
    category_id    INTEGER REFERENCES categories (id),
    transfer_id    INTEGER REFERENCES transfers (id),
    note           TEXT,
    CHECK (
        CASE kind
            WHEN 'income' THEN amount > 0
            WHEN 'refund' THEN amount > 0
            WHEN 'expense' THEN amount < 0
            WHEN 'opening' THEN 1
            ELSE amount <> 0
        END
    ),
    CHECK ((kind IN ('income', 'expense', 'refund')) = (category_id IS NOT NULL)),
    CHECK ((kind = 'transfer') = (transfer_id IS NOT NULL))
) STRICT;

CREATE INDEX transaction_lines_transaction ON transaction_lines (transaction_id);
CREATE INDEX transaction_lines_category ON transaction_lines (category_id);
CREATE INDEX transaction_lines_transfer ON transaction_lines (transfer_id);

CREATE TABLE line_tags (
    line_id INTEGER NOT NULL REFERENCES transaction_lines (id) ON DELETE CASCADE,
    tag_id  INTEGER NOT NULL REFERENCES tags (id),
    PRIMARY KEY (line_id, tag_id)
) STRICT, WITHOUT ROWID;

CREATE INDEX line_tags_tag ON line_tags (tag_id);
