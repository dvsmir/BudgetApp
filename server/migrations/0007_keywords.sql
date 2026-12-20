-- Words that sort the rows of a bank statement: into a category, or into a transfer with an
-- account. A keyword belongs to one of them and goes when it is deleted. The id keeps the order
-- in which the keywords were given.
CREATE TABLE keywords (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    text        TEXT NOT NULL CHECK (length(text) BETWEEN 1 AND 100 AND text = trim(text)),
    text_key    TEXT NOT NULL,
    category_id INTEGER REFERENCES categories (id) ON DELETE CASCADE,
    account_id  INTEGER REFERENCES accounts (id) ON DELETE CASCADE,
    CHECK ((category_id IS NULL) <> (account_id IS NULL))
) STRICT;

CREATE UNIQUE INDEX keywords_of_categories ON keywords (category_id, text_key)
    WHERE category_id IS NOT NULL;
CREATE UNIQUE INDEX keywords_of_accounts ON keywords (account_id, text_key)
    WHERE account_id IS NOT NULL;
