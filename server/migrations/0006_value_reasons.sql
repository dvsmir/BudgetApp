-- Why a value update changed a tracking account. Only value updates have a reason, which the
-- ledger's check holds, and the ones recorded before reasons existed are market changes.
ALTER TABLE transaction_lines ADD COLUMN reason TEXT
    CHECK (reason IN ('interest', 'dividend', 'costs', 'market'));
UPDATE transaction_lines SET reason = 'market' WHERE kind = 'revaluation';
