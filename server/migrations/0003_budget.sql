CREATE TABLE category_groups (
    id       INTEGER PRIMARY KEY AUTOINCREMENT,
    name     TEXT NOT NULL,
    name_key TEXT NOT NULL UNIQUE,
    position INTEGER NOT NULL,
    version  INTEGER NOT NULL DEFAULT 1
) STRICT;

ALTER TABLE categories ADD COLUMN group_id INTEGER REFERENCES category_groups (id)
    CHECK (group_id IS NULL OR type = 'expense');

-- Order of expense categories within their group. Income categories are sorted by name.
ALTER TABLE categories ADD COLUMN position INTEGER NOT NULL DEFAULT 0;

UPDATE categories SET position = (
    SELECT count(*) FROM categories earlier
    WHERE earlier.type = 'expense' AND earlier.name_key < categories.name_key
) WHERE type = 'expense';

-- The only row says when budgeting starts. Without it, there is no budget yet.
CREATE TABLE budget_settings (
    id          INTEGER PRIMARY KEY CHECK (id = 1),
    first_month TEXT NOT NULL CHECK (
        first_month GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]'
        AND substr(first_month, 6) BETWEEN '01' AND '12'
    )
) STRICT;

-- Money given to a category in a month. Everything else in the budget is calculated. The
-- amount is negative when money from earlier months was taken back.
CREATE TABLE budget_assignments (
    category_id INTEGER NOT NULL REFERENCES categories (id),
    currency    TEXT NOT NULL CHECK (currency IN ('EUR', 'USD', 'RUB')),
    month       TEXT NOT NULL CHECK (
        month GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]' AND substr(month, 6) BETWEEN '01' AND '12'
    ),
    amount      INTEGER NOT NULL CHECK (amount <> 0),
    PRIMARY KEY (category_id, currency, month)
) STRICT, WITHOUT ROWID;
