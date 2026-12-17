-- Skema awal miwar: user Telegram, akun Xiaomi, coin, war, dan pembayaran.

CREATE TABLE tg_users (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    tg_id         INTEGER NOT NULL UNIQUE,
    username      TEXT NOT NULL DEFAULT '',
    created_at_ms INTEGER NOT NULL
);

CREATE TABLE mi_accounts (
    id             INTEGER PRIMARY KEY AUTOINCREMENT,
    tg_user_id     INTEGER NOT NULL REFERENCES tg_users(id) ON DELETE CASCADE,
    label          TEXT NOT NULL,
    xiaomi_user_id TEXT UNIQUE,
    device_id      TEXT,
    send_offset_ms INTEGER NOT NULL DEFAULT 0,
    enabled        INTEGER NOT NULL DEFAULT 1,
    created_at_ms  INTEGER NOT NULL,
    UNIQUE (tg_user_id, label)
);

CREATE TABLE coin_packages (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    name          TEXT NOT NULL,
    coins         INTEGER NOT NULL CHECK (coins > 0),
    price_idr     INTEGER NOT NULL CHECK (price_idr > 0),
    active        INTEGER NOT NULL DEFAULT 1,
    sort_order    INTEGER NOT NULL DEFAULT 0,
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL
);

CREATE TABLE coin_ledger (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    tg_user_id      INTEGER NOT NULL REFERENCES tg_users(id) ON DELETE CASCADE,
    delta           INTEGER NOT NULL,
    reason          TEXT NOT NULL,
    ref             TEXT NOT NULL DEFAULT '',
    idempotency_key TEXT NOT NULL UNIQUE,
    created_at_ms   INTEGER NOT NULL
);

CREATE INDEX idx_coin_ledger_user ON coin_ledger(tg_user_id);

CREATE TABLE war_runs (
    id             INTEGER PRIMARY KEY AUTOINCREMENT,
    account_id     INTEGER NOT NULL REFERENCES mi_accounts(id) ON DELETE CASCADE,
    war_date       TEXT NOT NULL,
    status         TEXT NOT NULL DEFAULT 'scheduled'
                   CHECK (status IN ('scheduled', 'reserved', 'sent', 'success', 'failed', 'unknown')),
    offset_ms      INTEGER NOT NULL DEFAULT 0,
    sent_at_ms     INTEGER,
    est_arrival_ms INTEGER,
    server_ts      INTEGER,
    result_code    INTEGER,
    coin_ledger_id INTEGER REFERENCES coin_ledger(id),
    created_at_ms  INTEGER NOT NULL,
    updated_at_ms  INTEGER NOT NULL,
    UNIQUE (account_id, war_date)
);

CREATE TABLE payments (
    id                INTEGER PRIMARY KEY AUTOINCREMENT,
    tg_user_id        INTEGER NOT NULL REFERENCES tg_users(id) ON DELETE CASCADE,
    package_id        INTEGER NOT NULL REFERENCES coin_packages(id),
    coins             INTEGER NOT NULL,
    amount_idr        INTEGER NOT NULL,
    provider          TEXT NOT NULL DEFAULT 'midtrans',
    provider_order_id TEXT NOT NULL UNIQUE,
    transaction_id    TEXT,
    qr_url            TEXT,
    status            TEXT NOT NULL DEFAULT 'pending'
                      CHECK (status IN ('pending', 'paid', 'expired', 'failed', 'refunded')),
    expires_at_ms     INTEGER NOT NULL,
    paid_at_ms        INTEGER,
    raw_callback      TEXT NOT NULL DEFAULT '',
    coin_ledger_id    INTEGER REFERENCES coin_ledger(id),
    created_at_ms     INTEGER NOT NULL,
    updated_at_ms     INTEGER NOT NULL
);

CREATE TABLE payment_events (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    payment_id    INTEGER NOT NULL REFERENCES payments(id) ON DELETE CASCADE,
    event_id      TEXT NOT NULL,
    created_at_ms INTEGER NOT NULL,
    UNIQUE (payment_id, event_id)
);
