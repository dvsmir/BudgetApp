-- An account can have the number of its bank account, so that a bank statement finds it.
-- bank_number is shown, bank_number_key is compared: a Dutch IBAN and its domestic number
-- have the same key.
ALTER TABLE accounts ADD COLUMN bank_number TEXT;
ALTER TABLE accounts ADD COLUMN bank_number_key TEXT;

CREATE UNIQUE INDEX accounts_bank_number ON accounts (bank_number_key)
    WHERE bank_number_key IS NOT NULL;
