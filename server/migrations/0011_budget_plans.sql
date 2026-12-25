-- What a household plans to get in a month. It is no money: nothing but the budget reads it.
CREATE TABLE planned_income (
    category_id INTEGER NOT NULL REFERENCES categories (id),
    currency    TEXT NOT NULL CHECK (currency IN ('EUR', 'USD', 'RUB')),
    month       TEXT NOT NULL CHECK (
        month GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]' AND substr(month, 6) BETWEEN '01' AND '12'
    ),
    amount      INTEGER NOT NULL CHECK (amount > 0),
    PRIMARY KEY (category_id, currency, month)
) STRICT, WITHOUT ROWID;

-- What it plans to move to a savings account in a month, in the currency of the money that
-- leaves the on-budget account.
CREATE TABLE planned_savings (
    account_id INTEGER NOT NULL REFERENCES accounts (id),
    currency   TEXT NOT NULL CHECK (currency IN ('EUR', 'USD', 'RUB')),
    month      TEXT NOT NULL CHECK (
        month GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]' AND substr(month, 6) BETWEEN '01' AND '12'
    ),
    amount     INTEGER NOT NULL CHECK (amount > 0),
    PRIMARY KEY (account_id, currency, month)
) STRICT, WITHOUT ROWID;
