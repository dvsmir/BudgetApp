-- Money paid to a tracking account can be a regular repayment, such as to a mortgage. The
-- dashboard takes it from what is left of a month. Money to other tracking accounts is a
-- transfer like any other.
ALTER TABLE accounts ADD COLUMN repayments INTEGER NOT NULL DEFAULT 0
    CHECK (repayments IN (0, 1) AND (repayments = 0 OR type = 'tracking'));
