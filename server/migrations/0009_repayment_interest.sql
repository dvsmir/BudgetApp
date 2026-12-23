-- The part of a regular repayment that is interest, in hundredths of a percent, valid from a
-- date until the next one of the account. The interest is calculated and never saved.
CREATE TABLE repayment_interest (
    account_id INTEGER NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    valid_from TEXT NOT NULL,
    hundredths INTEGER NOT NULL CHECK (hundredths BETWEEN 0 AND 10000),
    PRIMARY KEY (account_id, valid_from)
) STRICT, WITHOUT ROWID;

-- Money from on-budget accounts to accounts with regular repayments. The interest is above zero
-- and rounded to hundredths, halves up, as `Percent::of` does.
CREATE VIEW repayments AS
SELECT t.id, t.account_id, t.date, l.amount AS paid,
    (l.amount * coalesce(
        (SELECT r.hundredths FROM repayment_interest r
         WHERE r.account_id = t.account_id AND r.valid_from <= t.date
         ORDER BY r.valid_from DESC LIMIT 1), 0) + 5000) / 10000 AS interest
FROM accounts a
JOIN transactions t ON t.account_id = a.id
JOIN transaction_lines l ON l.transaction_id = t.id AND l.kind = 'transfer' AND l.amount > 0
JOIN transaction_lines o ON o.transfer_id = l.transfer_id AND o.id <> l.id
JOIN transactions ot ON ot.id = o.transaction_id
JOIN accounts b ON b.id = ot.account_id AND b.type = 'onBudget'
WHERE a.repayments = 1;

-- Everything that a balance is the sum of: the lines of all entries, and the interest of
-- repayments. A migration that changes a table of a view has to drop and create it again.
CREATE VIEW ledger_lines AS
SELECT t.account_id, t.date, l.kind, l.reason, l.amount
FROM transactions t JOIN transaction_lines l ON l.transaction_id = t.id
UNION ALL
SELECT account_id, date, 'repaymentInterest', 'interest', -interest
FROM repayments WHERE interest > 0;
