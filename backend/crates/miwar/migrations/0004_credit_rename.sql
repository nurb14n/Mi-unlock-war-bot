-- Ganti istilah coin menjadi credit tanpa kehilangan data.
ALTER TABLE coin_ledger RENAME TO credit_ledger;
ALTER TABLE coin_packages RENAME TO credit_packages;
ALTER TABLE credit_packages RENAME COLUMN coins TO credits;
ALTER TABLE war_runs RENAME COLUMN coins TO credits;
ALTER TABLE war_runs RENAME COLUMN coin_ledger_id TO credit_ledger_id;
ALTER TABLE payments RENAME COLUMN coins TO credits;
ALTER TABLE payments RENAME COLUMN coin_ledger_id TO credit_ledger_id;
DROP INDEX IF EXISTS idx_coin_ledger_user;
CREATE INDEX IF NOT EXISTS idx_credit_ledger_user ON credit_ledger(tg_user_id);
