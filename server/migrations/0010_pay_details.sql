-- What a payment was before taxes and other deductions. It explains income, which stays as it is
-- in the ledger. Whether it still equals that income is calculated and never saved.
CREATE TABLE pay_details (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    payer      TEXT NOT NULL CHECK (payer <> ''),
    payer_key  TEXT NOT NULL,
    period     TEXT,
    date       TEXT NOT NULL,
    currency   TEXT NOT NULL CHECK (currency IN ('EUR', 'USD', 'RUB')),
    -- Recognizes a payslip that was read before. None when entered by hand.
    reference  TEXT UNIQUE,
    created_by INTEGER NOT NULL REFERENCES users (id),
    version    INTEGER NOT NULL DEFAULT 1
) STRICT;

CREATE INDEX pay_details_payer ON pay_details (payer_key, date);

-- Amounts are in hundredths. Pay and allowances raise the gross amount, and the other groups are
-- deductions, which are above zero when they lower the net amount.
CREATE TABLE pay_lines (
    pay_id      INTEGER NOT NULL REFERENCES pay_details (id) ON DELETE CASCADE,
    position    INTEGER NOT NULL,
    description TEXT NOT NULL CHECK (description <> ''),
    grp         TEXT NOT NULL CHECK (
        grp IN ('pay', 'allowance', 'tax', 'pension', 'commission', 'other')
    ),
    amount      INTEGER NOT NULL CHECK (amount <> 0),
    PRIMARY KEY (pay_id, position)
) STRICT, WITHOUT ROWID;

-- The transactions with which the net amount arrived. Each belongs to at most one.
CREATE TABLE pay_transactions (
    transaction_id INTEGER PRIMARY KEY REFERENCES transactions (id) ON DELETE CASCADE,
    pay_id         INTEGER NOT NULL REFERENCES pay_details (id) ON DELETE CASCADE
) STRICT;

CREATE INDEX pay_transactions_pay ON pay_transactions (pay_id);
